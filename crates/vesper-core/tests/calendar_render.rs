//! Your calendar on the wall (spec 2026-11-12-vesper-your-calendar): the sun rhythm, the rhythm
//! off, the holidays on AHEAD, NOW's "Today" line, the countdown and "Closed today" on the
//! boards. At day, dusk, night and deep, on every display-fit panel at 100, 115 and 130 %: no
//! text under 22 units, every pairing clear of its contrast floor, every string inside its region
//! and nothing cut short.

use serde_json::{json, Value};
use std::path::PathBuf;
use vesper_core::gfx::Stage;
use vesper_core::palette::Palette;
use vesper_core::scene::{Model, Renderer, Screen};
use vesper_core::widgets::{placements, placements_on};
use vesper_types::{Layout, Rhythm, ScreenSpec, WidgetSet, WidgetSpec};

fn live() -> WidgetSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    for id in [
        "clock", "weather", "prayer", "events", "markets", "homelab", "cluster",
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
        set.merge_json(&serde_json::from_str::<Value>(&text).unwrap());
    }
    set
}

/// The live fixtures (22 October 2026, Cairo) with a holidays list: a long name today in Egypt,
/// both exchanges closed today, an Islamic day and a market closure ahead.
fn with_holidays() -> WidgetSet {
    let mut w = live();
    w.merge_json(&json!({
        "id": "holidays", "ok": true, "updatedAt": "2026-10-22T06:00:00.000Z",
        "source": "Nager.Date, Aladhan, nyse.com, egx.com.eg", "stale": false,
        "payload": {
            "today": "2026-10-22",
            "missing": [],
            "items": [
                { "date": "2026-10-21", "days": 3, "name": "Revolution and Independence Remembrance Day",
                  "kind": "public", "countries": ["EG"] },
                { "date": "2026-10-22", "name": "Armed Forces Day", "kind": "market", "exchange": "EGX" },
                { "date": "2026-10-22", "name": "Thanksgiving Day", "kind": "market", "exchange": "NYSE" },
                { "date": "2026-10-24", "name": "Mawlid an-Nabi", "kind": "islamic", "expected": true,
                  "countries": ["EG", "GB"] },
                { "date": "2026-11-26", "name": "Thanksgiving Day", "kind": "market", "exchange": "NYSE" },
                { "date": "2026-12-25", "name": "Christmas", "kind": "christian", "countries": ["GB", "US"] }
            ]
        }
    }));
    w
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

const PANELS: [(u32, u32); 6] = [
    (1920, 1080),
    (3840, 2160),
    (1366, 768),
    (1024, 768),
    (2560, 1080),
    (1280, 800),
];

fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

fn rhythm(r: Rhythm) -> Layout {
    let mut l = Layout::default();
    l.calendar.rhythm = r;
    l
}

/// A layout whose NOW card shows the countdown (the next holiday) instead of the weather.
fn countdown_on_now() -> Layout {
    let mut l = Layout::default();
    l.screens.insert(
        "now".into(),
        ScreenSpec {
            regions: [(
                "card1".to_string(),
                WidgetSpec {
                    kind: "countdown".into(),
                    options: Default::default(),
                },
            )]
            .into(),
        },
    );
    l
}

/// The text one screen draws, and everything wrong with it.
fn render_problems(
    r: &mut Renderer,
    l: &Layout,
    w: &WidgetSet,
    screen: Screen,
    (pw, ph, scale): (u32, u32, f32),
    at: &str,
) -> (Vec<String>, Vec<String>) {
    let st = Stage::of(pw, ph, scale);
    let mut bad = Vec::new();
    let mut texts = Vec::new();
    for (when, iso) in INSTANTS {
        let el = vesper_core::astro::solar_elevation((t(iso) / 60.0).floor() * 60.0, 30.05, 31.23);
        let mut m = Model::new(t(iso), l, w);
        m.rev = 1;
        m.pin = Some(screen);
        r.reset_min_text();
        r.render(&m);
        let tag = format!("{at} {pw}x{ph} {}% {when}", scale * 100.0);
        if r.min_text_size() < 22.0 {
            bad.push(format!("{tag}: text at {}", r.min_text_size()));
        }
        let placed = placements_on(l, screen, st.w, st.h);
        for b in r.drawn_boxes() {
            if b.text.trim().is_empty() {
                continue;
            }
            texts.push(b.text.clone());
            if b.text.contains('\u{2026}') {
                bad.push(format!("{tag}: {:?} is cut", b.text));
            }
            let kind = b
                .region
                .and_then(|(x, y, w, h)| {
                    placed
                        .iter()
                        .find(|p| (p.region.x, p.region.y, p.region.w, p.region.h) == (x, y, w, h))
                })
                .map(|p| p.widget.kind())
                .unwrap_or("");
            let seconds =
                kind == "clock" && b.text.len() == 2 && b.text.chars().all(|c| c.is_ascii_digit());
            let c = b.bg.contrast(b.fg);
            if c < floor_at(el) && !(seconds && c >= 3.0) {
                bad.push(format!("{tag}: [{kind}] {:?} {c:.2}:1", b.text));
            }
            // The sun's path keeps its native drawing (it dips under its region by design).
            if kind == "sun-arc" {
                continue;
            }
            let (top, bottom) = (b.y - 0.72 * b.size, b.y);
            let (x0, y0, x1, y1) = match b.region {
                Some((x, y, w, h)) => (x, y, x + w, y + h),
                None => (0.0, 0.0, st.w, st.h),
            };
            if !(b.x >= x0 - 0.5 && b.x + b.w <= x1 + 0.5 && top >= y0 - 0.5 && bottom <= y1 + 0.5)
            {
                bad.push(format!(
                    "{tag}: [{kind}] {:?} at {:.0},{:.0} ({:.0} wide) leaves {x0:.0},{y0:.0} to {x1:.0},{y1:.0}",
                    b.text, b.x, b.y, b.w
                ));
            }
        }
    }
    (bad, texts)
}

fn cases() -> Vec<(&'static str, Layout, Screen)> {
    vec![
        ("sun now", rhythm(Rhythm::Sun), Screen::Now),
        ("sun sky", rhythm(Rhythm::Sun), Screen::Sky),
        ("off now", rhythm(Rhythm::Off), Screen::Now),
        ("off sky", rhythm(Rhythm::Off), Screen::Sky),
        ("holidays now", Layout::default(), Screen::Now),
        ("holidays ahead", Layout::default(), Screen::Ahead),
        ("holidays markets", Layout::default(), Screen::Markets),
        ("holidays money", Layout::default(), Screen::Money),
        ("countdown now", countdown_on_now(), Screen::Now),
    ]
}

#[test]
fn every_calendar_screen_reads_at_every_hour_size_and_text_scale() {
    let w = with_holidays();
    let mut bad = Vec::new();
    for scale in [1.0f32, 1.15, 1.3] {
        for (pw, ph) in PANELS {
            let mut r = Renderer::with_scale(pw, ph, scale);
            r.record_text(true);
            for (name, l, screen) in cases() {
                bad.extend(render_problems(&mut r, &l, &w, screen, (pw, ph, scale), name).0);
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} problems:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

fn texts(l: &Layout, w: &WidgetSet, screen: Screen, iso: &str) -> Vec<String> {
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    let mut m = Model::new(t(iso), l, w);
    m.rev = 1;
    m.pin = Some(screen);
    r.render(&m);
    r.drawn_boxes().iter().map(|b| b.text.clone()).collect()
}

#[test]
fn the_sun_rhythm_shows_the_suns_day_where_the_prayers_were() {
    let w = live();
    let l = rhythm(Rhythm::Sun);
    // 11:30 in Cairo: the next is the golden hour, and the sun is up.
    let now = texts(&l, &w, Screen::Now, "2026-10-22T09:30:17Z");
    assert!(now.contains(&"SUN".to_string()), "{now:?}");
    assert!(now.contains(&"Golden hour".to_string()), "{now:?}");
    assert!(
        now.iter().any(|s| s.starts_with("Daylight left")),
        "{now:?}"
    );
    assert!(!now.iter().any(|s| s == "NEXT PRAYER"), "{now:?}");
    let sky = texts(&l, &w, Screen::Sky, "2026-10-22T09:30:17Z");
    for name in ["Dawn", "Sunrise", "Golden hour", "Sunset", "Dusk"] {
        assert!(sky.contains(&name.to_string()), "{name} on SKY: {sky:?}");
    }
    assert!(
        !sky.iter().any(|s| s == "Fajr" || s == "Maghrib"),
        "{sky:?}"
    );
    // At night it counts to tomorrow's sunrise.
    let night = texts(&l, &w, Screen::Now, "2026-10-22T21:05:09Z");
    assert!(night.contains(&"Sunrise".to_string()), "{night:?}");
    assert!(night.iter().any(|s| s.starts_with("in ")), "{night:?}");
    // The Hijri line follows the rhythm: off with the sun.
    assert!(!now.iter().any(|s| s.ends_with(" AH")), "{now:?}");
    let prayer = texts(&Layout::default(), &w, Screen::Now, "2026-10-22T09:30:17Z");
    assert!(prayer.iter().any(|s| s.ends_with(" AH")), "{prayer:?}");
}

#[test]
fn the_rhythm_off_shows_the_owners_pick_in_the_prayer_cards_place() {
    let l = rhythm(Rhythm::Off);
    let now = placements(&l, Screen::Now);
    let kinds: Vec<&str> = now.iter().map(|p| p.widget.kind()).collect();
    assert_eq!(
        kinds,
        [
            "date",
            "clock",
            "sun-bar",
            "weather-now",
            "countdown",
            "moon"
        ]
    );
    let sky: Vec<&str> = placements(&l, Screen::Sky)
        .iter()
        .map(|p| p.widget.kind())
        .collect();
    // The defaults never repeat a widget the screen already has.
    assert_eq!(sky, ["sun-arc", "sun-bar", "moon", "countdown", "events"]);
    let mut l = rhythm(Rhythm::Off);
    l.calendar.instead.now = "moon".into();
    let kinds: Vec<&str> = placements(&l, Screen::Now)
        .iter()
        .map(|p| p.widget.kind())
        .collect();
    assert_eq!(kinds[4], "moon");
    // Nothing says prayer on either screen.
    let w = live();
    for screen in [Screen::Now, Screen::Sky] {
        let s = texts(&rhythm(Rhythm::Off), &w, screen, "2026-10-22T09:30:17Z");
        assert!(
            !s.iter().any(|x| x.contains("PRAYER") || x == "Fajr"),
            "{s:?}"
        );
    }
}

#[test]
fn holidays_show_on_now_ahead_the_countdown_and_the_boards() {
    let w = with_holidays();
    let l = Layout::default();
    let now = texts(&l, &w, Screen::Now, "2026-10-22T09:30:17Z");
    assert!(
        now.iter()
            .any(|s| s == "Today: Revolution and Independence Remembrance Day"),
        "{now:?}"
    );
    let ahead = texts(&l, &w, Screen::Ahead, "2026-10-22T09:30:17Z");
    assert!(ahead.iter().any(|s| s == "Mawlid an-Nabi"), "{ahead:?}");
    assert!(ahead.iter().any(|s| s == "NYSE closed"), "{ahead:?}");
    assert!(ahead.iter().any(|s| s.contains("expected")), "{ahead:?}");
    assert!(
        ahead.iter().any(|s| s == "TODAY"),
        "a holiday begun yesterday is today's: {ahead:?}"
    );
    let count = texts(&countdown_on_now(), &w, Screen::Now, "2026-10-22T09:30:17Z");
    assert!(count.iter().any(|s| s == "COMING UP"), "{count:?}");
    let markets = texts(&l, &w, Screen::Markets, "2026-10-22T15:30:17Z");
    assert!(markets.iter().any(|s| s == "Closed today"), "{markets:?}");
    assert!(
        markets.iter().any(|s| s == "Thanksgiving Day"),
        "{markets:?}"
    );
    let money = texts(&l, &w, Screen::Money, "2026-10-22T09:30:17Z");
    assert!(
        money.iter().any(|s| s == "Closed today"),
        "EGX30: {money:?}"
    );
    assert!(money.iter().any(|s| s == "Armed Forces Day"), "{money:?}");
    // Market closures off: the price again.
    let mut quiet = Layout::default();
    quiet.calendar.holidays.markets = false;
    let markets = texts(&quiet, &w, Screen::Markets, "2026-10-22T15:30:17Z");
    assert!(!markets.iter().any(|s| s == "Closed today"), "{markets:?}");
}

#[test]
fn without_holidays_data_the_default_wall_draws_as_it_did() {
    // The golden frames hold this; here the words: nothing about holidays when there are none.
    let w = live();
    let now = texts(&Layout::default(), &w, Screen::Now, "2026-10-22T09:30:17Z");
    assert!(!now.iter().any(|s| s.starts_with("Today:")), "{now:?}");
    assert!(now.contains(&"NEXT PRAYER".to_string()));
}
