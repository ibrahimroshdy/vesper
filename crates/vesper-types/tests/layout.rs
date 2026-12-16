//! The layout wire contract: exact spellings both ways, and `validate` naming the dotted key of
//! the first problem.
use serde_json::{json, Value};
use vesper_types::*;

fn rt<T>(v: T, wire: Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_value(&v).unwrap(), wire, "{v:?} on the wire");
    assert_eq!(serde_json::from_value::<T>(wire).unwrap(), v, "back");
}

#[test]
fn enums_use_their_wire_spellings() {
    rt(ClockFormat::H24, json!("24h"));
    rt(ClockFormat::H12, json!("12h"));
    rt(DateFormat::WeekdayDayMonth, json!("weekday-day-month"));
    rt(DateFormat::DayMonthYear, json!("day-month-year"));
    rt(DateFormat::MonthDayYear, json!("month-day-year"));
    rt(DateFormat::Iso, json!("iso"));
    rt(TempUnit::C, json!("c"));
    rt(TempUnit::F, json!("f"));
    rt(ThemeChoice::Auto, json!("auto"));
    rt(ThemeChoice::Day, json!("day"));
    rt(ThemeChoice::Night, json!("night"));
    rt(ThemeChoice::Deep, json!("deep"));
    for (p, s) in [
        (Poster::Yellow, "yellow"),
        (Poster::Amber, "amber"),
        (Poster::Red, "red"),
        (Poster::Blue, "blue"),
        (Poster::Sky, "sky"),
        (Poster::Pink, "pink"),
        (Poster::Green, "green"),
        (Poster::Paper, "paper"),
    ] {
        rt(p, json!(s));
    }
    assert_eq!(Poster::ALL.len(), 8);
    for (d, s) in [
        (Depth::Rgb, "rgb"),
        (Depth::Rgb565, "rgb565"),
        (Depth::Gray, "gray"),
        (Depth::Bw, "bw"),
        (Depth::ThreeColour, "three-colour"),
    ] {
        rt(d, json!(s));
    }
}

#[test]
fn structs_are_camel_case() {
    rt(
        Slot {
            screen: "sky".into(),
            enabled: true,
            dwell: 20,
            colour: Some(Poster::Pink),
        },
        json!({"screen": "sky", "enabled": true, "dwell": 20, "colour": "pink"}),
    );
    rt(
        Slot {
            screen: "now".into(),
            enabled: false,
            dwell: 14,
            colour: None,
        },
        json!({"screen": "now", "enabled": false, "dwell": 14, "colour": null}),
    );
    rt(
        Formats {
            date: DateFormat::Iso,
            clock: ClockFormat::H12,
            temperature: TempUnit::F,
            ..Formats::default()
        },
        json!({"date": "iso", "clock": "12h", "temperature": "f"}),
    );
    rt(
        Profile {
            width: 800,
            height: 480,
            depth: Depth::ThreeColour,
            refresh_secs: 60,
            animated: false,
        },
        json!({"width": 800, "height": 480, "depth": "three-colour", "refreshSecs": 60, "animated": false}),
    );
    rt(
        LayoutZones {
            home: "Africa/Cairo".into(),
            strip: vec!["Europe/London".into()],
        },
        json!({"home": "Africa/Cairo", "strip": ["Europe/London"]}),
    );
}

#[test]
fn the_default_layout_is_todays_wall() {
    let l = Layout::default();
    let screens: Vec<&str> = l.rotation.iter().map(|s| s.screen.as_str()).collect();
    assert_eq!(
        screens,
        ["now", "homelab", "world", "sky", "weather", "markets", "money", "ahead"]
    );
    assert_eq!(screens, SCREENS);
    assert!(l
        .rotation
        .iter()
        .all(|s| s.enabled && s.dwell == 14 && s.colour.is_none()));
    assert_eq!(l.theme, ThemeChoice::Auto);
    assert_eq!(l.formats, Formats::default());
    assert_eq!(
        (l.formats.date, l.formats.clock, l.formats.temperature),
        (DateFormat::WeekdayDayMonth, ClockFormat::H24, TempUnit::C)
    );
    assert_eq!(l.zones.home, "Africa/Cairo");
    assert_eq!(
        l.zones.strip,
        [
            "America/Edmonton",
            "America/Toronto",
            "America/Los_Angeles",
            "America/New_York"
        ]
    );
    assert_eq!(
        l.markets,
        ["^GSPC", "^DJI", "^IXIC", "^RUT", "^VIX", "^TNX", "DX-Y.NYB"]
    );
    assert_eq!(
        l.money,
        ["^CASE30", "EGP=X", "GC=F", "SI=F", "BZ=F", "CL=F"]
    );
    assert_eq!(l.validate(), Ok(()));
}

#[test]
fn a_layout_round_trips_and_missing_fields_take_the_defaults() {
    let mut l = Layout::default();
    l.rotation.swap(5, 6);
    l.rotation[3].colour = Some(Poster::Pink);
    l.theme = ThemeChoice::Night;
    l.formats.clock = ClockFormat::H12;
    let v = serde_json::to_value(&l).unwrap();
    for key in ["rotation", "theme", "formats", "zones", "markets", "money"] {
        assert!(v.get(key).is_some(), "{key} on the wire");
    }
    assert_eq!(v["rotation"][5]["screen"], "money");
    assert_eq!(serde_json::from_value::<Layout>(v).unwrap(), l);
    // An older hub, or a hand-written file, may leave fields out.
    let partial: Layout = serde_json::from_value(json!({"theme": "deep"})).unwrap();
    assert_eq!(
        partial,
        Layout {
            theme: ThemeChoice::Deep,
            ..Layout::default()
        }
    );
}

/// `validate`'s verdict on a layout changed by `f`.
fn check(f: impl FnOnce(&mut Layout)) -> Result<(), LayoutError> {
    let mut l = Layout::default();
    f(&mut l);
    l.validate()
}

fn key(f: impl FnOnce(&mut Layout)) -> String {
    let e = check(f).expect_err("should be rejected");
    assert!(!e.message.is_empty());
    assert_eq!(e.to_string(), format!("{}: {}", e.key, e.message));
    e.key
}

#[test]
fn validate_names_an_unknown_screen() {
    assert_eq!(
        key(|l| l.rotation[2].screen = "radar".into()),
        "rotation[2].screen"
    );
    // Ids are the lowercase wire names, nothing looser.
    assert_eq!(
        key(|l| l.rotation[0].screen = "NOW".into()),
        "rotation[0].screen"
    );
}

#[test]
fn validate_names_a_duplicate_screen() {
    assert_eq!(
        key(|l| l.rotation[4].screen = "sky".into()),
        "rotation[4].screen"
    );
}

#[test]
fn validate_wants_one_screen_on() {
    assert_eq!(
        key(|l| l.rotation.iter_mut().for_each(|s| s.enabled = false)),
        "rotation"
    );
    assert_eq!(key(|l| l.rotation.clear()), "rotation");
    // One is enough, and screens may be left out altogether.
    assert_eq!(
        check(|l| {
            l.rotation
                .retain(|s| s.screen == "sky" || s.screen == "now");
            l.rotation[0].enabled = false;
        }),
        Ok(())
    );
}

#[test]
fn validate_bounds_the_dwell() {
    assert_eq!(key(|l| l.rotation[1].dwell = 7), "rotation[1].dwell");
    assert_eq!(key(|l| l.rotation[7].dwell = 61), "rotation[7].dwell");
    assert_eq!(check(|l| l.rotation[1].dwell = 8), Ok(()));
    assert_eq!(check(|l| l.rotation[1].dwell = 60), Ok(()));
}

#[test]
fn validate_keeps_the_homelab_its_status_colour() {
    assert_eq!(
        key(|l| l.rotation[1].colour = Some(Poster::Green)),
        "rotation[1].colour"
    );
}

#[test]
fn validate_rejects_a_poster_that_fails_its_screen() {
    // The sky arc is drawn in ink straight onto the field: ink cannot be read on blue by day.
    assert!(!Poster::Blue.fits("sky"));
    assert_eq!(
        key(|l| l.rotation[3].colour = Some(Poster::Blue)),
        "rotation[3].colour"
    );
    // Yellow is the sky's own colour.
    assert!(Poster::Yellow.fits("sky"));
    assert_eq!(
        check(|l| l.rotation[3].colour = Some(Poster::Yellow)),
        Ok(())
    );
    // Nothing fits the homelab, whose field is its status.
    assert!(Poster::ALL.iter().all(|p| !p.fits("homelab")));
}

#[test]
fn validate_wants_real_time_zones() {
    assert_eq!(
        key(|l| l.zones.home = "America/Atlanta".into()),
        "zones.home"
    );
    assert_eq!(
        key(|l| l.zones.strip[2] = "Mars/Olympus".into()),
        "zones.strip[2]"
    );
    assert_eq!(check(|l| l.zones.strip.clear()), Ok(()));
}

#[test]
fn validate_wants_tickers_without_spaces() {
    assert_eq!(key(|l| l.markets[1] = "".into()), "markets[1]");
    assert_eq!(key(|l| l.money[3] = "GC F".into()), "money[3]");
    assert_eq!(check(|l| l.money.clear()), Ok(()));
}

#[test]
fn validate_keeps_a_board_to_the_eight_tiles_it_has() {
    let nine: Vec<String> = (0..9).map(|i| format!("T{i}")).collect();
    assert_eq!(key(|l| l.markets = nine.clone()), "markets[8]");
    assert_eq!(key(|l| l.money = nine), "money[8]");
    assert_eq!(
        check(|l| l.markets = (0..MAX_TICKERS).map(|i| format!("T{i}")).collect()),
        Ok(())
    );
}

#[test]
fn validate_reports_the_first_problem() {
    let e = check(|l| {
        l.rotation[6].dwell = 2;
        l.zones.home = "Nowhere".into();
        l.money[0] = " ".into();
    })
    .unwrap_err();
    assert_eq!(e.key, "rotation[6].dwell");
}

#[test]
fn a_layout_answers_for_its_screens() {
    let mut l = Layout::default();
    l.rotation[3].dwell = 30;
    l.rotation[3].colour = Some(Poster::Paper);
    assert_eq!(l.slot("sky").map(|s| s.dwell), Some(30));
    assert_eq!(l.slot("radar"), None);
    let l = Layout::default().with_dwell(20);
    assert!(l.rotation.iter().all(|s| s.dwell == 20));
}
