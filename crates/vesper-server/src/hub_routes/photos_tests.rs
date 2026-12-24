//! The screen's photo route and the photos the hub draws itself, through the real router, with a
//! folder of solid-colour pictures made here.

use super::tests::{call, claimed, hub, login, KEY_A};
use super::*;
use crate::config::PhotosCfg;
use crate::photos::Photos;
use axum::http::Method;

struct Pics {
    dir: std::path::PathBuf,
    data: std::path::PathBuf,
}

impl Drop for Pics {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

/// A JPEG of one colour, `w` by `h`, dated.
fn solid(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let px = rgb.repeat((w * h) as usize);
    let jpg = crate::photos::jpeg::encode(&px, w, h, 90).unwrap();
    crate::photos::picture::tests::with_exif(
        &jpg,
        &crate::photos::exif::tests::block(1, Some("2024:05:12 10:00:00")),
    )
}

/// A hub whose photos are `n` red pictures in a folder, already listed.
async fn with_photos(name: &str, n: usize) -> (tests::T, Pics) {
    let base =
        std::env::temp_dir().join(format!("vesper-hub-photos-{name}-{}", std::process::id()));
    let (dir, data) = (base.join("pictures"), base.join("data"));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..n {
        std::fs::write(
            dir.join(format!("p{i}.jpg")),
            solid(160 + i as u32, 90, [210, 30, 30]),
        )
        .unwrap();
    }
    let cfg = PhotosCfg {
        immich: None,
        folder: Some(dir.to_str().unwrap().into()),
        cache_mb: 16,
    };
    let photos = Arc::new(
        Photos::new(
            &cfg,
            &data,
            Arc::new(crate::http::NoNetwork),
            crate::cache::system_clock(),
        )
        .unwrap(),
    );
    photos.refresh(true).await;
    let mut t = hub();
    let h = t.state.hub.take().unwrap().with_photos(Some(photos));
    t.state.hub = Some(h);
    (t, Pics { dir: base, data })
}

/// Put the photos page alone in the Living room's rotation.
async fn photos_only(t: &tests::T, cookie: &str) {
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["custom"] = json!([{"id": "custom-1", "name": "Photos", "template": "photos"}]);
    l["rotation"] = json!([{"page": "custom-1", "enabled": true, "dwell": 30}]);
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &[("cookie", cookie)],
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
}

#[tokio::test]
async fn a_screen_gets_its_visits_photo_with_an_etag_and_the_day_taken() {
    let (t, _p) = with_photos("route", 3).await;
    claimed(&t.state, KEY_A).await;
    let auth = format!("Bearer {KEY_A}");
    let h = [("authorization", auth.as_str())];
    let get = |q: &'static str| call(&t.state, Method::GET, q, &h, None);
    let r = get("/api/v1/screen/photo?visit=100&w=128&h=72").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers[header::CONTENT_TYPE], "image/jpeg");
    assert_eq!(r.headers[photos::TAKEN_HEADER], "2024-05-12");
    let (w, h_px, _) = vesper_core::photo::decode_jpeg(&r.bytes).unwrap();
    assert_eq!((w, h_px), (128, 72), "16:9 on a 16:9 field fills it");
    let etag = r.headers[header::ETAG].to_str().unwrap().to_owned();
    // Asked again (the screen's next poll, a second screen): the same picture, a 304 when it says
    // it has it.
    let again = get("/api/v1/screen/photo?visit=100&w=128&h=72").await;
    assert_eq!(again.headers[header::ETAG], etag.as_str());
    let tagged = call(
        &t.state,
        Method::GET,
        "/api/v1/screen/photo?visit=100&w=128&h=72",
        &[
            ("authorization", auth.as_str()),
            ("if-none-match", etag.as_str()),
        ],
        None,
    )
    .await;
    assert_eq!(tagged.status, StatusCode::NOT_MODIFIED);
    assert!(tagged.bytes.is_empty());
    // The next visit is the next photo.
    let next = get("/api/v1/screen/photo?visit=101&w=128&h=72").await;
    assert_ne!(next.headers[header::ETAG], etag.as_str());
    // A held page: the photo dealt last.
    let held = get("/api/v1/screen/photo?w=128&h=72").await;
    assert_eq!(held.headers[header::ETAG], next.headers[header::ETAG]);
    // A size no page has.
    let r = get("/api/v1/screen/photo?visit=1&w=8&h=8").await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["key"], "w");
    // A field past 3840 a side: prepared at the largest of its shape within it, for the screen
    // to scale (not refused, so it is not asked again and again).
    let r = get("/api/v1/screen/photo?visit=102&w=7680&h=200").await;
    assert_eq!(r.status, StatusCode::OK);
    let (w, h_px, _) = vesper_core::photo::decode_jpeg(&r.bytes).unwrap();
    assert!(w <= 3840 && h_px == 100, "{w}x{h_px}");
}

#[tokio::test]
async fn the_panels_previews_deal_no_photo_a_screen_would_show() {
    let (t, _p) = with_photos("previews", 4).await;
    let cookie = claimed(&t.state, KEY_A).await;
    photos_only(&t, &cookie).await;
    let auth = format!("Bearer {KEY_A}");
    let h = [("authorization", auth.as_str())];
    let screen = |q: &'static str| call(&t.state, Method::GET, q, &h, None);
    // The card the deck deals first (a held page deals nothing).
    let first = screen("/api/v1/screen/photo?w=128&h=72").await.headers[header::ETAG].clone();
    // The owner previews a draft with another rotation, at several moments.
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["custom"] = json!([{"id": "custom-1", "name": "Photos", "template": "photos"}]);
    l["rotation"] = json!([{"page": "custom-1", "enabled": true, "dwell": 20}]);
    for at in ["20:00:00", "20:00:20", "20:00:40", "20:01:00"] {
        let r = call(
            &t.state,
            Method::POST,
            &format!("/api/v1/layouts/living-room/preview.png?at=2026-11-11T{at}Z"),
            &[("cookie", cookie.as_str())],
            Some(l.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{at}");
    }
    // The screen's first visit still gets the first card.
    let r = screen("/api/v1/screen/photo?visit=1&w=128&h=72").await;
    assert_eq!(r.headers[header::ETAG], first);
}

#[tokio::test]
async fn only_a_claimed_screens_key_gets_a_photo() {
    let (t, _p) = with_photos("auth", 1).await;
    let cookie = claimed(&t.state, KEY_A).await;
    let q = "/api/v1/screen/photo?visit=1&w=128&h=72";
    let r = call(&t.state, Method::GET, q, &[], None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = call(
        &t.state,
        Method::GET,
        q,
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "the owner's session is not a screen"
    );
    let r = call(
        &t.state,
        Method::GET,
        q,
        &[("authorization", "Bearer screen-key-not-known-anywhere-0000")],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn no_photos_is_204_and_a_hub_without_photos_has_none_to_give() {
    let (t, _p) = with_photos("none", 0).await;
    claimed(&t.state, KEY_A).await;
    let auth = format!("Bearer {KEY_A}");
    let q = "/api/v1/screen/photo?visit=1&w=128&h=72";
    let r = call(
        &t.state,
        Method::GET,
        q,
        &[("authorization", auth.as_str())],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let t = hub();
    claimed(&t.state, KEY_A).await;
    let r = call(
        &t.state,
        Method::GET,
        q,
        &[("authorization", auth.as_str())],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn screens_and_the_panel_read_the_photos_widget_without_paths() {
    let (t, p) = with_photos("widget", 2).await;
    claimed(&t.state, KEY_A).await;
    let auth = format!("Bearer {KEY_A}");
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/widgets/photos",
        &[("authorization", auth.as_str())],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let w = r.json();
    assert_eq!(w["payload"]["count"], 2);
    assert_eq!(w["payload"]["sources"][0]["kind"], "folder");
    let text = String::from_utf8_lossy(&r.bytes).into_owned();
    assert!(
        !text.contains(p.dir.to_str().unwrap()) && !text.contains("p0.jpg"),
        "{text}"
    );
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/widgets/photos",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(r.json()["payload"]["count"], 2);
}

/// The middle of the photo field in a PNG the hub drew.
fn middle(png_bytes: &[u8]) -> [u8; 3] {
    let mut r = png::Decoder::new(std::io::Cursor::new(png_bytes))
        .read_info()
        .unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let f = r.next_frame(&mut buf).unwrap();
    let samples = f.color_type.samples();
    let (x, y) = (f.width / 2, f.height / 2);
    let i = (y * f.width + x) as usize * samples;
    [buf[i], buf[i + 1], buf[i + 2]]
}

#[tokio::test]
async fn frame_screens_and_the_mirror_show_the_photo_the_hub_prepared() {
    let (t, _p) = with_photos("frame", 2).await;
    let cookie = claimed(&t.state, KEY_A).await;
    photos_only(&t, &cookie).await;
    let auth = format!("Bearer {KEY_A}");
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screen/frame",
        &[("authorization", auth.as_str())],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let c = middle(&r.bytes);
    // Red (210, 30, 30): at least 35% of it deep in the night, never dark.
    assert!(
        c[0] > 60 && c[0] as u32 > 3 * c[1] as u32 && c[0] as u32 > 3 * c[2] as u32,
        "{c:?}"
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen/mirror.png",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let c = middle(&r.bytes);
    assert!(c[0] > 60 && c[0] as u32 > 3 * c[1] as u32, "{c:?}");
}
