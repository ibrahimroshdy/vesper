//! The documentation (`docs-site/dist`, an Astro Starlight build with `base: '/docs'`), embedded
//! at build time by `build.rs`, served at `/docs` whether or not the hub is on.
//!
//! * `/docs/` is `index.html`; a page is its folder (`/docs/hub/deploy/` is
//!   `hub/deploy/index.html`), and the same path without its slash is sent to the one with it.
//! * Cache rules as the panel's: Astro's hashed files (`_astro/...`) are kept for a year; pages
//!   (`.html`) and the search index (`pagefind/...`, whose entry file is not hashed) are
//!   `no-cache`, so a new release is seen on the next load; the rest (the icon) for an hour.
//! * An unknown path is the site's own `404.html`, with status 404.
//! * A binary built without `docs-site/dist` answers every docs path with a one-line page.

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};

include!(concat!(env!("OUT_DIR"), "/docs.rs"));

pub use crate::panel::File;

pub const NOT_BUILT: &str = "<!doctype html><meta charset=utf-8><title>Vesper docs</title><p>The documentation was not built into this binary: run <code>npm ci &amp;&amp; npm run build</code> in <code>docs-site/</code>, then build vesper again.</p>\n";

fn cache_control(path: &str) -> &'static str {
    if path.starts_with("_astro/") {
        "public, max-age=31536000, immutable"
    } else if path.ends_with(".html") || path.starts_with("pagefind/") {
        "no-cache"
    } else {
        "public, max-age=3600"
    }
}

fn file(f: &File, status: StatusCode) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, f.1),
            (header::CACHE_CONTROL, cache_control(f.0)),
        ],
        f.2,
    )
        .into_response()
}

/// The answer for `path` (the request path, `/docs` or under it) from `table`.
pub fn serve(table: &'static [File], path: &str) -> Response {
    if table.is_empty() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            NOT_BUILT,
        )
            .into_response();
    }
    let Some(rel) = path.strip_prefix("/docs") else {
        return not_found(table);
    };
    if rel.is_empty() {
        return Redirect::permanent("/docs/").into_response();
    }
    let Some(rel) = rel.strip_prefix('/') else {
        // `/docsfoo` is not under the docs.
        return not_found(table);
    };
    let find = |p: &str| table.iter().find(|f| f.0 == p);
    if rel.is_empty() || rel.ends_with('/') {
        return match find(&format!("{rel}index.html")) {
            Some(f) => file(f, StatusCode::OK),
            None => not_found(table),
        };
    }
    if let Some(f) = find(rel) {
        return file(f, StatusCode::OK);
    }
    if find(&format!("{rel}/index.html")).is_some() {
        return Redirect::permanent(&format!("/docs/{rel}/")).into_response();
    }
    not_found(table)
}

fn not_found(table: &'static [File]) -> Response {
    match table.iter().find(|f| f.0 == "404.html") {
        Some(f) => file(f, StatusCode::NOT_FOUND),
        None => (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "not found\n",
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
            "404.html",
            "text/html; charset=utf-8",
            b"<!doctype html>lost",
        ),
        ("_astro/print.AbC123.css", "text/css; charset=utf-8", b"css"),
        ("favicon.svg", "image/svg+xml", b"<svg/>"),
        (
            "hub/deploy/index.html",
            "text/html; charset=utf-8",
            b"<!doctype html>deploy",
        ),
        (
            "index.html",
            "text/html; charset=utf-8",
            b"<!doctype html>start",
        ),
        (
            "pagefind/pagefind.js",
            "text/javascript; charset=utf-8",
            b"pf",
        ),
    ];

    async fn get(table: &'static [File], path: &str) -> (StatusCode, String, String, String) {
        let r = serve(table, path);
        let h = |k| {
            r.headers()
                .get(k)
                .map(|v: &axum::http::HeaderValue| v.to_str().unwrap().to_owned())
                .unwrap_or_default()
        };
        let (cc, loc) = (h(header::CACHE_CONTROL), h(header::LOCATION));
        let status = r.status();
        let body = r.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, cc, loc, String::from_utf8(body).unwrap())
    }

    #[tokio::test]
    async fn pages_are_their_folders_and_never_kept() {
        for (p, want) in [
            ("/docs/", "<!doctype html>start"),
            ("/docs/index.html", "<!doctype html>start"),
            ("/docs/hub/deploy/", "<!doctype html>deploy"),
        ] {
            let (s, cc, _, b) = get(TABLE, p).await;
            assert_eq!(
                (s, b.as_str(), cc.as_str()),
                (StatusCode::OK, want, "no-cache"),
                "{p}"
            );
        }
    }

    #[tokio::test]
    async fn a_page_without_its_slash_is_sent_to_the_one_with_it() {
        for (p, to) in [
            ("/docs", "/docs/"),
            ("/docs/hub/deploy", "/docs/hub/deploy/"),
        ] {
            let (s, _, loc, _) = get(TABLE, p).await;
            assert_eq!(
                (s, loc.as_str()),
                (StatusCode::PERMANENT_REDIRECT, to),
                "{p}"
            );
        }
    }

    #[tokio::test]
    async fn hashed_files_for_a_year_the_search_index_never_the_rest_an_hour() {
        let (s, cc, _, b) = get(TABLE, "/docs/_astro/print.AbC123.css").await;
        assert_eq!((s, b.as_str()), (StatusCode::OK, "css"));
        assert_eq!(cc, "public, max-age=31536000, immutable");
        let (_, cc, _, _) = get(TABLE, "/docs/pagefind/pagefind.js").await;
        assert_eq!(cc, "no-cache");
        let (_, cc, _, _) = get(TABLE, "/docs/favicon.svg").await;
        assert_eq!(cc, "public, max-age=3600");
    }

    #[tokio::test]
    async fn an_unknown_path_is_the_sites_own_404() {
        for p in [
            "/docs/nope/",
            "/docs/nope",
            "/docs/_astro/gone.css",
            "/docsx",
        ] {
            let (s, _, _, b) = get(TABLE, p).await;
            assert_eq!(
                (s, b.as_str()),
                (StatusCode::NOT_FOUND, "<!doctype html>lost"),
                "{p}"
            );
        }
    }

    #[tokio::test]
    async fn without_a_built_site_it_says_so() {
        let (s, _, _, b) = get(&[], "/docs/").await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert!(b.contains("not built"));
    }

    #[test]
    fn the_build_embedded_the_docs_when_docs_site_dist_exists() {
        let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs-site/dist");
        if dist.join("index.html").is_file() {
            assert!(DOCS.iter().any(|f| f.0 == "index.html"));
            assert!(DOCS.iter().any(|f| f.0 == "404.html"));
            assert!(DOCS.iter().any(|f| f.0.starts_with("_astro/")));
        } else {
            assert!(DOCS.is_empty());
        }
    }
}
