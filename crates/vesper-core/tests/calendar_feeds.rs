//! The hub's calendar feeds on the wall (decisions W17 to W21): each event carries its feed's
//! marker, a small flat square or strip that always sits on black and clears 3:1 there at every
//! hour; AHEAD and the countdown show when an event ends and that one is under way; the Agenda
//! lists today and the next days by day. At day, dusk, night and deep, on every display-fit panel
//! at 100, 115 and 130 %: no text under 22 units, every pairing clear of its floor, every string
//! inside its region and nothing cut short. The calendar is `fixtures/calendar/widget.json`,
//! written by hand for Thursday 22 October 2026 in Cairo (three feeds: Family, School, Work).

use serde_json::{json, Value};
use std::path::PathBuf;
use vesper_core::gfx::Stage;
use vesper_core::palette::{Palette, Rgb, Theme};
use vesper_core::scene::{Model, Renderer, Screen};
use vesper_core::widgets::placements_on;
use vesper_types::{Layout, MarkerColour, ThemeChoice, WidgetSet};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn live() -> WidgetSet {
    let mut set = WidgetSet::default();
    for id in [
        "clock", "weather", "prayer", "events", "markets", "homelab", "cluster",
    ] {
        let p = fixtures().join(format!("live/{id}.json"));
        set.merge_json(
            &serde_json::from_str::<Value>(&std::fs::read_to_string(p).unwrap()).unwrap(),
        );
    }
    set
}

fn calendar_json() -> Value {
    let p = fixtures().join("calendar/widget.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn with_calendar() -> WidgetSet {
    let mut w = live();
    w.merge_json(&calendar_json());
    w
}

/// The same calendar from a hub with one feed.
fn one_feed() -> WidgetSet {
    let mut c = calendar_json();
    let feeds = c["payload"]["feeds"].as_array().unwrap()[..1].to_vec();
    c["payload"]["feeds"] = Value::Array(feeds);
    let mut w = live();
    w.merge_json(&c);
    w
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// 12:30 in Cairo: the morning run is over, lunch is under way.
const NOON: &str = "2026-10-22T09:30:17Z";

const INSTANTS: [(&str, &str); 4] = [
    ("day", NOON),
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

/// The layout's custom screens: the agenda over the whole content (custom-1), in NOW's big
/// region with a countdown and a small agenda in the cards (custom-2), and in a grid block
/// (custom-3).
fn layout(agenda: Value) -> Layout {
    let spec = |kind: &str, opts: &Value| json!({"kind": kind, "options": opts});
    serde_json::from_value(json!({
        "custom": [
            {"id": "custom-1", "name": "Agenda", "template": "hero"},
            {"id": "custom-2", "name": "Week", "template": "hero-3"},
            {"id": "custom-3", "name": "Grid", "template": "grid-2x2"}
        ],
        "rotation": [
            {"screen": "now", "enabled": true, "dwell": 14},
            {"screen": "custom-1", "enabled": true, "dwell": 14},
            {"screen": "custom-2", "enabled": true, "dwell": 14},
            {"screen": "custom-3", "enabled": true, "dwell": 14}
        ],
        "screens": {
            "custom-1": {"regions": {"hero": spec("agenda", &agenda)}},
            "custom-2": {"regions": {
                "hero": spec("agenda", &agenda),
                "card1": spec("countdown", &json!({"sources": ["calendar"]})),
                "card2": spec("agenda", &agenda),
                "card3": spec("countdown", &json!({"sources": ["calendar"], "match": "lunch"}))
            }},
            "custom-3": {"regions": {"a": spec("agenda", &agenda), "d": spec("events", &json!({}))}}
        }
    }))
    .unwrap()
}

fn screens() -> [Screen; 4] {
    [
        Screen::Ahead,
        Screen::Custom(1),
        Screen::Custom(2),
        Screen::Custom(3),
    ]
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

fn has(texts: &[String], s: &str) -> bool {
    texts.iter().any(|x| x == s)
}

#[test]
fn every_marker_clears_3_to_1_on_black_at_every_hour() {
    // Every quarter degree of the sun, and the looks a layout can pin.
    let mut els: Vec<f64> = (-360..=360).map(|q| q as f64 / 4.0).collect();
    for th in [Theme::Day, Theme::Night, Theme::Deep] {
        els.push(th.elevation(0.0));
    }
    for el in els {
        let p = Palette::at(el);
        for m in MarkerColour::ALL {
            let c = p.black.contrast(p.marker(m));
            assert!(c >= 3.0, "{} on black at {el}°: {c:.2}", m.id());
        }
    }
}

#[test]
fn the_markers_are_told_apart_from_each_other_and_the_fields_by_day() {
    let p = Palette::signal();
    let all: Vec<Rgb> = MarkerColour::ALL.iter().map(|m| p.marker(*m)).collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b, "two markers share a colour");
        }
        // Never exactly a field colour, so a marker is never mistaken for a block.
        for f in [
            p.yellow, p.amber, p.red, p.blue, p.sky, p.pink, p.green, p.paper,
        ] {
            assert_ne!(*a, f);
        }
    }
}

/// The pixels around every marker drawn are the palette's black: a marker never touches paper
/// or a poster. Markers are found as small patches of exactly their colour.
fn markers_on_black(px: &[u8], (w, h): (u32, u32), p: &Palette) -> (usize, Vec<String>) {
    let (w, h) = (w as usize, h as usize);
    let at = |x: usize, y: usize| {
        let i = 4 * (y * w + x);
        Rgb(px[i], px[i + 1], px[i + 2])
    };
    let mut seen = vec![false; w * h];
    let mut found = 0;
    let mut bad = Vec::new();
    for m in MarkerColour::ALL {
        let c = p.marker(m);
        for y0 in 0..h {
            for x0 in 0..w {
                if seen[y0 * w + x0] || at(x0, y0) != c {
                    continue;
                }
                // The patch: flood fill of this exact colour.
                let (mut x1, mut y1, mut x2, mut y2) = (x0, y0, x0, y0);
                let mut todo = vec![(x0, y0)];
                seen[y0 * w + x0] = true;
                while let Some((x, y)) = todo.pop() {
                    (x1, y1, x2, y2) = (x1.min(x), y1.min(y), x2.max(x), y2.max(y));
                    for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                        let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                        if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                            continue;
                        }
                        let (nx, ny) = (nx as usize, ny as usize);
                        if !seen[ny * w + nx] && at(nx, ny) == c {
                            seen[ny * w + nx] = true;
                            todo.push((nx, ny));
                        }
                    }
                }
                // A field-sized patch is a block, not a marker.
                if x2 - x1 > 60 || y2 - y1 > 200 {
                    continue;
                }
                found += 1;
                let ring = |x: i64, y: i64| {
                    let (x, y) = (x.clamp(0, w as i64 - 1), y.clamp(0, h as i64 - 1));
                    at(x as usize, y as usize)
                };
                let (a, b, cc, d) = (x1 as i64 - 2, y1 as i64 - 2, x2 as i64 + 2, y2 as i64 + 2);
                let edge = (a..=cc)
                    .flat_map(|x| [(x, b), (x, d)])
                    .chain((b..=d).flat_map(|y| [(a, y), (cc, y)]));
                for (x, y) in edge {
                    if ring(x, y) != p.black {
                        bad.push(format!(
                            "{} marker at {x1},{y1}: {:?} beside it at {x},{y}",
                            m.id(),
                            ring(x, y)
                        ));
                        break;
                    }
                }
            }
        }
    }
    (found, bad)
}

#[test]
fn every_marker_sits_on_black_at_day_night_and_deep() {
    let w = with_calendar();
    let mut bad = Vec::new();
    for (choice, theme) in [
        (ThemeChoice::Day, Theme::Day),
        (ThemeChoice::Night, Theme::Night),
        (ThemeChoice::Deep, Theme::Deep),
    ] {
        let mut l = layout(json!({}));
        l.theme = choice;
        let p = Palette::at(theme.elevation(0.0));
        for screen in screens() {
            for (pw, ph) in [(1280u32, 800u32), (1920, 1080)] {
                let mut r = Renderer::new(pw, ph);
                let mut m = Model::new(t(NOON), &l, &w);
                m.rev = 1;
                m.pin = Some(screen);
                r.render(&m);
                let (found, problems) = markers_on_black(r.rgba(), (pw, ph), &p);
                assert!(
                    found >= 2,
                    "{screen:?} {pw}x{ph} {theme:?}: {found} markers"
                );
                bad.extend(
                    problems
                        .into_iter()
                        .map(|s| format!("{screen:?} {pw}x{ph} {theme:?}: {s}")),
                );
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

#[test]
fn every_calendar_view_reads_at_every_hour_size_and_text_scale() {
    let w = with_calendar();
    let l = layout(json!({}));
    let mut bad = Vec::new();
    for scale in [1.0f32, 1.15, 1.3] {
        for (pw, ph) in PANELS {
            let st = Stage::of(pw, ph, scale);
            let mut r = Renderer::with_scale(pw, ph, scale);
            r.record_text(true);
            for screen in screens() {
                for (when, iso) in INSTANTS {
                    let el = vesper_core::astro::solar_elevation(
                        (t(iso) / 60.0).floor() * 60.0,
                        30.05,
                        31.23,
                    );
                    let mut m = Model::new(t(iso), &l, &w);
                    m.rev = 1;
                    m.pin = Some(screen);
                    r.reset_min_text();
                    r.render(&m);
                    let tag = format!("{screen:?} {pw}x{ph} {}% {when}", scale * 100.0);
                    if r.min_text_size() < 22.0 {
                        bad.push(format!("{tag}: text at {}", r.min_text_size()));
                    }
                    let placed = placements_on(&l, screen, st.w, st.h);
                    for b in r.drawn_boxes() {
                        if b.text.trim().is_empty() {
                            continue;
                        }
                        if b.text.contains('\u{2026}') {
                            bad.push(format!("{tag}: {:?} is cut", b.text));
                        }
                        let kind = b
                            .region
                            .and_then(|(x, y, w, h)| {
                                placed.iter().find(|p| {
                                    (p.region.x, p.region.y, p.region.w, p.region.h) == (x, y, w, h)
                                })
                            })
                            .map(|p| p.widget.kind())
                            .unwrap_or("");
                        let seconds = kind == "clock"
                            && b.text.len() == 2
                            && b.text.chars().all(|c| c.is_ascii_digit());
                        let c = b.bg.contrast(b.fg);
                        if c < floor_at(el) && !(seconds && c >= 3.0) {
                            bad.push(format!("{tag}: [{kind}] {:?} {c:.2}:1", b.text));
                        }
                        let (top, bottom) = (b.y - 0.72 * b.size, b.y);
                        let (x0, y0, x1, y1) = match b.region {
                            Some((x, y, w, h)) => (x, y, x + w, y + h),
                            None => (0.0, 0.0, st.w, st.h),
                        };
                        if !(b.x >= x0 - 0.5
                            && b.x + b.w <= x1 + 0.5
                            && top >= y0 - 0.5
                            && bottom <= y1 + 0.5)
                        {
                            bad.push(format!(
                                "{tag}: [{kind}] {:?} at {:.0},{:.0} ({:.0} wide) leaves {x0:.0},{y0:.0} to {x1:.0},{y1:.0}",
                                b.text, b.x, b.y, b.w
                            ));
                        }
                    }
                }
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

#[test]
fn ahead_shows_what_is_under_way_and_when_things_end() {
    let w = with_calendar();
    let a = texts(&Layout::default(), &w, Screen::Ahead, NOON);
    // Lunch began at 12:00 and runs to 13:30: under way.
    assert!(has(&a, "Team lunch"), "{a:?}");
    assert!(has(&a, "NOW") && has(&a, "UNTIL 13:30"), "{a:?}");
    assert!(has(&a, "12:00 to 13:30, Work"), "{a:?}");
    // The trip began yesterday and is today's, three days long, with its feed's name.
    assert!(has(&a, "School trip") && has(&a, "3 days, School"), "{a:?}");
    assert!(has(&a, "TODAY"), "{a:?}");
    // The run was over at 08:00.
    assert!(!has(&a, "Morning run"), "{a:?}");
    // In the deep small hours the run is still to come.
    let deep = texts(
        &Layout::default(),
        &w,
        Screen::Ahead,
        "2026-10-22T01:40:52Z",
    );
    assert!(has(&deep, "Morning run"), "{deep:?}");
    // From a hub with one feed the name is no help and is left out.
    let one = texts(&Layout::default(), &one_feed(), Screen::Ahead, NOON);
    assert!(has(&one, "12:00 to 13:30"), "{one:?}");
    assert!(!one.iter().any(|s| s.ends_with(", Work")), "{one:?}");
}

#[test]
fn the_countdown_says_now_for_what_is_under_way() {
    let w = with_calendar();
    let c = texts(&layout(json!({})), &w, Screen::Custom(2), NOON);
    // card1: the first thing on the calendar is the trip, today; card3 matches lunch: under way.
    assert!(has(&c, "TODAY") && has(&c, "School trip"), "{c:?}");
    assert!(has(&c, "NOW") && has(&c, "Team lunch"), "{c:?}");
    assert!(!c.iter().any(|s| s.contains("IN -")), "{c:?}");
}

#[test]
fn the_agenda_lists_by_day_and_drops_what_is_over() {
    let w = with_calendar();
    let a = texts(&layout(json!({})), &w, Screen::Custom(1), NOON);
    assert!(has(&a, "TODAY") && has(&a, "TOMORROW"), "{a:?}");
    assert!(has(&a, "ALL DAY") && has(&a, "NOW"), "{a:?}");
    assert!(has(&a, "Team lunch") && has(&a, "Swimming lesson"), "{a:?}");
    assert!(!has(&a, "Morning run"), "over by noon: {a:?}");
    // Several feeds: each event names its own.
    assert!(has(&a, "Work") && has(&a, "Family"), "{a:?}");
    // Three days do not fit the whole content: the rest are counted.
    assert!(
        a.iter().any(|s| s.starts_with('+') && s.ends_with(" MORE")),
        "{a:?}"
    );

    // One feed, two days: the trip is listed on both of its days, and no feed's name shows.
    let school = texts(
        &layout(json!({"feeds": ["School"], "days": 2})),
        &w,
        Screen::Custom(1),
        NOON,
    );
    assert_eq!(
        school.iter().filter(|s| *s == "School trip").count(),
        2,
        "{school:?}"
    );
    assert!(has(&school, "Parents, teachers meeting"), "{school:?}");
    assert!(
        !has(&school, "School") && !has(&school, "Team lunch"),
        "{school:?}"
    );

    // A later day is headed by its date.
    let late = texts(
        &layout(json!({"days": 7, "feeds": ["Work"]})),
        &w,
        Screen::Custom(1),
        NOON,
    );
    assert!(has(&late, "SAT 24 OCT"), "{late:?}");
    assert!(
        has(&late, "Repeats"),
        "a series the hub did not work out: {late:?}"
    );

    // Nothing from the feeds picked: it says so.
    let none = texts(
        &layout(json!({"feeds": ["Holidays"]})),
        &w,
        Screen::Custom(1),
        NOON,
    );
    assert!(has(&none, "Nothing on the calendar"), "{none:?}");
}

/// The calendar with these items in place of the fixture's.
fn with_items(items: Value) -> WidgetSet {
    let mut c = calendar_json();
    c["payload"]["items"] = items;
    let mut w = live();
    w.merge_json(&c);
    w
}

/// 21:00 in Cairo on Thursday 22 October.
const NINE_PM: &str = "2026-10-22T18:00:00Z";

#[test]
fn an_event_ending_at_midnight_runs_to_the_end_of_its_day_on_every_widget() {
    // The hub sends an end at midnight as "00:00" on the last day the event runs into: the late
    // show from 20:00 on Thursday, and a shift from Wednesday 18:00 to Thursday's midnight.
    let w = with_items(json!([
        {"uid": "late@calendar.example.com", "summary": "Late show", "startDate": "2026-10-22",
         "startTime": "20:00", "allDay": false, "recurring": false, "feed": "Family",
         "colour": "blue", "endTime": "00:00"},
        {"uid": "shift@calendar.example.com", "summary": "Night shift", "startDate": "2026-10-21",
         "startTime": "18:00", "allDay": false, "recurring": false, "feed": "Work",
         "colour": "orange", "lastDate": "2026-10-22", "endTime": "00:00"}
    ]));

    // The Agenda: at noon the show is still to come and the shift under way; at 21:00 both are.
    let a = texts(&layout(json!({"days": 1})), &w, Screen::Custom(1), NOON);
    assert!(has(&a, "Late show") && has(&a, "20:00"), "{a:?}");
    assert!(has(&a, "Night shift") && has(&a, "NOW"), "{a:?}");
    let a = texts(&layout(json!({"days": 1})), &w, Screen::Custom(1), NINE_PM);
    assert!(has(&a, "Late show") && has(&a, "Night shift"), "{a:?}");
    assert!(!has(&a, "Nothing on the calendar"), "{a:?}");

    // Events (AHEAD): both under way at 21:00, until midnight, and the shift ends on Friday's
    // first minute, not Thursday's.
    let e = texts(&Layout::default(), &w, Screen::Ahead, NINE_PM);
    assert!(has(&e, "Late show") && has(&e, "Night shift"), "{e:?}");
    assert!(has(&e, "NOW") && has(&e, "UNTIL 00:00"), "{e:?}");
    assert!(has(&e, "20:00 to 00:00, Family"), "{e:?}");
    assert!(has(&e, "Until 23 Oct, 00:00, Work"), "{e:?}");

    // The countdown: under way, never counting down to a time already gone.
    let l: Layout = serde_json::from_value(json!({
        "custom": [{"id": "custom-1", "name": "Tonight", "template": "hero-3"}],
        "rotation": [{"screen": "custom-1", "enabled": true, "dwell": 14}],
        "screens": {"custom-1": {"regions": {
            "hero": {"kind": "agenda", "options": {"days": 1}},
            "card1": {"kind": "countdown", "options": {"sources": ["calendar"], "match": "late"}},
            "card2": {"kind": "countdown", "options": {"sources": ["calendar"], "match": "shift"}},
            "card3": {"kind": "countdown", "options": {"sources": ["calendar"], "match": "none such"}}
        }}}
    }))
    .unwrap();
    let c = texts(&l, &w, Screen::Custom(1), NINE_PM);
    assert!(has(&c, "Late show") && has(&c, "Night shift"), "{c:?}");
    assert_eq!(c.iter().filter(|s| *s == "NOW").count(), 4, "{c:?}");
    assert!(!c.iter().any(|s| s.contains("IN -")), "{c:?}");
}

#[test]
fn without_a_calendar_the_agenda_has_nothing_to_show() {
    // A custom screen with only an agenda and no calendar on the hub leaves the rotation.
    let w = live();
    let l = layout(json!({}));
    let rot = vesper_core::scene::rotation(&w, &l);
    assert!(!rot.contains(&Screen::Custom(1)), "{rot:?}");
    let rot = vesper_core::scene::rotation(&with_calendar(), &l);
    assert!(rot.contains(&Screen::Custom(1)), "{rot:?}");
}
