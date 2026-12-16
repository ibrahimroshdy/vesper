//! The running version, very quiet, in the top bar right after "VESPER" (owner's ask,
//! 2026-11-12): only when the model carries one, never on a card, at the 22-unit floor, in the
//! dimmest grey that still reads on the bar at every hour.
use serde_json::Value;
use std::path::PathBuf;
use vesper_core::palette::Palette;
use vesper_core::scene::{Card, Link, Model, Renderer, Screen, TextBox};
use vesper_types::{Layout, WidgetSet};

fn live() -> WidgetSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    for id in [
        "clock",
        "host",
        "weather",
        "prayer",
        "events",
        "markets",
        "homelab",
        "cluster",
        "homelab-gatus",
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
        set.merge_json(&serde_json::from_str::<Value>(&text).unwrap());
    }
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

const INSTANTS: [(&str, &str); 4] = [
    ("day", "2026-10-22T09:30:17Z"),
    ("dusk", "2026-10-22T14:58:41Z"),
    ("night", "2026-10-22T21:05:09Z"),
    ("deep", "2026-10-22T01:40:52Z"),
];

fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

fn boxes(m: &Model) -> (Vec<TextBox>, f32) {
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.reset_min_text();
    r.render(m);
    (r.drawn_boxes().to_vec(), r.min_text_size())
}

#[test]
fn the_version_shows_after_the_name_only_when_given() {
    let (l, w) = (Layout::default(), live());
    for (when, iso) in INSTANTS {
        let el = vesper_core::astro::solar_elevation((t(iso) / 60.0).floor() * 60.0, 30.05, 31.23);
        let mut m = Model::new(t(iso), &l, &w);
        m.pin = Some(Screen::Now);
        let (none, _) = boxes(&m);
        assert!(
            !none.iter().any(|b| b.text.starts_with('v') && b.y < 72.0),
            "{when}: none"
        );
        m.version = Some("0.1.26");
        let (b, min) = boxes(&m);
        assert!(min >= 22.0, "{when}");
        let name = b.iter().find(|b| b.text == "VESPER").expect("the name");
        let v = b.iter().find(|b| b.text == "v0.1.26").expect("the version");
        assert_eq!(v.size, 22.0, "at the floor");
        assert!(
            v.x >= name.x + name.w && v.x <= name.x + name.w + 24.0,
            "right after VESPER"
        );
        assert!(v.y < 72.0, "in the top bar");
        let c = v.bg.contrast(v.fg);
        assert!(c >= floor_at(el), "{when}: {c:.2}:1");
        // Quiet: dimmer than the name.
        assert!(
            c < name.bg.contrast(name.fg),
            "{when}: not dimmer than VESPER"
        );
        // A wall still says something is wrong, after the version.
        m.version = Some("v0.1.26");
        let mut bad = w.clone();
        let mut hl = bad.homelab.clone().unwrap();
        hl.payload.checks[0].status = "DOWN".into();
        bad.homelab = Some(hl);
        let m2 = Model { widgets: &bad, ..m };
        let (b, _) = boxes(&m2);
        let v = b.iter().find(|b| b.text == "v0.1.26").expect("no double v");
        let chip = b
            .iter()
            .find(|b| b.text.ends_with(" DOWN"))
            .expect("the chip");
        assert!(chip.x > v.x + v.w, "the status chip follows the version");
    }
}

#[test]
fn the_version_never_shows_on_a_card_or_moves_the_seconds() {
    let (l, w) = (Layout::default(), live());
    let mut m = Model::new(t("2026-10-22T09:30:17Z"), &l, &w);
    m.version = Some("0.1.26");
    m.card = Some(Card::Claim {
        code: "KQ7DXM",
        panel: Some("https://vesper.example.com"),
    });
    let (b, _) = boxes(&m);
    assert!(
        !b.iter().any(|b| b.text.contains("0.1.26")),
        "not on a card"
    );
    m.card = None;
    m.link = Link::Offline { last_ok: None };
    let empty = WidgetSet::default();
    let m3 = Model {
        widgets: &empty,
        ..m
    };
    let (b, _) = boxes(&m3);
    assert!(
        b.iter().any(|b| b.text == "v0.1.26"),
        "on the no-signal page too"
    );
    // The per-second layer leaves it alone: partial updates still equal full redraws.
    let base = t("2026-10-22T09:30:20Z");
    let mut inc = Renderer::new(1280, 800);
    for s in 0..4 {
        let mut m = Model::new(base + s as f64, &l, &w);
        m.rev = 1;
        m.version = Some("0.1.26");
        m.pin = Some(Screen::Now);
        inc.render(&m);
        let mut fresh = Renderer::new(1280, 800);
        fresh.render(&m);
        assert!(inc.rgba() == fresh.rgba(), "differs at +{s}s");
    }
}

/// The colour is the dimmest grey between the bar's black and its white that clears 4.5:1 on
/// the bar, at every solar elevation.
#[test]
fn the_version_grey_is_the_dimmest_that_reads_at_every_hour() {
    for el in -90..=90 {
        let p = Palette::at(el as f64);
        let q = p.quiet_on_black();
        let c = p.black.contrast(q);
        assert!(c >= 4.5, "{el}: {c:.2}");
        assert!(c < p.black.contrast(p.white), "{el}: dimmer than white");
        assert!(c < 5.2, "{el}: as dim as passes ({c:.2})");
    }
}
