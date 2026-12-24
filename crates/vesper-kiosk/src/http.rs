//! A deliberately tiny HTTP/1.1 client over plain TCP (GET, and POST with a JSON body), for the
//! one trusted peer the kiosk talks to: the Vesper server or hub on localhost or the LAN. A screen
//! that belongs to a hub sends its key as `Authorization: Bearer`. No TLS: pointing the kiosk at
//! an https URL is an error, not a silent downgrade.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub struct Url {
    pub host: String,
    pub port: u16,
    pub path: String,
}

pub fn parse_url(s: &str) -> Result<Url, String> {
    let rest = s
        .strip_prefix("http://")
        .ok_or_else(|| format!("only http:// endpoints are supported, got {s:?}"))?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse::<u16>().map_err(|_| format!("bad port in {s:?}"))?,
        ),
        None => (authority, 80),
    };
    if host.is_empty() {
        return Err(format!("no host in {s:?}"));
    }
    Ok(Url {
        host: host.to_string(),
        port,
        path: path.to_string(),
    })
}

/// A response as it came: the status, the headers (names in lower case) and the (de-chunked)
/// body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// The first header called `name` (any case), as sent.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// GET `base` + `path`, returning the body of a 2xx response.
pub fn get(base: &Url, path: &str, timeout: Duration) -> Result<Vec<u8>, String> {
    let r = request(base, "GET", path, None, None, timeout)?;
    ok_body(r)
}

/// GET with the screen's key; any status comes back (a hub says "pending" with a 403).
pub fn get_auth(
    base: &Url,
    path: &str,
    bearer: Option<&str>,
    timeout: Duration,
) -> Result<Response, String> {
    request(base, "GET", path, bearer, None, timeout)
}

/// POST a JSON body, with the screen's key when there is one; any status comes back.
pub fn post_json(
    base: &Url,
    path: &str,
    bearer: Option<&str>,
    body: &serde_json::Value,
    timeout: Duration,
) -> Result<Response, String> {
    let bytes = serde_json::to_vec(body).map_err(|e| format!("encode: {e}"))?;
    request(base, "POST", path, bearer, Some(&bytes), timeout)
}

/// One request on a fresh connection (`Connection: close`), over in `timeout` at most from
/// first to last byte: a peer that answers a byte at a time cannot hold the screen's hub thread
/// past it.
pub fn request(
    base: &Url,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    json: Option<&[u8]>,
    timeout: Duration,
) -> Result<Response, String> {
    // `localhost` resolves to ::1 and 127.0.0.1; the server may listen on only one, so try each.
    let addrs: Vec<_> = (base.host.as_str(), base.port)
        .to_socket_addrs()
        .map_err(|e| format!("resolve {}: {e}", base.host))?
        .collect();
    if addrs.is_empty() {
        return Err(format!("no address for {}", base.host));
    }
    let deadline = Instant::now() + timeout;
    // What is left of `timeout`; an error once it is spent (a socket refuses a zero timeout).
    let left = |what: &str| {
        let t = deadline.saturating_duration_since(Instant::now());
        if t.is_zero() {
            Err(format!("{what}: timed out"))
        } else {
            Ok(t)
        }
    };
    let mut last = String::new();
    let mut stream = None;
    for addr in &addrs {
        let t = match left("connect") {
            Ok(t) => t,
            Err(e) => {
                last = e;
                break;
            }
        };
        match TcpStream::connect_timeout(addr, t) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = format!("connect {addr}: {e}"),
        }
    }
    let mut s = stream.ok_or(last)?;
    s.set_write_timeout(Some(left("write")?)).ok();
    let mut req = format!(
        "{method} {}{} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nAccept: application/json\r\nUser-Agent: vesper-kiosk\r\n",
        base.path.trim_end_matches('/'),
        path,
        base.host,
        base.port
    );
    if let Some(key) = bearer {
        req.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    if let Some(body) = json {
        req.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    req.push_str("\r\n");
    let mut bytes = req.into_bytes();
    if let Some(body) = json {
        bytes.extend_from_slice(body);
    }
    s.write_all(&bytes).map_err(|e| format!("write: {e}"))?;
    let mut raw = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        s.set_read_timeout(Some(left("read")?)).ok();
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            // The socket's timeout, which ends at the deadline (`WouldBlock` on some systems).
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return Err("read: timed out".into())
            }
            Err(e) => return Err(format!("read: {e}")),
        }
    }
    parse_full(&raw)
}

fn ok_body(r: Response) -> Result<Vec<u8>, String> {
    if (200..300).contains(&r.status) {
        Ok(r.body)
    } else {
        Err(format!("HTTP {}", r.status))
    }
}

/// The body of a 2xx response; any other status is an error naming it.
pub fn parse_response(raw: &[u8]) -> Result<Vec<u8>, String> {
    ok_body(parse_full(raw)?)
}

/// Status and body of any response.
pub fn parse_full(raw: &[u8]) -> Result<Response, String> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("no header terminator")?;
    let head = std::str::from_utf8(&raw[..split]).map_err(|_| "non-utf8 headers")?;
    let body = &raw[split + 4..];
    let mut lines = head.lines();
    let status = lines.next().unwrap_or_default();
    let code: u16 = status
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| format!("bad status line {status:?}"))?;
    let header = |name: &str| {
        lines.clone().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case(name)
                .then(|| v.trim().to_ascii_lowercase())
        })
    };
    let body = if header("transfer-encoding").as_deref() == Some("chunked") {
        dechunk(body)?
    } else if let Some(len) = header("content-length").and_then(|v| v.parse::<usize>().ok()) {
        if body.len() < len {
            return Err(format!("short body: {} of {len}", body.len()));
        }
        body[..len].to_vec()
    } else {
        body.to_vec()
    };
    let headers = lines
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        })
        .collect();
    Ok(Response {
        status: code,
        headers,
        body,
    })
}

fn dechunk(mut b: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let eol = b.windows(2).position(|w| w == b"\r\n").ok_or("bad chunk")?;
        let size = usize::from_str_radix(
            std::str::from_utf8(&b[..eol])
                .map_err(|_| "bad chunk size")?
                .split(';')
                .next()
                .unwrap_or("")
                .trim(),
            16,
        )
        .map_err(|_| "bad chunk size")?;
        b = &b[eol + 2..];
        if size == 0 {
            return Ok(out);
        }
        if b.len() < size + 2 {
            return Err("short chunk".into());
        }
        out.extend_from_slice(&b[..size]);
        b = &b[size + 2..];
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            parse_url("http://localhost:7900").unwrap(),
            Url {
                host: "localhost".into(),
                port: 7900,
                path: "/".into()
            }
        );
        assert_eq!(parse_url("http://10.0.0.5/x").unwrap().port, 80);
        assert!(parse_url("https://vesper.example.com").is_err());
        assert!(parse_url("http://:80").is_err());
    }

    #[test]
    fn content_length_chunked_and_close() {
        let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello-extra";
        assert_eq!(parse_response(ok).unwrap(), b"hello");
        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n";
        assert_eq!(parse_response(chunked).unwrap(), b"abcde");
        let close = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nrest";
        assert_eq!(parse_response(close).unwrap(), b"rest");
    }

    /// Regression: the server listened on 127.0.0.1 only while `localhost` resolved to ::1 first.
    #[test]
    fn localhost_reaches_an_ipv4_only_listener() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = [0u8; 512];
            let _ = std::io::Read::read(&mut c, &mut buf);
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        });
        let url = Url {
            host: "localhost".into(),
            port,
            path: "/".into(),
        };
        assert_eq!(get(&url, "/x", Duration::from_secs(2)).unwrap(), b"ok");
    }

    /// Read one whole request (head and a Content-Length body) off a test connection.
    pub(crate) fn read_request(c: &mut std::net::TcpStream) -> String {
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = std::io::Read::read(c, &mut buf).unwrap();
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
            let Some(end) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
                continue;
            };
            let head = String::from_utf8_lossy(&raw[..end]).to_ascii_lowercase();
            let len = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .map(|v| v.trim().parse::<usize>().unwrap())
                .unwrap_or(0);
            if raw.len() >= end + 4 + len {
                break;
            }
        }
        String::from_utf8(raw).unwrap()
    }

    /// One connection: hand back what was asked, answer with `reply`.
    fn serve_once(reply: &'static [u8]) -> (Url, std::sync::mpsc::Receiver<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            tx.send(read_request(&mut c)).unwrap();
            c.write_all(reply).unwrap();
        });
        (parse_url(&format!("http://127.0.0.1:{port}")).unwrap(), rx)
    }

    #[test]
    fn post_json_sends_the_body_and_the_bearer_key() {
        let (url, rx) =
            serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 17\r\n\r\n{\"code\":\"KQ7DXM\"}");
        let body = serde_json::json!({"key": "abc", "version": "0.3.0"});
        let r = post_json(
            &url,
            "/api/v1/enrol",
            Some("s3cret"),
            &body,
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.body, br#"{"code":"KQ7DXM"}"#);
        let req = rx.recv().unwrap();
        let (head, sent) = req.split_once("\r\n\r\n").unwrap();
        assert!(
            head.starts_with("POST /api/v1/enrol HTTP/1.1\r\n"),
            "{head}"
        );
        assert!(head.contains("\r\nAuthorization: Bearer s3cret"), "{head}");
        assert!(
            head.contains("\r\nContent-Type: application/json"),
            "{head}"
        );
        assert!(
            head.contains(&format!("\r\nContent-Length: {}", sent.len())),
            "{head}"
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(sent).unwrap(),
            body
        );
    }

    #[test]
    fn a_keyed_get_hands_back_refusals_with_their_body() {
        let (url, rx) = serve_once(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 35\r\n\r\n{\"state\":\"pending\",\"code\":\"KQ7DXM\"}",
        );
        let r = get_auth(&url, "/api/v1/screen", Some("k"), Duration::from_secs(2)).unwrap();
        assert_eq!(r.status, 403);
        assert_eq!(r.body, br#"{"state":"pending","code":"KQ7DXM"}"#);
        let req = rx.recv().unwrap();
        assert!(req.starts_with("GET /api/v1/screen HTTP/1.1\r\n"), "{req}");
        assert!(req.contains("\r\nAuthorization: Bearer k\r\n"), "{req}");
        assert!(!req.contains("Content-Length"), "{req}");
    }

    #[test]
    fn no_content_is_an_empty_body_and_no_key_sends_no_header() {
        let (url, rx) = serve_once(b"HTTP/1.1 204 No Content\r\n\r\n");
        let r = post_json(
            &url,
            "/api/v1/screen/heartbeat",
            None,
            &serde_json::json!({}),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!((r.status, r.body.len()), (204, 0));
        assert!(!rx.recv().unwrap().contains("Authorization"));
    }

    #[test]
    fn a_peer_answering_a_byte_at_a_time_is_cut_off_at_the_timeout() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let _ = read_request(&mut c);
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\n\r\n");
            // A byte every 100 ms: each read is quick, the whole never ends.
            while c.write_all(b"x").is_ok() {
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let base = parse_url(&format!("http://127.0.0.1:{port}")).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let started = Instant::now();
        std::thread::spawn(move || {
            let _ = tx.send(get(&base, "/slow", Duration::from_millis(800)));
        });
        let got = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the request ends near its timeout");
        assert!(got.unwrap_err().contains("timed out"));
        assert!(
            started.elapsed() < Duration::from_millis(1500),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn https_hubs_are_refused_as_before() {
        assert!(parse_url("https://192.168.1.21:30790").is_err());
    }

    #[test]
    fn errors_are_errors() {
        assert_eq!(
            parse_response(b"HTTP/1.1 503 Service Unavailable\r\n\r\n").unwrap_err(),
            "HTTP 503"
        );
        assert!(parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort").is_err());
        assert!(parse_response(b"garbage").is_err());
    }
}
