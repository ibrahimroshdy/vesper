//! The fixes that came with v2 (spec 2026-11-12, A6), one test each: they change the golden
//! frames they name in their commit and nothing else.
use serde_json::Value;
use std::path::PathBuf;
use vesper_core::palette::{Palette, Rgb};
use vesper_core::scene::{Model, Renderer, Screen, TextBox};
use vesper_types::{ClockFormat, HourlyPoint, Layout, Place, WidgetSet};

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
    let wx = set.weather.as_mut().unwrap();
    wx.payload.hourly = Some(
        (0..24)
            .map(|i| HourlyPoint {
                time: format!("2026-10-22T{:02}:00", (9 + i) % 24),
                temperature_c: 22.0 + (i as f64 * 0.4).sin() * 6.0,
                weather_code: None,
            })
            .collect(),
    );
    wx.payload.high_c = Some(28.4);
    wx.payload.low_c = Some(16.6);
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// Render one screen pinned and keep what was printed and where.
fn render(l: &Layout, w: &WidgetSet, screen: Screen, now: f64) -> (Renderer, Vec<TextBox>) {
    let mut m = Model::new(now, l, w);
    m.rev = 1;
    m.pin = Some(screen);
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.render(&m);
    let boxes = r.drawn_boxes().to_vec();
    (r, boxes)
}

/// What a screen drew above the tab bar (whose screen names sit on the baseline at 781).
fn content(b: &[TextBox]) -> Vec<&TextBox> {
    b.iter().filter(|t| t.y != 781.0).collect()
}

fn joined(b: &[TextBox]) -> String {
    b.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// The palette's floor at this solar elevation: 4.5:1 by day and by night, 2:1 in the dusk.
fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

/// WEATHER's four tiles, every hour of a day: each tile's text reads on its own field. The
/// HIGH / LOW tile was cream on cream at night (seen on the Pi, 2026-11-12).
#[test]
fn every_weather_tile_reads_at_every_hour() {
    let (l, w) = (Layout::default(), live());
    for hour in 0..24 {
        let now = t("2026-10-22T00:00:00Z") + hour as f64 * 3600.0 + 30.0;
        let el = vesper_core::astro::solar_elevation((now / 60.0).floor() * 60.0, 30.05, 31.23);
        let (r, _) = render(&l, &w, Screen::Weather, now);
        let px = r.rgba();
        let at = |x: usize, y: usize| {
            let i = (y * 1280 + x) * 4;
            Rgb(px[i], px[i + 1], px[i + 2])
        };
        for i in 0..4 {
            let (x0, y0) = (672 + (i % 2) * 298, 88 + (i / 2) * 224);
            let bg = at(x0 + 4, y0 + 4);
            let best = (y0..y0 + 216)
                .flat_map(|y| (x0..x0 + 288).map(move |x| (x, y)))
                .map(|(x, y)| bg.contrast(at(x, y)))
                .fold(0.0f64, f64::max);
            assert!(
                best >= floor_at(el),
                "tile {i} at {hour}:00 UTC (sun {el:.1}): its text is {best:.2}:1 on its field"
            );
        }
    }
}

/// The card's words (drawn between baselines `top` and `bottom`) stay inside it, apart.
fn card_fits(b: &[TextBox], (left, right): (f32, f32), (top, bottom): (f32, f32), words: &[&str]) {
    let found: Vec<&TextBox> = words
        .iter()
        .map(|w| {
            b.iter()
                .find(|t| t.text == *w && t.y > top && t.y < bottom && t.x + t.w > left)
                .unwrap_or_else(|| panic!("{w} not drawn: {}", joined(b)))
        })
        .collect();
    for t in &found {
        assert!(
            t.x >= left && t.x + t.w <= right,
            "{:?} runs out of its card: {:.0}..{:.0} not in {left}..{right}",
            t.text,
            t.x,
            t.x + t.w
        );
    }
    let (a, z) = (found[0], found[1]);
    assert!(
        a.x + a.w + 12.0 <= z.x,
        "{:?} runs into {:?}",
        a.text,
        z.text
    );
}

/// NOW's next prayer at dusk on a 24-hour wall: "Maghrib 18:17" at 62 was wider than the card.
#[test]
fn the_next_prayer_fits_its_card_on_a_24_hour_wall() {
    let (l, w) = (Layout::default(), live());
    let dusk = t("2026-10-22T14:58:41Z");
    let (_, b) = render(&l, &w, Screen::Now, dusk);
    card_fits(&b, (836.0, 1236.0), (302.0, 504.0), &["Maghrib", "18:17"]);
    let (_, b) = render(&l, &w, Screen::Sky, dusk);
    card_fits(&b, (776.0, 1236.0), (88.0, 288.0), &["Maghrib", "18:17"]);
}

/// SKY's next-prayer card says so when there are no prayer times, as NOW's does.
#[test]
fn skys_next_prayer_card_is_never_blank() {
    let (_, b) = render(
        &Layout::default(),
        &WidgetSet::default(),
        Screen::Sky,
        t("2026-10-22T09:30:30Z"),
    );
    let card: Vec<&TextBox> = b
        .iter()
        .filter(|t| t.x >= 752.0 && t.y > 88.0 && t.y < 288.0)
        .collect();
    assert!(
        card.iter().any(|t| t.text == "No prayer times"),
        "{}",
        joined(&b)
    );
}

fn long_events() -> WidgetSet {
    let mut w = live();
    let ev = w.events.as_mut().unwrap();
    ev.payload.events[0].label =
        "Federal Reserve chair testimony before the Senate Banking Committee".into();
    ev.payload.events[1].detail =
        "US nonfarm payrolls, the unemployment rate and average hourly earnings for October, revised"
            .into();
    // Past its check date and its grace: the hub marks it for a review.
    ev.payload.unverified = true;
    w
}

/// The hub decides when the curated list is due for a review (its check date plus a grace,
/// `unverified`); the wall says so only then. A list a few days past its check date, within the
/// grace, is drawn plainly.
#[test]
fn ahead_flags_the_list_only_when_the_hub_says_it_is_unverified() {
    let mut w = live();
    let noon = t("2026-10-22T09:30:30Z");
    let ev = w.events.as_mut().unwrap();
    assert_eq!(
        ev.payload.check_after, "2026-10-18",
        "four days before noon"
    );
    ev.payload.unverified = false;
    let (_, b) = render(&Layout::default(), &w, Screen::Ahead, noon);
    assert!(!joined(&b).contains("due for a review"), "{}", joined(&b));
    w.events.as_mut().unwrap().payload.unverified = true;
    let (_, b) = render(&Layout::default(), &w, Screen::Ahead, noon);
    assert!(joined(&b).contains("due for a review"), "{}", joined(&b));
}

/// AHEAD wraps a long name or detail onto two lines in a taller row instead of cutting it with
/// an ellipsis, and fewer rows fit; none runs under the tab bar.
#[test]
fn ahead_wraps_instead_of_cutting() {
    let w = long_events();
    let (_, b) = render(
        &Layout::default(),
        &w,
        Screen::Ahead,
        t("2026-10-22T09:30:30Z"),
    );
    let all = joined(&b);
    assert!(!all.contains('\u{2026}') && !all.contains("..."), "{all}");
    let words: String = b
        .iter()
        .filter(|t| t.size >= 32.0 && t.x < 980.0)
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        words.contains("Federal Reserve chair testimony")
            && words.contains("Senate Banking Committee"),
        "{words}"
    );
    let spaced = all.replace(" | ", " ");
    assert!(
        spaced.contains("average hourly earnings") && spaced.contains("revised"),
        "{all}"
    );
    for t in content(&b) {
        assert!(t.y <= 738.0, "{:?} at {} is under the tab bar", t.text, t.y);
        // The top bar's date (on by default since W13) is the bar's, fitted by `plan_bar`.
        if t.x < 980.0 && t.x > 150.0 && t.y > 72.0 {
            assert!(
                t.x + t.w <= 980.0 - 12.0,
                "{:?} runs into the when block",
                t.text
            );
        }
    }
    // Rows grow: the long one is taller, so the default eight items no longer all show; the
    // review banner still does.
    assert!(all.contains("due for a review"), "{all}");
}

/// MONEY's note names MONEY, and the time zone is the home place's.
#[test]
fn moneys_note_names_its_own_screen_and_the_home_places_zone() {
    let w = live();
    let noon = t("2026-10-22T09:30:30Z");
    let (_, b) = render(&Layout::default(), &w, Screen::Money, noon);
    let all = joined(&b);
    assert!(content(&b).iter().any(|t| t.text == "MONEY"), "{all}");
    assert!(!content(&b).iter().any(|t| t.text == "MARKETS"), "{all}");
    assert!(all.contains("Cairo"), "{all}");
    let london = Layout {
        home: Some(Place {
            name: "London".into(),
            country: "United Kingdom".into(),
            admin: None,
            lat: 51.5074,
            lon: -0.1278,
            zone: "Europe/London".into(),
            country_code: None,
        }),
        ..Layout::default()
    };
    let (_, b) = render(&london, &w, Screen::Money, noon);
    let all = joined(&b).replace(" | ", " ");
    assert!(all.contains("in London time"), "{all}");
    assert!(!all.contains("Cairo"), "{all}");
    // MARKETS keeps its own name.
    let (_, b) = render(&Layout::default(), &w, Screen::Markets, noon);
    assert!(content(&b).iter().any(|t| t.text == "MARKETS"));
}

/// HOMELAB says how many checks did not fit instead of dropping them silently.
#[test]
fn homelab_says_how_many_checks_it_could_not_show() {
    let mut w = live();
    let hl = w.homelab.as_mut().unwrap();
    let base = hl.payload.checks[0].clone();
    hl.payload.checks = (0..70)
        .map(|i| {
            let mut c = base.clone();
            c.key = format!("tools_service{i}");
            c.label = format!("Service {i}");
            c.status = "up".into();
            c
        })
        .collect();
    let (_, b) = render(
        &Layout::default(),
        &w,
        Screen::Homelab,
        t("2026-10-22T09:30:30Z"),
    );
    let chips = b.iter().filter(|t| t.text.starts_with("Service ")).count();
    let more = b
        .iter()
        .find(|t| t.text.starts_with('+') && t.text.ends_with(" more") && t.y > 400.0)
        .unwrap_or_else(|| panic!("no +N more chip: {}", joined(&b)));
    assert_eq!(more.text, format!("+{} more", 70 - chips), "{}", joined(&b));
    for t in content(&b) {
        assert!(t.y <= 738.0, "{:?} under the tab bar", t.text);
        assert!(t.x + t.w <= 1260.0, "{:?} off the right edge", t.text);
    }
    // When everything fits there is no such chip.
    let (_, b) = render(
        &Layout::default(),
        &live(),
        Screen::Homelab,
        t("2026-10-22T09:30:30Z"),
    );
    assert!(
        !b.iter()
            .any(|t| t.text.starts_with('+') && t.text.ends_with(" more")),
        "{}",
        joined(&b)
    );
}

/// A price's change on MARKETS and MONEY reads at every hour: a fall was dark red on dark paper
/// at night (1.29:1). Read from the pixels of every tile's change line.
#[test]
fn a_prices_change_reads_at_every_hour() {
    let (l, w) = (Layout::default(), live());
    for hour in 0..24 {
        let now = t("2026-10-22T00:00:00Z") + hour as f64 * 3600.0 + 30.0;
        let el = vesper_core::astro::solar_elevation((now / 60.0).floor() * 60.0, 30.05, 31.23);
        for screen in [Screen::Markets, Screen::Money] {
            let (_, b) = render(&l, &w, screen, now);
            for t in b
                .iter()
                .filter(|t| t.text.ends_with('%') || t.text.ends_with(" pts"))
            {
                let c = t.bg.contrast(t.fg);
                assert!(
                    c >= floor_at(el),
                    "{screen:?} {:?} at {hour}:00 UTC: {c:.2}:1",
                    t.text
                );
            }
        }
    }
}

/// Every word on MARKETS and MONEY keeps clear of the others, with every market closed and with
/// every market open, and every closed tile says so. RUSSELL 2000 was printed over its own
/// CLOSED (seen after US hours, 2026-12-16).
#[test]
fn a_closed_markets_tile_prints_no_word_over_another() {
    let mut l = Layout::default();
    let now = t("2026-10-28T21:30:30Z");
    for clock in [ClockFormat::H24, ClockFormat::H12] {
        l.formats.clock = clock;
        for closed in [true, false] {
            let mut w = live();
            for q in &mut w.markets.as_mut().unwrap().payload.quotes {
                q.is_closed = closed;
            }
            for (screen, tiles) in [
                (Screen::Markets, l.markets.len()),
                (Screen::Money, l.money.len()),
            ] {
                let (_, b) = render(&l, &w, screen, now);
                let at = |t: &TextBox| (t.x, t.x + t.w, t.y - 0.73 * t.size, t.y);
                let words: Vec<&TextBox> = content(&b)
                    .into_iter()
                    .filter(|t| t.region.is_some())
                    .collect();
                let signs = words
                    .iter()
                    .filter(|t| t.text.starts_with("CLOSED"))
                    .count();
                assert_eq!(signs, if closed { tiles } else { 0 }, "{}", joined(&b));
                for (i, a) in words.iter().enumerate() {
                    for z in &words[i + 1..] {
                        let ((al, ar, at0, ab), (zl, zr, zt, zb)) = (at(a), at(z));
                        assert!(
                            ar + 8.0 <= zl || zr + 8.0 <= al || ab <= zt || zb <= at0,
                            "{screen:?}: {:?} ({al:.0}..{ar:.0}) runs into {:?} ({zl:.0}..{zr:.0})",
                            a.text,
                            z.text
                        );
                    }
                }
            }
        }
    }
}

/// No middle dot on the wall (the owner's rule): NOW's place line, HOMELAB's headline, its
/// "needs a look" header and its machine lines use commas or separate elements instead. Every
/// screen by day and by night, with a check down so the header shows.
#[test]
fn no_middle_dot_anywhere_on_the_wall() {
    let mut w = live();
    let hl = w.homelab.as_mut().unwrap();
    hl.payload.checks[0].status = "DOWN".into();
    for iso in ["2026-10-22T09:30:30Z", "2026-10-22T20:30:30Z"] {
        for s in Screen::ALL {
            let (_, b) = render(&Layout::default(), &w, s, t(iso));
            assert!(!b.is_empty(), "{s:?} drew no text");
            for tb in &b {
                assert!(!tb.text.contains('\u{b7}'), "{s:?} at {iso}: {:?}", tb.text);
            }
        }
    }
    let (_, b) = render(
        &Layout::default(),
        &w,
        Screen::Homelab,
        t("2026-10-22T09:30:30Z"),
    );
    let text = joined(&b);
    assert!(text.contains("NEEDS A LOOK"), "{text}");
    assert!(text.contains("services up, "), "{text}");
    let (_, b) = render(
        &Layout::default(),
        &w,
        Screen::Now,
        t("2026-10-22T09:30:30Z"),
    );
    assert!(joined(&b).contains("Cairo, UTC+3"), "{}", joined(&b));
}

/// The host widget is the machine the hub runs on, not a wall: without a cluster, HOMELAB names
/// it "Hub", and a hub over 80 °C needs a look.
#[test]
fn homelab_names_the_hubs_own_machine_the_hub() {
    let mut w = live();
    w.cluster = None;
    w.host.as_mut().unwrap().payload.cpu_temp_c = Some(84.0);
    let (_, b) = render(
        &Layout::default(),
        &w,
        Screen::Homelab,
        t("2026-10-22T09:30:30Z"),
    );
    let all = joined(&b);
    assert!(all.contains("Hub"), "{all}");
    assert!(all.contains("Hub is too hot"), "{all}");
    assert!(!all.contains("Wall Pi"), "{all}");
}
