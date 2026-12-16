//! Your calendar (spec 2026-11-12-vesper-your-calendar): the daily rhythm, the prayer settings
//! and the holidays a layout asks for, on the wire and checked with dotted keys.

use serde_json::{json, Value};
use vesper_types::{
    method_for_country, Calendar, DataKey, HighLatitude, Holiday, HolidayKind, HolidaysPayload,
    Layout, Place, Rhythm, School, Spot, WidgetSet, PRAYER_METHODS,
};

fn key(f: impl FnOnce(&mut Layout)) -> String {
    let mut l = Layout::default();
    f(&mut l);
    l.validate().unwrap_err().key
}

#[test]
fn a_layout_without_a_calendar_reads_the_default_one() {
    let l: Layout = serde_json::from_value(json!({ "theme": "auto" })).unwrap();
    assert_eq!(l.calendar, Calendar::default());
    let c = &l.calendar;
    assert_eq!(c.rhythm, Rhythm::Prayer);
    assert_eq!(
        (c.instead.now.as_str(), c.instead.sky.as_str()),
        ("countdown", "countdown")
    );
    assert_eq!(c.prayer.method, None);
    assert_eq!(c.prayer.school, School::Standard);
    assert_eq!(c.prayer.high_latitude, HighLatitude::Auto);
    assert_eq!(c.hijri, None);
    assert!(c.holidays.countries.is_none());
    assert!(c.holidays.public && c.holidays.islamic && c.holidays.christian && c.holidays.markets);
}

#[test]
fn the_calendar_travels_in_camel_case() {
    let v = serde_json::to_value(Calendar::default()).unwrap();
    assert_eq!(
        v,
        json!({
            "rhythm": "prayer",
            "instead": { "now": "countdown", "sky": "countdown" },
            "prayer": { "method": null, "school": "standard", "highLatitude": "auto" },
            "hijri": null,
            "holidays": { "countries": null, "public": true, "islamic": true, "christian": true, "markets": true }
        })
    );
    let c: Calendar = serde_json::from_value(json!({
        "rhythm": "sun",
        "prayer": { "method": 3, "school": "hanafi", "highLatitude": "seventh" },
        "holidays": { "countries": ["GB", "EG"], "markets": false }
    }))
    .unwrap();
    assert_eq!(c.rhythm, Rhythm::Sun);
    assert_eq!(c.prayer.method, Some(3));
    assert_eq!(c.prayer.school, School::Hanafi);
    assert_eq!(c.prayer.high_latitude, HighLatitude::Seventh);
    assert_eq!(
        c.holidays.countries.as_deref(),
        Some(&["GB".to_string(), "EG".to_string()][..])
    );
    assert!(!c.holidays.markets && c.holidays.public);
}

#[test]
fn the_method_comes_from_the_country_unless_the_layout_picks_one() {
    // Ids from https://api.aladhan.com/v1/methods, read 2026-11-12.
    assert_eq!(method_for_country(Some("EG")), 5);
    assert_eq!(method_for_country(Some("US")), 2);
    assert_eq!(method_for_country(Some("CA")), 2);
    assert_eq!(method_for_country(Some("SA")), 4);
    assert_eq!(method_for_country(Some("TR")), 13);
    for europe in ["GB", "DE", "FR", "SE", "NL", "IT"] {
        assert_eq!(method_for_country(Some(europe)), 3, "{europe}");
    }
    assert_eq!(method_for_country(Some("JP")), 3);
    assert_eq!(method_for_country(None), 3);
    let mut c = Calendar::default();
    assert_eq!(c.method(Some("EG")), 5);
    c.prayer.method = Some(4);
    assert_eq!(c.method(Some("EG")), 4);
    assert!(!PRAYER_METHODS.contains(&6) && !PRAYER_METHODS.contains(&99));
    assert_eq!(PRAYER_METHODS.len(), 23);
}

#[test]
fn school_and_high_latitude_map_to_aladhans_parameters() {
    assert_eq!(School::Standard.param(), 0);
    assert_eq!(School::Hanafi.param(), 1);
    // 0: leave latitudeAdjustmentMethod out.
    assert_eq!(HighLatitude::Auto.param(30.04), 0);
    assert_eq!(HighLatitude::Auto.param(51.5), 3);
    assert_eq!(HighLatitude::Auto.param(-48.0), 3);
    assert_eq!(HighLatitude::Middle.param(30.0), 1);
    assert_eq!(HighLatitude::Seventh.param(30.0), 2);
    assert_eq!(HighLatitude::Angle.param(30.0), 3);
}

#[test]
fn the_hijri_date_follows_the_rhythm_unless_set() {
    let mut c = Calendar::default();
    assert!(c.hijri_on());
    c.rhythm = Rhythm::Sun;
    assert!(!c.hijri_on());
    c.hijri = Some(true);
    assert!(c.hijri_on());
    c.rhythm = Rhythm::Prayer;
    c.hijri = Some(false);
    assert!(!c.hijri_on());
}

#[test]
fn a_bad_calendar_names_its_dotted_key() {
    assert_eq!(
        key(|l| l.calendar.prayer.method = Some(6)),
        "calendar.prayer.method"
    );
    assert_eq!(
        key(|l| l.calendar.prayer.method = Some(99)),
        "calendar.prayer.method"
    );
    assert_eq!(
        key(|l| l.calendar.holidays.countries = Some(vec!["EG".into(), "eg".into()])),
        "calendar.holidays.countries[1]"
    );
    assert_eq!(
        key(|l| l.calendar.holidays.countries = Some(vec!["EG".into(), "EG".into()])),
        "calendar.holidays.countries[1]"
    );
    assert_eq!(
        key(|l| l.calendar.holidays.countries = Some(vec!["EGY".into()])),
        "calendar.holidays.countries[0]"
    );
    assert_eq!(
        key(|l| {
            l.calendar.holidays.countries = Some(
                ["EG", "GB", "US", "DE", "FR", "TR", "SA"]
                    .map(String::from)
                    .to_vec(),
            )
        }),
        "calendar.holidays.countries[6]"
    );
    assert_eq!(
        key(|l| l.calendar.instead.now = String::new()),
        "calendar.instead.now"
    );
    let mut ok = Layout::default();
    ok.calendar.prayer.method = Some(23);
    ok.calendar.holidays.countries = Some(vec![]);
    assert_eq!(ok.validate(), Ok(()));
}

#[test]
fn a_place_keeps_its_country_code_and_older_places_read_without_one() {
    let p: Place = serde_json::from_value(json!({
        "name": "London", "country": "United Kingdom", "lat": 51.5, "lon": -0.12, "zone": "Europe/London"
    }))
    .unwrap();
    assert_eq!(p.country_code, None);
    assert!(serde_json::to_value(&p)
        .unwrap()
        .get("countryCode")
        .is_none());
    let p = Place {
        country_code: Some("GB".into()),
        ..p
    };
    assert_eq!(serde_json::to_value(&p).unwrap()["countryCode"], "GB");
}

#[test]
fn prayer_keys_carry_the_settings_and_old_keys_read_as_the_defaults() {
    let k: DataKey = serde_json::from_value(json!({
        "source": "prayer", "at": { "lat": 30.05, "lon": 31.23 }, "method": 5
    }))
    .unwrap();
    assert_eq!(
        k,
        DataKey::Prayer {
            at: Spot::new(30.05, 31.23),
            method: 5,
            school: 0,
            latitude: 0
        }
    );
    let v = serde_json::to_value(DataKey::Holidays {
        country: "EG".into(),
    })
    .unwrap();
    assert_eq!(v, json!({ "source": "holidays", "country": "EG" }));
    assert_eq!(
        serde_json::to_value(DataKey::IslamicHolidays).unwrap(),
        json!({ "source": "islamicHolidays" })
    );
}

#[test]
fn the_holidays_payload_reads_into_the_widget_set() {
    let w: Value = json!([{
        "id": "holidays", "ok": true, "updatedAt": "2026-11-12T10:00:00.000Z",
        "source": "Nager.Date, Aladhan", "stale": false,
        "payload": {
            "today": "2026-11-12",
            "missing": ["SA"],
            "items": [
                { "date": "2026-11-26", "name": "Thanksgiving Day", "kind": "market", "exchange": "NYSE" },
                { "date": "2027-03-09", "name": "Eid al-Fitr", "kind": "islamic", "expected": true },
                { "date": "2026-05-27", "days": 5, "name": "Eid al-Adha", "kind": "public", "countries": ["EG"] }
            ]
        }
    }]);
    let set = WidgetSet::from_json(&w);
    let h: &HolidaysPayload = &set.holidays.as_ref().unwrap().payload;
    assert_eq!(h.missing, ["SA"]);
    assert_eq!(
        h.items[0],
        Holiday {
            date: "2026-11-26".into(),
            days: 1,
            name: "Thanksgiving Day".into(),
            kind: HolidayKind::Market,
            countries: vec![],
            exchange: Some("NYSE".into()),
            expected: false,
        }
    );
    assert!(h.items[1].expected);
    assert_eq!(h.items[2].days, 5);
    assert_eq!(h.items[2].kind, HolidayKind::Public);
    assert!(h.items[2].covers("2026-05-31") && !h.items[2].covers("2026-06-01"));
    assert!(h.items[0].covers("2026-11-26") && !h.items[0].covers("2026-11-25"));
}
