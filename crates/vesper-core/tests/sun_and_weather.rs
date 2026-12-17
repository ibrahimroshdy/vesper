//! NOW, SKY, WEATHER and the top bar where their words meet: no word over another and none
//! outside its region at any clock, unit, text size, panel, place or season; the sun told right
//! where it sets after midnight or not at all; readings from another time never shown as now's.
use serde_json::{json, Value};
use std::path::PathBuf;
use vesper_core::calendar;
use vesper_core::gfx::Stage;
use vesper_core::palette::{Palette, Rgb, Theme};
use vesper_core::scene::{Link, Model, Renderer, Screen, TextBox};
use vesper_core::timez;
use vesper_core::widgets::{fits_region, templates, widget, Opts, Region};
use vesper_types::{Layout, Size, WidgetSet};

fn t(iso: &str) -> f64 {
    timez::parse_iso(iso).unwrap()
}

fn iso(at: f64) -> String {
    chrono::DateTime::from_timestamp(at as i64, 0)
        .unwrap()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

type Place = (&'static str, f64, f64, &'static str);
const LONDON: Place = ("London", 51.51, -0.13, "Europe/London");
const NEW_YORK: Place = ("New York", 40.71, -74.01, "America/New_York");
const TOKYO: Place = ("Tokyo", 35.69, 139.69, "Asia/Tokyo");
const SYDNEY: Place = ("Sydney", -33.87, 151.21, "Australia/Sydney");
const REYKJAVIK: Place = ("Reykjavik", 64.15, -21.94, "Atlantic/Reykjavik");
const TROMSO: Place = ("Tromsø", 69.65, 18.96, "Europe/Oslo");
const LLANFAIR: Place = ("Llanfairpwllgwyngyll", 53.22, -4.2, "Europe/London");

/// A wall at `place`, on this clock (`"24h"`, `"12h"`), unit (`"c"`, `"f"`) and rhythm.
fn layout(place: Place, clock: &str, unit: &str, rhythm: &str) -> Layout {
    serde_json::from_value(json!({
        "home": {"name": place.0, "country": "Somewhere", "lat": place.1, "lon": place.2, "zone": place.3},
        "zones": {"home": place.3, "strip": []},
        "formats": {"clock": clock, "temperature": unit},
        "calendar": {"rhythm": rhythm},
    }))
    .unwrap()
}

/// The same with a custom screen on `template`, its region `at` holding `kind`.
fn custom(mut l: Layout, template: &str, at: &str, kind: &str, options: Value) -> Layout {
    let v = json!({
        "custom": [{"id": "custom-1", "name": "Test", "template": template}],
        "rotation": [{"screen": "now", "enabled": true, "dwell": 14},
                     {"screen": "custom-1", "enabled": true, "dwell": 14}],
        "screens": {"custom-1": {"regions": {at: {"kind": kind, "options": options}}}},
    });
    let c: Layout = serde_json::from_value(v).unwrap();
    (l.custom, l.rotation, l.screens) = (c.custom, c.rotation, c.screens);
    l
}

/// The weather at `place` read at `read`: `temps` from the hour it was read on.
fn weather(place: Place, read: f64, stale: bool, temps: &[f64]) -> Value {
    let hour = (read / 3600.0).floor() * 3600.0;
    let hourly: Vec<Value> = temps
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let l = timez::local(hour + i as f64 * 3600.0, timez::zone(place.3));
            json!({"time": format!("{}T{:02}:00", l.date(), l.h), "temperatureC": c})
        })
        .collect();
    let (hi, lo) = temps
        .iter()
        .fold((f64::MIN, f64::MAX), |a, c| (a.0.max(*c), a.1.min(*c)));
    json!({"id": "weather", "ok": true, "updatedAt": iso(read), "source": "Open-Meteo",
        "stale": stale, "payload": {
            "latitude": place.1, "longitude": place.2, "timezone": place.3,
            "temperatureC": temps[0], "humidityPct": 100, "apparentC": temps[0] - 4.0,
            "isDay": true, "precipitationMm": 0.0, "weatherCode": 86, "windKmh": 112,
            "units": {"temperature": "°C", "humidity": "%", "precipitation": "mm", "wind": "km/h"},
            "hourly": hourly, "highC": hi, "lowC": lo}})
}

/// The prayer times at `place` for the day `at` is in there.
fn prayer(place: Place, at: f64) -> Value {
    let l = timez::local(at, timez::zone(place.3));
    json!({"id": "prayer", "ok": true, "updatedAt": iso(at), "source": "Aladhan", "stale": false,
        "payload": {"date": format!("{:02}-{:02}-{}", l.day, l.month, l.year), "weekday": "",
            "hijri": {"date": "11-05-1448", "month": "Jumādá al-ūlá", "year": "1448"},
            "prayers": {"Fajr": "05:34", "Dhuhr": "12:40", "Asr": "15:53", "Maghrib": "22:17",
                        "Isha": "23:35"},
            "method": {"id": 3, "name": "Muslim World League"}, "timezone": place.3}})
}

fn set(of: &[Value]) -> WidgetSet {
    let mut s = WidgetSet::default();
    for v in of {
        s.merge_json(v);
    }
    s
}

/// The recorded homelab, for the screens that need one.
fn homelab() -> Vec<Value> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    ["homelab-gatus", "cluster"]
        .iter()
        .map(|id| {
            serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap())
                .unwrap()
        })
        .collect()
}

/// Temperatures through a day around `mid`, `swing` either way.
fn day_of(mid: f64, swing: f64) -> Vec<f64> {
    (0..24)
        .map(|i| mid + swing * (i as f64 / 24.0 * std::f64::consts::TAU).sin())
        .collect()
}

struct Wall {
    r: Renderer,
    st: Stage,
}

impl Wall {
    fn new(w: u32, h: u32, scale: f32) -> Wall {
        let mut r = Renderer::with_scale(w, h, scale);
        r.record_text(true);
        Wall {
            r,
            st: Stage::of(w, h, scale),
        }
    }

    fn draw(&mut self, l: &Layout, w: &WidgetSet, s: Screen, now: f64) -> Vec<TextBox> {
        self.linked(l, w, s, now, Link::Live)
    }

    fn linked(
        &mut self,
        l: &Layout,
        w: &WidgetSet,
        s: Screen,
        now: f64,
        link: Link,
    ) -> Vec<TextBox> {
        let mut m = Model::new(now, l, w);
        (m.pin, m.link) = (Some(s), link);
        self.r.invalidate();
        self.r.render(&m);
        self.r.drawn_boxes().to_vec()
    }
}

/// One screen at 1280 by 800.
fn draw(l: &Layout, w: &WidgetSet, s: Screen, now: f64) -> Vec<TextBox> {
    Wall::new(1280, 800, 1.0).draw(l, w, s, now)
}

fn says(b: &[TextBox], text: &str) -> bool {
    b.iter().any(|t| t.text == text)
}

fn all(b: &[TextBox]) -> String {
    b.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Words over another, or outside their region or the canvas. Two words of four letters or more
/// on one line keep 14 units apart; a figure and its unit may sit closer.
fn clashes(b: &[TextBox], st: &Stage) -> Vec<String> {
    let words: Vec<&TextBox> = b.iter().filter(|t| !t.text.trim().is_empty()).collect();
    let tail = |t: &TextBox| {
        if t.text.contains(|c| "gjpqy".contains(c)) {
            0.2 * t.size
        } else {
            0.0
        }
    };
    let mut bad = Vec::new();
    for (i, a) in words.iter().enumerate() {
        let (x, y, w, h) = a.region.unwrap_or((0.0, 0.0, st.w, st.h));
        if a.x < x - 0.5
            || a.x + a.w > x + w + 0.5
            || a.y - 0.73 * a.size < y - 0.5
            || a.y + tail(a) > y + h + 0.5
        {
            bad.push(format!(
                "{:?} ({:.0}..{:.0} at {:.0}, size {:.0}) leaves {x:.0},{y:.0} {w:.0}x{h:.0}",
                a.text,
                a.x,
                a.x + a.w,
                a.y,
                a.size
            ));
        }
        for z in &words[i + 1..] {
            // The bar's version sits close to the name by design.
            let long = [a, z]
                .iter()
                .all(|t| t.text.chars().count() >= 4 && !t.text.starts_with("v0."));
            let gap = if long { 14.0 } else { 2.0 };
            let across = a.x < z.x + z.w + gap && z.x < a.x + a.w + gap;
            let down = a.y - 0.73 * a.size < z.y + tail(z) && z.y - 0.73 * z.size < a.y + tail(a);
            if across && down {
                bad.push(format!(
                    "{:?} ({:.0}..{:.0} at {:.0}, size {:.0}) runs into {:?} ({:.0}..{:.0} at {:.0}, size {:.0})",
                    a.text, a.x, a.x + a.w, a.y, a.size, z.text, z.x, z.x + z.w, z.y, z.size
                ));
            }
        }
    }
    bad
}

fn report(mut bad: Vec<String>) {
    bad.sort();
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} problems:\n{}",
        bad.len(),
        bad.iter().take(60).cloned().collect::<Vec<_>>().join("\n")
    );
}

const PANELS: [(u32, u32); 4] = [(1280, 800), (1920, 1080), (1024, 600), (1080, 1920)];
const SCALES: [f32; 3] = [1.0, 1.15, 1.3];

/// NOW, SKY and WEATHER at places north, south, east and west, through the year and the day, on
/// both clocks, both units and both rhythms: no word over another, none outside its region.
fn sweep((w, h): (u32, u32)) {
    let mut bad = Vec::new();
    for scale in SCALES {
        let mut wall = Wall::new(w, h, scale);
        for (i, place) in [LONDON, NEW_YORK, TOKYO, SYDNEY, REYKJAVIK, TROMSO, LLANFAIR]
            .into_iter()
            .enumerate()
        {
            for (j, (clock, unit)) in [("12h", "f"), ("24h", "c"), ("12h", "c"), ("24h", "f")]
                .into_iter()
                .enumerate()
            {
                for month in [1, 3, 6, 10, 12] {
                    // A different hour each time, so the sweep meets every event as the next one.
                    let hour = (i * 5 + j * 7 + month * 3) % 24;
                    let now = t(&format!("2026-{month:02}-21T{hour:02}:30:00Z"));
                    let rhythm = if (i + j + month) % 4 == 0 {
                        "prayer"
                    } else {
                        "sun"
                    };
                    let l = layout(place, clock, unit, rhythm);
                    let cold = [-40.0, -9.7, 21.3, 40.0, 54.4][(i + j + month) % 5];
                    let wx = weather(place, now - 60.0, false, &day_of(cold, 6.0));
                    // Every fourth wall has no weather and no prayer times for its place.
                    let data = if (i + j) % 4 == 3 {
                        set(&[
                            weather(TOKYO, now, false, &day_of(9.0, 6.0)),
                            prayer(TOKYO, now),
                        ])
                    } else {
                        set(&[wx, prayer(place, now)])
                    };
                    for s in [Screen::Now, Screen::Sky, Screen::Weather] {
                        let b = wall.draw(&l, &data, s, now);
                        bad.extend(clashes(&b, &wall.st).into_iter().map(|e| {
                            format!(
                                "{w}x{h} {:.0}% {s:?} {} {clock} {unit} {rhythm} {}: {e}",
                                scale * 100.0,
                                place.0,
                                iso(now)
                            )
                        }));
                    }
                }
            }
        }
    }
    report(bad);
}

#[test]
fn no_word_over_another_at_1280x800() {
    sweep(PANELS[0]);
}

#[test]
fn no_word_over_another_at_1920x1080() {
    sweep(PANELS[1]);
}

#[test]
fn no_word_over_another_at_1024x600() {
    sweep(PANELS[2]);
}

#[test]
fn no_word_over_another_at_1080x1920() {
    sweep(PANELS[3]);
}

/// Golden hour, the longest of the sun's names, is the next one on NOW and SKY at every text
/// size, with the hours' leading zero too, and its time stands clear of it.
#[test]
fn golden_hour_stands_clear_of_its_time() {
    let now = t("2026-10-22T21:30:00Z");
    for (w, h) in PANELS {
        for scale in SCALES {
            let mut wall = Wall::new(w, h, scale);
            for zero in [false, true] {
                let mut l = layout(
                    ("Los Angeles", 34.05, -118.24, "America/Los_Angeles"),
                    "12h",
                    "f",
                    "sun",
                );
                l.formats.leading_zero = zero.then_some(true);
                let time = if zero { "05:36 PM" } else { "5:36 PM" };
                for s in [Screen::Now, Screen::Sky] {
                    let b = wall.draw(&l, &WidgetSet::default(), s, now);
                    let names = b.iter().filter(|t| t.text.starts_with("Golden")).count();
                    let times = b.iter().filter(|t| t.text == time).count();
                    assert!(names >= 1 && names == times, "{s:?}: {}", all(&b));
                    let at = format!("{w}x{h} {scale} {s:?} zero {zero}");
                    report(
                        clashes(&b, &wall.st)
                            .iter()
                            .map(|e| format!("{at}: {e}"))
                            .collect(),
                    );
                }
                // SKY's table stays even: every name at one size, every time at one size.
                let b = wall.draw(&l, &WidgetSet::default(), Screen::Sky, now);
                let list = b.iter().filter(|t| t.region.is_some_and(|r| r.1 > 200.0));
                let (names, times): (Vec<&TextBox>, Vec<&TextBox>) = list
                    .filter(|t| {
                        ["Dawn", "Sunrise", "Golden hour", "Golden", "Sunset", "Dusk"]
                            .contains(&t.text.as_str())
                            || t.text.ends_with('M') && t.text.contains(':')
                    })
                    .filter(|t| t.x > 0.55 * wall.st.w)
                    .partition(|t| !t.text.contains(':'));
                assert_eq!((names.len(), times.len()), (5, 5), "{}", all(&b));
                assert!(names.iter().all(|t| t.size == names[0].size));
                assert!(times.iter().all(|t| t.size == times[0].size));
            }
        }
    }
}

/// Every widget of these screens in every region that takes it, at every text size: the words
/// stay apart and inside (the tiles in a grid block, the clock in a status strip, the sun's day
/// in a card, the hourly labels at every spacing).
#[test]
fn every_placement_keeps_its_words_apart() {
    let place = LLANFAIR;
    let now = t("2026-10-22T21:30:00Z");
    let mut bad = Vec::new();
    let kinds = [
        ("date", vec![json!({})]),
        ("clock", vec![json!({})]),
        ("sun-bar", vec![json!({}), json!({"daylight": false})]),
        ("weather-now", vec![json!({})]),
        (
            "weather-tiles",
            vec![json!({}), json!({"show": ["wind", "hilo"]})],
        ),
        (
            "weather-24h",
            (1..=6)
                .flat_map(|n| [12, 24, 36].map(|h| json!({"labelEvery": n, "hours": h})))
                .collect(),
        ),
        ("next-prayer", vec![json!({})]),
        ("prayer-list", vec![json!({})]),
        ("sun-arc", vec![json!({})]),
        ("moon", vec![json!({})]),
    ];
    for (w, h) in PANELS {
        for scale in SCALES {
            let mut wall = Wall::new(w, h, scale);
            for (clock, unit, rhythm, temp) in [
                ("12h", "f", "sun", -40.0),
                ("24h", "c", "prayer", -40.0),
                ("12h", "f", "prayer", 50.0),
                ("24h", "f", "sun", 50.0),
            ] {
                let l = layout(place, clock, unit, rhythm);
                let hours: Vec<f64> = day_of(temp, 4.0)
                    .into_iter()
                    .chain(day_of(temp, 3.0))
                    .collect();
                let data = set(&[weather(place, now, false, &hours), prayer(place, now)]);
                for (kind, options) in &kinds {
                    let wd = widget(kind).unwrap();
                    for t in templates() {
                        for r in t.regions.iter().filter(|r| fits_region(wd, r)) {
                            for o in options {
                                let reg: Region = r.on(wall.st.w, wall.st.h);
                                let mut m = Model::new(now, &l, &data);
                                m.pin = Some(Screen::Now);
                                let o = Opts::new(wd, o.as_object().unwrap());
                                wall.r.render_widget(&m, &reg, wd, &o, Rgb(240, 240, 240));
                                let b: Vec<TextBox> = wall
                                    .r
                                    .drawn_boxes()
                                    .iter()
                                    .cloned()
                                    .map(|mut b| {
                                        b.region = Some((reg.x, reg.y, reg.w, reg.h));
                                        b
                                    })
                                    .collect();
                                assert!(!b.is_empty(), "{kind} draws nothing");
                                bad.extend(clashes(&b, &wall.st).into_iter().map(|e| {
                                    format!(
                                        "{kind} in {}.{} {w}x{h} {:.0}% {clock} {rhythm} {temp}: {e}",
                                        t.id,
                                        r.id,
                                        scale * 100.0
                                    )
                                }));
                            }
                        }
                    }
                }
            }
        }
    }
    report(bad);
}

/// A clock that follows another part down the screen (the status template's last strip): its
/// seconds go where the hours went, at every text size.
#[test]
fn the_seconds_follow_a_clock_that_moved() {
    let now = t("2026-10-22T09:30:20Z");
    let data = set(&homelab());
    for clock in ["12h", "24h"] {
        let l = custom(
            layout(LONDON, clock, "c", "sun"),
            "status",
            "checks",
            "clock",
            json!({}),
        );
        for (w, h) in PANELS {
            for scale in SCALES {
                let mut wall = Wall::new(w, h, scale);
                let b = wall.draw(&l, &data, Screen::Custom(1), now);
                let hours = b.iter().rfind(|t| t.text == "10:30").expect("the hours");
                let secs = b.iter().rfind(|t| t.text == "20").expect("the seconds");
                assert_eq!(hours.y, secs.y, "{w}x{h} {scale}");
                assert!(
                    secs.x >= hours.x + hours.w + 2.0 && secs.x < hours.x + hours.w + 20.0,
                    "{w}x{h} {scale}: {hours:?} {secs:?}"
                );
                // And a second later only the seconds' box is drawn again, as a full redraw is.
                let mut m = Model::new(now, &l, &data);
                m.pin = Some(Screen::Custom(1));
                let mut inc = Renderer::with_scale(w, h, scale);
                inc.render(&m);
                m.now += 1.0;
                assert!(!inc.render(&m).full);
                let mut fresh = Renderer::with_scale(w, h, scale);
                fresh.render(&m);
                assert!(
                    inc.rgba() == fresh.rgba(),
                    "{w}x{h} {scale}: the partial update differs"
                );
            }
        }
    }
}

// ── the sun ─────────────────────────────────────────────────────────────────

/// The value drawn under `label`.
fn under<'a>(b: &'a [TextBox], label: &str) -> &'a str {
    let l = b
        .iter()
        .find(|t| t.text == label)
        .unwrap_or_else(|| panic!("no {label}: {}", all(b)));
    let mid = |t: &TextBox| t.x + t.w / 2.0;
    b.iter()
        .filter(|t| t.y > l.y && t.y < l.y + 70.0 && t.text != label)
        .filter(|t| t.x <= mid(l) && t.x + t.w >= mid(l))
        .map(|t| t.text.as_str())
        .next()
        .unwrap_or_else(|| panic!("nothing under {label}: {}", all(b)))
}

/// The colours of the sun's bar on NOW at 1280 by 800, at these hours of the day.
fn bar(l: &Layout, now: f64, hours: &[f32]) -> Vec<Rgb> {
    let mut r = Renderer::new(1280, 800);
    let w = WidgetSet::default();
    let mut m = Model::new(now, l, &w);
    m.pin = Some(Screen::Now);
    r.render(&m);
    let px = r.rgba();
    hours
        .iter()
        .map(|h| {
            let x = (48.0 + 716.0 * h / 24.0) as usize;
            let i = ((488 + 15) * 1280 + x) * 4;
            Rgb(px[i], px[i + 1], px[i + 2])
        })
        .collect()
}

/// Reykjavik's June sun sets after midnight: the day is 21 hours long, its part of the bar wraps,
/// and the sunset shown is the one that ends today's sun.
#[test]
fn a_sunset_after_midnight_still_ends_its_day() {
    let l = layout(REYKJAVIK, "24h", "c", "sun");
    let w = WidgetSet::default();
    let noon = t("2026-06-21T13:00:00Z");
    let b = draw(&l, &w, Screen::Now, noon);
    assert!(
        ["02:54", "02:55", "02:56"].contains(&under(&b, "SUNRISE")),
        "{}",
        all(&b)
    );
    assert!(
        ["00:03", "00:04"].contains(&under(&b, "SUNSET")),
        "{}",
        all(&b)
    );
    assert!(
        ["21h 08m", "21h 09m"].contains(&under(&b, "DAYLIGHT")),
        "{}",
        all(&b)
    );
    let p = Palette::at(Theme::Auto.elevation(49.0));
    // 00:01 is yesterday's sun, 01:30 the short night, then day to the end of the bar.
    assert_eq!(
        bar(&l, noon, &[0.02, 1.5, 4.0, 12.0, 23.0, 23.9]),
        [p.land, p.black, p.land, p.land, p.land, p.land]
    );
    let b = draw(&l, &w, Screen::Sky, noon);
    assert!(
        b.iter()
            .any(|t| t.text.starts_with("21h 0") && t.text.ends_with("m of daylight")),
        "{}",
        all(&b)
    );
    // The day reads in its own order, its sunset last.
    let y = |n: &str| {
        b.iter()
            .filter(|t| t.text == n)
            .map(|t| t.y)
            .fold(0.0, f32::max)
    };
    assert!(
        y("Sunrise") < y("Golden hour") && y("Golden hour") < y("Sunset"),
        "{}",
        all(&b)
    );
}

/// In the minutes past midnight with the sun still up, the sunset to come is this one, not
/// tomorrow's sunrise.
#[test]
fn minutes_past_midnight_the_sun_that_is_up_still_sets() {
    let (tz, lat, lon) = (timez::zone(REYKJAVIK.3), REYKJAVIK.1, REYKJAVIK.2);
    let now = t("2026-06-22T00:01:00Z");
    let next = calendar::next_sun(now, tz, lat, lon).unwrap();
    assert_eq!(next.name, "Sunset");
    assert!(next.at - now < 240.0, "{}", next.at - now);
    let left = calendar::daylight_left(now, tz, lat, lon).unwrap();
    assert!((left - (next.at - now)).abs() < 1.0);
    let l = layout(REYKJAVIK, "24h", "c", "sun");
    let b = draw(&l, &WidgetSet::default(), Screen::Now, now);
    assert!(
        b.iter().any(|t| t.text.starts_with("Daylight left 0 h 0")),
        "{}",
        all(&b)
    );
    // Ten minutes on it has set: the sunrise is next.
    let next = calendar::next_sun(now + 600.0, tz, lat, lon).unwrap();
    assert_eq!(next.name, "Sunrise");
}

/// A polar day and a polar night say so in words on NOW's slab, on the sun's card and on SKY, and
/// the bar is day all along, or night all along.
#[test]
fn a_polar_day_and_night_say_so() {
    let w = WidgetSet::default();
    let north = layout(TROMSO, "24h", "c", "sun");
    let higher = layout(
        ("Longyearbyen", 78.22, 15.65, "Arctic/Longyearbyen"),
        "12h",
        "c",
        "sun",
    );
    let south = layout(
        ("McMurdo", -77.85, 166.67, "Antarctica/McMurdo"),
        "24h",
        "c",
        "sun",
    );
    let (june, dec) = (t("2026-06-21T10:00:00Z"), t("2026-12-21T10:00:00Z"));
    let (up, down) = ("Sun up all day", "No sun today");
    for (l, now, words, lit) in [
        (&north, june, up, true),
        (&north, dec, down, false),
        (&higher, june, up, true),
        (&higher, dec, down, false),
        (&south, june, down, false),
        (&south, dec, up, true),
    ] {
        for s in [Screen::Now, Screen::Sky] {
            let b = draw(l, &w, s, now);
            let n = b.iter().filter(|t| t.text == words).count();
            assert!(n >= 2, "{s:?} says {words:?} {n} times: {}", all(&b));
            assert!(
                !says(&b, if words == up { down } else { up }),
                "{}",
                all(&b)
            );
            assert!(!b.iter().any(|t| t.text.contains("--")), "{}", all(&b));
        }
        // Away from the marker.
        let here = timez::local(now, timez::zone(&l.zones.home)).h as f32;
        let hours = [1.0, 5.0, 9.0, 14.0, 18.0, 23.0f32];
        let hours: Vec<f32> = hours
            .into_iter()
            .filter(|h| (h - here).abs() > 1.0)
            .collect();
        let c = bar(l, now, &hours);
        assert!(c.iter().all(|x| *x == c[0]), "{c:?}");
        let (land, black) = {
            let p = Palette::at(vesper_core::astro::solar_elevation(
                now,
                l.home.as_ref().unwrap().lat,
                l.home.as_ref().unwrap().lon,
            ));
            (p.land, p.black)
        };
        assert_eq!(c[0], if lit { land } else { black });
    }
}

/// Every day of the year at places north and south, east and west of their zones' middles: the
/// day's length never jumps, agrees with the sun's height minute by minute, and the next event
/// told is always ahead and within the season's reach.
#[test]
fn daylight_holds_through_the_polar_seasons_and_the_year() {
    use vesper_core::astro;
    for (name, lat, lon, zone) in [
        REYKJAVIK,
        TROMSO,
        LONDON,
        SYDNEY,
        ("Vardo", 70.37, 31.11, "Europe/Oslo"),
        ("Nuuk", 64.18, -51.72, "America/Nuuk"),
        ("Nome", 64.5, -165.41, "America/Nome"),
        ("Inari", 68.91, 27.03, "Europe/Helsinki"),
        ("Ushuaia", -54.8, -68.3, "America/Argentina/Ushuaia"),
        ("McMurdo", -77.85, 166.67, "Antarctica/McMurdo"),
        ("Casey", -66.28, 110.53, "Antarctica/Casey"),
    ] {
        let tz = timez::zone(zone);
        let mut before: Option<f64> = None;
        for d in 0..366 {
            let noonish = t("2026-01-01T12:00:00Z") + d as f64 * 86400.0;
            let start = timez::day_start(noonish, tz);
            let sd = astro::sun_day(start, lat, lon);
            // The sun's height, counted every five minutes over the same day.
            let up = (0..288)
                .filter(|i| {
                    let at = sd.noon - 43200.0 + *i as f64 * 300.0 + 150.0;
                    astro::solar_elevation(at, lat, lon) >= astro::HORIZON
                })
                .count() as f64
                * 300.0;
            let len = sd.daylight();
            assert!((0.0..=86400.0).contains(&len), "{name} day {d}: {len}");
            assert!(
                (len - up).abs() <= 900.0,
                "{name} day {d}: {len} but up {up}"
            );
            match sd.polar() {
                Some(words) => {
                    let all = words == "Sun up all day";
                    assert_eq!(len, if all { 86400.0 } else { 0.0 }, "{name} day {d}");
                }
                None => assert!(len > 0.0 && len < 86400.0, "{name} day {d}: {len}"),
            }
            if let Some(b) = before {
                // The steepest days, at the season's edges, gain or lose under two hours.
                assert!((len - b).abs() < 7200.0, "{name} day {d}: {b} then {len}");
            }
            before = Some(len);
            for h in [0.0, 5.5, 11.0, 17.5, 23.9] {
                let now = start + h * 3600.0;
                if let Some(n) = calendar::next_sun(now, tz, lat, lon) {
                    assert!(n.at > now && n.at - now <= 51.0 * 3600.0, "{name} {d} {h}");
                    // Nothing is skipped: the sun does not cross the horizon before it.
                    let is_up = |t: f64| astro::solar_elevation(t, lat, lon) >= astro::HORIZON;
                    let mut at = now + 120.0;
                    while at < n.at - 120.0 {
                        assert_eq!(is_up(at), is_up(now + 120.0), "{name} day {d} at {h}");
                        at += 600.0;
                    }
                }
                if let Some(left) = calendar::daylight_left(now, tz, lat, lon) {
                    assert!(left > 0.0 && left <= 86400.0, "{name} day {d} {h}: {left}");
                    assert!(astro::solar_elevation(now + 60.0, lat, lon) > -1.0);
                }
            }
        }
    }
}

/// SKY's sun marker is whole inside its part or not drawn: no half circle over the moon's and
/// the sun's blocks or the tab bar, at any hour, at any place.
#[test]
fn skys_sun_never_leaves_its_part() {
    let w = WidgetSet::default();
    let field = Rgb(1, 254, 3);
    let wd = widget("sun-arc").unwrap();
    for (pw, ph, scale) in [(1280, 800, 1.0), (1280, 800, 1.3), (1080, 1920, 1.0)] {
        let st = Stage::of(pw, ph, scale);
        let reg = templates()
            .iter()
            .flat_map(|t| t.regions)
            .find(|r| r.id == "arc" && r.size == Size::L)
            .unwrap()
            .on(st.w, st.h);
        for place in [LONDON, SYDNEY, TROMSO, REYKJAVIK] {
            let l = layout(place, "24h", "c", "sun");
            for month in [6, 12] {
                for h in 0..24 {
                    let now = t(&format!("2026-{month:02}-17T{h:02}:25:00Z"));
                    let mut r = Renderer::with_scale(pw, ph, scale);
                    let mut m = Model::new(now, &l, &w);
                    m.pin = Some(Screen::Sky);
                    r.render_widget(&m, &reg, wd, &Opts::defaults(wd), field);
                    let px = r.rgba();
                    let (x0, x1) = ((reg.x * st.u) as i64 - 2, (reg.right() * st.u) as i64 + 2);
                    let (y0, y1) = ((reg.y * st.u) as i64 - 2, (reg.bottom() * st.u) as i64 + 2);
                    let out = (0..ph as i64)
                        .flat_map(|y| (0..pw as i64).map(move |x| (x, y)))
                        .filter(|(x, y)| !(x0..=x1).contains(x) || !(y0..=y1).contains(y))
                        .filter(|(x, y)| {
                            let i = ((y * pw as i64 + x) * 4) as usize;
                            px[i..i + 3] != [1, 254, 3]
                        })
                        .count();
                    assert_eq!(out, 0, "{} {} {pw}x{ph} {scale}", place.0, iso(now));
                }
            }
        }
    }
}

// ── readings from another time ──────────────────────────────────────────────

/// The Hijri date is today's or not there; yesterday's prayer times stand in until the hub reads
/// again; older ones are no prayer times at all.
#[test]
fn prayer_times_of_another_day_are_not_todays() {
    let l = layout(LONDON, "24h", "c", "prayer");
    let now = t("2026-10-22T11:00:00Z");
    for (age, hijri, times) in [
        (0, true, true),
        (1, false, true),
        (2, false, false),
        (11, false, false),
    ] {
        let w = set(&[prayer(LONDON, now - age as f64 * 86400.0)]);
        let b = draw(&l, &w, Screen::Now, now);
        assert_eq!(
            b.iter().any(|t| t.text.ends_with(" AH")),
            hijri,
            "{age}: {}",
            all(&b)
        );
        assert_eq!(says(&b, "Dhuhr"), times, "{age}: {}", all(&b));
        assert_eq!(says(&b, "No prayer times"), !times, "{age}: {}", all(&b));
        let b = draw(&l, &w, Screen::Sky, now);
        assert_eq!(
            b.iter().any(|t| t.text == "Maghrib"),
            times,
            "{age}: {}",
            all(&b)
        );
        assert_eq!(
            b.iter().any(|t| t.text.starts_with("No prayer")),
            !times,
            "{age}: {}",
            all(&b)
        );
    }
    // SKY's ticks are the prayers': two days old, the path has none.
    let pixels = |w: &WidgetSet| {
        let (mut r, wd) = (Renderer::new(1280, 800), widget("sun-arc").unwrap());
        let mut m = Model::new(now, &l, w);
        m.pin = Some(Screen::Sky);
        let reg = Region::new("arc", 20.0, 88.0, 720.0, 452.0, Size::L);
        r.render_widget(&m, &reg, wd, &Opts::defaults(wd), Rgb(255, 255, 255));
        r.rgba().to_vec()
    };
    let none = pixels(&WidgetSet::default());
    assert!(pixels(&set(&[prayer(LONDON, now - 2.0 * 86400.0)])) == none);
    assert!(pixels(&set(&[prayer(LONDON, now - 86400.0)])) != none);
}

/// Weather that could not be read again says when it is from, on NOW and on WEATHER, at every
/// panel and text size, in place of the label and the source, over nothing.
#[test]
fn old_weather_says_when_it_is_from() {
    let now = t("2026-10-22T13:30:00Z"); // 14:30 in London
    let mut bad = Vec::new();
    for (clock, ago, words) in [
        ("24h", 2.0, "From 12:30"),
        ("12h", 2.0, "From 12:30 PM"),
        ("24h", 71.0, "From Mon 15:30"),
        ("12h", 71.0, "From Mon 3:30 PM"),
        ("24h", 240.0, "From 12 Oct"),
    ] {
        let l = layout(LONDON, clock, "f", "sun");
        let read = now - ago * 3600.0;
        for (w, h) in PANELS {
            for scale in SCALES {
                let mut wall = Wall::new(w, h, scale);
                for (stale, link) in [
                    (true, Link::Live),
                    (
                        false,
                        Link::Offline {
                            last_ok: Some(read),
                        },
                    ),
                ] {
                    let data = set(&[weather(LONDON, read, stale, &day_of(48.0, 6.0))]);
                    for s in [Screen::Now, Screen::Weather] {
                        let b = wall.linked(&l, &data, s, now, link);
                        let at = format!("{w}x{h} {scale} {s:?} {clock} {ago} h");
                        assert!(says(&b, words), "{at}: {}", all(&b));
                        let label = if s == Screen::Now {
                            "WEATHER"
                        } else {
                            "Source: Open-Meteo"
                        };
                        assert!(
                            !b.iter().any(|t| t.text == label && t.region.is_some()),
                            "{at}: {}",
                            all(&b)
                        );
                        bad.extend(clashes(&b, &wall.st).iter().map(|e| format!("{at}: {e}")));
                    }
                }
            }
        }
    }
    report(bad);
    // Within the hour, and while it is read as it should be, it says nothing.
    let l = layout(LONDON, "24h", "c", "sun");
    for (ago, stale) in [(0.9, true), (5.0, false)] {
        let data = set(&[weather(
            LONDON,
            now - ago * 3600.0,
            stale,
            &day_of(18.0, 6.0),
        )]);
        for s in [Screen::Now, Screen::Weather] {
            let b = draw(&l, &data, s, now);
            assert!(
                !b.iter().any(|t| t.text.starts_with("From ")),
                "{}",
                all(&b)
            );
        }
    }
}

/// Another day's high and low are not today's, and an old forecast starts at the hour it is now.
#[test]
fn weather_of_another_day_is_not_todays() {
    let l = layout(LONDON, "24h", "c", "sun");
    let now = t("2026-10-22T13:30:00Z"); // 14:30 in London
    let wx = |ago: f64, stale: bool| {
        set(&[weather(
            LONDON,
            now - ago * 3600.0,
            stale,
            &day_of(18.0, 6.0),
        )])
    };
    let hilo = |b: &[TextBox]| {
        b.iter().any(|t| t.text.starts_with("H 2")) || b.iter().any(|t| t.text == "24° / 12°")
    };
    for (ago, stale, today) in [
        (0.1, false, true),
        (5.0, true, true),
        (20.0, true, false),
        (70.0, true, false),
    ] {
        let w = wx(ago, stale);
        let b = draw(&l, &w, Screen::Now, now);
        assert_eq!(hilo(&b), today, "{ago}: {}", all(&b));
        let b = draw(&l, &w, Screen::Weather, now);
        assert_eq!(hilo(&b), today, "{ago}: {}", all(&b));
        assert!(!b.iter().any(|t| t.text == "\u{2014}"), "{}", all(&b));
    }
    // Read five hours ago at 09:00: the strip starts now, its next label three hours on.
    let b = draw(&l, &wx(5.0, true), Screen::Weather, now);
    let strip: Vec<&str> = b
        .iter()
        .filter(|t| t.y > 700.0 && t.region.is_some() && t.size == 22.0)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(strip[..3], ["now", "17:00", "20:00"], "{}", all(&b));
    // Read twenty hours ago it has four hours left; three days ago it has none.
    let b = draw(&l, &wx(20.0, true), Screen::Weather, now);
    assert!(says(&b, "now") && !says(&b, "20:00"), "{}", all(&b));
    let b = draw(&l, &wx(70.0, true), Screen::Weather, now);
    assert!(
        says(&b, "No hourly forecast") && !says(&b, "now"),
        "{}",
        all(&b)
    );
}

/// The OFFLINE chip says the day when the last contact was not today, and fits with everything
/// the bar can hold at every panel and text size.
#[test]
fn the_offline_chip_says_its_day_and_fits() {
    let now = t("2026-10-22T09:30:00Z"); // 10:30 in London
    let data = set(&homelab());
    let l = layout(LONDON, "24h", "c", "sun");
    let chip = |l: &Layout, ago: f64| {
        let link = Link::Offline {
            last_ok: Some(now - ago * 3600.0),
        };
        let b = Wall::new(1280, 800, 1.0).linked(l, &data, Screen::Now, now, link);
        b.into_iter()
            .find(|t| t.text.starts_with("OFFLINE"))
            .unwrap()
            .text
    };
    assert_eq!(chip(&l, 1.0), "OFFLINE  09:30");
    assert_eq!(chip(&l, 25.0), "OFFLINE  Wed 09:30");
    assert_eq!(chip(&l, 24.0 * 9.0), "OFFLINE  13 Oct");
    // The bar's own clock decides how the time is written.
    let mut own = l.clone();
    own.bar = json!({"format": "12h"}).as_object().unwrap().clone();
    assert_eq!(chip(&own, 25.0), "OFFLINE  Wed 9:30 AM");
    let mut bad = Vec::new();
    for bar in [
        json!({}),
        json!({"format": "12h", "left": "wall", "version": true, "date": true, "year": true,
               "weekday": "full", "secondClock": {"name": "New York", "country": "United States",
               "lat": 40.71, "lon": -74.01, "zone": "America/New_York"}}),
        json!({"format": "12h", "left": "screen", "date": false}),
        json!({"clock": false}),
    ] {
        let mut l = layout(LONDON, "12h", "c", "sun");
        l.bar = bar.as_object().unwrap().clone();
        l.formats.leading_zero = Some(true);
        for (w, h) in PANELS {
            for scale in SCALES {
                for ago in [1.0, 25.0, 24.0 * 9.0] {
                    let mut wall = Wall::new(w, h, scale);
                    let mut m = Model::new(now + 4.0 * 3600.0 + 59.0, &l, &data);
                    (m.pin, m.wall, m.version) = (
                        Some(Screen::Now),
                        Some("Living room by the window"),
                        Some("v0.10.12"),
                    );
                    m.link = Link::Offline {
                        last_ok: Some(now - ago * 3600.0),
                    };
                    wall.r.render(&m);
                    let b: Vec<TextBox> = wall
                        .r
                        .drawn_boxes()
                        .iter()
                        .filter(|t| t.y < 72.0)
                        .cloned()
                        .collect();
                    assert!(
                        b.iter().any(|t| t.text.starts_with("OFFLINE")),
                        "{}",
                        all(&b)
                    );
                    let at = format!("{w}x{h} {scale} {ago} h {}", bar);
                    bad.extend(clashes(&b, &wall.st).iter().map(|e| format!("{at}: {e}")));
                }
            }
        }
    }
    report(bad);
}

// ── figures ─────────────────────────────────────────────────────────────────

/// A temperature that rounds to nothing is 0, never minus 0, wherever it is printed.
#[test]
fn zero_has_no_minus() {
    let now = t("2026-10-22T13:30:00Z");
    let mut wx = weather(LONDON, now, false, &day_of(-0.3, 0.1));
    wx["payload"]["apparentC"] = json!(-0.4);
    // -17.9 C is -0.2 F.
    let mut f = weather(LONDON, now, false, &day_of(-17.9, 0.05));
    f["payload"]["apparentC"] = json!(-17.9);
    for (unit, data) in [("c", set(&[wx])), ("f", set(&[f]))] {
        let l = layout(LONDON, "24h", unit, "sun");
        for s in [Screen::Now, Screen::Weather] {
            for scale in SCALES {
                let b = Wall::new(1280, 800, scale).draw(&l, &data, s, now);
                assert!(
                    !b.iter().any(|t| t.text.contains("-0")),
                    "{unit} {s:?}: {}",
                    all(&b)
                );
                assert!(b.iter().any(|t| t.text == "0"), "{unit} {s:?}: {}", all(&b));
            }
        }
    }
}

/// Every temperature a wall may meet, from -40 to 130 in both units, with its unit inside
/// WEATHER's block and NOW's card, three figures and a minus included.
#[test]
fn every_temperature_fits_with_its_unit() {
    let now = t("2026-10-22T13:30:00Z");
    let mut bad = Vec::new();
    for (w, h) in PANELS {
        for scale in SCALES {
            let mut wall = Wall::new(w, h, scale);
            for (unit, shown) in [
                ("c", [-40.0, -8.0, 0.0, 44.0, 100.0, 130.0]),
                ("f", [-40.0, -8.0, 0.0, 88.0, 100.0, 130.0]),
            ] {
                let l = layout(LONDON, "12h", unit, "sun");
                for v in shown {
                    let c = if unit == "f" { (v - 32.0) / 1.8 } else { v };
                    let data = set(&[weather(LONDON, now, false, &day_of(c, 3.0))]);
                    for s in [Screen::Now, Screen::Weather] {
                        let b = wall.draw(&l, &data, s, now);
                        assert!(says(&b, &format!("{v}")), "{v}: {}", all(&b));
                        assert!(says(&b, if unit == "f" { "°F" } else { "°C" }));
                        bad.extend(
                            clashes(&b, &wall.st)
                                .iter()
                                .map(|e| format!("{w}x{h} {scale} {s:?} {v}{unit}: {e}")),
                        );
                    }
                }
            }
        }
    }
    report(bad);
}

/// The hourly strip's labels stand apart at every spacing asked for and are evenly spaced; of
/// equal peaks the first has the figure.
#[test]
fn the_hourly_strip_labels_what_fits_and_one_peak() {
    let now = t("2026-10-22T13:30:00Z");
    let twice: Vec<f64> = day_of(18.0, 6.0)
        .iter()
        .take(12)
        .chain(day_of(18.0, 6.0).iter().take(12))
        .copied()
        .collect();
    for clock in ["12h", "24h"] {
        for every in 1..=6 {
            let l = custom(
                layout(LONDON, clock, "c", "sun"),
                "weather",
                "hourly",
                "weather-24h",
                json!({"labelEvery": every}),
            );
            let data = set(&[weather(LONDON, now, false, &twice)]);
            let b = draw(&l, &data, Screen::Custom(1), now);
            let strip: Vec<&TextBox> = b
                .iter()
                .filter(|t| t.y > 700.0 && t.region.is_some())
                .collect();
            assert!(
                strip.len() >= 24 / (every as usize).max(3) - 1,
                "{every}: {}",
                all(&b)
            );
            let step = strip[1].x - strip[0].x;
            for p in strip.windows(2) {
                assert!(
                    (p[1].x - p[0].x - step).abs() < 0.1,
                    "{clock} {every}: uneven"
                );
                assert!(
                    p[0].x + p[0].w + 14.0 <= p[1].x,
                    "{clock} {every}: {}",
                    all(&b)
                );
            }
            let peaks: Vec<_> = b
                .iter()
                .filter(|t| t.text == "24°" && t.y > 500.0 && t.size == 26.0)
                .collect();
            assert_eq!(peaks.len(), 1, "{}", all(&b));
            // With air above it, not against the strip's edge.
            let top = peaks[0].region.unwrap().1;
            let air = peaks[0].y - 0.74 * peaks[0].size - top;
            assert!(air >= 6.0, "{clock} {every}: {air} units under the edge");
        }
    }
}
