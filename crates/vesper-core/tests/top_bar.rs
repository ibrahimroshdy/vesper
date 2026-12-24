//! The top bar as a widget (spec "Date and time and the top bar"): its options are the layout's,
//! its defaults put the date beside the clock with the short weekday and no year, drawn as the
//! clock is (decision W13; tests/golden.rs holds the default screen), and whatever is asked of it
//! fits: every combination of its parts on every display-fit panel at 100, 115 and 130 %, never
//! overlapping, nothing under 22 units, the date never smaller than the clock; the date shortens
//! first (the month short, then no weekday), then the second clock goes, then the date.

use serde_json::{json, Value};
use std::path::PathBuf;
use vesper_core::font::{Face, Fonts};
use vesper_core::gfx::Stage;
use vesper_core::palette::Palette;
use vesper_core::scene::{
    plan_bar, BarParts, BarPlan, Model, Page, Renderer, CLOCK_SIZE, SECOND_SIZE,
};
use vesper_core::widgets::Widget;
use vesper_types::{DateFormat, Formats, Layout, WeekdayStyle, WidgetSet};

const PANELS: [(u32, u32); 6] = [
    (1920, 1080),
    (3840, 2160),
    (1366, 768),
    (1024, 768),
    (2560, 1080),
    (1280, 800),
];
const SCALES: [f32; 3] = [1.0, 1.15, 1.3];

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

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// Every right edge's extent and the left side's end, for checking a plan against the canvas.
fn spans(
    plan: &BarPlan,
    parts: &BarParts,
    dw: f32,
    m: &mut dyn FnMut(Face, f32, f32, &str) -> f32,
) -> (f32, Vec<(f32, f32)>) {
    let mut right = Vec::new();
    if let Some(c) = &parts.clock {
        let w = m(Face::Black, CLOCK_SIZE, 0.0, c);
        right.push((dw - 20.0 - w, dw - 20.0));
    }
    if let Some((s, r)) = &plan.date {
        let w = m(Face::Black, CLOCK_SIZE, 0.0, s);
        right.push((r - w, *r));
    }
    if let Some((s, r)) = &plan.second {
        let w = m(Face::Bold, SECOND_SIZE, 0.0, s);
        right.push((r - w, *r));
    }
    let chips: f32 = parts
        .chips
        .iter()
        .enumerate()
        .map(|(i, c)| m(Face::Black, 30.0, 0.0, c) + 44.0 + if i > 0 { 12.0 } else { 0.0 })
        .sum();
    (plan.chips_x + chips, right)
}

#[test]
fn every_combination_fits_on_every_panel_and_text_size() {
    let titles = [None, Some("MARKETS"), Some("LIVING ROOM BY THE WINDOW")];
    let versions = [None, Some("v0.3.0")];
    let chips: [&[&str]; 3] = [&[], &["2 ALERTS"], &["2 ALERTS", "OFFLINE  12:05 PM"]];
    let clocks = [
        None,
        Some("14:05"),
        Some("14:05:09"),
        Some("12:05:09 PM"),
        Some("12:05 pm"),
    ];
    let dates: [Option<&[&str]>; 5] = [
        None,
        Some(&[
            "Wednesday 22 October 2026",
            "Wednesday 22 Oct 2026",
            "22 Oct",
        ]),
        Some(&["Wednesday, October 22", "Wednesday, Oct 22", "Oct 22"]),
        Some(&["Wed 22 October", "Wed 22 Oct", "22 Oct"]),
        Some(&["2026-10-22"]),
    ];
    let seconds = [None, Some("Los Angeles 12:05 AM")];
    let mut fonts = Fonts::new();
    let mut bad = Vec::new();
    let mut n = 0;
    for scale in SCALES {
        for (pw, ph) in PANELS {
            let st = Stage::of(pw, ph, scale);
            let mut m =
                |f: Face, z: f32, tr: f32, s: &str| fonts.measure(f, z * st.u, tr * st.u, s) / st.u;
            for title in titles {
                for version in versions {
                    for ch in chips {
                        for clock in clocks {
                            for date in dates {
                                for second in seconds {
                                    n += 1;
                                    let parts = BarParts {
                                        title: title.map(String::from),
                                        version: version.map(String::from),
                                        chips: ch.iter().map(|c| c.to_string()).collect(),
                                        clock: clock.map(String::from),
                                        date: date
                                            .map(|d| d.iter().map(|s| s.to_string()).collect()),
                                        second: second.map(String::from),
                                    };
                                    let plan = plan_bar(&parts, st.w, &mut m);
                                    let at = format!(
                                        "{pw}x{ph} {}% {title:?} {version:?} {ch:?} {clock:?} {date:?} {second:?}",
                                        scale * 100.0
                                    );
                                    if let Some((_, z)) = &plan.title {
                                        if *z < 22.0 {
                                            bad.push(format!("{at}: title at {z}"));
                                        }
                                    }
                                    let (left, right) = spans(&plan, &parts, st.w, &mut m);
                                    let mut all = right.clone();
                                    all.sort_by(|a, b| a.0.total_cmp(&b.0));
                                    if all.first().is_some_and(|(x, _)| left > *x) {
                                        bad.push(format!(
                                            "{at}: the left side runs into the right"
                                        ));
                                    }
                                    if all.windows(2).any(|w| w[0].1 > w[1].0) {
                                        bad.push(format!("{at}: the right side's parts overlap"));
                                    }
                                    if all.iter().any(|(x, r)| *x < 0.0 || *r > st.w) {
                                        bad.push(format!("{at}: off the canvas"));
                                    }
                                    // The order things give way in: the date shortens all
                                    // the way before the second clock goes, the second clock
                                    // goes before the date, and the date goes before anything
                                    // on the left gives way.
                                    let shortest = parts.date.as_ref().and_then(|f| f.last());
                                    if parts.second.is_some()
                                        && plan.second.is_none()
                                        && plan
                                            .date
                                            .as_ref()
                                            .is_some_and(|(d, _)| Some(d) != shortest)
                                    {
                                        bad.push(format!(
                                            "{at}: the second clock went before the date shortened"
                                        ));
                                    }
                                    if plan.second.is_some()
                                        && parts.date.is_some()
                                        && plan.date.is_none()
                                    {
                                        bad.push(format!(
                                            "{at}: the date went before the second clock"
                                        ));
                                    }
                                    let left_gave = (parts.version.is_some() && !plan.version)
                                        || plan.title.as_ref().is_some_and(|(_, z)| *z < 34.0)
                                        || (parts.title.is_some() && plan.title.is_none())
                                        || !plan.word;
                                    if left_gave && (plan.date.is_some() || plan.second.is_some()) {
                                        bad.push(format!(
                                            "{at}: the left side gave way before the date went"
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(n > 10_000, "{n} combinations");
    bad.truncate(40);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn with_bar(bar: Value) -> Layout {
    Layout {
        bar: bar.as_object().unwrap().clone(),
        ..Layout::default()
    }
}

fn bar_text(
    l: &Layout,
    w: &WidgetSet,
    iso: &str,
    screen: Option<&str>,
    size: (u32, u32),
    scale: f32,
) -> (Vec<String>, f32, Vec<String>) {
    let mut r = Renderer::with_scale(size.0, size.1, scale);
    r.record_text(true);
    let mut m = Model::new(t(iso), l, w);
    m.rev = 1;
    m.pin = Some(Page::Now);
    m.screen = screen;
    m.version = Some("0.3.0");
    r.reset_min_text();
    r.render(&m);
    let el = vesper_core::astro::solar_elevation((t(iso) / 60.0).floor() * 60.0, 30.05, 31.23);
    let d = Palette::day_factor(el);
    let floor = if (0.02..=0.98).contains(&d) { 2.0 } else { 4.5 };
    let st = Stage::of(size.0, size.1, scale);
    let mut problems = Vec::new();
    let bar: Vec<_> = r
        .drawn_boxes()
        .iter()
        .filter(|b| b.y <= 72.0 && b.region.is_none())
        .cloned()
        .collect();
    for (i, a) in bar.iter().enumerate() {
        if a.bg.contrast(a.fg) < floor {
            problems.push(format!("{:?} {:.2}:1", a.text, a.bg.contrast(a.fg)));
        }
        if a.x < -0.5 || a.x + a.w > st.w + 0.5 {
            problems.push(format!("{:?} off the canvas", a.text));
        }
        for b in &bar[..i] {
            if a.x < b.x + b.w + 6.0 && b.x < a.x + a.w + 6.0 {
                problems.push(format!("{:?} runs into {:?}", a.text, b.text));
            }
        }
    }
    (
        bar.iter().map(|b| b.text.clone()).collect(),
        r.min_text_size(),
        problems,
    )
}

#[test]
fn the_bar_says_what_its_options_ask() {
    let w = live();
    let london = json!({"name": "London", "country": "United Kingdom", "lat": 51.5, "lon": -0.12, "zone": "Europe/London"});
    let l = with_bar(
        json!({"date": true, "weekday": "full", "secondClock": london, "left": "page-name"}),
    );
    let (text, _, problems) = bar_text(&l, &w, "2026-10-22T09:30:17Z", None, (1920, 1080), 1.0);
    assert!(problems.is_empty(), "{problems:?}");
    // The bar's own no-year default holds beside the full weekday.
    assert!(
        text.contains(&"Thursday 22 October".to_string()),
        "{text:?}"
    );
    assert!(text.contains(&"London 10:30".to_string()), "{text:?}");
    assert!(
        text.contains(&"NOW".to_string()) && !text.contains(&"VESPER".to_string()),
        "{text:?}"
    );
    // The screen's name, or the mark when the picture is no screen's.
    let l = with_bar(json!({"left": "screen-name", "version": false}));
    let (text, ..) = bar_text(
        &l,
        &w,
        "2026-10-22T09:30:17Z",
        Some("Kitchen"),
        (1280, 800),
        1.0,
    );
    assert!(
        text.contains(&"KITCHEN".to_string()) && !text.iter().any(|t| t.starts_with('v')),
        "{text:?}"
    );
    let (text, ..) = bar_text(&l, &w, "2026-10-22T09:30:17Z", None, (1280, 800), 1.0);
    assert!(text.contains(&"VESPER".to_string()), "{text:?}");
    // No clock, no alerts.
    let l = with_bar(json!({"clock": false, "alerts": false}));
    let (text, ..) = bar_text(&l, &w, "2026-10-22T09:30:17Z", None, (1280, 800), 1.0);
    assert!(!text.iter().any(|t| t.contains(':')), "{text:?}");
    assert!(!text.iter().any(|t| t.contains("ALERT")), "{text:?}");
    // The layout's formats: a lowercase 12-hour clock with its leading zero, and the date's
    // pattern. The weekday and the year are the bar's own (W13): the layout's full weekday and
    // its year do not reach it, the bar's short weekday and no year do.
    let mut l = with_bar(json!({"seconds": false}));
    l.formats = Formats {
        clock: vesper_types::ClockFormat::H12,
        meridiem: vesper_types::MeridiemCase::Lower,
        leading_zero: Some(true),
        date: DateFormat::DayMonYear,
        weekday: WeekdayStyle::Full,
        year: true,
        ..Formats::default()
    };
    let (text, ..) = bar_text(&l, &w, "2026-10-22T09:30:17Z", None, (1280, 800), 1.0);
    assert!(text.contains(&"12:30 pm".to_string()), "{text:?}");
    assert!(text.contains(&"Thu 22 Oct".to_string()), "{text:?}");
    let l = Layout {
        bar: json!({"seconds": false, "weekday": "full", "year": true})
            .as_object()
            .unwrap()
            .clone(),
        ..l
    };
    let (text, ..) = bar_text(&l, &w, "2026-10-22T09:30:17Z", None, (1920, 1080), 1.0);
    assert!(
        text.contains(&"Thursday 22 Oct 2026".to_string()),
        "{text:?}"
    );
}

#[test]
fn the_date_is_on_by_default_with_the_short_weekday_and_no_year() {
    let w = live();
    // The owner's look (W13): a layout with no bar reads "Thu 22 October" beside the clock,
    // exactly what `{date: true, weekday: "short", year: false}` draws.
    let (text, _, problems) = bar_text(
        &Layout::default(),
        &w,
        "2026-10-22T09:30:17Z",
        None,
        (1280, 800),
        1.0,
    );
    assert!(problems.is_empty(), "{problems:?}");
    assert!(text.contains(&"Thu 22 October".to_string()), "{text:?}");
    let (friday, ..) = bar_text(
        &Layout::default(),
        &w,
        "2026-11-13T09:30:17Z",
        None,
        (1280, 800),
        1.0,
    );
    assert!(
        friday.contains(&"Fri 13 November".to_string()),
        "{friday:?}"
    );
    let pixels = |l: &Layout| {
        let mut r = Renderer::new(1280, 800);
        let mut m = Model::new(t("2026-10-22T09:30:17Z"), l, &w);
        m.pin = Some(Page::Now);
        r.render(&m);
        r.rgba().to_vec()
    };
    let owners = with_bar(json!({"date": true, "weekday": "short", "year": false}));
    assert!(pixels(&Layout::default()) == pixels(&owners));
    // `bar: null` is no bar: the default.
    let null: Layout = serde_json::from_value(json!({"bar": null})).unwrap();
    assert!(pixels(&null) == pixels(&owners));
    // The month as the layout's date format writes it.
    let mut dots = Layout::default();
    dots.formats.date = DateFormat::DayMonthDot;
    let (text, ..) = bar_text(&dots, &w, "2026-10-22T09:30:17Z", None, (1280, 800), 1.0);
    assert!(text.contains(&"Thu 22.10.".to_string()), "{text:?}");
    // A layout that saved the date off keeps it off.
    let (text, ..) = bar_text(
        &with_bar(json!({"date": false})),
        &w,
        "2026-10-22T09:30:17Z",
        None,
        (1280, 800),
        1.0,
    );
    assert!(
        !text
            .iter()
            .any(|t| t.contains("October") || t.contains("Thu")),
        "{text:?}"
    );
}

#[test]
fn the_default_date_moves_only_the_bar() {
    // Every page at the golden instants and mid-slide: the default and a saved `date: false`
    // differ in the bar's 72 rows and nowhere under them (the golden frames' re-bless for W13
    // changed only the bar).
    let w = live();
    let off = with_bar(json!({"date": false}));
    let on = Layout::default();
    let bar_bytes = 72 * 1280 * 4;
    let mut instants: Vec<(f64, Option<Page>)> = Vec::new();
    for iso in [
        "2026-10-22T09:30:17Z",
        "2026-10-22T14:58:41Z",
        "2026-10-22T21:05:09Z",
        "2026-10-22T01:40:52Z",
    ] {
        for s in Page::ALL {
            instants.push((t(iso), Some(s)));
        }
    }
    let slide = (t("2026-10-22T09:30:00Z") / 14.0).floor() * 14.0 + 14.45;
    instants.push((slide, None));
    for (now, pin) in instants {
        let draw = |l: &Layout| {
            let mut r = Renderer::new(1280, 800);
            let mut m = Model::new(now, l, &w);
            m.rev = 1;
            m.pin = pin;
            r.render(&m);
            r.rgba().to_vec()
        };
        let (a, b) = (draw(&off), draw(&on));
        assert!(
            a[..bar_bytes] != b[..bar_bytes],
            "{now} {pin:?}: no date drawn"
        );
        assert!(
            a[bar_bytes..] == b[bar_bytes..],
            "{now} {pin:?}: the date moved something under the bar"
        );
    }
}

/// The bar's text boxes as drawn (the frame's, above 72 units).
fn bar_boxes(
    l: &Layout,
    w: &WidgetSet,
    iso: &str,
    screen: Option<&str>,
    size: (u32, u32),
    scale: f32,
) -> Vec<vesper_core::gfx::TextBox> {
    let mut r = Renderer::with_scale(size.0, size.1, scale);
    r.record_text(true);
    let mut m = Model::new(t(iso), l, w);
    m.rev = 1;
    m.pin = Some(Page::Now);
    m.screen = screen;
    m.version = Some("0.3.0");
    r.render(&m);
    r.drawn_boxes()
        .iter()
        .filter(|b| b.y <= 72.0 && b.region.is_none())
        .cloned()
        .collect()
}

#[test]
fn the_default_bar_fits_drawn_on_every_panel_at_every_size() {
    // The default date on every display-fit panel at 100, 115 and 130 %, with a short and the
    // longest name and a second clock: nothing overlaps or leaves the canvas, nothing is under 22
    // units, the date is drawn as the clock is (its size and baseline), and where room runs out
    // the date shortens first ("Thu 22 Oct", then "22 Oct"), then the second clock goes, then
    // the date, and only then does anything on the left give way.
    let w = live();
    let la = json!({"name": "Los Angeles", "country": "United States", "lat": 34.05, "lon": -118.24, "zone": "America/Los_Angeles"});
    let mut bad = Vec::new();
    let mut seen = [0usize; 4];
    for (bar, screen) in [
        (json!({}), None),
        (json!({"left": "screen-name"}), Some("Living room")),
        (
            json!({"left": "screen-name"}),
            Some("Living room by the window"),
        ),
        (
            json!({"left": "screen-name", "secondClock": la}),
            Some("Living room"),
        ),
        (
            json!({"left": "screen-name", "secondClock": la}),
            Some("Living room by the window"),
        ),
    ] {
        let l = with_bar(bar.clone());
        let asked_second = bar.get("secondClock").is_some();
        for scale in SCALES {
            for size in PANELS {
                for iso in ["2026-10-22T09:30:17Z", "2026-10-22T21:05:09Z"] {
                    let at = format!("{bar} {screen:?} {size:?} {scale} {iso}");
                    let (_, min, problems) = bar_text(&l, &w, iso, screen, size, scale);
                    if min < 22.0 {
                        bad.push(format!("{at}: text at {min}"));
                    }
                    bad.extend(problems.into_iter().map(|p| format!("{at}: {p}")));
                    let boxes = bar_boxes(&l, &w, iso, screen, size, scale);
                    // "Thu 22 October" (0), "Thu 22 Oct" (1), "22 Oct" (2); "Fri 23" past
                    // midnight in Cairo.
                    let form = |t: &str| {
                        if t.ends_with(" October") {
                            Some(0)
                        } else if t.ends_with(" Oct") {
                            Some(if t.starts_with(|c: char| c.is_ascii_digit()) {
                                2
                            } else {
                                1
                            })
                        } else {
                            None
                        }
                    };
                    let dates: Vec<_> = boxes.iter().filter(|b| form(&b.text).is_some()).collect();
                    if dates.len() > 1 {
                        bad.push(format!("{at}: two dates"));
                    }
                    let date = dates.first().map(|b| (form(&b.text).unwrap(), *b));
                    seen[date.map(|(f, _)| f).unwrap_or(3)] += 1;
                    let clock = boxes
                        .iter()
                        .max_by(|a, b| (a.x + a.w).total_cmp(&(b.x + b.w)))
                        .unwrap();
                    if let Some((_, d)) = date {
                        if d.size != clock.size || d.y != clock.y || d.fg != clock.fg {
                            bad.push(format!(
                                "{at}: the date at {} on {} is not the clock's {} on {}",
                                d.size, d.y, clock.size, clock.y
                            ));
                        }
                        if clock.x - (d.x + d.w) < 20.0 {
                            bad.push(format!("{at}: no clear gap between the date and the clock"));
                        }
                    }
                    let second = boxes.iter().any(|b| b.text.starts_with("Los Angeles"));
                    if second && date.is_none() {
                        bad.push(format!("{at}: the date went before the second clock"));
                    }
                    if asked_second && !second && date.is_some_and(|(f, _)| f != 2) {
                        bad.push(format!(
                            "{at}: the second clock went before the date shortened"
                        ));
                    }
                    let version = boxes.iter().any(|b| b.text == "v0.3.0");
                    let name_shrunk = boxes
                        .iter()
                        .any(|b| b.text.starts_with("LIVING ROOM") && b.size < 34.0);
                    let gave = !version
                        || name_shrunk
                        || (screen.is_some()
                            && bar.get("left").is_some()
                            && !boxes.iter().any(|b| b.text.starts_with("LIVING ROOM")));
                    if gave && (date.is_some() || second) {
                        bad.push(format!("{at}: the left side gave way before the date went"));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // Every step is reached somewhere: in full, the month short, no weekday, and gone.
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}

#[test]
fn a_full_bar_fits_drawn_on_every_panel_at_every_size() {
    let w = live();
    let london = json!({"name": "Los Angeles", "country": "United States", "lat": 34.05, "lon": -118.24, "zone": "America/Los_Angeles"});
    let mut l = with_bar(
        json!({"date": true, "weekday": "full", "secondClock": london, "left": "screen-name", "format": "12h"}),
    );
    l.formats.date = DateFormat::MonthDayYear;
    let mut bad = Vec::new();
    for scale in SCALES {
        for size in PANELS {
            for iso in ["2026-10-22T09:30:17Z", "2026-10-22T21:05:09Z"] {
                let (_, min, problems) =
                    bar_text(&l, &w, iso, Some("Living room by the window"), size, scale);
                if min < 22.0 {
                    bad.push(format!("{size:?} {scale} {iso}: text at {min}"));
                }
                bad.extend(
                    problems
                        .into_iter()
                        .map(|p| format!("{size:?} {scale} {iso}: {p}")),
                );
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn partial_updates_still_equal_full_redraws_with_the_bar_changed() {
    let w = live();
    for bar in [
        json!({"seconds": false}),
        json!({"clock": false}),
        json!({"date": true, "weekday": "short", "format": "12h"}),
    ] {
        let l = with_bar(bar.clone());
        let base = t("2026-10-22T09:30:20Z");
        let mut inc = Renderer::new(1280, 800);
        for s in 0..3 {
            let mut m = Model::new(base + s as f64, &l, &w);
            m.pin = Some(Page::Now);
            inc.render(&m);
            let mut fresh = Renderer::new(1280, 800);
            fresh.render(&m);
            assert!(inc.rgba() == fresh.rgba(), "{bar}: pixels differ at +{s}s");
        }
    }
}

#[test]
fn a_bad_bar_option_names_its_dotted_key() {
    let key = |bar: Value| {
        vesper_core::widgets::validate(&with_bar(bar))
            .unwrap_err()
            .key
    };
    assert_eq!(key(json!({"colour": "red"})), "bar.colour");
    assert_eq!(key(json!({"left": "middle"})), "bar.left");
    assert_eq!(key(json!({"seconds": "yes"})), "bar.seconds");
    assert_eq!(
        key(json!({"secondClock": {"name": "X"}})),
        "bar.secondClock"
    );
    assert!(vesper_core::widgets::validate(&with_bar(
        json!({"date": true, "weekday": "full", "dateFormat": "day-month-dot"})
    ))
    .is_ok());
}

#[test]
fn every_bar_option_changes_what_the_bar_draws() {
    let w = live();
    let london = json!({"name": "London", "country": "United Kingdom", "lat": 51.5, "lon": -0.12, "zone": "Europe/London"});
    let cases = [
        (json!({}), json!({"clock": false})),
        (json!({}), json!({"seconds": false})),
        (json!({}), json!({"format": "12h"})),
        (json!({}), json!({"date": false})),
        (json!({}), json!({"dateFormat": "iso"})),
        (json!({}), json!({"weekday": "full"})),
        (json!({}), json!({"year": true})),
        (json!({}), json!({"secondClock": london})),
        (json!({}), json!({"alerts": false})),
        (json!({}), json!({"version": false})),
        (json!({}), json!({"left": "page-name"})),
        (json!({}), json!({"left": "screen-name"})),
    ];
    let frame = |bar: &Value| {
        let l = with_bar(bar.clone());
        let mut r = Renderer::new(1280, 800);
        let mut m = Model::new(t("2026-10-22T09:30:17Z"), &l, &w);
        m.pin = Some(Page::Now);
        m.version = Some("0.3.0");
        m.screen = Some("Kitchen");
        r.render(&m);
        r.rgba().to_vec()
    };
    let mut covered = std::collections::HashSet::new();
    for (before, after) in &cases {
        assert!(
            frame(before) != frame(after),
            "{after} draws nothing different from {before}"
        );
        for k in after.as_object().unwrap().keys() {
            covered.insert(k.clone());
        }
    }
    for o in vesper_core::scene::TopBar.options() {
        assert!(covered.contains(&o.key), "no test turns bar.{}", o.key);
    }
}
