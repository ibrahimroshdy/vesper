//! The widget contract the panel draws its editors from (spec 2026-11-12, C3) and the data keys a
//! hub fetches once per key (C5): exact spellings, and every option value checked against its
//! type before a layout is accepted.
use serde_json::{json, Value};
use std::collections::BTreeSet;
use vesper_types::*;

fn rt<T>(v: T, wire: Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_value(&v).unwrap(), wire, "{v:?} on the wire");
    assert_eq!(serde_json::from_value::<T>(wire).unwrap(), v, "back");
}

#[test]
fn sizes_use_the_specs_spellings() {
    rt(Size::Hero, json!("hero"));
    rt(Size::L, json!("L"));
    rt(Size::M, json!("M"));
    rt(Size::S, json!("S"));
    rt(Size::Strip, json!("strip"));
    rt(Size::Full, json!("full"));
    assert_eq!(Size::ALL.len(), 6);
    assert_eq!(Size::L.id(), "L");
}

#[test]
fn option_types_use_the_specs_spellings() {
    for (t, s) in [
        (OptionType::Toggle, "toggle"),
        (OptionType::Choice, "choice"),
        (OptionType::Multi, "multi"),
        (OptionType::Count, "count"),
        (OptionType::Poster, "poster"),
        (OptionType::Place, "place"),
        (OptionType::Places, "places"),
        (OptionType::Symbol, "symbol"),
        (OptionType::Symbols, "symbols"),
        (OptionType::Checks, "checks"),
        (OptionType::Machines, "machines"),
        (OptionType::Feeds, "feeds"),
        (OptionType::Prayers, "prayers"),
        (OptionType::DateFormat, "dateFormat"),
        (OptionType::Text, "text"),
    ] {
        rt(t, json!(s));
    }
}

#[test]
fn affects_is_self_or_a_list_of_regions() {
    rt(Affects::This, json!("self"));
    rt(
        Affects::Regions(vec!["card1".into(), "card2".into()]),
        json!(["card1", "card2"]),
    );
    assert!(serde_json::from_value::<Affects>(json!("others")).is_err());
}

/// The C3 example, field for field.
#[test]
fn an_option_spec_reads_as_the_contract_shows() {
    let spec = OptionSpec::multi(
        "show",
        "Show",
        &["humidity", "wind", "rain", "hilo"],
        vec![
            Choice::new("humidity", "Humidity").icon("drop"),
            Choice::new("wind", "Wind").icon("wind"),
            Choice::new("rain", "Rain").icon("rain"),
            Choice::new("hilo", "High low").icon("thermometer"),
        ],
        1,
        4,
    );
    let v = serde_json::to_value(&spec).unwrap();
    assert_eq!(
        v,
        json!({
            "key": "show", "type": "multi", "label": "Show",
            "default": ["humidity", "wind", "rain", "hilo"], "affects": "self",
            "choices": [
                {"id": "humidity", "label": "Humidity", "icon": "drop"},
                {"id": "wind", "label": "Wind", "icon": "wind"},
                {"id": "rain", "label": "Rain", "icon": "rain"},
                {"id": "hilo", "label": "High low", "icon": "thermometer"}
            ],
            "min": 1, "max": 4
        })
    );
    assert_eq!(serde_json::from_value::<OptionSpec>(v).unwrap(), spec);
    // Fields a type does not use stay off the wire.
    let t = serde_json::to_value(OptionSpec::toggle("seconds", "Seconds", true)).unwrap();
    assert_eq!(
        t,
        json!({"key": "seconds", "type": "toggle", "label": "Seconds", "default": true, "affects": "self"})
    );
    let c = serde_json::to_value(OptionSpec::count("rows", "Rows", 5, 3, 7).presets(&[3, 5, 7]))
        .unwrap();
    assert_eq!(c["presets"], json!([3, 5, 7]));
    assert_eq!((c["min"].clone(), c["max"].clone()), (json!(3), json!(7)));
    // An option that falls back to the layout says where from, and its default is null.
    let p = serde_json::to_value(OptionSpec::place("place", "Place").inherit("home")).unwrap();
    assert_eq!(p["default"], Value::Null);
    assert_eq!(p["inherit"], "home");
    let a =
        serde_json::to_value(OptionSpec::toggle("ticks", "Ticks", true).affects(&["arc", "list"]))
            .unwrap();
    assert_eq!(a["affects"], json!(["arc", "list"]));
}

fn bad(spec: &OptionSpec, v: Value) -> OptionError {
    spec.check(&v)
        .expect_err(&format!("{} should reject {v}", spec.key))
}

#[test]
fn each_option_type_checks_its_values() {
    let t = OptionSpec::toggle("on", "On", true);
    assert!(t.check(&json!(false)).is_ok());
    assert_eq!(bad(&t, json!("yes")).index, None);
    assert!(
        t.check(&Value::Null).is_err(),
        "only inherited options may be null"
    );

    let c = OptionSpec::choice(
        "hours",
        "Hours",
        "24",
        vec![Choice::new("12", "12"), Choice::new("24", "24")],
    );
    assert!(c.check(&json!("12")).is_ok());
    bad(&c, json!("36"));
    bad(&c, json!(12));

    let m = OptionSpec::multi(
        "show",
        "Show",
        &["a"],
        vec![
            Choice::new("a", "A"),
            Choice::new("b", "B"),
            Choice::new("c", "C"),
        ],
        1,
        2,
    );
    assert!(m.check(&json!(["b", "a"])).is_ok());
    assert_eq!(bad(&m, json!(["a", "x"])).index, Some(1));
    assert_eq!(bad(&m, json!(["a", "a"])).index, Some(1));
    assert_eq!(bad(&m, json!(["a", "b", "c"])).index, Some(2));
    assert_eq!(bad(&m, json!([])).index, None);

    let n = OptionSpec::count("rows", "Rows", 5, 3, 7);
    assert!(n.check(&json!(3)).is_ok() && n.check(&json!(7)).is_ok());
    bad(&n, json!(8));
    bad(&n, json!(2));
    bad(&n, json!(4.5));
    let stepped = OptionSpec::count("hours", "Hours", 24, 12, 36).step(12);
    assert!(stepped.check(&json!(36)).is_ok());
    bad(&stepped, json!(30));

    let p = OptionSpec::poster("poster", "Colour");
    assert!(p.check(&json!("pink")).is_ok());
    bad(&p, json!("teal"));

    let place = OptionSpec::place("place", "Place").inherit("home");
    assert!(
        place.check(&Value::Null).is_ok(),
        "null = the layout's home"
    );
    assert!(place
        .check(&json!({"name": "Paris", "country": "France", "lat": 48.85, "lon": 2.35, "zone": "Europe/Paris"}))
        .is_ok());
    bad(
        &place,
        json!({"name": "Paris", "country": "France", "lat": 48.85, "lon": 2.35, "zone": "Paris"}),
    );
    bad(&place, json!("Paris"));

    let places = OptionSpec::places("cities", "Cities", 1, 5).inherit("zones.strip");
    let city = json!({"name": "Tokyo", "country": "Japan", "lat": 35.68, "lon": 139.69, "zone": "Asia/Tokyo"});
    assert!(places.check(&json!([city.clone()])).is_ok());
    assert_eq!(bad(&places, json!(vec![city.clone(); 6])).index, Some(5));
    assert_eq!(
        bad(&places, json!([city.clone(), {"name": "X"}])).index,
        Some(1)
    );

    let s = OptionSpec::symbol("symbol", "Symbol", "^GSPC");
    assert!(s.check(&json!("GC=F")).is_ok());
    bad(&s, json!("GC F"));
    bad(&s, json!(""));
    let ss = OptionSpec::symbols("symbols", "Symbols", 8).inherit("markets");
    assert!(ss.check(&json!(["^GSPC", "AAPL"])).is_ok());
    assert_eq!(bad(&ss, json!(["^GSPC", " "])).index, Some(1));
    assert_eq!(bad(&ss, json!(vec!["A"; 9])).index, Some(8));

    let ck = OptionSpec::checks("checks", "Checks");
    assert!(ck.check(&json!(["tools_kept", "platform"])).is_ok());
    assert_eq!(bad(&ck, json!(["ok", ""])).index, Some(1));
    let mc = OptionSpec::machines("machines", "Machines", 3);
    assert_eq!(bad(&mc, json!(["a", "b", "c", "d"])).index, Some(3));

    // Calendar feeds by the names the config gives them; unset is every feed.
    let fd = OptionSpec::feeds("feeds", "Feeds");
    assert!(fd.check(&Value::Null).is_ok(), "null = every feed");
    assert!(fd.check(&json!(["Family", "School"])).is_ok());
    assert_eq!(bad(&fd, json!(["Family", " "])).index, Some(1));
    assert_eq!(bad(&fd, json!(["Family", "Family"])).index, Some(1));
    bad(&fd, json!("Family"));

    let pr = OptionSpec::prayers("prayers", "Prayers");
    assert!(pr.check(&json!(["fajr", "isha"])).is_ok());
    assert_eq!(bad(&pr, json!(["fajr", "tahajjud"])).index, Some(1));
    bad(&pr, json!([]));

    let df = OptionSpec::date_format("format", "Format").inherit("formats.date");
    assert!(df.check(&json!("iso")).is_ok() && df.check(&Value::Null).is_ok());
    bad(&df, json!("yyyy"));

    let tx = OptionSpec::text("label", "Label", 12);
    assert!(tx.check(&json!("S&P")).is_ok());
    bad(&tx, json!("x".repeat(13)));
    assert!(tx.check(&json!("")).is_ok(), "an empty label is no label");
}

#[test]
fn a_data_key_names_one_fetch() {
    let k = DataKey::Weather {
        at: Spot::new(51.50741, -0.12779),
        units: Units::default(),
    };
    assert_eq!(
        serde_json::to_value(&k).unwrap(),
        json!({"source": "weather", "at": {"lat": 51.5074, "lon": -0.1278}, "units": {"wind": "kmh", "rain": "mm"}})
    );
    // Coordinates are kept to 1e-4 degrees (about 11 m): two readings of one city are one key.
    assert_eq!(
        k,
        DataKey::Weather {
            at: Spot::new(51.507401, -0.127801),
            units: Units::default()
        }
    );
    rt(
        DataKey::Prayer {
            at: Spot::new(30.0444, 31.2357),
            method: 5,
            school: 0,
            latitude: 0,
        },
        json!({"source": "prayer", "at": {"lat": 30.0444, "lon": 31.2357}, "method": 5}),
    );
    rt(
        DataKey::Quote {
            symbol: "^GSPC".into(),
        },
        json!({"source": "quote", "symbol": "^GSPC"}),
    );
    for (k, s) in [
        (DataKey::Calendar, "calendar"),
        (DataKey::Events, "events"),
        (DataKey::Checks, "checks"),
        (DataKey::Cluster, "cluster"),
        (DataKey::Host, "host"),
    ] {
        rt(k, json!({"source": s}));
    }
    // A hub keeps a set of keys: the union of what its screens need, each once.
    let set: BTreeSet<DataKey> = [
        DataKey::Checks,
        DataKey::Quote { symbol: "A".into() },
        DataKey::Checks,
        k.clone(),
        k,
    ]
    .into_iter()
    .collect();
    assert_eq!(set.len(), 3);
    let s = Spot::new(-33.8688, 151.2093);
    assert_eq!((s.lat(), s.lon()), (-33.8688, 151.2093));
}
