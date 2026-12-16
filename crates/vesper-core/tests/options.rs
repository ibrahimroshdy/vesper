//! Widget options (spec 2026-11-12, A3): every option a widget declares changes what it draws,
//! its defaults draw what the wall always drew, values are checked against their types, and
//! every widget says which fetches it needs.
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use vesper_core::photo::Photo;
use vesper_core::scene::{Model, Renderer, Screen};
use vesper_core::widgets::{self, needs, placements, validate, Opts};
use vesper_types::{
    DataKey, HourlyPoint, Layout, Place, RainUnit, Spot, Units, WidgetSet, WidgetSpec, WindUnit,
};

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
                time: format!("2026-10-22T{:02}:00", (12 + i) % 24),
                temperature_c: 20.0 + (i as f64 * 0.7).sin() * 5.0,
                weather_code: None,
            })
            .collect(),
    );
    wx.payload.high_c = Some(28.4);
    wx.payload.low_c = Some(16.6);
    // The hub's photo sources: three photos to show.
    set.merge_json(&json!({
        "id": "photos", "ok": true, "updatedAt": "2026-10-22T09:00:00.000Z", "source": "Folder",
        "stale": false, "payload": {"count": 3, "sources": [], "cacheUsed": 0, "cacheCap": 0}
    }));
    set
}

/// The live fixtures with the hub's calendar feeds (written by hand for 22 October 2026).
fn with_calendar() -> WidgetSet {
    let mut set = live();
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/calendar/widget.json");
    set.merge_json(&serde_json::from_str::<Value>(&std::fs::read_to_string(p).unwrap()).unwrap());
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// 12:30 in Cairo, a Thursday, with prayers past and to come.
const NOON: &str = "2026-10-22T09:30:30Z";

fn london() -> Place {
    Place {
        name: "London".into(),
        country: "United Kingdom".into(),
        admin: None,
        lat: 51.5074,
        lon: -0.1278,
        zone: "Europe/London".into(),
        country_code: None,
    }
}

fn tokyo() -> Value {
    json!({"name": "Tokyo", "country": "Japan", "lat": 35.6762, "lon": 139.6503, "zone": "Asia/Tokyo"})
}

fn with(l: &Layout, screen: &str, region: &str, kind: &str, opts: Value) -> Layout {
    let mut l = l.clone();
    l.screens.entry(screen.into()).or_default().regions.insert(
        region.into(),
        WidgetSpec {
            kind: kind.into(),
            options: opts.as_object().cloned().unwrap(),
        },
    );
    l
}

fn frame(l: &Layout, w: &WidgetSet, screen: Screen, iso: &str) -> (Vec<u8>, Vec<String>) {
    // A photo for any visit, taken on a known day (a gradient, so every pixel is known).
    let photos = vec![Photo {
        taken: Some("2024-05-12".into()),
        rgb: (0..64u32 * 36)
            .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 7) as u8, 128])
            .collect::<Vec<u8>>()
            .into(),
        ..Photo::solid(vesper_core::photo::ANY, 64, 36, [0, 0, 0])
    }];
    let mut m = Model::new(t(iso), l, w);
    m.photos = &photos;
    m.rev = 1;
    m.pin = Some(screen);
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.reset_min_text();
    r.render(&m);
    assert!(r.min_text_size() >= 22.0, "{screen:?}: text under 22");
    (r.rgba().to_vec(), r.drawn_text().to_vec())
}

/// One option set to a value that is not its default, on a built-in screen's region (or a custom
/// screen's), at an instant where it shows.
struct Case {
    screen: &'static str,
    region: &'static str,
    kind: &'static str,
    /// Compared with the widget under these options (the defaults unless said).
    before: Value,
    opts: Value,
    iso: &'static str,
    /// Drawn with the calendar feeds (`with_calendar`).
    calendar: bool,
}

fn case(screen: &'static str, region: &'static str, kind: &'static str, opts: Value) -> Case {
    Case {
        screen,
        region,
        kind,
        before: json!({}),
        opts,
        iso: NOON,
        calendar: false,
    }
}

impl Case {
    fn at(mut self, iso: &'static str) -> Self {
        self.iso = iso;
        self
    }
    fn against(mut self, before: Value) -> Self {
        self.before = before;
        self
    }
    fn with_calendar(mut self) -> Self {
        self.calendar = true;
        self
    }
}

/// 14:05 in Cairo: a 12-hour clock reads differently from a 24-hour one.
const AFTERNOON: &str = "2026-10-22T11:05:09Z";

/// Options that change the data fetched, not the drawing (their pixels move once the data does).
const DATA_ONLY: [(&str, &str); 1] = [("next-prayer", "method")];

fn cases() -> Vec<Case> {
    vec![
        case("now", "clock", "clock", json!({"seconds": false})),
        case("now", "clock", "clock", json!({"format": "12h"})).at(AFTERNOON),
        case(
            "now",
            "clock",
            "clock",
            json!({"format": "12h", "meridiem": false}),
        )
        .against(json!({"format": "12h"}))
        .at(AFTERNOON),
        case("now", "date", "date", json!({"weekday": false})),
        case("now", "date", "date", json!({"format": "iso"})),
        case("now", "date", "date", json!({"hijri": false})),
        case("now", "sun", "sun-bar", json!({"sunrise": false})),
        case("now", "sun", "sun-bar", json!({"daylight": false})),
        case("now", "sun", "sun-bar", json!({"sunset": false})),
        case("sky", "sun", "sun-bar", json!({"noon": false})),
        case("weather", "now", "weather-now", json!({"feels": false})),
        case("weather", "now", "weather-now", json!({"condition": false})),
        case(
            "weather",
            "tiles",
            "weather-tiles",
            json!({"show": ["wind", "rain"]}),
        ),
        case("weather", "tiles", "weather-tiles", json!({"wind": "mph"})),
        case("weather", "tiles", "weather-tiles", json!({"rain": "in"})),
        case("weather", "hourly", "weather-24h", json!({"hours": 12})),
        case("weather", "hourly", "weather-24h", json!({"labelEvery": 2})),
        case("now", "card2", "next-prayer", json!({"countdown": false})),
        case(
            "sky",
            "list",
            "prayer-list",
            json!({"prayers": ["fajr", "maghrib"]}),
        ),
        case("sky", "list", "prayer-list", json!({"dimPast": false})),
        case("sky", "arc", "sun-arc", json!({"prayerTicks": false})),
        case("sky", "arc", "sun-arc", json!({"hourTicks": false})),
        case("now", "card3", "moon", json!({"next": false})),
        case("world", "map", "world-map", json!({"night": false})),
        case("world", "map", "world-map", json!({"cities": [tokyo()]})),
        case("world", "map", "world-map", json!({"home": london()})),
        case(
            "world",
            "cities",
            "city-clocks",
            json!({"cities": [tokyo()]}),
        ),
        case("world", "cities", "city-clocks", json!({"relative": false})),
        case(
            "homelab",
            "headline",
            "homelab-status",
            json!({"parts": ["pods"]}),
        ),
        case("homelab", "machines", "machines", json!({"bars": ["cpu"]})),
        case(
            "homelab",
            "machines",
            "machines",
            json!({"machines": ["Proxmox host"]}),
        ),
        case("homelab", "needs", "needs-a-look", json!({"lines": 1})),
        case(
            "homelab",
            "checks",
            "service-checks",
            json!({"groups": ["platform"]}),
        ),
        case(
            "homelab",
            "checks",
            "service-checks",
            json!({"checks": ["tools"]}),
        ),
        case(
            "markets",
            "hero",
            "ticker-board",
            json!({"symbols": ["^VIX", "^GSPC"]}),
        ),
        case("money", "hero", "ticker-board", json!({"closed": false})),
        case("ahead", "hero", "events", json!({"sources": ["calendar"]})),
        case("ahead", "hero", "events", json!({"rows": 3})),
        case("ahead", "hero", "events", json!({"near": 7})),
        case("ahead", "hero", "events", json!({"countdown": 1})),
        case("custom-1", "t1", "ticker", json!({"symbol": "^VIX"})),
        case("custom-1", "t1", "ticker", json!({"label": "Stocks"})),
        case("custom-1", "t1", "ticker", json!({"decimals": "2"})),
        case(
            "custom-2",
            "card1",
            "countdown",
            json!({"sources": ["calendar"]}),
        ),
        case("custom-2", "card1", "countdown", json!({"label": "Rates"})),
        case("custom-2", "card1", "countdown", json!({"match": "CPI"})),
        case("custom-2", "hero", "agenda", json!({"feeds": ["Work"]})).with_calendar(),
        case("custom-2", "hero", "agenda", json!({"days": 1})).with_calendar(),
        case("custom-3", "photo", "photo", json!({"caption": true})),
    ]
}

/// A layout with two custom screens to try the widgets no built-in screen holds.
fn base() -> Layout {
    let l: Layout = serde_json::from_value(json!({
        "custom": [
            {"id": "custom-1", "name": "Board", "template": "board-4x2"},
            {"id": "custom-2", "name": "Soon", "template": "hero-3"},
            {"id": "custom-3", "name": "Photos", "template": "photos"}
        ]
    }))
    .unwrap();
    let mut l = with(&l, "custom-2", "card1", "countdown", json!({}));
    l.rotation.push(
        serde_json::from_value(json!({"screen": "custom-1", "enabled": true, "dwell": 14}))
            .unwrap(),
    );
    l.rotation.push(
        serde_json::from_value(json!({"screen": "custom-2", "enabled": true, "dwell": 14}))
            .unwrap(),
    );
    l.rotation.push(
        serde_json::from_value(json!({"screen": "custom-3", "enabled": true, "dwell": 14}))
            .unwrap(),
    );
    l
}

#[test]
fn every_option_changes_what_its_widget_draws() {
    let (plain, cal) = (live(), with_calendar());
    let base = base();
    assert_eq!(validate(&base), Ok(()));
    let mut covered: HashSet<(String, String)> = HashSet::new();
    for c in cases() {
        let w = if c.calendar { &cal } else { &plain };
        let screen = Screen::from_id(c.screen).unwrap();
        let l = with(&base, c.screen, c.region, c.kind, c.opts.clone());
        assert_eq!(validate(&l), Ok(()), "{} {}", c.kind, c.opts);
        let (before, _) = frame(
            &with(&base, c.screen, c.region, c.kind, c.before.clone()),
            w,
            screen,
            c.iso,
        );
        let (after, texts) = frame(&l, w, screen, c.iso);
        assert!(
            before != after,
            "{} {} draws nothing different: {texts:?}",
            c.kind,
            c.opts
        );
        for k in c.opts.as_object().unwrap().keys() {
            covered.insert((c.kind.to_string(), k.clone()));
        }
    }
    let mut missing = Vec::new();
    // The top bar's options are the layout's, not a region's: tests/top_bar.rs turns each one.
    for wdg in widgets::widgets().iter().filter(|w| w.kind() != "top-bar") {
        for o in wdg.options() {
            let k = (wdg.kind().to_string(), o.key.clone());
            if !covered.contains(&k) && !DATA_ONLY.contains(&(wdg.kind(), o.key.as_str())) {
                missing.push(format!("{}.{}", k.0, k.1));
            }
        }
    }
    assert!(missing.is_empty(), "options no test turns: {missing:?}");
}

/// The defaults written out draw exactly what an empty choice draws (and so the golden frames).
#[test]
fn every_widgets_defaults_are_todays_drawing() {
    let w = live();
    for wdg in widgets::widgets() {
        let d = Opts::defaults(*wdg);
        for o in wdg.options() {
            assert!(
                o.check(d.get(&o.key)).is_ok(),
                "{}.{} default",
                wdg.kind(),
                o.key
            );
            assert!(
                !o.label.is_empty() && o.label.split(' ').count() <= 2,
                "{}.{}",
                wdg.kind(),
                o.key
            );
        }
    }
    let l = Layout::default();
    for s in Screen::ALL {
        let mut written = l.clone();
        for p in placements(&l, s) {
            written = with(
                &written,
                &s.id(),
                p.region.id,
                p.widget.kind(),
                Value::Object(p.opts.map().clone()),
            );
        }
        assert_eq!(validate(&written), Ok(()), "{s:?}");
        assert!(
            frame(&written, &w, s, NOON).0 == frame(&l, &w, s, NOON).0,
            "{s:?}"
        );
    }
}

#[test]
fn option_values_are_checked_with_their_dotted_key() {
    let l = with(
        &Layout::default(),
        "weather",
        "tiles",
        "weather-tiles",
        json!({"show": ["wind", "snow"]}),
    );
    assert_eq!(
        validate(&l).unwrap_err().key,
        "screens.weather.regions.tiles.options.show[1]"
    );
    let l = with(
        &Layout::default(),
        "now",
        "clock",
        "clock",
        json!({"seconds": "yes"}),
    );
    assert_eq!(
        validate(&l).unwrap_err().key,
        "screens.now.regions.clock.options.seconds"
    );
    let l = with(
        &Layout::default(),
        "now",
        "clock",
        "clock",
        json!({"colour": "red"}),
    );
    assert_eq!(
        validate(&l).unwrap_err().key,
        "screens.now.regions.clock.options.colour"
    );
    let l = with(
        &Layout::default(),
        "world",
        "cities",
        "city-clocks",
        json!({"cities": vec![tokyo(); 6]}),
    );
    assert_eq!(
        validate(&l).unwrap_err().key,
        "screens.world.regions.cities.options.cities[5]"
    );
    let l = with(
        &Layout::default(),
        "ahead",
        "hero",
        "events",
        json!({"rows": 9}),
    );
    assert_eq!(
        validate(&l).unwrap_err().key,
        "screens.ahead.regions.hero.options.rows"
    );
}

fn cairo_spot() -> Spot {
    let p = vesper_core::geo::place_for_zone("Africa/Cairo").unwrap();
    Spot::new(p.lat, p.lon)
}

#[test]
fn the_default_wall_needs_what_it_always_fetched() {
    let got = needs(&Layout::default());
    let mut want: BTreeSet<DataKey> = [
        DataKey::Weather {
            at: cairo_spot(),
            units: Units::default(),
        },
        DataKey::Prayer {
            at: cairo_spot(),
            method: 5,
            school: 0,
            latitude: 0,
        },
        DataKey::Checks,
        DataKey::Cluster,
        DataKey::Host,
        DataKey::Events,
        DataKey::Calendar,
        // Your calendar (2026-11-12): Egypt's public holidays and the Islamic days, for AHEAD
        // and NOW's "Today" line.
        DataKey::Holidays {
            country: "EG".into(),
        },
        DataKey::IslamicHolidays,
    ]
    .into_iter()
    .collect();
    for s in Layout::default()
        .markets
        .iter()
        .chain(&Layout::default().money)
    {
        want.insert(DataKey::Quote { symbol: s.clone() });
    }
    assert_eq!(got, want);
}

#[test]
fn needs_follow_the_options_the_layout_and_the_rotation() {
    // The layout's place moves every weather and prayer widget there (one set per wall).
    let mut l = Layout {
        home: Some(london()),
        units: Units {
            wind: WindUnit::Mph,
            rain: RainUnit::In,
        },
        ..Layout::default()
    };
    let n = needs(&l);
    assert!(n.contains(&DataKey::Weather {
        at: Spot::of(&london()),
        units: l.units
    }));
    // London is in the United Kingdom (its zone's country): the Muslim World League's method,
    // and above 48 degrees the high-latitude rule (angle based).
    assert!(n.contains(&DataKey::Prayer {
        at: Spot::of(&london()),
        method: 3,
        school: 0,
        latitude: 3
    }));
    assert!(!n
        .iter()
        .any(|k| matches!(k, DataKey::Weather { at, .. } if *at == cairo_spot())));
    // A board's own symbols replace the layout's; a screen switched off needs nothing.
    l = with(
        &l,
        "markets",
        "hero",
        "ticker-board",
        json!({"symbols": ["AAPL"]}),
    );
    l.rotation.retain(|s| s.screen != "money");
    let quotes: Vec<String> = needs(&l)
        .into_iter()
        .filter_map(|k| match k {
            DataKey::Quote { symbol } => Some(symbol),
            _ => None,
        })
        .collect();
    assert_eq!(quotes, ["AAPL"]);
    let l = with(
        &Layout::default(),
        "now",
        "card2",
        "next-prayer",
        json!({"method": "3"}),
    );
    assert!(needs(&l).contains(&DataKey::Prayer {
        at: cairo_spot(),
        method: 3,
        school: 0,
        latitude: 0
    }));
    let mut off = Layout::default();
    off.rotation
        .iter_mut()
        .for_each(|s| s.enabled = s.screen == "world");
    assert!(
        needs(&off).is_empty(),
        "WORLD is drawn from the clock alone"
    );
}

/// The spec's location mismatch: a wall set to London never shows Cairo's weather or prayers
/// as London's.
#[test]
fn a_wall_set_elsewhere_never_shows_the_wrong_citys_data() {
    let w = live();
    let l = Layout {
        home: Some(london()),
        ..Layout::default()
    };
    let (_, now) = frame(&l, &w, Screen::Now, NOON);
    assert!(now.iter().any(|s| s == "No weather for London"), "{now:?}");
    assert!(
        now.iter().any(|s| s == "No prayer times for London"),
        "{now:?}"
    );
    // And the clock keeps London's time: 10:30 in London at 09:30 UTC.
    assert!(now.iter().any(|s| s.starts_with("10:30:")), "{now:?}");
    let (_, wx) = frame(&l, &w, Screen::Weather, NOON);
    assert!(wx.iter().any(|s| s.contains("No weather")), "{wx:?}");
}

#[test]
fn the_layouts_units_reach_the_tiles() {
    let w = live();
    let l = Layout {
        units: Units {
            wind: WindUnit::Mph,
            rain: RainUnit::In,
        },
        ..Layout::default()
    };
    let (_, wx) = frame(&l, &w, Screen::Weather, NOON);
    assert!(wx.iter().any(|s| s.ends_with(" mph")), "{wx:?}");
    assert!(wx.iter().any(|s| s.ends_with(" in")), "{wx:?}");
    assert!(!wx.iter().any(|s| s.ends_with("km/h")), "{wx:?}");
}

/// The hub fetches in the layout's units and the payload says which (Open-Meteo's own words:
/// "km/h" or "mp/h", "mm" or "inch"). A tile converts only when it shows another unit, so a
/// mph layout is never converted twice.
#[test]
fn tiles_convert_only_from_the_units_the_payload_was_fetched_in() {
    // 18 km/h is 11.18 mph; 2.54 mm is 0.1 in.
    let reading = |wind: &str, rain: &str| {
        let mut w = live();
        let wx = w.weather.as_mut().unwrap();
        wx.payload.units.wind = wind.into();
        wx.payload.units.precipitation = rain.into();
        let (k, m) = (wind == "mp/h", rain == "inch");
        wx.payload.wind_kmh = if k { 11.18 } else { 18.0 };
        wx.payload.precipitation_mm = if m { 0.1 } else { 2.54 };
        w
    };
    let shown = |w: &WidgetSet, wind: WindUnit, rain: RainUnit| {
        let l = Layout {
            units: Units { wind, rain },
            ..Layout::default()
        };
        frame(&l, w, Screen::Weather, NOON).1
    };
    for (fw, fr) in [
        ("km/h", "mm"),
        ("mp/h", "inch"),
        ("km/h", "inch"),
        ("mp/h", "mm"),
    ] {
        let w = reading(fw, fr);
        let t = shown(&w, WindUnit::Kmh, RainUnit::Mm);
        assert!(t.iter().any(|s| s == "18 km/h"), "{fw} shown km/h: {t:?}");
        assert!(t.iter().any(|s| s == "2.5 mm"), "{fr} shown mm: {t:?}");
        let t = shown(&w, WindUnit::Mph, RainUnit::In);
        assert!(t.iter().any(|s| s == "11 mph"), "{fw} shown mph: {t:?}");
        assert!(t.iter().any(|s| s == "0.10 in"), "{fr} shown in: {t:?}");
    }
}

/// Place is the layout's (one weather and one set of prayer times per wall): no weather or
/// prayer widget offers a place of its own. The map and the city clocks fetch nothing and keep
/// their own cities.
#[test]
fn only_the_layout_has_a_place_for_weather_and_prayers() {
    for kind in [
        "weather-now",
        "weather-tiles",
        "weather-24h",
        "next-prayer",
        "prayer-list",
    ] {
        let w = widgets::widget(kind).unwrap();
        assert!(
            !w.options().iter().any(|o| matches!(
                o.kind,
                vesper_types::OptionType::Place | vesper_types::OptionType::Places
            )),
            "{kind} offers a place"
        );
    }
    for kind in ["world-map", "city-clocks"] {
        let w = widgets::widget(kind).unwrap();
        assert!(w.options().iter().any(|o| o.key == "cities"), "{kind}");
    }
}

#[test]
fn machines_are_picked_by_the_names_the_widgets_route_reports() {
    // The panel lists machines from `GET /api/v1/widgets`: the cluster's node names and the
    // Proxmox host's name. Those pick the same machines as the words the wall draws.
    let w = live();
    let l = Layout::default();
    let pick = |names: Value| {
        let l = with(
            &l,
            "homelab",
            "machines",
            "machines",
            json!({ "machines": names }),
        );
        frame(&l, &w, Screen::Homelab, NOON)
    };
    let by_route = pick(json!(["pve", "k3s-node-01"]));
    assert_eq!(by_route.0, pick(json!(["Proxmox host", "node-01"])).0);
    assert_ne!(
        by_route.0,
        frame(&l, &w, Screen::Homelab, NOON).0,
        "two machines of three"
    );
    assert!(!by_route.1.iter().any(|t| t == "node-02"));
}
