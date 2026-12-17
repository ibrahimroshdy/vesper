use std::path::PathBuf;
use vesper_core::scene::{
    rotation, schedule, Link, Model, Renderer, Screen, DEFAULT_DWELL, SETTLE_SECS, SLIDE_SECS,
};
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
        let Ok(text) = std::fs::read_to_string(dir.join(format!("{id}.json"))) else {
            continue;
        };
        set.merge_json(&serde_json::from_str::<serde_json::Value>(&text).unwrap());
    }
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

fn model<'a>(now: f64, cfg: &'a Layout, w: &'a WidgetSet) -> Model<'a> {
    let mut m = Model::new(now, cfg, w);
    m.rev = 1;
    m.endpoint = "http://localhost:7900";
    m
}

/// A moment `phase` seconds into the turn of a given screen in the live rotation.
fn at(screen: Screen, phase: f64, w: &WidgetSet) -> f64 {
    let list = rotation(w, &Layout::default());
    let i = list
        .iter()
        .position(|s| *s == screen)
        .expect("screen in rotation") as i64;
    let mut slot = (t("2026-10-22T09:30:00Z") / DEFAULT_DWELL).floor() as i64;
    while slot.rem_euclid(list.len() as i64) != i {
        slot += 1;
    }
    slot as f64 * DEFAULT_DWELL + phase
}

#[test]
fn rendering_is_deterministic() {
    let (cfg, w) = (Layout::default(), live());
    let mut a = Renderer::new(1680, 1050);
    let mut b = Renderer::new(1680, 1050);
    let mut m = model(t("2026-10-22T09:30:00Z"), &cfg, &w);
    m.pin = Some(Screen::Now);
    a.render(&m);
    b.render(&m);
    assert!(a.rgba() == b.rgba());
}

/// The invariant the dirty-rect path relies on: a partial second update must produce exactly the
/// pixels a from-scratch render of that second would.
#[test]
fn partial_second_update_equals_a_full_redraw() {
    let (cfg, w) = (Layout::default(), live());
    for screen in Screen::ALL {
        let start = at(screen, 6.0, &w) + 0.0;
        // Stay inside one minute so only the per-second layer may change.
        let start = (start / 60.0).floor() * 60.0 + 20.0 - (start % DEFAULT_DWELL).min(0.0);
        let mut inc = Renderer::new(1280, 800);
        let mut first_full = true;
        for s in 0..4 {
            let now = at(screen, 6.0 + s as f64, &w);
            if (now / 60.0).floor() != (at(screen, 6.0, &w) / 60.0).floor() {
                break;
            }
            let d = inc.render(&model(now, &cfg, &w));
            if s == 0 {
                first_full = d.full;
            } else {
                assert!(
                    !d.full || first_full,
                    "{screen:?}: second {s} should be a partial update"
                );
            }
            let mut fresh = Renderer::new(1280, 800);
            fresh.render(&model(now, &cfg, &w));
            assert!(
                inc.rgba() == fresh.rgba(),
                "{screen:?}: pixels differ at +{s}s"
            );
        }
        let _ = start;
    }
}

#[test]
fn the_schedule_rotates_and_slides_then_settles() {
    let (cfg, w) = (Layout::default(), live());
    let list = rotation(&w, &cfg);
    assert!(list.len() >= 5, "{list:?}");
    let base = (t("2026-10-22T09:30:00Z") / DEFAULT_DWELL).floor() * DEFAULT_DWELL;
    let s0 = schedule(&model(base + 0.2, &cfg, &w));
    assert!(s0.slide.is_some_and(|p| p > 0.0 && p < 0.5) && s0.enter == 0.0);
    let s1 = schedule(&model(base + SLIDE_SECS + SETTLE_SECS / 2.0, &cfg, &w));
    assert!(s1.slide.is_none() && s1.enter > 0.3 && s1.enter < 0.8);
    let s2 = schedule(&model(base + 8.0, &cfg, &w));
    assert!(s2.slide.is_none() && s2.enter == 1.0 && s2.screen == s0.screen);
    let next = schedule(&model(base + DEFAULT_DWELL + 1.0, &cfg, &w));
    assert_ne!(next.screen, s0.screen);
    assert_eq!(next.prev, s0.screen);
}

#[test]
fn every_screen_slides_into_the_next_without_panicking() {
    let (cfg, w) = (Layout::default(), live());
    let mut r = Renderer::new(1280, 800);
    let base = (t("2026-10-22T09:30:00Z") / DEFAULT_DWELL).floor() * DEFAULT_DWELL;
    let mut now = base;
    for _ in 0..(rotation(&w, &cfg).len() * 14 * 5) {
        r.render(&model(now, &cfg, &w));
        now += 0.2;
    }
    assert!(r.png().unwrap().len() > 1000);
}

#[test]
fn a_pinned_screen_never_rotates() {
    let (cfg, w) = (Layout::default(), live());
    let mut m = model(t("2026-10-22T09:30:00Z"), &cfg, &w);
    m.pin = Some(Screen::Weather);
    for off in [0.0, 5.0, 30.0, 300.0] {
        m.now += off;
        let s = schedule(&m);
        assert_eq!((s.screen, s.slide, s.enter), (Screen::Weather, None, 1.0));
    }
}

#[test]
fn a_bad_homelab_brings_the_homelab_screen_round_more_often() {
    let mut w = live();
    let base = rotation(&w, &Layout::default());
    assert_eq!(base.iter().filter(|s| **s == Screen::Homelab).count(), 1);
    // One Gatus check goes down.
    let mut hl = w.homelab.clone().unwrap();
    hl.payload.checks[0].status = "DOWN".into();
    w.homelab = Some(hl);
    let bad = rotation(&w, &Layout::default());
    assert!(
        bad.iter().filter(|s| **s == Screen::Homelab).count() > 1,
        "{bad:?}"
    );
    assert!(
        bad.windows(2).all(|p| p[0] != p[1]),
        "no screen twice in a row: {bad:?}"
    );
}

#[test]
fn every_size_and_state_renders_without_panicking() {
    let cfg = Layout::default();
    let w = live();
    let empty = WidgetSet::default();
    for (pw, ph) in [(1680, 1050), (1280, 720), (800, 480)] {
        let mut r = Renderer::new(pw, ph);
        for screen in Screen::ALL {
            for hour in [3, 12] {
                let now = t("2026-10-22T00:00:00Z") + hour as f64 * 3600.0 + 17.0;
                for set in [&w, &empty] {
                    let mut m = model(now, &cfg, set);
                    m.pin = Some(screen);
                    r.render(&m);
                    m.link = Link::Offline {
                        last_ok: Some(now - 600.0),
                    };
                    r.render(&m);
                }
            }
        }
        assert!(r.png().unwrap().len() > 1000);
    }
}

/// Low-vision rule: nothing the wall draws is smaller than 22 design units (~29 px on the panel).
#[test]
fn no_text_on_any_screen_is_smaller_than_22() {
    let cfg = Layout::default();
    let w = live();
    let empty = WidgetSet::default();
    let mut r = Renderer::new(1680, 1050);
    for screen in Screen::ALL {
        for set in [&w, &empty] {
            for link in [Link::Live, Link::Offline { last_ok: None }] {
                r.reset_min_text();
                let mut m = model(t("2026-10-22T09:30:30Z"), &cfg, set);
                m.pin = Some(screen);
                m.link = link;
                r.render(&m);
                let min = r.min_text_size();
                assert!(min >= 22.0, "{screen:?} draws text at {min}");
            }
        }
    }
}

fn mean_brightness(hour: u32) -> f64 {
    let (cfg, w) = (Layout::default(), live());
    let now = t("2026-10-22T00:00:00Z") + hour as f64 * 3600.0;
    let mut m = model(now, &cfg, &w);
    m.pin = Some(Screen::Now);
    let mut r = Renderer::new(640, 400);
    r.render(&m);
    let px = r.rgba();
    px.chunks(4)
        .map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0)
        .sum::<f64>()
        / (px.len() / 4) as f64
}

/// The wall follows the sun at the local time: bright by day, genuinely dark and warm at night.
#[test]
fn the_wall_is_dark_at_night_and_bright_by_day() {
    let (noon_cairo, midnight_cairo) = (mean_brightness(9), mean_brightness(21));
    assert!(noon_cairo > 100.0, "daytime mean {noon_cairo}");
    assert!(
        midnight_cairo < noon_cairo * 0.4,
        "night ({midnight_cairo}) should be far dimmer than day ({noon_cairo})"
    );
    assert!(
        midnight_cairo > 8.0,
        "but still readable, not black: {midnight_cairo}"
    );
}

#[test]
fn a_frame_without_seconds_shows_the_minute_and_stays_still_for_it() {
    // e-paper and other still displays: no seconds anywhere, so a frame changes once a minute.
    let (cfg, w) = (Layout::default(), live());
    let base = t("2026-10-22T09:30:10Z");
    let mut r = Renderer::new(1280, 800);
    r.set_seconds(false);
    r.record_text(true);
    let mut m = model(base, &cfg, &w);
    m.pin = Some(Screen::Now);
    r.render(&m);
    let texts = r.drawn_text().to_vec();
    let a = r.rgba().to_vec();
    assert!(
        !texts.iter().any(|s| s.matches(':').count() == 2),
        "no HH:MM:SS clock: {texts:?}"
    );
    let mut r2 = Renderer::new(1280, 800);
    r2.set_seconds(false);
    m.now = base + 1.0;
    r2.render(&m);
    assert_eq!(a, r2.rgba(), "one second later the frame is the same");
    // With seconds (the default) the top bar carries them.
    let mut r3 = Renderer::new(1280, 800);
    r3.record_text(true);
    r3.render(&m);
    assert!(r3.drawn_text().iter().any(|s| s.matches(':').count() == 2));
}

// ---- The claim, identify and looking-for-the-hub cards (a wall that talks to the hub) ----

use vesper_core::palette::{Palette, Rgb};
use vesper_core::scene::{card_plan, Card, OPEN_PANEL};

/// The panel's address as an owner sets `VESPER_PANEL_URL`, and as the card prints it.
const PANEL: &str = "https://vesper.example.com";
const PANEL_ADDRESS: &str = "vesper.example.com";

fn claim(code: &str) -> Card<'_> {
    Card::Claim {
        code,
        panel: Some(PANEL),
    }
}

/// Cairo noon, dusk, midnight and the deep small hours (the golden instants).
const CARD_INSTANTS: [(&str, &str); 4] = [
    ("day", "2026-10-22T09:30:17Z"),
    ("dusk", "2026-10-22T14:58:41Z"),
    ("night", "2026-10-22T21:05:09Z"),
    ("deep", "2026-10-22T01:40:52Z"),
];

fn cards() -> Vec<Card<'static>> {
    vec![
        claim("KQ7DXM"),
        claim("WWWWWW"),
        Card::Claim {
            code: "KQ7DXM",
            panel: None,
        },
        Card::Identify { name: "Kitchen" },
        Card::Identify {
            name: "The big wall in the living room by the window, the one Mum looks at",
        },
        Card::Identify {
            name: "Averyveryveryveryveryveryveryveryverylongnamewithnospacesatallanywhere",
        },
        Card::Seeking {
            hub: "http://192.168.1.21:30790",
        },
        Card::Calibrate {
            mode: "1920 x 1080, 60 Hz",
            text_scale: 100,
            ruler_px: Some(159),
        },
        Card::Calibrate {
            mode: "3840 x 2160, 30 Hz",
            text_scale: 130,
            ruler_px: None,
        },
    ]
}

/// The floor a text pairing must clear at this solar elevation (the palette's own rule: 4.5:1 by
/// day and by night, 2:1 in the ten-minute dusk crossfade).
fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

fn card_frame(card: Card, iso: &str) -> Renderer {
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    let mut m = model(t(iso), &cfg, &w);
    m.card = Some(card);
    let mut r = Renderer::new(1680, 1050);
    r.record_text(true);
    r.reset_min_text();
    r.render(&m);
    r
}

#[test]
fn every_card_draws_no_text_under_22_at_any_size() {
    let (cfg, w, live) = (Layout::default(), WidgetSet::default(), live());
    for card in cards() {
        for (pw, ph) in [(1680, 1050), (1280, 800), (800, 480)] {
            for set in [&w, &live] {
                for link in [Link::Live, Link::Offline { last_ok: None }] {
                    let mut r = Renderer::new(pw, ph);
                    r.reset_min_text();
                    let mut m = model(t("2026-10-22T09:30:30Z"), &cfg, set);
                    m.card = Some(card);
                    m.link = link;
                    r.render(&m);
                    let min = r.min_text_size();
                    assert!(min >= 22.0, "{card:?} at {pw}x{ph} draws text at {min}");
                }
            }
        }
    }
}

#[test]
fn the_claim_code_is_huge_and_the_panel_is_named() {
    let mut fonts = vesper_core::font::Fonts::new();
    let pal = Palette::signal();
    let plan = card_plan(claim("KQ7DXM"), &pal, &mut fonts);
    let code = plan.iter().find(|l| l.text == "KQ7DXM").expect("the code");
    assert!(code.size >= 120.0, "code at {}", code.size);
    assert!(plan
        .iter()
        .any(|l| l.text.eq_ignore_ascii_case("Claim this wall")));
    assert!(plan.iter().any(|l| l.text == PANEL_ADDRESS));
    assert!(plan.iter().all(|l| l.size >= 22.0), "{plan:?}");
    // What is planned is what is drawn.
    let r = card_frame(claim("KQ7DXM"), CARD_INSTANTS[0].1);
    for l in &plan {
        assert!(
            r.drawn_text().contains(&l.text),
            "{:?} not drawn: {:?}",
            l.text,
            r.drawn_text()
        );
    }
}

/// A hub without `VESPER_PANEL_URL` never names an address it was not given: the code, the
/// plain line to open the panel, no address and no QR.
#[test]
fn without_the_panel_address_the_claim_card_shows_the_code_and_no_qr() {
    let mut fonts = vesper_core::font::Fonts::new();
    let pal = Palette::signal();
    let card = Card::Claim {
        code: "KQ7DXM",
        panel: None,
    };
    let plan = card_plan(card, &pal, &mut fonts);
    assert!(plan.iter().any(|l| l.text == "KQ7DXM" && l.size >= 120.0));
    assert!(plan.iter().any(|l| l.text == OPEN_PANEL), "{plan:?}");
    assert!(
        plan.iter()
            .all(|l| !l.text.contains('.') && !l.text.to_lowercase().contains("scan")),
        "no address, nothing to scan: {plan:?}"
    );
    for l in &plan {
        assert!(
            fonts.measure(l.face, l.size, l.track, &l.text) <= 1240.0,
            "{l:?}"
        );
    }
    for (pw, ph) in [(1280, 800), (800, 480)] {
        let mut r = Renderer::new(pw, ph);
        let (cfg, w) = (Layout::default(), WidgetSet::default());
        let mut m = model(t(CARD_INSTANTS[0].1), &cfg, &w);
        m.card = Some(card);
        r.render(&m);
        assert!(scan(&r).is_empty(), "{pw}x{ph}: no QR without an address");
    }
}

#[test]
fn a_long_panel_address_wraps_beside_the_qr_and_is_never_cut() {
    let mut fonts = vesper_core::font::Fonts::new();
    let pal = Palette::signal();
    let long = "https://the-wall-dashboard.living-room.some-long-family-name.example.com";
    let plan = card_plan(
        Card::Claim {
            code: "KQ7DXM",
            panel: Some(long),
        },
        &pal,
        &mut fonts,
    );
    let tail: String = plan
        .iter()
        .filter(|l| l.y >= 600.0)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(tail, vesper_core::scene::panel_address(long));
    for l in plan.iter().filter(|l| l.y >= 600.0) {
        let w = fonts.measure(l.face, l.size, l.track, &l.text);
        assert!(w <= 1240.0 - 420.0 - 40.0 - 48.0, "{l:?} is {w} wide");
        assert!(l.y + 0.15 * l.size <= 800.0, "{l:?}");
    }
}

#[test]
fn the_identify_card_shows_the_whole_name_however_long() {
    let mut fonts = vesper_core::font::Fonts::new();
    let pal = Palette::signal();
    for card in cards() {
        let Card::Identify { name } = card else {
            continue;
        };
        let plan = card_plan(card, &pal, &mut fonts);
        // Never cut: every character of the name is on the card (lines joined back).
        let body: String = plan
            .iter()
            .filter(|l| l.size > 48.0)
            .map(|l| l.text.replace(' ', ""))
            .collect();
        assert_eq!(body, name.replace(' ', ""), "{plan:?}");
        assert!(plan
            .iter()
            .all(|l| !l.text.contains('\u{2026}') && !l.text.contains("...")));
        assert!(plan.iter().all(|l| l.size >= 22.0));
        // Each line fits across the wall.
        for l in &plan {
            let w = fonts.measure(l.face, l.size, l.track, &l.text);
            assert!(w <= 1240.0, "{:?} is {w} wide", l.text);
        }
    }
    let short = card_plan(Card::Identify { name: "Kitchen" }, &pal, &mut fonts);
    let name = short.iter().find(|l| l.text == "Kitchen").unwrap();
    assert!(
        name.size >= 160.0,
        "a short name fills the wall: {}",
        name.size
    );
}

#[test]
fn the_seeking_card_names_the_hub() {
    let hub = "http://192.168.1.21:30790";
    let r = card_frame(Card::Seeking { hub }, CARD_INSTANTS[0].1);
    let all = r.drawn_text().join(" ");
    assert!(all.contains("Looking for the hub"), "{all}");
    assert!(all.contains(hub), "{all}");
    assert!(
        !all.contains("NO SIGNAL"),
        "calm, not the red no-signal card"
    );
}

/// Before the hub answers the wall knows neither its zone nor, on a Pi, the right time.
#[test]
fn the_seeking_card_has_no_clock() {
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    let mut r = Renderer::new(1280, 800);
    let mut at = |iso: &str| {
        let mut m = model(t(iso), &cfg, &w);
        m.card = Some(Card::Seeking {
            hub: "http://192.168.1.21:7900",
        });
        r.render(&m);
        r.rgba().to_vec()
    };
    assert!(at("2026-10-22T09:30:10Z") == at("2026-10-22T09:31:20Z"));
}

/// Every text on every card clears its contrast floor at every solar elevation (so at every
/// hour and in every pinned theme), and at the four named instants as rendered.
#[test]
fn every_card_clears_its_contrast_floor_at_every_hour() {
    let mut fonts = vesper_core::font::Fonts::new();
    for card in cards() {
        for el in -90..=90 {
            let pal = Palette::at(el as f64);
            for l in card_plan(card, &pal, &mut fonts) {
                let c = l.bg.contrast(l.fg);
                assert!(
                    c >= floor_at(el as f64),
                    "{card:?} {:?} at {el} degrees: {c:.2}",
                    l.text
                );
            }
        }
        for (name, iso) in CARD_INSTANTS {
            let el =
                vesper_core::astro::solar_elevation((t(iso) / 60.0).floor() * 60.0, 30.05, 31.23);
            let pal = Palette::at(el);
            let r = card_frame(card, iso);
            // The card's field is on screen where the plan says, in the plan's colour.
            let plan = card_plan(card, &pal, &mut fonts);
            let bg = plan[0].bg;
            let px = r.rgba();
            let at = |x: usize, y: usize| {
                let i = (y * 1680 + x) * 4;
                Rgb(px[i], px[i + 1], px[i + 2])
            };
            assert_eq!(at(40, 1000), bg, "{card:?} field at {name}");
            for l in plan {
                assert!(l.bg.contrast(l.fg) >= floor_at(el), "{card:?} {name}");
            }
        }
    }
}

/// The dirty-rect invariant holds on a card too: the clock in the top bar ticks over it.
#[test]
fn a_card_keeps_partial_updates_equal_to_full_redraws() {
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    for card in cards() {
        let start = t("2026-10-22T09:30:10Z");
        let mut inc = Renderer::new(1280, 800);
        for s in 0..4 {
            let mut m = model(start + s as f64, &cfg, &w);
            m.card = Some(card);
            let d = inc.render(&m);
            if s > 0 {
                assert!(!d.full, "{card:?}: second {s} should be partial");
            }
            let mut fresh = Renderer::new(1280, 800);
            fresh.render(&m);
            assert!(inc.rgba() == fresh.rgba(), "{card:?}: differs at +{s}s");
        }
    }
}

/// A card wins over a pinned screen and over the no-signal card, and never rotates.
#[test]
fn a_card_holds_the_wall_still() {
    let (cfg, w) = (Layout::default(), live());
    let mut m = model(t("2026-10-22T09:30:00Z"), &cfg, &w);
    m.card = Some(claim("KQ7DXM"));
    m.pin = Some(Screen::Weather);
    let first = schedule(&m);
    for off in [0.5, 7.0, 30.0, 300.0] {
        m.now += off;
        let s = schedule(&m);
        assert_eq!((s.screen, s.slide, s.enter), (first.screen, None, 1.0));
    }
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.render(&m);
    assert!(r.drawn_text().iter().any(|s| s == "KQ7DXM"));
    assert!(
        !r.drawn_text().iter().any(|s| s == "WEATHER"),
        "no tab bar under a card"
    );
}

// ---- The claim card's QR: scan it and land in the panel's claim sheet with the code filled ----

use vesper_core::scene::{claim_qr, claim_url, QR_MIN};

const CLAIM_URL: &str = "https://vesper.example.com/walls?claim=KQ7DXM";

/// Read every QR code in a frame, from its pixels (luma), with a decoder that knows nothing of
/// how the wall drew it.
fn scan(r: &Renderer) -> Vec<String> {
    let (w, h) = r.size();
    let px = r.rgba();
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w as usize, h as usize, |x, y| {
        let i = (y * w as usize + x) * 4;
        ((px[i] as u32 * 299 + px[i + 1] as u32 * 587 + px[i + 2] as u32 * 114) / 1000) as u8
    });
    img.detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok().map(|(_, s)| s))
        .collect()
}

#[test]
fn the_claim_url_opens_the_claim_sheet_with_the_code() {
    assert_eq!(claim_url(PANEL, "KQ7DXM"), CLAIM_URL);
    assert_eq!(
        claim_url("https://vesper.example.com/", "A B&C"),
        "https://vesper.example.com/walls?claim=A%20B%26C"
    );
    // The panel at a path or on a port, as the owner typed it.
    assert_eq!(
        claim_url("http://192.168.1.20:7900/vesper/", "KQ7DXM"),
        "http://192.168.1.20:7900/vesper/walls?claim=KQ7DXM"
    );
    assert_eq!(
        vesper_core::scene::panel_address("http://192.168.1.20:7900/"),
        "192.168.1.20:7900"
    );
}

/// The QR scans from the real pixels at every panel size and at every hour, and says exactly
/// the claim URL.
#[test]
fn the_claim_card_qr_scans_to_the_claim_url_at_every_size_and_hour() {
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    for (pw, ph) in [(1280, 800), (1680, 1050), (800, 480)] {
        for (name, iso) in CARD_INSTANTS {
            let mut r = Renderer::new(pw, ph);
            let mut m = model(t(iso), &cfg, &w);
            m.card = Some(claim("KQ7DXM"));
            r.render(&m);
            assert_eq!(scan(&r), vec![CLAIM_URL.to_string()], "{pw}x{ph} at {name}");
        }
    }
}

/// Near-black modules on a light square with a four-module quiet zone, the same pair at every
/// hour (scanning beats the night palette), and at least `QR_MIN` design units square.
#[test]
fn the_claim_qr_is_dark_on_light_with_a_quiet_zone_at_every_hour() {
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    let day = Palette::signal();
    for (pw, ph) in [(1280, 800), (1680, 1050), (800, 480)] {
        let q = claim_qr(PANEL, "KQ7DXM", pw, ph).unwrap();
        assert_eq!(q.light, day.paper);
        assert_eq!(q.dark, day.black);
        assert!(q.light.contrast(q.dark) >= 15.0);
        let u = (pw as f32 / 1280.0).min(ph as f32 / 800.0);
        let side = q.module_px * q.count;
        assert!(
            side as f32 / u >= QR_MIN && QR_MIN >= 260.0,
            "{pw}x{ph}: QR is {} design units",
            side as f32 / u
        );
        assert!(
            q.x + side <= pw && q.y + side <= ph,
            "{pw}x{ph}: off the panel"
        );
        for (name, iso) in CARD_INSTANTS {
            let mut r = Renderer::new(pw, ph);
            let mut m = model(t(iso), &cfg, &w);
            m.card = Some(claim("KQ7DXM"));
            r.render(&m);
            let px = r.rgba();
            let at = |x: u32, y: u32| {
                let i = ((y * pw + x) * 4) as usize;
                Rgb(px[i], px[i + 1], px[i + 2])
            };
            let quiet = 4 * q.module_px;
            let mut dark = 0;
            for y in q.y..q.y + side {
                for x in q.x..q.x + side {
                    let c = at(x, y);
                    let border = x < q.x + quiet
                        || y < q.y + quiet
                        || x >= q.x + side - quiet
                        || y >= q.y + side - quiet;
                    if border {
                        assert_eq!(c, q.light, "{pw}x{ph} {name}: quiet zone at {x},{y}");
                    } else {
                        assert!(c == q.light || c == q.dark, "{pw}x{ph} {name}: {c:?}");
                        dark += (c == q.dark) as u32;
                    }
                }
            }
            assert!(dark > 0, "{pw}x{ph} {name}: no modules");
        }
    }
}

/// Code, QR, "Claim this wall" and the panel address all fit: the code across the top, the
/// words left of the QR under it, nothing overlapping the QR, nothing off the wall, the code
/// still huge (120 units even for six Ws, at every panel size).
#[test]
fn the_claim_card_fits_text_beside_the_qr() {
    let mut fonts = vesper_core::font::Fonts::new();
    for code in ["KQ7DXM", "WWWWWW", "MMMMMM"] {
        for el in [-40.0, 0.0, 60.0] {
            let pal = Palette::at(el);
            let plan = card_plan(claim(code), &pal, &mut fonts);
            let c = plan.iter().find(|l| l.text == code).expect("the code");
            assert!(c.size >= 120.0, "{code}: code at {}", c.size);
            assert!(plan.iter().any(|l| l.text == PANEL_ADDRESS));
            for (pw, ph) in [(1280, 800), (1680, 1050), (800, 480)] {
                let q = claim_qr(PANEL, code, pw, ph).unwrap();
                let u = (pw as f32 / 1280.0).min(ph as f32 / 800.0);
                let (ox, oy) = (
                    (pw as f32 - 1280.0 * u) / 2.0,
                    (ph as f32 - 800.0 * u) / 2.0,
                );
                let side = (q.module_px * q.count) as f32 / u;
                let (qx, qy) = ((q.x as f32 - ox) / u, (q.y as f32 - oy) / u);
                assert!(qy >= 72.0 && qy + side <= 800.0, "{pw}x{ph}: QR at {qy}");
                for l in &plan {
                    let w = fonts.measure(l.face, l.size, l.track, &l.text);
                    assert_eq!(l.anchor, vesper_core::font::Anchor::Left, "{l:?}");
                    assert!(
                        l.x >= 20.0 && l.x + w <= 1260.0,
                        "{:?} off the wall",
                        l.text
                    );
                    // The line's box: cap height above the baseline, a Q's tail below it.
                    let (top, bottom) = (l.y - 0.75 * l.size, l.y + 0.15 * l.size);
                    assert!(top >= 72.0 && bottom <= 800.0, "{l:?}");
                    let beside = bottom > qy - 16.0 && top < qy + side + 16.0;
                    assert!(
                        !beside || l.x + w <= qx - 16.0,
                        "{pw}x{ph}: {:?} ({w} wide) runs into the QR at {qx},{qy}",
                        l.text
                    );
                }
            }
        }
    }
}

// ---- The calibration card: the safe area's corners, the mode, the text size, 10 cm ----

/// A TV 1210 mm wide at 1920 x 1080 shows 10 cm as 159 pixels; the card says its mode, puts a
/// bracket in each corner of the safe area (the panel less its edges), prints the sample line at
/// the wall's text size and draws the ruler that long.
#[test]
fn the_calibration_card_marks_the_safe_area_and_measures_ten_centimetres() {
    use vesper_core::panel::{Fit, Panel};
    use vesper_core::scene::{calibration_mode, ruler_px, BRACKET};
    use vesper_types::{DisplayInfo, DisplayMode, SizeMm};
    let info = DisplayInfo {
        mode: Some(DisplayMode::new(1920, 1080, 60)),
        size_mm: Some(SizeMm {
            width: 1210,
            height: 680,
        }),
        ..DisplayInfo::default()
    };
    assert_eq!(ruler_px(Some(&info)), Some(159));
    assert_eq!(calibration_mode(Some(&info), (1, 1)), "1920 x 1080, 60 Hz");
    assert_eq!(calibration_mode(None, (1280, 800)), "1280 x 800");
    assert_eq!(ruler_px(None), None);
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    let fit = Fit {
        edges: [5.0, 5.0, 5.0, 5.0],
        upside_down: false,
        scale: 1.3,
    };
    for (name, iso) in CARD_INSTANTS {
        let mut p = Panel::new(1920, 1080, fit);
        p.renderer().record_text(true);
        let mut m = model(t(iso), &cfg, &w);
        m.card = Some(Card::Calibrate {
            mode: "1920 x 1080, 60 Hz",
            text_scale: 130,
            ruler_px: Some(159),
        });
        p.render(&m);
        let (sx, sy, sw, sh) = p.safe();
        assert_eq!((sx, sy, sw, sh), (96, 54, 1728, 972));
        let px = p.rgba().to_vec();
        let at = |x: u32, y: u32| {
            let i = ((y * 1920 + x) * 4) as usize;
            Rgb(px[i], px[i + 1], px[i + 2])
        };
        assert_eq!(at(20, 20), Rgb(0, 0, 0), "{name}: the margin");
        let ink = at(sx + 2, sy + 2);
        let field = at(960, sy + 300);
        assert_ne!(ink, field, "{name}: a bracket at the safe area's corner");
        for (x, y) in [
            (sx + sw - 3, sy + 2),
            (sx + 2, sy + sh - 3),
            (sx + sw - 3, sy + sh - 3),
        ] {
            assert_eq!(at(x, y), ink, "{name}: a bracket at {x},{y}");
        }
        // The bracket's arm is BRACKET.0 units of the card's canvas (drawn at 100%).
        let u = (sw as f32 / 1280.0).min(sh as f32 / 800.0);
        let arm = (BRACKET.0 * u) as u32;
        assert_eq!(at(sx + arm - 3, sy + 2), ink);
        assert_eq!(at(sx + arm + 3, sy + 2), field);
        // The ruler, along the middle of its bar: 159 pixels, give or take one.
        let y = sy + ((470.0 + 9.0) * u) as u32;
        let run = (sx..sx + sw).filter(|x| at(*x, y) == ink).count() as i64;
        assert!((run - 159).abs() <= 1, "{name}: the ruler is {run} pixels");
        let boxes = p.renderer().drawn_boxes().to_vec();
        let sample = boxes
            .iter()
            .find(|b| b.text == "This is how big text is")
            .expect("the sample line");
        assert!((sample.size - 34.0 * 1.3).abs() < 0.01, "{}", sample.size);
        assert!(boxes.iter().any(|b| b.text == "1920 x 1080, 60 Hz"));
        assert!(boxes.iter().any(|b| b.text == "10 cm"));
        assert!(boxes.iter().all(|b| b.size >= 22.0));
    }
}
