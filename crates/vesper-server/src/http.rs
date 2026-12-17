//! The one seam between the widgets and the network. Widgets take an
//! `Arc<dyn Http>`; production uses reqwest, tests inject recorded fixtures.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A request with headers and maybe a JSON body, answered in bytes (the photo sources: an
/// Immich key goes in a header, a preview comes back as a JPEG).
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// `"GET"` or `"POST"`.
    pub method: &'a str,
    pub url: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub json: Option<&'a serde_json::Value>,
    /// The most bytes the answer may have; more is an error.
    pub max_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct BytesResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// A WebDAV request (CalDAV's PROPFIND and REPORT): any method, headers, an XML body. Not
/// `Debug`: its headers carry a password.
#[derive(Clone, Copy)]
pub struct DavRequest<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a str,
    /// The most bytes the answer may have; more is an error, read no further.
    pub max_bytes: usize,
}

/// A WebDAV answer, with where a redirect points (never followed by the reader).
#[derive(Debug, Clone)]
pub struct DavResponse {
    pub status: u16,
    pub body: Vec<u8>,
    pub location: Option<String>,
}

pub trait Http: Send + Sync {
    /// GET `url`. `Err` is a transport failure (never carries the URL, which
    /// may hold a token); a non-2xx status is an `Ok` the caller judges.
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>>;

    /// GET `url` with a body of at most `max_bytes`: a longer one is an `Err`, and is read no
    /// further than the limit. (This default, for test doubles that hold a body whole, judges
    /// its length the same way.)
    fn get_limited<'a>(
        &'a self,
        url: &'a str,
        max_bytes: usize,
    ) -> BoxFut<'a, Result<HttpResponse, String>> {
        Box::pin(async move {
            let res = self.get(url).await?;
            if res.body.len() > max_bytes {
                return Err(too_big(max_bytes));
            }
            Ok(res)
        })
    }

    /// Send `req`. The same rules as `get`: `Err` never carries the URL or a header. A redirect
    /// is not followed (its headers, an API key among them, would go wherever it points): it
    /// comes back as its 3xx for the caller to refuse.
    fn send<'a>(&'a self, _req: Request<'a>) -> BoxFut<'a, Result<BytesResponse, String>> {
        Box::pin(async { Err("this reader sends no requests".to_owned()) })
    }

    /// Send a WebDAV request. As `send`: a redirect is not followed but comes back with its
    /// `Location` (the caller decides whether its host may have the password), and `Err` never
    /// carries the URL or a header.
    fn dav<'a>(&'a self, _req: DavRequest<'a>) -> BoxFut<'a, Result<DavResponse, String>> {
        Box::pin(async { Err("this reader sends no requests".to_owned()) })
    }
}

/// The error for a body past `max` bytes.
pub fn too_big(max: usize) -> String {
    if max >= 1_000_000 && max % 1_000_000 == 0 {
        format!("the response is larger than {} MB", max / 1_000_000)
    } else {
        format!("the response is larger than {max} bytes")
    }
}

pub struct ReqwestHttp {
    client: reqwest::Client,
    /// For `send`: the requests that carry a key in a header never follow a redirect.
    unredirected: reqwest::Client,
}

impl ReqwestHttp {
    pub fn new() -> Self {
        let builder = || {
            reqwest::Client::builder()
                .user_agent(format!("vesper/{}", vesper_types::release_label()))
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(20))
                // A redirect's next server is never told the address it came from: a calendar's
                // secret link is a path.
                .referer(false)
        };
        let client = builder().build().expect("reqwest client");
        let unredirected = builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("reqwest client");
        Self {
            client,
            unredirected,
        }
    }
}

impl Default for ReqwestHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl Http for ReqwestHttp {
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        Box::pin(async move {
            let res = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|e| e.without_url().to_string())?;
            let status = res.status().as_u16();
            let body = res.text().await.map_err(|e| e.without_url().to_string())?;
            Ok(HttpResponse { status, body })
        })
    }

    fn get_limited<'a>(
        &'a self,
        url: &'a str,
        max_bytes: usize,
    ) -> BoxFut<'a, Result<HttpResponse, String>> {
        Box::pin(async move {
            let res = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|e| e.without_url().to_string())?;
            let status = res.status().as_u16();
            let body = body_within(res, max_bytes).await?;
            Ok(HttpResponse {
                status,
                body: calendar_text(body),
            })
        })
    }

    fn send<'a>(&'a self, req: Request<'a>) -> BoxFut<'a, Result<BytesResponse, String>> {
        Box::pin(async move {
            let mut b = match req.method {
                "POST" => self.unredirected.post(req.url),
                _ => self.unredirected.get(req.url),
            };
            for (k, v) in req.headers {
                b = b.header(*k, *v);
            }
            if let Some(j) = req.json {
                b = b
                    .header("content-type", "application/json")
                    .body(serde_json::to_vec(j).map_err(|e| e.to_string())?);
            }
            let res = b.send().await.map_err(|e| e.without_url().to_string())?;
            let status = res.status().as_u16();
            let body = body_within(res, req.max_bytes).await?;
            Ok(BytesResponse { status, body })
        })
    }

    fn dav<'a>(&'a self, req: DavRequest<'a>) -> BoxFut<'a, Result<DavResponse, String>> {
        Box::pin(async move {
            let method = reqwest::Method::from_bytes(req.method.as_bytes())
                .map_err(|_| "not an HTTP method".to_owned())?;
            let mut b = self
                .unredirected
                .request(method, req.url)
                .body(req.body.to_owned());
            for (k, v) in req.headers {
                b = b.header(*k, *v);
            }
            let res = b.send().await.map_err(|e| e.without_url().to_string())?;
            let status = res.status().as_u16();
            let location = res
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let body = body_within(res, req.max_bytes).await?;
            Ok(DavResponse {
                status,
                body,
                location,
            })
        })
    }
}

/// `res`'s body, at most `max` bytes of it, read a chunk at a time so one that never ends stops
/// at the limit.
async fn body_within(mut res: reqwest::Response, max: usize) -> Result<Vec<u8>, String> {
    if res.content_length().is_some_and(|n| n > max as u64) {
        return Err(too_big(max));
    }
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| e.without_url().to_string())? {
        if body.len() + chunk.len() > max {
            return Err(too_big(max));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// An `Http` with no network: every request fails. What a state built for tests or previews
/// reads with until one is injected, so nothing there reaches the internet by accident.
pub struct NoNetwork;

impl Http for NoNetwork {
    fn get<'a>(&'a self, _url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        Box::pin(async { Err("no network here".to_owned()) })
    }
}

/// A calendar's bytes as text. Its lines are folded by the byte, and some servers fold inside a
/// character: those are unfolded first, so the character is whole. What is still not UTF-8 is
/// marked, never refused.
fn calendar_text(body: Vec<u8>) -> String {
    let body = match String::from_utf8(body) {
        Ok(s) => return s,
        Err(e) => e.into_bytes(),
    };
    let mut out = Vec::with_capacity(body.len());
    let mut rest = body.as_slice();
    while let Some((&b, after)) = rest.split_first() {
        rest = after;
        out.push(b);
        // Within a character when what follows the fold is a byte no character starts with.
        let fold = [&b"\r\n "[..], b"\r\n\t", b"\n ", b"\n\t"]
            .into_iter()
            .find(|f| b >= 0x80 && after.starts_with(f));
        if let Some(next) = fold.and_then(|f| after.get(f.len()..)) {
            if next.first().is_some_and(|n| n & 0xc0 == 0x80) {
                rest = next;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encode a query value (keeps unreserved characters and ',').
pub fn pct(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b',') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Handler = dyn Fn(&str) -> Result<HttpResponse, String> + Send + Sync;

    /// A scripted `Http` that records every URL it is asked for.
    #[derive(Clone)]
    pub struct FakeHttp {
        pub urls: Arc<Mutex<Vec<String>>>,
        handler: Arc<Handler>,
    }

    impl FakeHttp {
        pub fn new(
            f: impl Fn(&str) -> Result<HttpResponse, String> + Send + Sync + 'static,
        ) -> Self {
            Self {
                urls: Arc::default(),
                handler: Arc::new(f),
            }
        }
        pub fn ok(body: &'static str) -> Self {
            Self::new(move |_| {
                Ok(HttpResponse {
                    status: 200,
                    body: body.to_owned(),
                })
            })
        }
        pub fn status(code: u16) -> Self {
            Self::new(move |_| {
                Ok(HttpResponse {
                    status: code,
                    body: "nope".into(),
                })
            })
        }
        pub fn requested(&self) -> Vec<String> {
            self.urls.lock().unwrap().clone()
        }
    }

    impl Http for FakeHttp {
        fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
            self.urls.lock().unwrap().push(url.to_owned());
            let r = (self.handler)(url);
            Box::pin(async move { r })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server on this machine that answers every request with `size` bytes: with a
    /// Content-Length under `/declared`, and without one (read to the end) anywhere else.
    async fn serve(size: usize) -> std::net::SocketAddr {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let declared = buf[..n].starts_with(b"GET /declared");
                    let head = if declared {
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n")
                    } else {
                        "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_owned()
                    };
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all("x".repeat(size).as_bytes()).await;
                });
            }
        });
        addr
    }

    #[tokio::test]
    async fn a_body_past_the_limit_is_refused_and_read_no_further() {
        let addr = serve(3000).await;
        let http = ReqwestHttp::new();
        for path in ["declared", "streamed"] {
            let url = format!("http://{addr}/{path}");
            let e = http.get_limited(&url, 1000).await.unwrap_err();
            assert_eq!(e, "the response is larger than 1000 bytes", "{path}");
            let ok = http.get_limited(&url, 3000).await.unwrap();
            assert_eq!((ok.status, ok.body.len()), (200, 3000), "{path}");
        }
        assert_eq!(too_big(5_000_000), "the response is larger than 5 MB");
    }

    /// RFC 5545 folds a line every 75 bytes, and some servers fold inside a character.
    #[test]
    fn a_character_folded_in_two_is_whole_again() {
        let folded = |s: &str, at: usize| {
            let b = s.as_bytes();
            [&b[..at], b"\r\n ", &b[at..]].concat()
        };
        let line = "SUMMARY:Caf\u{e9} \u{1f600}";
        for at in 1..line.len() {
            let text = calendar_text(folded(line, at));
            let one: Vec<_> = crate::ics::unfold(&text).unwrap().collect();
            assert_eq!(one, [line], "folded at byte {at}");
        }
        // Text with nothing wrong is left as it is, line ends and all; other bytes are marked.
        assert_eq!(calendar_text(b"A:1\r\n 2\r\n".to_vec()), "A:1\r\n 2\r\n");
        assert_eq!(
            calendar_text(b"A:caf\xe9\r\nB:2".to_vec()),
            "A:caf\u{fffd}\r\nB:2"
        );
    }

    #[tokio::test]
    async fn a_keyed_request_does_not_follow_a_redirect_to_another_host() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        // Where the redirect points: it records whatever reaches it.
        let elsewhere = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let to = elsewhere.local_addr().unwrap();
        let reached = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let r = reached.clone();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = elsewhere.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                r.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buf[..n]).into_owned());
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    )
                    .await;
            }
        });
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let from = source.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = source.accept().await {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let head = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://localhost:{}/stolen\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    to.port()
                );
                let _ = sock.write_all(head.as_bytes()).await;
            }
        });
        let url = format!("http://{from}/api/assets/x/thumbnail");
        let res = ReqwestHttp::new()
            .send(Request {
                method: "GET",
                url: &url,
                headers: &[("x-api-key", "a-key-for-this-test-only")],
                json: None,
                max_bytes: 1024,
            })
            .await
            .unwrap();
        assert_eq!(res.status, 302, "the redirect comes back to the caller");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            reached.lock().unwrap().is_empty(),
            "nothing reached the other host: {:?}",
            reached.lock().unwrap()
        );
    }

    #[tokio::test]
    async fn a_webdav_request_keeps_its_method_body_and_headers_and_hands_a_redirect_back() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let h = heard.clone();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                while !String::from_utf8_lossy(&got).contains("</propfind>") {
                    match sock.read(&mut buf).await {
                        Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                        _ => break,
                    }
                }
                let text = String::from_utf8_lossy(&got).into_owned();
                let answer = if text.starts_with("PROPFIND /moved ") {
                    "HTTP/1.1 301 Moved\r\nLocation: /dav/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
                } else {
                    format!("HTTP/1.1 207 Multi-Status\r\nContent-Length: 3000\r\nConnection: close\r\n\r\n{}", "x".repeat(3000))
                };
                h.lock().unwrap().push(text);
                let _ = sock.write_all(answer.as_bytes()).await;
            }
        });
        let http = ReqwestHttp::new();
        let ask = |url: String, max_bytes: usize| {
            let http = &http;
            async move {
                http.dav(DavRequest {
                    method: "PROPFIND",
                    url: &url,
                    headers: &[("depth", "0"), ("authorization", "Basic dGVzdDp0ZXN0")],
                    body: "<propfind xmlns='DAV:'></propfind>",
                    max_bytes,
                })
                .await
            }
        };
        let moved = ask(format!("http://{addr}/moved"), 1024).await.unwrap();
        assert_eq!(
            (moved.status, moved.location.as_deref()),
            (301, Some("/dav/"))
        );
        let ok = ask(format!("http://{addr}/dav/"), 3000).await.unwrap();
        assert_eq!((ok.status, ok.body.len(), ok.location), (207, 3000, None));
        let e = ask(format!("http://{addr}/dav/"), 1000).await.unwrap_err();
        assert_eq!(e, "the response is larger than 1000 bytes");
        let heard = heard.lock().unwrap().clone();
        assert_eq!(heard.len(), 3, "the redirect was not followed");
        let first = heard[0].to_lowercase();
        assert!(
            first.contains("depth: 0") && first.contains("authorization: basic "),
            "{first}"
        );
        // Nothing listening: the error says so without the address's path.
        let gone = ask("http://127.0.0.1:1/secret-path".into(), 10)
            .await
            .unwrap_err();
        assert!(!gone.contains("secret-path"), "{gone}");
    }

    #[test]
    fn pct_encodes_like_a_query_string_but_keeps_commas() {
        assert_eq!(pct("Africa/Cairo"), "Africa%2FCairo");
        assert_eq!(pct("a,b"), "a,b");
        assert_eq!(pct("São Paulo"), "S%C3%A3o%20Paulo");
    }

    #[tokio::test]
    async fn a_redirect_never_tells_the_next_server_where_it_came_from() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let h = heard.clone();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let text = String::from_utf8_lossy(&buf[..n]).into_owned();
                // To another name of this machine: another host to the client.
                let answer = if text.starts_with("GET /private-") {
                    format!("HTTP/1.1 302 Found\r\nLocation: http://localhost:{}/next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", addr.port())
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_owned()
                };
                h.lock().unwrap().push(text);
                let _ = sock.write_all(answer.as_bytes()).await;
            }
        });
        let http = ReqwestHttp::new();
        let url = format!("http://127.0.0.1:{}/private-5f1e9c/basic.ics", addr.port());
        assert_eq!(http.get(&url).await.unwrap().body, "ok");
        assert_eq!(http.get_limited(&url, 10).await.unwrap().body, "ok");
        let heard = heard.lock().unwrap().clone();
        let next: Vec<&String> = heard
            .iter()
            .filter(|t| t.starts_with("GET /next"))
            .collect();
        assert_eq!(next.len(), 2, "both followed: {heard:?}");
        for t in next {
            assert!(!t.to_lowercase().contains("referer"), "{t}");
            assert!(!t.contains("private-5f1e9c"), "{t}");
        }
    }
}
