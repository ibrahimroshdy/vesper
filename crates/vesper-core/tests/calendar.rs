//! Your calendar in vesper-core: the place's country, the prayer key a layout asks for, the sun's
//! events, the Christian dates and how holidays from several sources become one list.

use vesper_core::calendar::{self, SunEvent};
use vesper_core::holidays;
use vesper_core::timez;
use vesper_types::{
    DataKey, HighLatitude, Holiday, HolidayKind, Layout, Place, Rhythm, School, Spot,
};

fn place(name: &str, lat: f64, lon: f64, zone: &str, cc: Option<&str>) -> Place {
    Place {
        name: name.into(),
        country: String::new(),
        admin: None,
        lat,
        lon,
        zone: zone.into(),
        country_code: cc.map(String::from),
    }
}

fn h(date: &str, name: &str, kind: HolidayKind, countries: &[&str]) -> Holiday {
    Holiday {
        date: date.into(),
        days: 1,
        name: name.into(),
        kind,
        countries: countries.iter().map(|c| c.to_string()).collect(),
        exchange: None,
        expected: kind == HolidayKind::Islamic,
    }
}

#[test]
fn countries_come_from_the_tz_database() {
    assert_eq!(calendar::country_name("EG"), Some("Egypt"));
    assert_eq!(calendar::country_name("GB"), Some("United Kingdom"));
    assert_eq!(calendar::country_name("XX"), None);
    assert_eq!(calendar::zone_country("Africa/Cairo"), Some("EG"));
    assert_eq!(calendar::zone_country("Europe/London"), Some("GB"));
    assert_eq!(calendar::zone_country("America/Toronto"), Some("CA"));
    assert_eq!(calendar::zone_country("Etc/UTC"), None);
    assert!(calendar::countries().len() > 240);
}

#[test]
fn the_places_country_is_its_code_else_its_zones() {
    let mut l = Layout::default();
    assert_eq!(calendar::place_country(&l).as_deref(), Some("EG"));
    l.home = Some(place("London", 51.5, -0.12, "Europe/London", None));
    assert_eq!(calendar::place_country(&l).as_deref(), Some("GB"));
    l.home = Some(place(
        "Gibraltar",
        36.1,
        -5.35,
        "Europe/Gibraltar",
        Some("GI"),
    ));
    assert_eq!(calendar::place_country(&l).as_deref(), Some("GI"));
    assert_eq!(calendar::holiday_countries(&l), ["GI"]);
    l.calendar.holidays.countries = Some(vec!["EG".into(), "GB".into()]);
    assert_eq!(calendar::holiday_countries(&l), ["EG", "GB"]);
}

#[test]
fn the_default_layout_asks_for_what_the_hub_always_did() {
    let l = Layout::default();
    assert_eq!(
        calendar::prayer_key(&l, None),
        Some(DataKey::Prayer {
            // The city of the home zone, as `widgets::home_spot` has it.
            at: Spot::new(30.05, 31.23),
            method: 5,
            school: 0,
            latitude: 0
        })
    );
}

#[test]
fn a_layout_in_europe_asks_with_its_countrys_method_and_a_high_latitude_rule() {
    let mut l = Layout {
        home: Some(place(
            "Stockholm",
            59.33,
            18.07,
            "Europe/Stockholm",
            Some("SE"),
        )),
        ..Layout::default()
    };
    let Some(DataKey::Prayer {
        method,
        school,
        latitude,
        ..
    }) = calendar::prayer_key(&l, None)
    else {
        panic!()
    };
    assert_eq!((method, school, latitude), (3, 0, 3));
    l.calendar.prayer.school = School::Hanafi;
    l.calendar.prayer.high_latitude = HighLatitude::Seventh;
    l.calendar.prayer.method = Some(12);
    let Some(DataKey::Prayer {
        method,
        school,
        latitude,
        ..
    }) = calendar::prayer_key(&l, None)
    else {
        panic!()
    };
    assert_eq!((method, school, latitude), (12, 1, 2));
    // A widget's own method still wins (layouts saved before the layout had one).
    let Some(DataKey::Prayer { method, .. }) = calendar::prayer_key(&l, Some(5)) else {
        panic!()
    };
    assert_eq!(method, 5);
}

#[test]
fn holiday_keys_follow_the_kinds_and_countries() {
    let mut l = Layout::default();
    assert_eq!(
        calendar::holiday_keys(&l),
        [
            DataKey::Holidays {
                country: "EG".into()
            },
            DataKey::IslamicHolidays
        ]
    );
    l.calendar.holidays.public = false;
    assert_eq!(calendar::holiday_keys(&l), [DataKey::IslamicHolidays]);
    l.calendar.holidays.islamic = false;
    assert!(calendar::holiday_keys(&l).is_empty());
}

#[test]
fn the_suns_day_runs_dawn_sunrise_golden_hour_sunset_dusk() {
    // Cairo, 12 November 2026.
    let tz = timez::zone("Africa/Cairo");
    let noon = 1_794_477_600.0; // 2026-11-12T10:00:00Z, 12:00 in Cairo
    let start = timez::day_start(noon, tz);
    let ev = calendar::sun_events(start, 30.0444, 31.2357);
    let names: Vec<&str> = ev.iter().map(|e| e.name).collect();
    assert_eq!(names, ["Dawn", "Sunrise", "Golden hour", "Sunset", "Dusk"]);
    assert!(ev.windows(2).all(|w| w[0].at < w[1].at));
    let hm = |t: f64| {
        let l = timez::local(t, tz);
        format!("{:02}:{:02}", l.h, l.m)
    };
    // Aladhan's Sunrise and Sunset for Cairo on 12-11-2026 (read 2026-11-12): 06:18 and 17:00.
    let sunrise = hm(ev[1].at);
    let sunset = hm(ev[3].at);
    assert!(
        ["06:17", "06:18", "06:19"].contains(&sunrise.as_str()),
        "{sunrise}"
    );
    assert!(
        ["16:59", "17:00", "17:01"].contains(&sunset.as_str()),
        "{sunset}"
    );
    // Golden hour starts a little under an hour before sunset in Cairo in November.
    let before = (ev[3].at - ev[2].at) / 60.0;
    assert!((20.0..60.0).contains(&before), "{before}");
    let SunEvent { name, .. } = calendar::next_sun(noon, tz, 30.0444, 31.2357).unwrap();
    assert_eq!(name, "Golden hour");
    let late = noon + 9.0 * 3600.0; // 21:00
    let next = calendar::next_sun(late, tz, 30.0444, 31.2357).unwrap();
    assert_eq!(next.name, "Sunrise");
    assert!(next.at > late && next.at - late < 12.0 * 3600.0);
    let left = calendar::daylight_left(noon, tz, 30.0444, 31.2357).unwrap();
    assert!((4.5 * 3600.0..5.5 * 3600.0).contains(&left), "{left}");
    assert_eq!(calendar::daylight_left(late, tz, 30.0444, 31.2357), None);
}

#[test]
fn easter_both_ways_against_published_dates() {
    // Western: NYSE's Good Fridays (nyse.com/trade/hours-calendars, read 2026-11-12) are the
    // Fridays before 2026-04-05, 2027-03-28 and 2028-04-16; the rest are the Gregorian computus.
    let western = [
        (2024, 3, 31),
        (2025, 4, 20),
        (2026, 4, 5),
        (2027, 3, 28),
        (2028, 4, 16),
        (2029, 4, 1),
        (2030, 4, 21),
    ];
    for (y, m, d) in western {
        assert_eq!(holidays::western_easter(y), (m, d), "{y}");
    }
    // Orthodox: EGX closed for Easter on 2026-04-12 and Nager.Date's Egyptian Easter Mondays are
    // 2026-04-13 and 2027-05-03.
    let orthodox = [
        (2024, 5, 5),
        (2025, 4, 20),
        (2026, 4, 12),
        (2027, 5, 2),
        (2028, 4, 16),
        (2029, 4, 8),
        (2030, 4, 28),
    ];
    for (y, m, d) in orthodox {
        assert_eq!(holidays::orthodox_easter(y), (m, d), "{y}");
    }
}

#[test]
fn the_christian_days_of_a_year() {
    let c = holidays::christian(2027);
    let got: Vec<(&str, &str)> = c
        .iter()
        .map(|h| (h.date.as_str(), h.name.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("2027-01-07", "Coptic Christmas"),
            ("2027-03-28", "Easter"),
            ("2027-05-02", "Orthodox Easter"),
            ("2027-12-25", "Christmas"),
        ]
    );
    // One Easter when both fall on the same Sunday.
    let c = holidays::christian(2028);
    let easters: Vec<&str> = c
        .iter()
        .filter(|h| h.name.contains("Easter"))
        .map(|h| h.name.as_str())
        .collect();
    assert_eq!(easters, ["Easter"]);
    assert!(c
        .iter()
        .all(|h| h.kind == HolidayKind::Christian && !h.expected));
}

#[test]
fn the_islamic_days_are_five_hijri_dates() {
    let days: Vec<(u32, u32, &str)> = holidays::ISLAMIC.to_vec();
    assert_eq!(
        days,
        [
            (1, 9, "Ramadan begins"),
            (1, 10, "Eid al-Fitr"),
            (10, 12, "Eid al-Adha"),
            (1, 1, "Islamic New Year"),
            (12, 3, "Mawlid an-Nabi"),
        ]
    );
    // 12 November 2026 is in 1448 (Aladhan: 1 Muharram 1448 was 16 June 2026).
    assert_eq!(holidays::hijri_year("2026-11-12"), 1448);
    assert_eq!(holidays::hijri_year("2026-07-01"), 1448);
    assert_eq!(holidays::hijri_year("2027-07-01"), 1449);
}

#[test]
fn consecutive_days_of_one_holiday_become_one_item() {
    let list = vec![
        h("2026-05-27", "Eid Al-Adha", HolidayKind::Public, &["EG"]),
        h("2026-05-28", "Eid Al-Adha", HolidayKind::Public, &["EG"]),
        h("2026-05-29", "Eid Al-Adha", HolidayKind::Public, &["EG"]),
        h(
            "2026-06-16",
            "Islamic New Year",
            HolidayKind::Public,
            &["EG"],
        ),
    ];
    let m = holidays::merge(list);
    assert_eq!(m.len(), 2);
    assert_eq!((m[0].date.as_str(), m[0].days), ("2026-05-27", 3));
}

#[test]
fn the_same_holiday_from_two_sources_is_one_item() {
    let list = vec![
        h("2026-12-25", "Christmas Day", HolidayKind::Public, &["US"]),
        h("2026-12-25", "Christmas Day", HolidayKind::Public, &["GB"]),
        h("2026-12-25", "Christmas", HolidayKind::Christian, &[]),
        h(
            "2027-01-07",
            "Christmas Day (Orthodox)",
            HolidayKind::Public,
            &["EG"],
        ),
        h(
            "2027-01-07",
            "Coptic Christmas",
            HolidayKind::Christian,
            &[],
        ),
        // Easter Monday is its own day, never merged into Easter.
        h("2027-05-03", "Easter Monday", HolidayKind::Public, &["EG"]),
        h("2027-05-02", "Orthodox Easter", HolidayKind::Christian, &[]),
        // The Islamic day a day off the country's own date: one item, the country's date.
        h(
            "2027-08-14",
            "Prophet Muhammad's Birthday (Tentative Date)",
            HolidayKind::Public,
            &["EG"],
        ),
        h("2027-08-13", "Mawlid an-Nabi", HolidayKind::Islamic, &[]),
        h("2027-05-16", "Eid al-Adha", HolidayKind::Islamic, &[]),
    ];
    let m = holidays::merge(list);
    let got: Vec<(&str, &str, Vec<String>, bool)> = m
        .iter()
        .map(|h| {
            (
                h.date.as_str(),
                h.name.as_str(),
                h.countries.clone(),
                h.expected,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "2026-12-25",
                "Christmas",
                vec!["GB".to_string(), "US".to_string()],
                false
            ),
            (
                "2027-01-07",
                "Coptic Christmas",
                vec!["EG".to_string()],
                false
            ),
            ("2027-05-02", "Orthodox Easter", vec![], false),
            ("2027-05-03", "Easter Monday", vec!["EG".to_string()], false),
            ("2027-05-16", "Eid al-Adha", vec![], true),
            ("2027-08-14", "Mawlid an-Nabi", vec!["EG".to_string()], true),
        ]
    );
    assert_eq!(m[0].kind, HolidayKind::Christian);
    assert_eq!(m[3].kind, HolidayKind::Public);
}

#[test]
fn a_rhythm_other_than_prayer_needs_no_prayer_times() {
    let mut l = Layout::default();
    let prayer = |l: &Layout| {
        vesper_core::widgets::needs(l)
            .iter()
            .any(|k| matches!(k, DataKey::Prayer { .. }))
    };
    assert!(prayer(&l));
    l.calendar.rhythm = Rhythm::Sun;
    // The Hijri date follows the rhythm: off with the sun, so nothing asks for prayer times.
    assert!(!prayer(&l));
    l.calendar.hijri = Some(true);
    assert!(prayer(&l), "the Hijri date comes with the prayer times");
    l.calendar.hijri = None;
    l.calendar.rhythm = Rhythm::Off;
    assert!(!prayer(&l));
}
