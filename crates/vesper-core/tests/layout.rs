//! A wall draws from a `Layout`: its rotation order, on/off and dwell per screen, the colour each
//! screen wears and the formats it prints in. `Layout::default()` is today's wall.
use std::path::PathBuf;
use vesper_core::palette::{Palette, Theme};
use vesper_core::scene::{
    poster_fits, rotation, schedule, Model, Renderer, Screen, DEFAULT_DWELL, SLIDE_SECS,
};
use vesper_types::{ClockFormat, DateFormat, Layout, Poster, Slot, TempUnit, WidgetSet};

const IDS: [&str; 9] = [
    "clock",
    "host",
    "weather",
    "prayer",
    "events",
    "markets",
    "homelab",
    "cluster",
    "homelab-gatus",
];

fn load(id: &str, set: &mut WidgetSet) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
    set.merge_json(&serde_json::from_str::<serde_json::Value>(&text).unwrap());
}

fn live() -> WidgetSet {
    let mut set = WidgetSet::default();
    for id in IDS {
        load(id, &mut set);
    }
    set
}

fn bad(mut w: WidgetSet) -> WidgetSet {
    let mut hl = w.homelab.clone().unwrap();
    hl.payload.checks[0].status = "DOWN".into();
    w.homelab = Some(hl);
    w
}

fn names(list: &[Screen]) -> Vec<&'static str> {
    list.iter().map(|s| s.name()).collect()
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// What `rotation(&w)` returned before layouts existed, for every fixture on its own, for all
/// of them, for none, and with the homelab down. One change since: the hub's own machine alone
/// (`host`) no longer brings HOMELAB in (decision W36).
#[test]
fn the_default_layout_rotates_exactly_as_before() {
    let d = Layout::default();
    let three = vec!["NOW", "WORLD", "SKY"];
    let hl = vec!["NOW", "HOMELAB", "WORLD", "SKY"];
    let expect: [(&str, Vec<&str>); 9] = [
        ("clock", three.clone()),
        ("host", three.clone()),
        ("weather", vec!["NOW", "WORLD", "SKY", "WEATHER"]),
        ("prayer", three.clone()),
        ("events", vec!["NOW", "WORLD", "SKY", "AHEAD"]),
        ("markets", vec!["NOW", "WORLD", "SKY", "MARKETS", "MONEY"]),
        ("homelab", three.clone()),
        ("cluster", hl.clone()),
        ("homelab-gatus", hl.clone()),
    ];
    for (id, want) in expect {
        let mut w = WidgetSet::default();
        load(id, &mut w);
        assert_eq!(names(&rotation(&w, &d)), want, "{id}");
    }
    assert_eq!(names(&rotation(&WidgetSet::default(), &d)), three);
    assert_eq!(
        names(&rotation(&live(), &d)),
        ["NOW", "HOMELAB", "WORLD", "SKY", "WEATHER", "MARKETS", "MONEY", "AHEAD"]
    );
    assert_eq!(
        names(&rotation(&bad(live()), &d)),
        [
            "NOW", "HOMELAB", "WORLD", "HOMELAB", "SKY", "HOMELAB", "WEATHER", "HOMELAB",
            "MARKETS", "HOMELAB", "MONEY", "HOMELAB", "AHEAD", "HOMELAB"
        ]
    );
    let mut gatus = WidgetSet::default();
    load("homelab-gatus", &mut gatus);
    assert_eq!(
        names(&rotation(&bad(gatus), &d)),
        ["NOW", "HOMELAB", "WORLD", "HOMELAB", "SKY", "HOMELAB"]
    );
}

fn custom(order: &[(&str, bool, u32)]) -> Layout {
    Layout {
        rotation: order
            .iter()
            .map(|(s, on, d)| Slot {
                screen: (*s).into(),
                enabled: *on,
                dwell: *d,
                colour: None,
            })
            .collect(),
        ..Layout::default()
    }
}

#[test]
fn the_rotation_follows_the_layouts_order_and_switches() {
    let l = custom(&[
        ("money", true, 14),
        ("markets", true, 14),
        ("sky", false, 14),
        ("ahead", true, 14),
        ("now", true, 14),
        ("weather", true, 14),
    ]);
    assert_eq!(
        names(&rotation(&live(), &l)),
        ["MONEY", "MARKETS", "AHEAD", "NOW", "WEATHER"]
    );
    // Screens with nothing to show are still skipped.
    assert_eq!(names(&rotation(&WidgetSet::default(), &l)), ["NOW"]);
}

#[test]
fn a_bad_homelab_still_comes_round_after_every_screen() {
    let l = custom(&[("homelab", true, 20), ("sky", true, 14), ("now", true, 14)]);
    let r = rotation(&bad(live()), &l);
    assert_eq!(names(&r), ["HOMELAB", "SKY", "HOMELAB", "NOW"]);
    // Never the same screen twice in a row, across the wrap too.
    let n = r.len();
    assert!((0..n).all(|i| r[i] != r[(i + 1) % n]), "{r:?}");
    // Switched off, it is not forced back in.
    let off = custom(&[("homelab", false, 14), ("sky", true, 14), ("now", true, 14)]);
    assert_eq!(names(&rotation(&bad(live()), &off)), ["SKY", "NOW"]);
}

#[test]
fn a_rotation_with_nothing_to_show_keeps_its_first_screen() {
    let l = custom(&[("weather", true, 14), ("markets", true, 14)]);
    assert_eq!(names(&rotation(&WidgetSet::default(), &l)), ["WEATHER"]);
}

fn model<'a>(now: f64, l: &'a Layout, w: &'a WidgetSet) -> Model<'a> {
    let mut m = Model::new(now, l, w);
    m.rev = 1;
    m
}

#[test]
fn each_screen_stays_for_its_own_dwell() {
    let l = custom(&[("now", true, 10), ("world", true, 20), ("sky", true, 30)]);
    let w = WidgetSet::default();
    let cycle = 60.0;
    let k = (t("2026-10-22T09:30:00Z") / cycle).floor();
    let base = k * cycle;
    let at = |dt: f64| schedule(&model(base + dt, &l, &w));
    let s = at(5.0);
    assert_eq!(
        (s.screen, s.prev, s.phase, s.dwell),
        (Screen::Now, Screen::Sky, 5.0, 10.0)
    );
    let s = at(15.0);
    assert_eq!(
        (s.screen, s.prev, s.phase, s.dwell),
        (Screen::World, Screen::Now, 5.0, 20.0)
    );
    let s = at(35.0);
    assert_eq!(
        (s.screen, s.prev, s.phase, s.dwell),
        (Screen::Sky, Screen::World, 5.0, 30.0)
    );
    assert_eq!(at(59.5).screen, Screen::Sky);
    let s = at(60.2);
    assert_eq!((s.screen, s.prev), (Screen::Now, Screen::Sky));
    assert!(s.slide.is_some_and(|p| p > 0.0 && p < 1.0));
    // The index counts turns: one more for every screen shown.
    assert_eq!(at(35.0).index, at(15.0).index + 1);
    assert_eq!(at(65.0).index, at(35.0).index + 1);
    assert!(at(30.0 + SLIDE_SECS + 0.1).slide.is_none());
}

#[test]
fn the_default_schedule_is_the_old_fixed_dwell() {
    let (l, w) = (Layout::default(), live());
    let n = rotation(&w, &l).len() as i64;
    for i in 0..400 {
        let now = t("2026-10-22T09:30:00Z") + i as f64 * 1.37;
        let s = schedule(&model(now, &l, &w));
        let slot = (now / DEFAULT_DWELL).floor() as i64;
        assert_eq!(s.index, slot);
        assert_eq!(s.phase, now - slot as f64 * DEFAULT_DWELL);
        assert_eq!(s.screen, rotation(&w, &l)[slot.rem_euclid(n) as usize]);
        assert_eq!(s.dwell, DEFAULT_DWELL);
    }
}

#[test]
fn a_slot_colour_repaints_the_screens_field() {
    let w = live();
    let noon = t("2026-10-22T09:30:30Z");
    let field = |l: &Layout| {
        let mut m = model(noon, l, &w);
        m.pin = Some(Screen::Sky);
        let mut r = Renderer::new(1280, 800);
        r.render(&m);
        // Design (25, 95): the sky screen's field, above the sun's arc.
        let i = (95 * 1280 + 25) * 4;
        let px = &r.rgba()[i..i + 3];
        (px[0], px[1], px[2])
    };
    let pal = Palette::at(Theme::Auto.elevation(vesper_core::astro::solar_elevation(
        (noon / 60.0).floor() * 60.0,
        30.05,
        31.23,
    )));
    let mut l = Layout::default();
    assert_eq!(field(&l), (pal.yellow.0, pal.yellow.1, pal.yellow.2));
    l.rotation[3].colour = Some(Poster::Pink);
    assert_eq!(field(&l), (pal.pink.0, pal.pink.1, pal.pink.2));
}

/// The decision behind `Poster::fits`, recomputed from the palette: what each screen draws
/// straight onto its field must clear its floor on that poster at every hour.
#[test]
fn the_poster_table_is_what_the_palette_says() {
    let mut wrong = Vec::new();
    for s in Screen::ALL {
        for p in Poster::ALL {
            if poster_fits(s, p) != p.fits(&s.id()) {
                wrong.push(format!(
                    "{} on {}: palette says {}",
                    p.id(),
                    s.id(),
                    poster_fits(s, p)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // The homelab wears its status, and the sky's ink arc cannot sit on blue or red.
    assert!(Poster::ALL
        .iter()
        .all(|p| !poster_fits(Screen::Homelab, *p)));
    assert!(!poster_fits(Screen::Sky, Poster::Blue));
    assert!(!poster_fits(Screen::Sky, Poster::Red));
}

#[test]
fn validate_takes_every_poster_that_fits_and_no_other() {
    for (i, s) in Screen::ALL.into_iter().enumerate() {
        for p in Poster::ALL {
            let mut l = Layout::default();
            l.rotation[i].colour = Some(p);
            match l.validate() {
                Ok(()) => assert!(poster_fits(s, p), "{} on {} accepted", p.id(), s.id()),
                Err(e) => {
                    assert!(!poster_fits(s, p), "{} on {} rejected: {e}", p.id(), s.id());
                    assert_eq!(e.key, format!("rotation[{i}].colour"));
                }
            }
        }
    }
}

/// Every screen, every poster it accepts, day and night: renders, no text under 22.
#[test]
fn every_accepted_poster_renders_on_every_screen() {
    let w = live();
    let mut r = Renderer::new(640, 400);
    for (i, s) in Screen::ALL.into_iter().enumerate() {
        for p in Poster::ALL.into_iter().filter(|p| poster_fits(s, *p)) {
            for iso in ["2026-10-22T09:30:30Z", "2026-10-22T21:30:30Z"] {
                let mut l = Layout::default();
                l.rotation[i].colour = Some(p);
                let mut m = model(t(iso), &l, &w);
                m.pin = Some(s);
                r.reset_min_text();
                r.render(&m);
                assert!(r.min_text_size() >= 22.0, "{} on {}", p.id(), s.id());
            }
        }
    }
}

fn texts(l: &Layout, w: &WidgetSet, screen: Screen, iso: &str) -> Vec<String> {
    let mut m = model(t(iso), l, w);
    m.pin = Some(screen);
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.render(&m);
    r.drawn_text().to_vec()
}

fn with_weather_forecast(mut w: WidgetSet) -> WidgetSet {
    let wx = w.weather.as_mut().unwrap();
    wx.payload.hourly = Some(
        (0..24)
            .map(|i| vesper_types::HourlyPoint {
                time: format!("2026-10-22T{:02}:00", (14 + i) % 24),
                temperature_c: 20.0 + i as f64 * 0.25,
                weather_code: None,
            })
            .collect(),
    );
    wx.payload.high_c = Some(28.0);
    wx.payload.low_c = Some(17.0);
    w
}

#[test]
fn the_default_formats_print_todays_strings() {
    let w = with_weather_forecast(live());
    let d = Layout::default();
    // 2026-10-22 14:05:09 in Cairo.
    let at = "2026-10-22T11:05:09Z";
    let now = texts(&d, &w, Screen::Now, at);
    for s in ["Thursday", "22 October 2026", "14:05", "°C", "H 28°  L 17°"] {
        assert!(now.iter().any(|x| x == s), "NOW lacks {s:?}: {now:?}");
    }
    assert!(
        now.iter().any(|x| x == "14:05:09"),
        "top bar clock: {now:?}"
    );
    let wx = texts(&d, &w, Screen::Weather, at);
    for s in ["°C", "28° / 17°", "20°", "17:00"] {
        assert!(wx.iter().any(|x| x == s), "WEATHER lacks {s:?}: {wx:?}");
    }
}

#[test]
fn the_layouts_formats_reach_the_screens() {
    let w = with_weather_forecast(live());
    let mut l = Layout::default();
    l.formats.clock = ClockFormat::H12;
    l.formats.temperature = TempUnit::F;
    l.formats.date = DateFormat::MonthDayYear;
    let at = "2026-10-22T11:05:09Z";
    let now = texts(&l, &w, Screen::Now, at);
    for s in [
        "Thursday",
        "October 22, 2026",
        "2:05",
        "PM",
        "°F",
        "H 82°  L 63°",
        "2:05:09 PM",
    ] {
        assert!(now.iter().any(|x| x == s), "NOW lacks {s:?}: {now:?}");
    }
    assert!(!now.iter().any(|x| x.contains("°C")), "{now:?}");
    let wx = texts(&l, &w, Screen::Weather, at);
    for s in ["°F", "82° / 63°", "68°", "5 PM"] {
        assert!(wx.iter().any(|x| x == s), "WEATHER lacks {s:?}: {wx:?}");
    }
    let sky = texts(&l, &w, Screen::Sky, at);
    assert!(sky.iter().any(|x| x == "12 PM"), "SKY axis: {sky:?}");
    assert!(
        sky.iter().any(|x| x.ends_with(" AM")),
        "SKY prayers: {sky:?}"
    );
    let world = texts(&l, &w, Screen::World, at);
    assert!(
        world.iter().any(|x| x.ends_with(" PM")),
        "WORLD clocks: {world:?}"
    );
}

#[test]
fn a_twelve_hour_wall_keeps_partial_updates_equal_to_full_redraws() {
    let w = live();
    let mut l = Layout::default();
    l.formats.clock = ClockFormat::H12;
    let start = t("2026-10-22T07:59:20Z"); // 10:59:20 in Cairo: "10:59" is the widest hour.
    for (screen, base) in [(Screen::Now, start), (Screen::Now, start - 3.0 * 3600.0)] {
        let mut inc = Renderer::new(1280, 800);
        for s in 0..4 {
            let mut m = model(base + s as f64, &l, &w);
            m.pin = Some(screen);
            inc.render(&m);
            let mut fresh = Renderer::new(1280, 800);
            fresh.render(&m);
            assert!(inc.rgba() == fresh.rgba(), "{screen:?} differs at +{s}s");
        }
    }
}

/// Low-vision rule, with the widest formats: nothing under 22 on any screen, day or night.
#[test]
fn no_format_draws_text_under_22() {
    let w = with_weather_forecast(live());
    let mut l = Layout::default();
    l.formats.clock = ClockFormat::H12;
    l.formats.temperature = TempUnit::F;
    l.formats.date = DateFormat::MonthDayYear;
    let mut r = Renderer::new(1280, 800);
    for s in Screen::ALL {
        for iso in [
            "2026-10-22T07:59:30Z",
            "2026-10-22T14:30:30Z",
            "2026-10-22T21:59:30Z",
        ] {
            let mut m = model(t(iso), &l, &w);
            m.pin = Some(s);
            r.reset_min_text();
            r.render(&m);
            assert!(r.min_text_size() >= 22.0, "{s:?} at {iso}");
        }
    }
}

fn with_quote(mut w: WidgetSet, symbol: &str, label: &str, currency: &str) -> WidgetSet {
    let m = w.markets.as_mut().unwrap();
    let mut q = m.payload.quotes[0].clone();
    q.symbol = symbol.into();
    q.label = label.into();
    q.currency = Some(currency.into());
    q.last = 231.5;
    m.payload.quotes.push(q);
    w
}

#[test]
fn markets_and_money_draw_the_layouts_tickers_in_its_order() {
    let w = with_quote(live(), "AAPL", "", "USD");
    let l = Layout {
        markets: vec!["^VIX".into(), "AAPL".into(), "NOPE".into()],
        money: vec!["GC=F".into(), "^GSPC".into()],
        ..Layout::default()
    };
    let at = "2026-10-28T15:30:00Z";
    let m = texts(&l, &w, Screen::Markets, at);
    let pos = |s: &str| {
        m.iter()
            .position(|x| x == s)
            .unwrap_or_else(|| panic!("{s} in {m:?}"))
    };
    assert!(
        pos("VIX") < pos("AAPL") && pos("AAPL") < pos("NOPE"),
        "{m:?}"
    );
    assert!(
        !m.iter().any(|x| x == "S&P 500"),
        "only its own tickers: {m:?}"
    );
    assert!(m.iter().any(|x| x == "231.50"), "AAPL's price");
    assert!(
        m.iter().any(|x| x == "price in USD"),
        "a ticker the wall has no words for: {m:?}"
    );
    assert!(m.iter().any(|x| x == "no reading"), "NOPE has no quote");
    let money = texts(&l, &w, Screen::Money, at);
    let p = |s: &str| money.iter().position(|x| x == s).unwrap();
    assert!(p("GOLD") < p("S&P 500"), "{money:?}");
    assert!(!money.iter().any(|x| x == "EGX30"));
}

#[test]
fn a_board_with_no_tickers_leaves_the_rotation() {
    let l = Layout {
        money: vec![],
        ..Layout::default()
    };
    let r = rotation(&live(), &l);
    assert!(
        !r.contains(&Screen::Money) && r.contains(&Screen::Markets),
        "{:?}",
        names(&r)
    );
}

/// A hub with nothing connected: its own machine's readings, no Prometheus and no Gatus.
fn hub_alone(temp: Option<f64>) -> WidgetSet {
    let mut w = WidgetSet::default();
    load("clock", &mut w);
    load("host", &mut w);
    w.host.as_mut().unwrap().payload.cpu_temp_c = temp;
    w
}

#[test]
fn homelab_stays_out_of_the_rotation_until_something_is_connected() {
    let l = Layout::default();
    let shows = |w: &WidgetSet| rotation(w, &l).contains(&Screen::Homelab);
    let mut w = hub_alone(Some(50.0));
    assert!(!shows(&w), "a new hub, nothing connected");
    assert!(!shows(&hub_alone(None)), "a machine with no sensor");
    // Either source brings it in, with no change to the layout.
    load("cluster", &mut w);
    assert!(shows(&w), "Prometheus connected");
    let mut w = hub_alone(None);
    load("homelab-gatus", &mut w);
    assert!(shows(&w), "Gatus connected");
}

#[test]
fn a_hub_too_hot_brings_homelab_in_with_nothing_connected() {
    let r = rotation(&hub_alone(Some(85.0)), &Layout::default());
    assert!(r.contains(&Screen::Homelab), "{:?}", names(&r));
}

#[test]
fn homelab_with_nothing_connected_still_shows_what_it_was_asked_to() {
    // The only screen switched on: it stays, with the hub's own machine.
    let only = custom(&[("homelab", true, 14), ("now", false, 14)]);
    assert_eq!(names(&rotation(&hub_alone(None), &only)), ["HOMELAB"]);
    let drawn = texts(
        &only,
        &hub_alone(None),
        Screen::Homelab,
        "2026-10-22T11:05:09Z",
    );
    assert!(drawn.iter().any(|x| x == "Hub"), "{drawn:?}");
}

#[test]
fn a_full_board_of_eight_has_no_note_tile() {
    let mut w = live();
    for s in ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8"] {
        w = with_quote(w, s, s, "USD");
    }
    let l = Layout {
        markets: ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8"]
            .map(String::from)
            .to_vec(),
        ..Layout::default()
    };
    let m = texts(&l, &w, Screen::Markets, "2026-10-28T15:30:00Z");
    assert!(m.iter().any(|x| x == "A8"));
    assert!(!m.iter().any(|x| x.contains("Yahoo Finance")), "{m:?}");
}

#[test]
fn weather_names_its_source_as_markets_does() {
    // MARKETS says "Source: Yahoo Finance."; WEATHER says where its reading came from, from the
    // reading itself (WidgetData's source), never a name the wall made up.
    let w = with_weather_forecast(live());
    let at = "2026-10-22T11:05:09Z";
    let wx = texts(&Layout::default(), &w, Screen::Weather, at);
    assert!(wx.iter().any(|x| x == "Source: Open-Meteo"), "{wx:?}");
    let markets = texts(&Layout::default(), &w, Screen::Markets, at);
    assert!(
        markets.iter().any(|x| x.contains("Yahoo Finance")),
        "{markets:?}"
    );
    // No reading, no source line: the screen says it has no weather instead.
    let mut none = w.clone();
    none.weather = None;
    let wx = texts(&Layout::default(), &none, Screen::Weather, at);
    assert!(!wx.iter().any(|x| x.starts_with("Source:")), "{wx:?}");
}

// ---- A new layout starts neutral (a newly seeded hub's Living room and built-in template) ----

fn lisbon() -> vesper_types::Place {
    vesper_types::Place {
        name: "Lisbon".into(),
        country: "Portugal".into(),
        admin: None,
        lat: 38.72,
        lon: -9.14,
        zone: "Europe/Lisbon".into(),
        country_code: Some("PT".into()),
    }
}

/// Nobody's own defaults: the owner's place, no strip of other cities, the sun's rhythm, AHEAD
/// without the curated US economic releases, MARKETS and MONEY off until the owner turns them
/// on (their quotes come from an unofficial Yahoo Finance endpoint), and a MONEY board with no
/// one country's index or currency. `Layout::default()`, what a stored layout's missing fields
/// mean, is not touched.
#[test]
fn a_fresh_layout_is_neutral_and_valid() {
    use vesper_core::widgets::{fresh_layout, needs, validate};
    use vesper_types::{DataKey, Rhythm};
    let l = fresh_layout(Some(lisbon()), "Europe/Lisbon");
    validate(&l).unwrap();
    assert_eq!(l.home, Some(lisbon()));
    assert_eq!(l.zones.home, "Europe/Lisbon");
    assert!(l.zones.strip.is_empty());
    assert_eq!(l.calendar.rhythm, Rhythm::Sun);
    for off in ["markets", "money"] {
        assert!(!l.slot(off).unwrap().enabled, "{off} starts off");
    }
    let on: Vec<&str> = l
        .rotation
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.screen.as_str())
        .collect();
    assert_eq!(on, ["now", "homelab", "world", "sky", "weather", "ahead"]);
    for sym in ["^CASE30", "EGP=X"] {
        assert!(!l.money.iter().any(|m| m == sym), "{sym} on MONEY");
    }
    assert!(!l.money.is_empty());
    let n = needs(&l);
    assert!(!n.contains(&DataKey::Events), "no US releases: {n:?}");
    assert!(
        !n.iter().any(|k| matches!(k, DataKey::Quote { .. })),
        "no quotes read while the boards are off: {n:?}"
    );
    // Without a place: the zone, and the layout says it has none.
    let bare = fresh_layout(None, "Europe/Lisbon");
    validate(&bare).unwrap();
    assert_eq!(
        (bare.home.clone(), bare.zones.home.as_str()),
        (None, "Europe/Lisbon")
    );
    // Today's default is what it was.
    assert_eq!(Layout::default().calendar.rhythm, Rhythm::Prayer);
    assert!(Layout::default().rotation.iter().all(|s| s.enabled));
}
