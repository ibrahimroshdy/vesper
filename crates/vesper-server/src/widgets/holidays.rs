//! Holidays (spec 2026-11-12-vesper-your-calendar), read and assembled per screen:
//!
//! - a country's public holidays from Nager.Date (`GET /api/v4/Holidays/{CC}/{year}`, docs at
//!   nagerholidays.com/api and its OpenAPI `openapi/community-v4.json`, read 2026-11-12): only
//!   ones of type `Public` the whole country has; a country it does not cover answers 204 with no body;
//! - the five Islamic days from Aladhan's Hijri calendar (`GET /v1/hToG/{DD-MM-YYYY}`, OpenAPI
//!   `v1/documentation/openapi/islamic-calendar/yaml`), "expected" because the moon can move them;
//! - the Christian days, worked out by `vesper_core::holidays`;
//! - market closures from the curated `closures.yaml`.
//!
//! Each read is one keyed fetch shared by every screen (`crate::data`); [`assemble`] makes a screen's
//! list from them and its layout.

use crate::cache::{iso, ok_widget};
use crate::http::Http;
use chrono::{DateTime, Datelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use vesper_core::holidays as core;
use vesper_types::{date_of, day_number, Holiday, HolidayKind, HolidaysPayload, WidgetData};

pub const NAGER: &str = "Nager.Date";
pub const ALADHAN: &str = "Aladhan";
/// Every country Nager.Date has public holidays for: `[{ countryCode, name }]`.
pub const NAGER_COUNTRIES: &str = "https://nagerholidays.com/api/v4/Countries/Available";
/// How far ahead a screen's list reaches, in days.
pub const AHEAD_DAYS: i64 = 400;

/// One country's public holidays for one year.
pub fn nager_url(country: &str, year: i32) -> String {
    format!("https://nagerholidays.com/api/v4/Holidays/{country}/{year}")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NagerDay {
    date: String,
    name: String,
    #[serde(default)]
    national_holiday: bool,
    /// The parts of the country that have the day, when not all of it: `GB-SCT`.
    #[serde(default)]
    subdivision_codes: Option<Vec<String>>,
    #[serde(default)]
    holiday_types: Vec<String>,
}

impl NagerDay {
    fn is_public(&self) -> bool {
        self.holiday_types.iter().any(|t| t == "Public")
    }

    fn parts(&self) -> &[String] {
        self.subdivision_codes.as_deref().unwrap_or_default()
    }
}

/// The days that are the country's though each entry is a part's own: the United Kingdom's New
/// Year's Day is listed as its four nations'. A date counts when its entries together name every
/// part the whole list does (two at least: one part alone says nothing of the rest), under the
/// name most of them use.
fn shared_days(days: &[NagerDay]) -> Vec<(&str, &str)> {
    let every: BTreeSet<&String> = days.iter().flat_map(NagerDay::parts).collect();
    let mut dates: BTreeMap<&str, Vec<&NagerDay>> = BTreeMap::new();
    for d in days.iter().filter(|d| d.is_public()) {
        dates.entry(&d.date).or_default().push(d);
    }
    dates.retain(|_, on| {
        let parts: BTreeSet<&String> = on.iter().flat_map(|d| d.parts()).collect();
        every.len() > 1 && parts == every && !on.iter().any(|d| d.national_holiday)
    });
    dates
        .into_iter()
        .filter_map(|(date, on)| {
            // The first of the largest: `max_by_key` alone takes the last.
            let most = on.iter().rev().max_by_key(|d| d.parts().len())?;
            Some((date, most.name.as_str()))
        })
        .collect()
}

/// A Nager.Date year as public holidays of `country`: national ones of type `Public` only (a
/// state's own day, an observance or a bank holiday is not the country's public holiday), the
/// days every part of it shares included.
pub fn parse_nager(body: &str, country: &str) -> Result<Vec<Holiday>, String> {
    let days: Vec<NagerDay> = serde_json::from_str(body)
        .map_err(|e| format!("Nager.Date response failed validation: {e}"))?;
    let mut named: Vec<(&str, &str)> = days
        .iter()
        .filter(|d| d.national_holiday && d.is_public())
        .map(|d| (d.date.as_str(), d.name.as_str()))
        .chain(shared_days(&days))
        .collect();
    named.sort_by_key(|(date, _)| *date);
    Ok(named
        .into_iter()
        .filter(|(date, _)| day_number(date).is_some())
        .map(|(date, name)| Holiday {
            date: date.to_owned(),
            days: 1,
            name: name.to_owned(),
            kind: HolidayKind::Public,
            countries: vec![country.to_owned()],
            exchange: None,
            expected: false,
        })
        .collect())
}

/// One country's read: whether Nager.Date covers it, and its holidays this year and next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicRead {
    pub country: String,
    pub covered: bool,
    pub items: Vec<Holiday>,
}

/// Read `country`'s public holidays for `years`. A 204 is "not covered", not an error.
pub async fn read_public(
    http: &dyn Http,
    country: &str,
    years: &[i32],
) -> Result<PublicRead, String> {
    let mut items = Vec::new();
    for y in years {
        let res = http.get(&nager_url(country, *y)).await?;
        match res.status {
            204 => {
                return Ok(PublicRead {
                    country: country.to_owned(),
                    covered: false,
                    items: Vec::new(),
                })
            }
            s if (200..300).contains(&s) => items.extend(parse_nager(&res.body, country)?),
            s => return Err(format!("Nager.Date responded {s} for {country} {y}")),
        }
    }
    Ok(PublicRead {
        country: country.to_owned(),
        covered: true,
        items,
    })
}

/// The keyed read of one country's public holidays, this year and next, stamped `t`.
pub async fn fetch_public(
    http: &dyn Http,
    country: &str,
    t: DateTime<Utc>,
) -> Result<WidgetData<Value>, String> {
    let y = t.year();
    let read = read_public(http, country, &[y, y + 1]).await?;
    ok_widget("holidays-public", NAGER, t, read)
}

/// Aladhan's Hijri to Gregorian conversion for one Hijri date.
pub fn htog_url(day: u32, month: u32, year: i64) -> String {
    format!("https://api.aladhan.com/v1/hToG/{day:02}-{month:02}-{year}")
}

/// The Gregorian date (`YYYY-MM-DD`) of an `hToG` answer.
pub fn parse_htog(body: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(body)
        .map_err(|e| format!("Aladhan response failed validation: {e}"))?;
    let d = v["data"]["gregorian"]["date"]
        .as_str()
        .ok_or("Aladhan response failed validation: no data.gregorian.date")?;
    // DD-MM-YYYY
    let p: Vec<&str> = d.split('-').collect();
    let iso = match p.as_slice() {
        [dd, mm, yyyy] if dd.len() == 2 && mm.len() == 2 && yyyy.len() == 4 => {
            format!("{yyyy}-{mm}-{dd}")
        }
        _ => return Err(format!("Aladhan gave a date it did not explain: {d:?}")),
    };
    day_number(&iso).ok_or_else(|| format!("Aladhan gave no real date: {d:?}"))?;
    Ok(iso)
}

/// The five Islamic days of the Hijri year `today` is in and of the next one.
pub async fn read_islamic(http: &dyn Http, today: &str) -> Result<Vec<Holiday>, String> {
    let h = core::hijri_year(today);
    let mut out = Vec::new();
    for year in [h, h + 1] {
        for (day, month, name) in core::ISLAMIC {
            let res = http.get(&htog_url(day, month, year)).await?;
            if !(200..300).contains(&res.status) {
                return Err(format!("Aladhan responded {}", res.status));
            }
            out.push(Holiday {
                date: parse_htog(&res.body)?,
                days: 1,
                name: name.to_owned(),
                kind: HolidayKind::Islamic,
                countries: Vec::new(),
                exchange: None,
                expected: true,
            });
        }
    }
    out.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(out)
}

/// The keyed read of the Islamic days, stamped `t`.
pub async fn fetch_islamic(http: &dyn Http, t: DateTime<Utc>) -> Result<WidgetData<Value>, String> {
    let today = t.format("%Y-%m-%d").to_string();
    ok_widget(
        "holidays-islamic",
        ALADHAN,
        t,
        read_islamic(http, &today).await?,
    )
}

#[derive(Deserialize)]
struct Closure {
    exchange: String,
    date: String,
    #[serde(default = "one")]
    days: u32,
    name: String,
}

fn one() -> u32 {
    1
}

/// Every curated closure (`closures.yaml`), as market holidays.
pub fn closures() -> Vec<Holiday> {
    let list: Vec<Closure> =
        serde_yaml::from_str(include_str!("../closures.yaml")).unwrap_or_default();
    list.into_iter()
        .map(|c| Holiday {
            date: c.date,
            days: c.days.max(1),
            name: c.name,
            kind: HolidayKind::Market,
            countries: Vec::new(),
            exchange: Some(c.exchange),
            expected: false,
        })
        .collect()
}

/// The years each exchange's closures are curated for, for the panel to say ("EGX 2026 only").
pub fn closure_years() -> BTreeMap<String, Vec<i32>> {
    let mut out: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    for c in closures() {
        let y: i32 = c.date[..4].parse().unwrap_or(0);
        let ex = c.exchange.unwrap_or_default();
        let years = out.entry(ex).or_default();
        if !years.contains(&y) {
            years.push(y);
        }
    }
    out
}

/// The exchange a board's market trades on (`markets::BOARD`'s words): US quotes and NYSE, EGX.
pub fn exchange_of_market(market: &str) -> Option<&'static str> {
    match market {
        "US" => Some("NYSE"),
        "EGX" => Some("EGX"),
        _ => None,
    }
}

/// What one screen's list is made of.
pub struct Parts<'a> {
    /// `YYYY-MM-DD` at the layout's place.
    pub today: &'a str,
    pub public: bool,
    pub islamic: bool,
    pub christian: bool,
    pub markets: bool,
    /// Each country with its read, if there is one yet.
    pub countries: Vec<(String, Option<WidgetData<Value>>)>,
    pub islamic_read: Option<WidgetData<Value>>,
    /// The exchanges on the layout's boards.
    pub exchanges: Vec<&'static str>,
    pub now: DateTime<Utc>,
}

/// One screen's holidays: every kind it asks for, merged (`vesper_core::holidays::merge`), from
/// yesterday to `AHEAD_DAYS` ahead. As old as its oldest read and stale when any read is; the
/// countries without a list are named in `missing`.
pub fn assemble(p: Parts) -> WidgetData<Value> {
    let mut items: Vec<Holiday> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut sources: Vec<&str> = Vec::new();
    let mut oldest: Option<String> = None;
    let mut stale = false;
    let mut error: Option<String> = None;
    let mut seen = |w: &WidgetData<Value>, src: &'static str, sources: &mut Vec<&str>| {
        if oldest.as_ref().is_none_or(|o| w.updated_at < *o) {
            oldest = Some(w.updated_at.clone());
        }
        if w.stale {
            stale = true;
            if error.is_none() {
                error = w.error.clone();
            }
        }
        if !sources.contains(&src) {
            sources.push(src);
        }
    };
    if p.public {
        for (country, read) in &p.countries {
            let parsed = read
                .as_ref()
                .filter(|w| !w.payload.is_null())
                .and_then(|w| serde_json::from_value::<PublicRead>(w.payload.clone()).ok());
            if let Some(w) = read.as_ref() {
                seen(w, NAGER, &mut sources);
            }
            match parsed {
                Some(r) if r.covered => items.extend(r.items),
                _ => missing.push(country.clone()),
            }
        }
    }
    if p.islamic {
        if let Some(w) = p.islamic_read.as_ref() {
            seen(w, ALADHAN, &mut sources);
            if let Ok(list) = serde_json::from_value::<Vec<Holiday>>(w.payload.clone()) {
                items.extend(list);
            }
        }
    }
    let year: i32 = p
        .today
        .get(..4)
        .and_then(|y| y.parse().ok())
        .unwrap_or(1970);
    if p.christian {
        for y in [year, year + 1] {
            items.extend(core::christian(y));
        }
    }
    if p.markets {
        items.extend(closures().into_iter().filter(|c| {
            c.exchange
                .as_deref()
                .is_some_and(|e| p.exchanges.contains(&e))
        }));
        for e in &p.exchanges {
            let src = match *e {
                "NYSE" => "nyse.com",
                _ => "egx.com.eg",
            };
            if !sources.contains(&src) {
                sources.push(src);
            }
        }
    }
    let today = day_number(p.today).unwrap_or(0);
    let (from, to) = (date_of(today - 1), date_of(today + AHEAD_DAYS));
    let items: Vec<Holiday> = core::merge(items)
        .into_iter()
        .filter(|h| h.last() >= from && h.date <= to)
        .collect();
    let payload = HolidaysPayload {
        today: p.today.to_owned(),
        items,
        missing,
    };
    let source = if sources.is_empty() {
        "Vesper".to_owned()
    } else {
        sources.join(", ")
    };
    // Nothing read (only days worked out here): as of this minute, so a still frame drawn from
    // it keeps its tag for the minute (`render::still_etag`).
    let minute =
        DateTime::from_timestamp(p.now.timestamp().div_euclid(60) * 60, 0).unwrap_or(p.now);
    WidgetData {
        id: "holidays".into(),
        ok: !stale,
        updated_at: oldest.unwrap_or_else(|| iso(minute)),
        source,
        stale,
        error,
        payload: serde_json::to_value(payload).unwrap_or(Value::Null),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::fake::FakeHttp;
    use crate::http::HttpResponse;

    const EG_2026: &str = include_str!("../../fixtures/nager-holidays-eg-2026.json");
    const EG_2027: &str = include_str!("../../fixtures/nager-holidays-eg-2027.json");
    const US_2026: &str = include_str!("../../fixtures/nager-holidays-us-2026.json");

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn the_urls_are_the_documented_ones() {
        assert_eq!(
            nager_url("EG", 2026),
            "https://nagerholidays.com/api/v4/Holidays/EG/2026"
        );
        assert_eq!(
            htog_url(1, 10, 1448),
            "https://api.aladhan.com/v1/hToG/01-10-1448"
        );
    }

    #[test]
    fn egypt_is_covered_and_only_national_public_days_count() {
        // Recorded 2026-11-12 from nagerholidays.com/api/v4/Holidays/EG/2026.
        let eg = parse_nager(EG_2026, "EG").unwrap();
        assert_eq!(eg.len(), 15);
        assert_eq!(
            (eg[0].date.as_str(), eg[0].name.as_str()),
            ("2026-01-07", "Christmas Day (Orthodox)")
        );
        assert!(eg
            .iter()
            .all(|h| h.countries == ["EG"] && h.kind == HolidayKind::Public));
        // Nager.Date's Egypt has no Eid al-Fitr in 2026 and neither Eid in 2027: the Islamic kind
        // fills that gap.
        assert!(!eg.iter().any(|h| h.name.contains("Fitr")));
        let eg27 = parse_nager(EG_2027, "EG").unwrap();
        assert_eq!(eg27.len(), 10);
        assert!(!eg27.iter().any(|h| h.name.contains("Eid")));
        // The US list has state-only days (Good Friday, Lincoln's Birthday) and bank-only ones:
        // left out.
        let us = parse_nager(US_2026, "US").unwrap();
        let names: Vec<&str> = us.iter().map(|h| h.name.as_str()).collect();
        assert!(names.contains(&"Thanksgiving Day") && names.contains(&"Christmas Day"));
        assert!(!names.contains(&"Good Friday") && !names.contains(&"Lincoln's Birthday"));
        assert!(!names.contains(&"Columbus Day"));
    }

    /// Nager.Date lists a day the four nations of the United Kingdom share as each nation's own.
    #[test]
    fn a_day_every_part_of_the_country_has_is_the_countrys() {
        let day = |date: &str, name: &str, parts: &[&str]| {
            serde_json::json!({
                "date": date, "name": name, "countryCode": "GB",
                "nationalHoliday": parts.is_empty(),
                "subdivisionCodes": (!parts.is_empty()).then_some(parts),
                "holidayTypes": ["Public"],
            })
        };
        let gb = |days: &[Value]| -> Vec<(String, String)> {
            parse_nager(&serde_json::to_string(days).unwrap(), "GB")
                .unwrap()
                .into_iter()
                .map(|h| (h.date, h.name))
                .collect()
        };
        let own = |v: &[(&str, &str)]| -> Vec<(String, String)> {
            v.iter()
                .map(|(d, n)| (d.to_string(), n.to_string()))
                .collect()
        };
        let all = ["GB-ENG", "GB-NIR", "GB-SCT", "GB-WLS"];
        let list = [
            day("2027-01-01", "New Year's Day", &all),
            day("2027-01-02", "2 January", &["GB-SCT"]),
            day("2027-03-17", "Saint Patrick's Day", &["GB-NIR"]),
            day("2027-03-26", "Good Friday", &[]),
            day(
                "2027-03-29",
                "Easter Monday",
                &["GB-ENG", "GB-NIR", "GB-WLS"],
            ),
            day("2027-12-25", "Christmas Day", &[]),
            // Two names for one day: the one most of the country has.
            day("2027-12-26", "St. Stephen's Day", &["GB-NIR"]),
            day("2027-12-26", "Boxing Day", &["GB-ENG", "GB-SCT", "GB-WLS"]),
        ];
        assert_eq!(
            gb(&list),
            own(&[
                ("2027-01-01", "New Year's Day"),
                ("2027-03-26", "Good Friday"),
                ("2027-12-25", "Christmas Day"),
                ("2027-12-26", "Boxing Day"),
            ])
        );
        // The whole country's own entry wins over its parts', and is said once.
        let both = [
            day("2027-12-26", "St. Stephen's Day", &all),
            day("2027-12-26", "Boxing Day", &[]),
        ];
        assert_eq!(gb(&both), own(&[("2027-12-26", "Boxing Day")]));
        // One part alone in the list is no country.
        let one = [day("2027-01-02", "2 January", &["GB-SCT"])];
        assert!(gb(&one).is_empty());
    }

    #[test]
    fn a_renamed_field_is_a_validation_error() {
        let e = parse_nager(&EG_2026.replace("\"date\"", "\"day\""), "EG").unwrap_err();
        assert!(
            e.starts_with("Nager.Date response failed validation"),
            "{e}"
        );
    }

    #[tokio::test]
    async fn a_country_nager_does_not_cover_is_said_not_invented() {
        // Saudi Arabia answered 204 with no body on 2026-11-12.
        let http = FakeHttp::new(|_| {
            Ok(HttpResponse {
                status: 204,
                body: String::new(),
            })
        });
        let r = read_public(&http, "SA", &[2026, 2027]).await.unwrap();
        assert_eq!((r.covered, r.items.len()), (false, 0));
        let err = read_public(&FakeHttp::status(503), "EG", &[2026])
            .await
            .unwrap_err();
        assert_eq!(err, "Nager.Date responded 503 for EG 2026");
    }

    #[tokio::test]
    async fn a_countrys_read_asks_for_this_year_and_the_next() {
        let http = FakeHttp::new(|u| {
            Ok(HttpResponse {
                status: 200,
                body: if u.ends_with("2026") {
                    EG_2026
                } else {
                    EG_2027
                }
                .to_owned(),
            })
        });
        let w = fetch_public(&http, "EG", at("2026-11-12T10:00:00Z"))
            .await
            .unwrap();
        assert_eq!(
            http.requested(),
            [nager_url("EG", 2026), nager_url("EG", 2027)]
        );
        assert_eq!(
            (w.id.as_str(), w.source.as_str()),
            ("holidays-public", "Nager.Date")
        );
        let r: PublicRead = serde_json::from_value(w.payload).unwrap();
        assert_eq!(r.items.len(), 25);
    }

    #[tokio::test]
    async fn the_islamic_days_come_from_their_hijri_dates() {
        // Recorded 2026-11-12 from api.aladhan.com/v1/hToG/<date>.
        let http = FakeHttp::new(|u| {
            let body = match u.rsplit('/').next().unwrap() {
                "01-01-1448" => include_str!("../../fixtures/aladhan-htog-01-01-1448.json"),
                "12-03-1448" => include_str!("../../fixtures/aladhan-htog-12-03-1448.json"),
                "01-09-1448" => include_str!("../../fixtures/aladhan-htog-01-09-1448.json"),
                "01-10-1448" => include_str!("../../fixtures/aladhan-htog-01-10-1448.json"),
                "10-12-1448" => include_str!("../../fixtures/aladhan-htog-10-12-1448.json"),
                "01-01-1449" => include_str!("../../fixtures/aladhan-htog-01-01-1449.json"),
                "12-03-1449" => include_str!("../../fixtures/aladhan-htog-12-03-1449.json"),
                "01-09-1449" => include_str!("../../fixtures/aladhan-htog-01-09-1449.json"),
                "01-10-1449" => include_str!("../../fixtures/aladhan-htog-01-10-1449.json"),
                "10-12-1449" => include_str!("../../fixtures/aladhan-htog-10-12-1449.json"),
                other => panic!("not recorded: {other}"),
            };
            Ok(HttpResponse {
                status: 200,
                body: body.to_owned(),
            })
        });
        let list = read_islamic(&http, "2026-11-12").await.unwrap();
        assert_eq!(http.requested().len(), 10);
        assert_eq!(http.requested()[0], htog_url(1, 9, 1448));
        assert_eq!(http.requested()[5], htog_url(1, 9, 1449));
        let dates = |n: &str| {
            list.iter()
                .filter(|h| h.name == n)
                .map(|h| h.date.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(dates("Ramadan begins"), ["2027-02-08", "2028-01-28"]);
        assert_eq!(dates("Eid al-Fitr"), ["2027-03-09", "2028-02-26"]);
        assert_eq!(dates("Eid al-Adha"), ["2027-05-16", "2028-05-05"]);
        assert_eq!(dates("Islamic New Year"), ["2026-06-16", "2027-06-06"]);
        assert_eq!(dates("Mawlid an-Nabi"), ["2026-08-25", "2027-08-14"]);
        assert!(list
            .iter()
            .all(|h| h.expected && h.kind == HolidayKind::Islamic));
        assert!(parse_htog("{}").is_err());
    }

    #[test]
    fn closures_are_the_curated_ones_and_egx_stops_at_2026() {
        let c = closures();
        assert_eq!(
            c.iter()
                .filter(|h| h.exchange.as_deref() == Some("NYSE"))
                .count(),
            20
        );
        let thanksgiving = c.iter().find(|h| h.date == "2026-11-26").unwrap();
        assert_eq!(thanksgiving.name, "Thanksgiving Day");
        let eid = c
            .iter()
            .find(|h| h.exchange.as_deref() == Some("EGX") && h.name == "Eid al-Adha")
            .unwrap();
        assert_eq!((eid.date.as_str(), eid.days), ("2026-05-26", 6));
        assert!(eid.covers("2026-05-31") && !eid.covers("2026-06-01"));
        let years = closure_years();
        assert_eq!(years["NYSE"], [2026, 2027]);
        assert_eq!(years["EGX"], [2026]);
        // Every row is a real date, and every name is plain text.
        assert!(c
            .iter()
            .all(|h| day_number(&h.date).is_some() && !h.name.is_empty()));
    }

    fn read(id: &str, src: &str, at: &str, payload: impl Serialize) -> WidgetData<Value> {
        WidgetData::ok(id, src, at, serde_json::to_value(payload).unwrap())
    }

    #[test]
    fn a_screens_list_merges_every_kind_inside_its_window() {
        let eg = PublicRead {
            country: "EG".into(),
            covered: true,
            items: [
                parse_nager(EG_2026, "EG").unwrap(),
                parse_nager(EG_2027, "EG").unwrap(),
            ]
            .concat(),
        };
        let islamic = vec![Holiday {
            date: "2027-05-16".into(),
            days: 1,
            name: "Eid al-Adha".into(),
            kind: HolidayKind::Islamic,
            countries: vec![],
            exchange: None,
            expected: true,
        }];
        let w = assemble(Parts {
            today: "2026-11-12",
            public: true,
            islamic: true,
            christian: true,
            markets: true,
            countries: vec![
                (
                    "EG".into(),
                    Some(read(
                        "holidays-public",
                        NAGER,
                        "2026-11-12T09:00:00.000Z",
                        &eg,
                    )),
                ),
                ("SA".into(), None),
            ],
            islamic_read: Some(read(
                "holidays-islamic",
                ALADHAN,
                "2026-11-12T08:00:00.000Z",
                &islamic,
            )),
            exchanges: vec!["NYSE"],
            now: at("2026-11-12T10:00:00Z"),
        });
        assert_eq!(w.id, "holidays");
        assert_eq!(
            w.updated_at, "2026-11-12T08:00:00.000Z",
            "as old as its oldest read"
        );
        assert_eq!(w.source, "Nager.Date, Aladhan, nyse.com");
        let p: HolidaysPayload = serde_json::from_value(w.payload).unwrap();
        assert_eq!(p.missing, ["SA"]);
        assert!(p.items.iter().all(|h| h.last().as_str() >= "2026-11-11"));
        let names: Vec<(&str, &str)> = p
            .items
            .iter()
            .take(4)
            .map(|h| (h.date.as_str(), h.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("2026-11-26", "Thanksgiving Day"),
                ("2026-12-25", "Christmas"),
                ("2026-12-25", "Christmas Day"),
                ("2027-01-01", "New Year's Day"),
            ]
        );
        assert_eq!(p.items[2].exchange.as_deref(), Some("NYSE"));
        // Egypt's Orthodox Christmas and Coptic Christmas are one item.
        let jan7 = p.items.iter().find(|h| h.date == "2027-01-07").unwrap();
        assert_eq!(
            (jan7.name.as_str(), jan7.countries.as_slice()),
            ("Coptic Christmas", &["EG".to_string()][..])
        );
        // The Eid from the Hijri calendar, expected.
        assert!(p
            .items
            .iter()
            .any(|h| h.name == "Eid al-Adha" && h.expected));
        // No EGX closures: EGX is not on this screen's boards.
        assert!(!p.items.iter().any(|h| h.exchange.as_deref() == Some("EGX")));
    }
}
