//! What a new screen downloads from the hub: the installer and the screen binary.
//!
//! * `GET /install`: `pi/install.sh` with the hub's address filled in: `VESPER_HUB_URL`, else the
//!   address this very request came to, which the device asking can plainly reach ([`asked_at`]).
//!   When neither will do, a script without an address cannot work, so it is a three-line script
//!   that says what to set and exits 1 ([`NO_HUB_URL`]): `curl -fsSL` hides the body of an error
//!   status, and the user would see only "curl: (22)".
//! * `GET /kiosk/vesper?arch=aarch64|x86_64`: the static screen binary for that architecture,
//!   from `$VESPER_KIOSK_DIR/<arch>/vesper` (default `/opt/vesper/kiosk`), streamed. Without
//!   `arch`, this very executable, as before (the current Pi follows the pod's version).
//! * `GET /kiosk/vesper.sha256?arch=`: `<hex>  vesper\n`, computed once per file version.
//!
//! These routes are always on: they do not depend on `DATA_DIR`.

use crate::routes::AppState;
use axum::body::{Body, Bytes};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use tokio::io::AsyncReadExt;

/// The installer, as built into this binary.
pub const SCRIPT: &str = include_str!("../../../pi/install.sh");
/// Replaced in the script by the hub's screen address.
pub const MARKER: &str = "@@VESPER_HUB_URL@@";
/// `/install` on a hub that does not know its screen address: say why, on stderr, and fail.
pub const NO_HUB_URL: &str = "#!/bin/sh
echo 'vesper: this hub does not know the address screens reach it at.' >&2
echo 'Set VESPER_HUB_URL on the hub (http://<lan-address>:<port>), restart it, then run this again.' >&2
exit 1
";
pub const DEFAULT_KIOSK_DIR: &str = "/opt/vesper/kiosk";
/// The architectures a screen binary is built for.
pub const ARCHES: [&str; 2] = ["aarch64", "x86_64"];

pub struct Install {
    /// `VESPER_HUB_URL`: how screens reach the hub (`http://192.168.1.21:30790`).
    pub hub_url: Option<String>,
    pub kiosk_dir: PathBuf,
    /// sha256 by file, with the (mtime, length) it was computed for.
    sums: Mutex<HashMap<PathBuf, (SystemTime, u64, String)>>,
}

/// `VESPER_HUB_URL`, the hub's address as screens reach it: empty is `None`. A screen speaks plain http
/// only, so one installed with an `https://` address, or with no scheme, could never reach the hub.
/// The error names the variable.
fn parse_hub_url(v: &str) -> Result<Option<String>, String> {
    let v = v.trim();
    if v.is_empty() {
        return Ok(None);
    }
    let why = match v.strip_prefix("http://") {
        Some(host) if host.is_empty() || host.starts_with('/') => "the address has no host",
        Some(_) if v.chars().any(|c| c.is_whitespace() || c.is_control()) => {
            "an address has no spaces"
        }
        Some(_) => return Ok(Some(v.trim_end_matches('/').to_owned())),
        None if v.starts_with("https://") => {
            "screens speak plain http to the hub, so give its own port on your network"
        }
        None => "a screen address starts with http://",
    };
    Err(format!(
        "VESPER_HUB_URL {v:?}: {why}, like http://192.168.1.10:7900"
    ))
}

/// `VESPER_HUB_URL`, else its name before 0.7, `VESPER_WALL_URL`; an empty one is not set.
pub fn hub_url_from(env: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["VESPER_HUB_URL", "VESPER_WALL_URL"]
        .into_iter()
        .find_map(|k| env(k).filter(|v| !v.trim().is_empty()))
}

/// The address a request came to, from its `Host`: `http://192.168.1.10:7900`. `None` for this
/// machine's own names, which mean another machine to a screen, and for a name reached over TLS,
/// which a screen does not speak. Letters, digits, dots, dashes, a port and an IPv6 address's
/// brackets only: it goes into a shell script.
fn asked_at(headers: &HeaderMap) -> Option<String> {
    if headers
        .get("x-forwarded-proto")
        .is_some_and(|p| p != "http")
    {
        return None;
    }
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-:[]".contains(c);
    let name = host.trim_start_matches('[');
    let own = ["localhost", "127.", "::1", "0.0.0.0"];
    (!host.is_empty() && host.chars().all(plain) && !own.iter().any(|o| name.starts_with(o)))
        .then(|| format!("http://{host}"))
}

impl Install {
    /// A screen address no screen can use is said in the log and counts as not set: `/install` then asks
    /// for a real one. It never stops the hub, whose browser screens need no such address.
    pub fn new(hub_url: Option<String>, kiosk_dir: PathBuf) -> Self {
        let hub_url = parse_hub_url(&hub_url.unwrap_or_default()).unwrap_or_else(|e| {
            crate::log::warn_!("{e}. Until then it counts as not set");
            None
        });
        Self {
            hub_url,
            kiosk_dir,
            sums: Mutex::new(HashMap::new()),
        }
    }

    pub fn from_env() -> Self {
        Self::new(
            hub_url_from(|k| std::env::var(k).ok()),
            std::env::var_os("VESPER_KIOSK_DIR")
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(DEFAULT_KIOSK_DIR)),
        )
    }

    /// The binary for `arch`: this executable when `None`.
    fn binary(&self, arch: Option<&str>) -> Result<PathBuf, Response> {
        match arch {
            None => std::env::current_exe()
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()),
            Some(a) if ARCHES.contains(&a) => {
                let p = self.kiosk_dir.join(a).join("vesper");
                if p.is_file() {
                    Ok(p)
                } else {
                    Err(not_found(format!(
                        "no screen binary for {a} on this hub (looked for {})",
                        p.display()
                    )))
                }
            }
            Some(a) => Err(not_found(format!(
                "no screen binary for {a:?}; this hub has aarch64 and x86_64"
            ))),
        }
    }

    /// The file's sha256, cached until its mtime or length changes.
    fn sha256(&self, path: &Path) -> std::io::Result<String> {
        let meta = std::fs::metadata(path)?;
        let key = (meta.modified()?, meta.len());
        if let Some((m, l, h)) = self.sums.lock().unwrap().get(path) {
            if (*m, *l) == key {
                return Ok(h.clone());
            }
        }
        let mut f = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let h = crate::keys::hex(&hasher.finalize());
        self.sums
            .lock()
            .unwrap()
            .insert(path.to_owned(), (key.0, key.1, h.clone()));
        Ok(h)
    }
}

fn not_found(msg: String) -> Response {
    (
        StatusCode::NOT_FOUND,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        msg + "\n",
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct ArchQuery {
    arch: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/install", get(install))
        .route("/kiosk/vesper", get(binary))
        .route("/kiosk/vesper.sha256", get(checksum))
}

async fn install(State(s): State<AppState>, headers: HeaderMap) -> Response {
    let script = match s.install.hub_url.clone().or_else(|| asked_at(&headers)) {
        None => NO_HUB_URL.to_owned(),
        Some(url) => SCRIPT.replace(MARKER, &url),
    };
    (
        [
            (header::CONTENT_TYPE, "text/x-shellscript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        script,
    )
        .into_response()
}

async fn binary(State(s): State<AppState>, Query(q): Query<ArchQuery>) -> Response {
    let path = match s.install.binary(q.arch.as_deref()) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let file = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let len = file.metadata().await.map(|m| m.len()).ok();
    // 64 KiB at a time: a ten-megabyte binary never sits in memory whole.
    let stream = futures_util::stream::unfold(Some(file), |f| async move {
        let mut f = f?;
        let mut buf = vec![0u8; 64 * 1024];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, std::io::Error>(Bytes::from(buf)), Some(f)))
            }
            Err(e) => Some((Err(e), None)),
        }
    });
    let mut res = (
        [(header::CONTENT_TYPE, "application/octet-stream")],
        Body::from_stream(stream),
    )
        .into_response();
    if let Some(n) = len {
        res.headers_mut().insert(header::CONTENT_LENGTH, n.into());
    }
    res
}

async fn checksum(State(s): State<AppState>, Query(q): Query<ArchQuery>) -> Response {
    let path = match s.install.binary(q.arch.as_deref()) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let inst = s.install.clone();
    match tokio::task::spawn_blocking(move || inst.sha256(&path)).await {
        Ok(Ok(h)) => (
            [
                (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            format!("{h}  vesper\n"),
        )
            .into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::Registry;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[test]
    fn the_hubs_address_is_read_under_its_name_before_0_7_too() {
        fn env(set: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
            let set: Vec<(String, String)> = set
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            move |k| set.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
        }
        let new = "http://192.168.1.21:30790";
        assert_eq!(hub_url_from(env(&[])), None);
        assert_eq!(
            hub_url_from(env(&[("VESPER_WALL_URL", new)])).as_deref(),
            Some(new)
        );
        assert_eq!(
            hub_url_from(env(&[("VESPER_HUB_URL", " "), ("VESPER_WALL_URL", new)])).as_deref(),
            Some(new),
            "an empty one is not set"
        );
        assert_eq!(
            hub_url_from(env(&[
                ("VESPER_HUB_URL", new),
                ("VESPER_WALL_URL", "http://192.168.1.9:7900")
            ]))
            .as_deref(),
            Some(new)
        );
    }

    fn kiosk_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vesper-kiosk-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("aarch64")).unwrap();
        d
    }

    fn state(url: Option<&str>, dir: PathBuf) -> AppState {
        AppState::new(crate::hub_routes::tests::cfg(), Registry::new(vec![]))
            .with_install(Install::new(url.map(String::from), dir))
    }

    async fn get(s: &AppState, uri: &str) -> (StatusCode, HeaderMapLite, Vec<u8>) {
        let res = crate::router(s.clone())
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let st = res.status();
        let h = HeaderMapLite(
            res.headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_owned()))
                .collect(),
        );
        (
            st,
            h,
            res.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
    }

    struct HeaderMapLite(Vec<(String, String)>);
    impl HeaderMapLite {
        fn get(&self, k: &str) -> Option<&str> {
            self.0.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
        }
    }

    #[tokio::test]
    async fn install_fills_in_the_hub_address_and_refuses_without_one() {
        let s = state(Some("http://192.168.1.21:30790/"), kiosk_dir("install"));
        let (st, h, body) = get(&s, "/install").await;
        assert_eq!(st, StatusCode::OK);
        assert!(h
            .get("content-type")
            .unwrap()
            .starts_with("text/x-shellscript"));
        let text = String::from_utf8(body).unwrap();
        assert!(text.contains("http://192.168.1.21:30790"), "{text}");
        assert!(!text.contains(MARKER));
        assert!(SCRIPT.contains(MARKER), "the script carries the marker");
    }

    /// One `docker run` with nothing set: a device that could ask can be told where it asked.
    #[test]
    fn without_a_hub_address_the_one_asked_at_will_do() {
        let at = |pairs: &[(&'static str, &'static str)]| {
            let mut h = HeaderMap::new();
            for (k, v) in pairs {
                h.insert(*k, v.parse().unwrap());
            }
            asked_at(&h)
        };
        for (host, want) in [
            ("192.168.1.10:7900", Some("http://192.168.1.10:7900")),
            ("hub.lan", Some("http://hub.lan")),
            ("[fd00::10]:7900", Some("http://[fd00::10]:7900")),
            ("localhost:7900", None),
            ("127.0.0.1:7900", None),
            ("[::1]:7900", None),
            ("$(reboot)", None),
            ("a';reboot;'", None),
            ("", None),
        ] {
            assert_eq!(at(&[("host", host)]).as_deref(), want, "{host}");
        }
        assert_eq!(at(&[]), None);
        let tls = [
            ("host", "vesper.example.com"),
            ("x-forwarded-proto", "https"),
        ];
        assert_eq!(at(&tls), None, "a screen speaks no TLS");
    }

    #[tokio::test]
    async fn install_without_a_hub_address_names_the_one_it_was_asked_at() {
        let s = state(None, kiosk_dir("install-host"));
        let req = Request::builder()
            .uri("/install")
            .header("host", "192.168.1.10:7900")
            .body(Body::empty())
            .unwrap();
        let res = crate::router(s).oneshot(req).await.unwrap();
        let body = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("http://192.168.1.10:7900"));
        assert!(!text.contains(MARKER));
    }

    /// `curl -fsSL HUB/install | sudo sh` hides a 503's body, so the user saw only
    /// "curl: (22)". Without a screen address the hub answers 200 with a script that says why and
    /// fails, so the pipe prints the reason and stops.
    #[tokio::test]
    async fn without_a_screen_address_install_is_a_script_that_says_why_and_fails() {
        let s = state(None, kiosk_dir("install-none"));
        let (st, h, body) = get(&s, "/install").await;
        assert_eq!(st, StatusCode::OK);
        assert!(h
            .get("content-type")
            .unwrap()
            .starts_with("text/x-shellscript"));
        let path =
            std::env::temp_dir().join(format!("vesper-install-none-{}.sh", std::process::id()));
        std::fs::write(&path, &body).unwrap();
        let out = std::process::Command::new("sh")
            .arg(&path)
            .output()
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(out.status.code(), Some(1), "it fails");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains("VESPER_HUB_URL"), "{said}");
        assert!(out.stdout.is_empty());
    }

    #[tokio::test]
    async fn the_binary_and_its_checksum_by_architecture() {
        let d = kiosk_dir("arch");
        let bin: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(d.join("aarch64/vesper"), &bin).unwrap();
        let s = state(None, d.clone());
        let (st, h, body) = get(&s, "/kiosk/vesper?arch=aarch64").await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(h.get("content-length"), Some("200000"));
        assert_eq!(body, bin);
        let (st, _, sum) = get(&s, "/kiosk/vesper.sha256?arch=aarch64").await;
        assert_eq!(st, StatusCode::OK);
        let want = crate::keys::hex(&Sha256::digest(&bin));
        assert_eq!(String::from_utf8(sum).unwrap(), format!("{want}  vesper\n"));
        // A new binary in place: a new checksum (the cache follows the file).
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(d.join("aarch64/vesper"), b"newer").unwrap();
        let (_, _, sum) = get(&s, "/kiosk/vesper.sha256?arch=aarch64").await;
        let want = crate::keys::hex(&Sha256::digest(b"newer"));
        assert_eq!(String::from_utf8(sum).unwrap(), format!("{want}  vesper\n"));
        // Missing or unknown: 404 naming the arch.
        let (st, _, body) = get(&s, "/kiosk/vesper?arch=x86_64").await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        assert!(String::from_utf8(body).unwrap().contains("x86_64"));
        let (st, _, body) = get(&s, "/kiosk/vesper.sha256?arch=riscv64").await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        assert!(String::from_utf8(body).unwrap().contains("riscv64"));
        let (st, _, _) = get(&s, "/kiosk/vesper?arch=../../etc").await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn without_arch_it_is_this_executable_as_before() {
        let s = state(None, kiosk_dir("legacy"));
        let res = crate::router(s.clone())
            .oneshot(
                Request::builder()
                    .uri("/kiosk/vesper")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let exe = std::env::current_exe().unwrap();
        let len = std::fs::metadata(&exe).unwrap().len();
        assert_eq!(
            res.headers()[header::CONTENT_LENGTH],
            len.to_string().as_str()
        );
        let (st, _, sum) = get(&s, "/kiosk/vesper.sha256").await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(sum.len(), 64 + "  vesper\n".len());
    }
}
