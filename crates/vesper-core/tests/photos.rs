//! The photo screen (decisions W29 to W33): edge to edge between the bars, the visit's own
//! photo, dimmer at night but never dark, out of the rotation while there are no photos, and
//! plain words when there are none.
use serde_json::json;
use vesper_core::photo::{Photo, ANY};
use vesper_core::scene::{rotation, schedule, Model, Renderer, Screen};
use vesper_core::widgets::Region;
use vesper_types::{Layout, Size, WidgetSet};

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

fn layout(rotation_on: bool) -> Layout {
    let mut l: Layout = serde_json::from_value(json!({
        "custom": [{"id": "custom-1", "name": "Photos", "template": "photos"}]
    }))
    .unwrap();
    if rotation_on {
        // The photos alone in the rotation.
        l.rotation.clear();
        l.rotation.push(
            serde_json::from_value(json!({"screen": "custom-1", "enabled": true, "dwell": 30}))
                .unwrap(),
        );
    }
    l
}

fn with_count(n: u32) -> WidgetSet {
    let mut w = WidgetSet::default();
    w.merge_json(&json!({
        "id": "photos", "ok": true, "updatedAt": "2026-10-22T09:00:00.000Z", "source": "Folder",
        "stale": false, "payload": {"count": n, "sources": [], "cacheUsed": 0, "cacheCap": 0}
    }));
    w
}

/// The mean of the field's pixels (under the top bar, over the tab bar), 0 to 255.
fn field_mean(r: &Renderer) -> f64 {
    let px = r.rgba();
    let (mut sum, mut n) = (0f64, 0f64);
    for y in 100..700usize {
        for x in (0..1280usize).step_by(4) {
            let i = (y * 1280 + x) * 4;
            sum += (px[i] as f64 + px[i + 1] as f64 + px[i + 2] as f64) / 3.0;
            n += 1.0;
        }
    }
    sum / n
}

fn draw(l: &Layout, w: &WidgetSet, now: f64, photos: &[Photo], pin: bool) -> Renderer {
    let mut m = Model::new(now, l, w);
    m.rev = 1;
    m.photos = photos;
    if pin {
        m.pin = Screen::from_id("custom-1");
    }
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.render(&m);
    r
}

#[test]
fn a_full_region_runs_edge_to_edge_between_the_bars_on_any_canvas() {
    let r = Region::new("photo", 0.0, 72.0, 1280.0, 672.0, Size::Full);
    for (dw, dh) in [(1280.0, 800.0), (1422.2, 800.0), (1280.0, 1024.0)] {
        let o = r.on(dw, dh);
        assert_eq!((o.x, o.y, o.w), (0.0, 72.0, dw));
        assert_eq!(o.y + o.h, dh - 56.0, "ends on the tab bar at {dw}x{dh}");
    }
    assert_eq!(Renderer::new(1280, 800).photo_field(), (1280, 672));
    assert_eq!(Renderer::new(1920, 1080).photo_field(), (1920, 907));
}

#[test]
fn a_photo_is_dimmer_at_night_but_never_dark() {
    let l = layout(false);
    let w = with_count(1);
    let white = [Photo::solid(ANY, 1280, 672, [255, 255, 255])];
    let day = field_mean(&draw(&l, &w, t("2026-10-22T09:30:00Z"), &white, true));
    let night = field_mean(&draw(&l, &w, t("2026-10-22T19:00:00Z"), &white, true));
    let deep = field_mean(&draw(&l, &w, t("2026-10-22T01:40:00Z"), &white, true));
    assert!(day > 250.0, "a white photo by day is white: {day}");
    assert!(
        night < day * 0.6,
        "night ({night}) is dimmer than day ({day})"
    );
    assert!(
        deep <= night,
        "the deep night ({deep}) is no brighter than the warm night"
    );
    assert!(deep > day * 0.3, "but never dark: {deep}");
}

#[test]
fn a_photo_prepared_at_the_fields_size_is_drawn_pixel_for_pixel() {
    let l = layout(false);
    let w = with_count(1);
    let rgb: Vec<u8> = (0..672u32)
        .flat_map(|y| (0..1280u32).flat_map(move |x| [(x % 251) as u8, (y % 241) as u8, 7]))
        .collect();
    let p = [Photo {
        rgb: rgb.into(),
        ..Photo::solid(ANY, 1280, 672, [0, 0, 0])
    }];
    let r = draw(&l, &w, t("2026-10-22T09:30:00Z"), &p, true);
    let px = r.rgba();
    for (x, y) in [(0u32, 0u32), (640, 300), (1279, 671), (17, 500)] {
        let i = (((y + 72) * 1280 + x) * 4) as usize;
        assert_eq!(&px[i..i + 3], &p[0].at(x, y), "at {x},{y}");
    }
}

#[test]
fn each_visit_draws_its_own_photo() {
    let l = layout(true);
    let w = with_count(2);
    let now = t("2026-10-22T09:30:10Z");
    let m = Model::new(now, &l, &w);
    let visit = schedule(&m).index;
    let photos = [
        Photo::solid(visit, 1280, 672, [200, 0, 0]),
        Photo::solid(visit + 1, 1280, 672, [0, 0, 200]),
    ];
    let here = draw(&l, &w, now, &photos, false);
    let next = draw(&l, &w, now + 30.0 + 5.0, &photos, false);
    let at = |r: &Renderer| {
        let i = ((400 * 1280 + 640) * 4) as usize;
        [r.rgba()[i], r.rgba()[i + 1], r.rgba()[i + 2]]
    };
    assert_eq!(at(&here), [200, 0, 0]);
    assert_eq!(at(&next), [0, 0, 200]);
}

#[test]
fn a_photo_screen_with_no_photos_leaves_the_rotation_and_says_so_when_held() {
    let mut l = layout(true);
    // NOW stays in, so there is a screen to show.
    l.rotation.insert(
        0,
        serde_json::from_value(json!({"screen": "now", "enabled": true, "dwell": 30})).unwrap(),
    );
    let photos = Screen::from_id("custom-1").unwrap();
    assert!(!rotation(&with_count(0), &l).contains(&photos));
    assert!(!rotation(&WidgetSet::default(), &l).contains(&photos));
    assert!(rotation(&with_count(3), &l).contains(&photos));
    let held = draw(&l, &with_count(0), t("2026-10-22T09:30:00Z"), &[], true);
    assert!(
        held.drawn_text().iter().any(|s| s == "No photos to show"),
        "{:?}",
        held.drawn_text()
    );
}

#[test]
fn a_photo_not_here_yet_says_so_rather_than_a_blank_box() {
    let l = layout(false);
    let r = draw(&l, &with_count(4), t("2026-10-22T09:30:00Z"), &[], true);
    assert!(r.drawn_text().iter().any(|s| s == "Photo on its way"));
}

#[test]
fn the_caption_is_the_day_taken_in_the_layouts_date_format() {
    let mut l = layout(false);
    l.screens
        .entry("custom-1".into())
        .or_default()
        .regions
        .insert(
            "photo".into(),
            serde_json::from_value(json!({"kind": "photo", "options": {"caption": true}})).unwrap(),
        );
    let p = [Photo {
        taken: Some("2024-05-12".into()),
        ..Photo::solid(ANY, 640, 336, [90, 90, 90])
    }];
    let r = draw(&l, &with_count(1), t("2026-10-22T09:30:00Z"), &p, true);
    assert!(r.drawn_text().iter().any(|s| s == "12 May 2024"));
    // Off by default.
    let r = draw(
        &layout(false),
        &with_count(1),
        t("2026-10-22T09:30:00Z"),
        &p,
        true,
    );
    assert!(!r.drawn_text().iter().any(|s| s == "12 May 2024"));
}

#[test]
fn a_wall_asks_for_the_visit_up_now_the_one_sliding_out_and_the_next() {
    use vesper_core::scene::photo_visits;
    // The photos and NOW take turns, 30 seconds each: slots alternate.
    let mut l = layout(true);
    l.rotation.push(
        serde_json::from_value(json!({"screen": "now", "enabled": true, "dwell": 30})).unwrap(),
    );
    let w = with_count(3);
    let at = |now: f64| {
        let m = Model::new(now, &l, &w);
        (schedule(&m), photo_visits(&m))
    };
    // Find a moment settled on the photo screen.
    let mut t0 = t("2026-10-22T09:00:00+03:00");
    while at(t0).0.screen != Screen::from_id("custom-1").unwrap() {
        t0 += 30.0;
    }
    let (s, v) = at(t0 + 10.0);
    assert_eq!(v.drawn, vec![s.index]);
    assert_eq!(v.next, Some(s.index + 2), "NOW comes between");
    // On NOW, nothing is drawn; the next photo visit is the slot after.
    let (s, v) = at(t0 + 40.0);
    assert!(v.drawn.is_empty());
    assert_eq!(v.next, Some(s.index + 1));
    // Alone in the rotation, a photo screen slides from its last visit to this one.
    let only = layout(true);
    let m = Model::new(t0, &only, &w);
    let s = schedule(&m);
    let v = photo_visits(&m);
    assert!(s.slide.is_some());
    assert_eq!(v.drawn, vec![s.index - 1, s.index]);
    assert_eq!(v.next, Some(s.index + 1));
    // Held on the photo screen (named in the panel): whichever photo is current.
    let mut m = Model::new(t0, &only, &w);
    m.pin = Screen::from_id("custom-1");
    assert_eq!(
        photo_visits(&m),
        vesper_core::scene::PhotoVisits {
            drawn: vec![ANY],
            next: None
        }
    );
}

#[test]
fn the_field_size_is_known_without_a_renderer_for_any_panel() {
    use vesper_core::panel::Fit;
    use vesper_core::photo::{field_px, panel_field_px};
    for (w, h, scale) in [
        (1280, 800, 1.0),
        (1920, 1080, 1.0),
        (1024, 600, 1.15),
        (800, 480, 1.3),
    ] {
        assert_eq!(
            field_px(w, h, scale),
            Renderer::with_scale(w, h, scale).photo_field(),
            "{w}x{h} at {scale}"
        );
    }
    let fit = Fit {
        edges: [5.0, 5.0, 5.0, 5.0],
        ..Fit::default()
    };
    let (_, _, sw, sh) = fit.safe(1920, 1080);
    assert_eq!(panel_field_px(1920, 1080, fit), field_px(sw, sh, 1.0));
}
