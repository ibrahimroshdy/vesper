//! The panel (`web/dist`), embedded at build time by `build.rs`, served by the hub at `/`.
//!
//! * A file in the table is served with its content type. Vite's hashed assets (`assets/...`)
//!   are cached for a year; `index.html` and `sw.js` are `no-cache`, so a new release is seen on
//!   the next load; the rest (icons, the manifest) for an hour.
//! * Any other path that is not under `/api` and does not look like a file (no dot in its last
//!   segment) is the app's own route (`/screens/kitchen`): it gets `index.html` (SPA fallback).
//! * A missing file (`/assets/gone.js`) and an unknown `/api/...` path are 404.
//! * A binary built without `web/dist` answers every panel path with a one-line page saying so.

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

include!(concat!(env!("OUT_DIR"), "/panel.rs"));

/// One embedded file: path relative to `web/dist`, content type, bytes.
pub type File = (&'static str, &'static str, &'static [u8]);

pub const NOT_BUILT: &str = "<!doctype html><meta charset=utf-8><title>Vesper</title><p>The panel was not built into this binary: run <code>npm ci &amp;&amp; npm run build</code> in <code>web/</code>, then build vesper again.</p>\n";

fn cache_control(path: &str) -> &'static str {
    if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else if path == "index.html" || path == "sw.js" {
        "no-cache"
    } else {
        "public, max-age=3600"
    }
}

fn file(f: &File) -> Response {
    (
        [
            (header::CONTENT_TYPE, f.1),
            (header::CACHE_CONTROL, cache_control(f.0)),
        ],
        f.2,
    )
        .into_response()
}

fn not_found(api: bool) -> Response {
    if api {
        (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({ "error": "no such API route" })),
        )
            .into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "not found\n",
        )
            .into_response()
    }
}

/// The answer for `path` (the request path, with its leading `/`) from `table`.
pub fn serve(table: &'static [File], path: &str) -> Response {
    if path == "/api" || path.starts_with("/api/") {
        return not_found(true);
    }
    let rel = path.trim_start_matches('/');
    if let Some(f) = table.iter().find(|f| f.0 == rel) {
        return file(f);
    }
    let looks_like_file = rel
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'));
    if looks_like_file && rel != "index.html" {
        return not_found(false);
    }
    match table.iter().find(|f| f.0 == "index.html") {
        Some(index) => file(index),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            NOT_BUILT,
        )
            .into_response(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use http_body_util::BodyExt;

    pub static TABLE: &[File] = &[
        (
            "assets/index-AbC123.js",
            "text/javascript; charset=utf-8",
            b"js",
        ),
        ("icon.svg", "image/svg+xml", b"<svg/>"),
        (
            "index.html",
            "text/html; charset=utf-8",
            b"<!doctype html>panel",
        ),
        ("manifest.webmanifest", "application/manifest+json", b"{}"),
        ("sw.js", "text/javascript; charset=utf-8", b"sw"),
    ];

    async fn get(table: &'static [File], path: &str) -> (StatusCode, String, String, Vec<u8>) {
        let r = serve(table, path);
        let h = |k| {
            r.headers()
                .get(k)
                .map(|v: &axum::http::HeaderValue| v.to_str().unwrap().to_owned())
                .unwrap_or_default()
        };
        let (ct, cc) = (h(header::CONTENT_TYPE), h(header::CACHE_CONTROL));
        let status = r.status();
        let body = r.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, ct, cc, body)
    }

    #[tokio::test]
    async fn files_come_with_their_type_and_how_long_to_keep_them() {
        let (s, ct, cc, b) = get(TABLE, "/assets/index-AbC123.js").await;
        assert_eq!((s, b.as_slice()), (StatusCode::OK, b"js".as_slice()));
        assert_eq!(ct, "text/javascript; charset=utf-8");
        assert_eq!(cc, "public, max-age=31536000, immutable");
        let (_, _, cc, _) = get(TABLE, "/sw.js").await;
        assert_eq!(cc, "no-cache");
        let (_, ct, cc, _) = get(TABLE, "/manifest.webmanifest").await;
        assert_eq!(
            (ct.as_str(), cc.as_str()),
            ("application/manifest+json", "public, max-age=3600")
        );
    }

    #[tokio::test]
    async fn app_routes_get_index_html_and_missing_files_do_not() {
        for p in [
            "/",
            "/screens",
            "/screens/kitchen/mirror",
            "/layouts/living-room",
            "/index.html",
        ] {
            let (s, ct, cc, b) = get(TABLE, p).await;
            assert_eq!(s, StatusCode::OK, "{p}");
            assert_eq!(b, b"<!doctype html>panel", "{p}");
            assert_eq!(
                (ct.as_str(), cc.as_str()),
                ("text/html; charset=utf-8", "no-cache")
            );
        }
        let (s, _, _, _) = get(TABLE, "/assets/gone-123.js").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, ct, _, b) = get(TABLE, "/api/v1/nope").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert_eq!(ct, "application/json");
        assert!(String::from_utf8(b).unwrap().contains("error"));
    }

    #[tokio::test]
    async fn without_a_built_panel_it_says_so() {
        let (s, _, _, b) = get(&[], "/screens").await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert!(String::from_utf8(b).unwrap().contains("not built"));
    }

    #[test]
    fn the_build_embedded_the_panel_when_web_dist_exists() {
        let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist");
        if dist.join("index.html").is_file() {
            assert!(PANEL.iter().any(|f| f.0 == "index.html"));
            assert!(PANEL.iter().any(|f| f.0.starts_with("assets/")));
        } else {
            assert!(PANEL.is_empty());
        }
    }
}
