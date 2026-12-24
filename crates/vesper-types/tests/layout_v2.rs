//! Layout v2 (spec 2026-11-12, contract C1): units, the layout's home place, per-page widget
//! choices and custom pages. Every addition is optional on the wire, so a v0.1.25 layout reads
//! exactly as it did, and `validate` names the dotted key of the first problem.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use vesper_types::*;

fn rt<T>(v: T, wire: Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_value(&v).unwrap(), wire, "{v:?} on the wire");
    assert_eq!(serde_json::from_value::<T>(wire).unwrap(), v, "back");
}

fn london() -> Place {
    Place {
        name: "London".into(),
        country: "United Kingdom".into(),
        admin: Some("England".into()),
        lat: 51.5074,
        lon: -0.1278,
        zone: "Europe/London".into(),
        country_code: None,
    }
}

fn v0_1_25() -> Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/layouts/v0.1.25.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn units_use_their_wire_spellings() {
    rt(WindUnit::Kmh, json!("kmh"));
    rt(WindUnit::Mph, json!("mph"));
    rt(RainUnit::Mm, json!("mm"));
    rt(RainUnit::In, json!("in"));
    rt(Units::default(), json!({"wind": "kmh", "rain": "mm"}));
    rt(
        Units {
            wind: WindUnit::Mph,
            rain: RainUnit::In,
        },
        json!({"wind": "mph", "rain": "in"}),
    );
    // One unit left out keeps its default.
    let u: Units = serde_json::from_value(json!({"wind": "mph"})).unwrap();
    assert_eq!(u.rain, RainUnit::Mm);
}

#[test]
fn a_place_is_a_city_with_its_coordinates_and_zone() {
    rt(
        london(),
        json!({"name": "London", "country": "United Kingdom", "admin": "England",
               "lat": 51.5074, "lon": -0.1278, "zone": "Europe/London"}),
    );
    // The admin area is optional.
    let p: Place = serde_json::from_value(json!({"name": "Cairo", "country": "Egypt",
        "lat": 30.0444, "lon": 31.2357, "zone": "Africa/Cairo"}))
    .unwrap();
    assert_eq!(p.admin, None);
    assert_eq!(serde_json::to_value(&p).unwrap()["admin"], Value::Null);
}

#[test]
fn widget_choices_and_custom_pages_are_camel_case() {
    let mut options = serde_json::Map::new();
    options.insert("show".into(), json!(["humidity", "wind"]));
    rt(
        WidgetSpec {
            kind: "weather-tiles".into(),
            options,
        },
        json!({"kind": "weather-tiles", "options": {"show": ["humidity", "wind"]}}),
    );
    // Options left out are none (the widget's defaults apply).
    let w: WidgetSpec = serde_json::from_value(json!({"kind": "moon"})).unwrap();
    assert!(w.options.is_empty());
    let mut regions = BTreeMap::new();
    regions.insert("card3".to_string(), w);
    rt(
        PageSpec { regions },
        json!({"regions": {"card3": {"kind": "moon", "options": {}}}}),
    );
    rt(
        CustomPage {
            id: "custom-1".into(),
            name: "Kitchen".into(),
            template: "hero-3".into(),
        },
        json!({"id": "custom-1", "name": "Kitchen", "template": "hero-3"}),
    );
}

#[test]
fn the_default_layout_adds_nothing_to_todays_screen() {
    let l = Layout::default();
    assert_eq!(l.units, Units::default());
    assert_eq!(l.home, None);
    assert!(l.pages.is_empty() && l.custom.is_empty());
    assert_eq!(l.home_zone(), "Africa/Cairo");
    let v = serde_json::to_value(&l).unwrap();
    for key in ["units", "home", "pages", "custom"] {
        assert!(v.get(key).is_some(), "{key} on the wire");
    }
    assert_eq!(v["units"], json!({"wind": "kmh", "rain": "mm"}));
    assert_eq!(v["home"], Value::Null);
    assert_eq!(v["pages"], json!({}));
    assert_eq!(v["custom"], json!([]));
}

/// The compatibility promise: a layout as the v0.1.25 hub wrote it (no v2 key at all) reads,
/// validates, keeps every v1 setting and takes the v2 defaults.
#[test]
fn a_v0_1_25_layout_still_reads_and_validates() {
    let wire = v0_1_25();
    for key in ["units", "home", "pages", "custom"] {
        assert!(wire.get(key).is_none(), "the fixture predates {key}");
    }
    let l: Layout = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(l.validate(), Ok(()));
    assert_eq!(l.rotation[0].dwell, 20);
    assert_eq!(l.rotation[3].colour, Some(Poster::Pink));
    assert_eq!(l.rotation[5].page, "money");
    assert!(!l.rotation[7].enabled);
    assert_eq!(l.formats.clock, ClockFormat::H12);
    assert_eq!(l.formats.date, DateFormat::MonthDayYear);
    assert_eq!(l.zones.strip, ["Europe/London", "Asia/Tokyo"]);
    assert_eq!(l.markets, ["^GSPC", "AAPL"]);
    assert_eq!(
        (&l.units, &l.home, l.pages.len(), l.custom.len()),
        (&Units::default(), &None, 0, 0)
    );
    // Written back, every v1 key is exactly as it came, but for a slot's `screen`, a page since 0.7.
    let mut back = serde_json::to_value(&l).unwrap();
    for slot in back["rotation"].as_array_mut().unwrap() {
        let page = slot.as_object_mut().unwrap().remove("page").unwrap();
        slot["screen"] = page;
    }
    for (k, v) in wire.as_object().unwrap() {
        assert_eq!(&back[k], v, "{k}");
    }
}

fn v2() -> Layout {
    let mut l = Layout {
        units: Units {
            wind: WindUnit::Mph,
            rain: RainUnit::In,
        },
        home: Some(london()),
        ..Layout::default()
    };
    let mut opts = serde_json::Map::new();
    opts.insert("seconds".into(), json!(false));
    l.pages.insert(
        "now".into(),
        PageSpec {
            regions: BTreeMap::from([(
                "clock".to_string(),
                WidgetSpec {
                    kind: "clock".into(),
                    options: opts,
                },
            )]),
        },
    );
    l.custom.push(CustomPage {
        id: "custom-1".into(),
        name: "Kitchen".into(),
        template: "hero-3".into(),
    });
    l.rotation.push(Slot {
        page: "custom-1".into(),
        enabled: true,
        dwell: 20,
        colour: None,
    });
    l
}

#[test]
fn a_v2_layout_round_trips() {
    let l = v2();
    assert_eq!(l.validate(), Ok(()));
    let v = serde_json::to_value(&l).unwrap();
    assert_eq!(v["home"]["zone"], "Europe/London");
    assert_eq!(v["pages"]["now"]["regions"]["clock"]["kind"], "clock");
    assert_eq!(v["custom"][0]["template"], "hero-3");
    assert_eq!(v["rotation"][8]["page"], "custom-1");
    assert_eq!(serde_json::from_value::<Layout>(v).unwrap(), l);
    // The layout's place decides its clock zone.
    assert_eq!(l.home_zone(), "Europe/London");
    assert!(l.is_page("custom-1") && l.is_page("sky"));
    assert!(!l.is_page("custom-2") && !l.is_page("radar"));
    assert_eq!(
        l.custom_page("custom-1").map(|c| c.name.as_str()),
        Some("Kitchen")
    );
}

fn key(f: impl FnOnce(&mut Layout)) -> String {
    let mut l = v2();
    f(&mut l);
    let e = l.validate().expect_err("should be rejected");
    assert!(!e.message.is_empty());
    e.key
}

fn ok(f: impl FnOnce(&mut Layout)) {
    let mut l = v2();
    f(&mut l);
    assert_eq!(l.validate(), Ok(()));
}

#[test]
fn validate_wants_custom_pages_declared_before_they_rotate() {
    assert_eq!(
        key(|l| l.rotation[8].page = "custom-2".into()),
        "rotation[8].page"
    );
    assert_eq!(key(|l| l.custom.clear()), "rotation[8].page");
    // Declared but not rotating is fine (an Off tray).
    ok(|l| {
        l.rotation.pop();
    });
}

#[test]
fn validate_checks_each_custom_page() {
    assert_eq!(key(|l| l.custom[0].id = "kitchen".into()), "custom[0].id");
    assert_eq!(key(|l| l.custom[0].id = "custom-".into()), "custom[0].id");
    assert_eq!(key(|l| l.custom[0].id = "custom-0x".into()), "custom[0].id");
    assert_eq!(key(|l| l.custom[0].id = "custom-01".into()), "custom[0].id");
    assert_eq!(
        key(|l| {
            let c = l.custom[0].clone();
            l.custom.push(c);
        }),
        "custom[1].id"
    );
    assert_eq!(key(|l| l.custom[0].name = "".into()), "custom[0].name");
    assert_eq!(key(|l| l.custom[0].name = "  ".into()), "custom[0].name");
    assert_eq!(
        key(|l| l.custom[0].name = "x".repeat(MAX_PAGE_NAME + 1)),
        "custom[0].name"
    );
    ok(|l| l.custom[0].name = "x".repeat(MAX_PAGE_NAME));
    assert_eq!(
        key(|l| l.custom[0].template = "".into()),
        "custom[0].template"
    );
    // A custom id never shadows a built-in page.
    assert!(!is_custom_id("now") && is_custom_id("custom-12") && !is_custom_id("custom-0"));
}

#[test]
fn validate_wants_page_choices_for_pages_that_exist() {
    assert_eq!(
        key(|l| {
            let s = l.pages["now"].clone();
            l.pages.insert("radar".into(), s);
        }),
        "pages.radar"
    );
    ok(|l| {
        let s = l.pages["now"].clone();
        l.pages.insert("custom-1".into(), s);
    });
    assert_eq!(
        key(|l| l
            .pages
            .get_mut("now")
            .unwrap()
            .regions
            .get_mut("clock")
            .unwrap()
            .kind = "".into()),
        "pages.now.regions.clock.kind"
    );
    assert_eq!(
        key(|l| {
            let w = l.pages["now"].regions["clock"].clone();
            l.pages.get_mut("now").unwrap().regions.insert("".into(), w);
        }),
        "pages.now.regions"
    );
}

#[test]
fn validate_wants_a_real_home_place() {
    assert_eq!(
        key(|l| l.home.as_mut().unwrap().zone = "Europe/Londinium".into()),
        "home.zone"
    );
    assert_eq!(key(|l| l.home.as_mut().unwrap().lat = 91.0), "home.lat");
    assert_eq!(key(|l| l.home.as_mut().unwrap().lat = f64::NAN), "home.lat");
    assert_eq!(key(|l| l.home.as_mut().unwrap().lon = -180.5), "home.lon");
    assert_eq!(
        key(|l| l.home.as_mut().unwrap().name = " ".into()),
        "home.name"
    );
    ok(|l| l.home = None);
}

#[test]
fn a_custom_pages_colour_is_left_to_its_widgets() {
    // vesper-types cannot see the widgets: a custom page's poster is checked by vesper-core.
    ok(|l| l.rotation[8].colour = Some(Poster::Blue));
    // A built-in page with its own widgets still answers to the table.
    assert_eq!(
        key(|l| l.rotation[3].colour = Some(Poster::Blue)),
        "rotation[3].colour"
    );
}

#[test]
fn a_built_in_page_with_its_own_widget_choices_defers_its_colour_to_vesper_core() {
    // Once SKY's widgets are chosen in the layout, only the widgets can say what reads on blue.
    ok(|l| {
        l.pages.insert(
            "sky".into(),
            PageSpec {
                regions: BTreeMap::from([(
                    "arc".to_string(),
                    WidgetSpec {
                        kind: "clock".into(),
                        options: serde_json::Map::new(),
                    },
                )]),
            },
        );
        l.rotation[3].colour = Some(Poster::Blue);
    });
    // An empty choice is no choice: the table still answers.
    assert_eq!(
        key(|l| {
            l.pages.insert("sky".into(), PageSpec::default());
            l.rotation[3].colour = Some(Poster::Blue);
        }),
        "rotation[3].colour"
    );
}

/// A layout stored by the hub on 2026-12-06 (`fixtures/layouts/2026-12-06-default.json`, what a
/// newly seeded hub wrote for its Living room and its built-in template), and one from before
/// the calendar and v2 fields existed, read back exactly as they were drawn: new layouts start
/// neutral, but a stored layout's meaning never changes. Fields a stored layout leaves out keep
/// today's defaults.
#[test]
fn a_layout_stored_today_reads_back_the_same() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/layouts/2026-12-06-default.json");
    let stored: Layout = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    assert_eq!(stored, Layout::default());
    let again: Layout = serde_json::from_value(serde_json::to_value(&stored).unwrap()).unwrap();
    assert_eq!(again, stored);
    assert_eq!(stored.calendar.rhythm, Rhythm::Prayer);
    assert_eq!(stored.zones.home, "Africa/Cairo");
    assert_eq!(
        stored.zones.strip,
        [
            "America/Edmonton",
            "America/Toronto",
            "America/Los_Angeles",
            "America/New_York"
        ]
    );
    assert!(stored.money.contains(&"^CASE30".to_string()));
    assert!(stored.money.contains(&"EGP=X".to_string()));
    assert!(stored.rotation.iter().all(|s| s.enabled), "every page on");
    assert_eq!(stored.home, None);
    // Older and sparser: no calendar, no zones, no boards. Each takes today's default.
    let sparse: Layout = serde_json::from_value(json!({
        "rotation": [{"page": "now", "enabled": true, "dwell": 14}],
        "theme": "auto"
    }))
    .unwrap();
    assert_eq!(sparse.calendar, Calendar::default());
    assert_eq!(sparse.calendar.rhythm, Rhythm::Prayer);
    assert_eq!(sparse.zones, LayoutZones::default());
    assert_eq!(sparse.money, Layout::default().money);
    assert_eq!(sparse.markets, Layout::default().markets);
}

/// Before 0.7 a slot named its `screen`, the choices were under `screens`, and the bar's left side
/// was `wall` or `screen`. Databases, exports and a device's own copy still say so: they read as
/// the same layout, and are written back in the new words.
#[test]
fn a_layout_from_before_0_7_reads_as_the_same_layout() {
    let old = json!({
        "rotation": [{"screen": "now", "enabled": true, "dwell": 20, "colour": "amber"}],
        "screens": {"now": {"regions": {"clock": {"kind": "clock", "options": {"seconds": false}}}}},
        "bar": {"left": "wall"},
    });
    let new = json!({
        "rotation": [{"page": "now", "enabled": true, "dwell": 20, "colour": "amber"}],
        "pages": {"now": {"regions": {"clock": {"kind": "clock", "options": {"seconds": false}}}}},
        "bar": {"left": "screen-name"},
    });
    let l: Layout = serde_json::from_value(old).unwrap();
    assert_eq!(l, serde_json::from_value::<Layout>(new).unwrap());
    let v = serde_json::to_value(&l).unwrap();
    assert_eq!(v["rotation"][0]["page"], "now");
    assert_eq!(v["bar"]["left"], "screen-name");
    assert!(v.get("screens").is_none() && v["rotation"][0].get("screen").is_none());
    let l: Layout = serde_json::from_value(json!({"bar": {"left": "screen"}})).unwrap();
    assert_eq!(l.bar["left"], "page-name");
}

/// What a device kept on its disk before 0.7: it starts from it before the hub has answered.
#[test]
fn a_devices_own_copy_from_before_0_7_still_reads() {
    let s: vesper_types::ScreenState = serde_json::from_value(json!({
        "wall": {"id": 4, "slug": "kitchen", "name": "Kitchen"},
        "layout": {"rotation": [{"screen": "now", "enabled": true, "dwell": 20}]},
        "rev": 7,
    }))
    .unwrap();
    assert_eq!((s.screen.name.as_str(), s.rev), ("Kitchen", 7));
    assert_eq!(s.layout.rotation[0].page, "now");
}
