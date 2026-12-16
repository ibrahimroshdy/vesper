//! Date and time formats (spec 2026-11-12-vesper-your-calendar, "Date and time and the top bar"):
//! the presets the owner picks by example travel as a pattern, a weekday, a year, a clock, seconds,
//! a case for AM and PM and a leading zero. A v1 or v2 layout's formats read as they always did
//! and write back exactly as they came.

use serde_json::json;
use vesper_types::{ClockFormat, DateFormat, Formats, Layout, MeridiemCase, WeekdayStyle};

#[test]
fn old_formats_read_and_write_back_as_they_came() {
    let wire = json!({"date": "month-day-year", "clock": "12h", "temperature": "f"});
    let f: Formats = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(f.date, DateFormat::MonthDayYear);
    assert_eq!(f.weekday, WeekdayStyle::Off);
    assert!(f.year);
    assert!(!f.seconds);
    assert_eq!(f.meridiem, MeridiemCase::Upper);
    assert_eq!(f.leading_zero, None);
    assert_eq!(serde_json::to_value(f).unwrap(), wire);
    assert_eq!(
        serde_json::to_value(Formats::default()).unwrap(),
        json!({"date": "weekday-day-month", "clock": "24h", "temperature": "c"})
    );
}

#[test]
fn the_new_choices_travel_in_camel_case() {
    let f: Formats = serde_json::from_value(json!({
        "date": "day-mon-year", "clock": "12h", "temperature": "c",
        "weekday": "short", "year": false, "seconds": true, "meridiem": "lower", "leadingZero": true
    }))
    .unwrap();
    assert_eq!(f.date, DateFormat::DayMonYear);
    assert_eq!(f.weekday, WeekdayStyle::Short);
    assert!(!f.year && f.seconds && f.leading_zero == Some(true));
    assert_eq!(f.meridiem, MeridiemCase::Lower);
    let back = serde_json::to_value(f).unwrap();
    assert_eq!(back["weekday"], "short");
    assert_eq!(back["year"], false);
    assert_eq!(back["leadingZero"], true);
    for (id, want) in [
        ("month-day-slash", DateFormat::MonthDaySlash),
        ("day-month-dot", DateFormat::DayMonthDot),
    ] {
        assert_eq!(
            serde_json::from_value::<DateFormat>(json!(id)).unwrap(),
            want
        );
    }
    assert_eq!(f.clock, ClockFormat::H12);
}

#[test]
fn the_top_bar_is_a_map_of_options_off_the_wire_when_unset() {
    let l = Layout::default();
    assert!(l.bar.is_empty());
    assert!(serde_json::to_value(&l).unwrap().get("bar").is_none());
    let l: Layout = serde_json::from_value(json!({"bar": {"seconds": false}})).unwrap();
    assert_eq!(l.bar["seconds"], json!(false));
}

#[test]
fn a_null_bar_is_no_bar_and_a_saved_choice_is_kept() {
    // `bar: null` and no bar both mean the top-bar widget's defaults (since W13: the date on,
    // the short weekday, no year); a layout that saved `date: false` keeps it, and writes it back.
    let l: Layout = serde_json::from_value(json!({"bar": null})).unwrap();
    assert!(l.bar.is_empty());
    assert!(serde_json::to_value(&l).unwrap().get("bar").is_none());
    let wire = json!({"bar": {"date": false}});
    let l: Layout = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(l.bar["date"], json!(false));
    assert_eq!(serde_json::to_value(&l).unwrap()["bar"], wire["bar"]);
}
