//! The browser screen's page (spec "browser screens", 2026-11-13): any device with a screen and a
//! browser (an iPad, a TV's browser, an old laptop, a phone) becomes a screen at `/display`.
//!
//! A small hand-written page, not the panel: one HTML file and one plain ES5 script, so a TV
//! browser as old as Chromium 38 runs it (`web/src/lib/display-page.test.ts` parses the script as
//! ES5 and checks every newer API is guarded). It enrols with a key it keeps, shows the hub's
//! claim card, then the hub's pictures once a second, sends a heartbeat every 30 s with what it
//! measured about itself (`vesper_types::BrowserInfo`), goes full screen on a tap and keeps the
//! screen awake (Screen Wake Lock, else a tiny muted video kept playing, served here).
//!
//! * `GET /display`, `/display/`: the page, with the hub's version in it (the page reloads itself
//!   when the hub's version changes, so a screen left on for months runs the current page).
//! * `GET /display/display.js`, `manifest.webmanifest` (full screen from the home screen),
//!   `keep-awake.mp4`, `keep-awake.webm`, `icon-192.png`.
//!
//! On with the hub only: without `DATA_DIR` there is nothing to enrol with.

use crate::routes::AppState;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

/// The page; `@@VERSION@@` is the hub's version.
pub const PAGE: &str = include_str!("display_page/index.html");
/// The script: ES5 only.
pub const SCRIPT: &str = include_str!("display_page/display.js");
pub const MANIFEST: &str = include_str!("display_page/manifest.webmanifest");
/// Black, a few frames, a silent track: played muted and looped, it keeps a browser without
/// the Wake Lock API from letting the screen sleep. Made by `display_page/make-video.sh`.
pub const MP4: &[u8] = include_bytes!("display_page/keep-awake.mp4");
pub const WEBM: &[u8] = include_bytes!("display_page/keep-awake.webm");
/// The home screen icon (the brand mark).
pub const ICON: &[u8] = include_bytes!("../../../assets/brand/icon-192.png");

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/display", get(page))
        .route("/display/", get(page))
        .route("/display/{file}", get(file))
}

/// The version as the page may carry it: letters, digits and `.+-_`, else `dev`.
pub fn page_version(v: &str) -> String {
    let ok = !v.is_empty()
        && v.len() <= 64
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'));
    if ok {
        v.to_owned()
    } else {
        "dev".to_owned()
    }
}

async fn page(State(s): State<AppState>) -> Response {
    let html = PAGE.replace("@@VERSION@@", &page_version(&s.version));
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        html,
    )
        .into_response()
}

async fn file(Path(name): Path<String>) -> Response {
    let (ct, cache, body): (&str, &str, &'static [u8]) = match name.as_str() {
        "display.js" => (
            "text/javascript; charset=utf-8",
            "no-cache",
            SCRIPT.as_bytes(),
        ),
        "manifest.webmanifest" => ("application/manifest+json", "no-cache", MANIFEST.as_bytes()),
        "keep-awake.mp4" => ("video/mp4", "public, max-age=86400", MP4),
        "keep-awake.webm" => ("video/webm", "public, max-age=86400", WEBM),
        "icon-192.png" => ("image/png", "public, max-age=86400", ICON),
        _ => {
            return (
                StatusCode::NOT_FOUND,
                [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                "not found\n",
            )
                .into_response()
        }
    };
    (
        [(header::CONTENT_TYPE, ct), (header::CACHE_CONTROL, cache)],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_version_goes_into_the_page() {
        assert_eq!(page_version("v0.1.30"), "v0.1.30");
        assert_eq!(page_version("0.3.0+sha.abc"), "0.3.0+sha.abc");
        assert_eq!(page_version(""), "dev");
        assert_eq!(page_version("v1\";alert(1)//"), "dev");
        assert_eq!(page_version(&"9".repeat(65)), "dev");
    }

    #[test]
    fn the_page_and_its_script_carry_no_module_or_newer_syntax_markers() {
        // The thorough check is the ES5 parse in web/; this keeps the obvious out of the crate.
        assert!(PAGE.contains("@@VERSION@@"));
        assert!(!PAGE.contains("type=\"module\""));
        for bad in ["=>", "`", "async ", "await ", "fetch("] {
            assert!(!SCRIPT.contains(bad), "display.js has {bad:?}");
        }
    }
}
