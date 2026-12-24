//! The prayer widget: Aladhan, keyless.
//!
//! The correctness trap is the date: Aladhan answers for a calendar DATE, and
//! the screen must ask for the date as the configured zone sees it, not the
//! host's. Asking for the UTC date at 01:00 Cairo would show yesterday's times,
//! which look entirely plausible and are entirely wrong.

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::config::PrayerCfg;
use crate::http::{pct, Http};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use vesper_types::{Hijri, PrayerMethod, PrayerPayload, Prayers, WidgetData};

#[derive(Deserialize)]
struct Timings {
    #[serde(rename = "Fajr")]
    fajr: String,
    #[serde(rename = "Dhuhr")]
    dhuhr: String,
    #[serde(rename = "Asr")]
    asr: String,
    #[serde(rename = "Maghrib")]
    maghrib: String,
    #[serde(rename = "Isha")]
    isha: String,
}
#[derive(Deserialize)]
struct En {
    en: String,
}
#[derive(Deserialize)]
struct Gregorian {
    date: String,
    weekday: En,
}
#[derive(Deserialize)]
struct HijriRaw {
    date: String,
    month: En,
    year: String,
}
#[derive(Deserialize)]
struct DateBlock {
    gregorian: Gregorian,
    hijri: HijriRaw,
}
#[derive(Deserialize)]
struct MethodRaw {
    id: u32,
    name: String,
}
#[derive(Deserialize)]
struct Meta {
    timezone: String,
    method: MethodRaw,
}
#[derive(Deserialize)]
struct Data {
    timings: Timings,
    date: DateBlock,
    meta: Meta,
}
#[derive(Deserialize)]
struct Response {
    code: u32,
    status: String,
    data: Data,
}

/// The `DD-MM-YYYY` date in `cfg.timezone` for an instant.
pub fn zoned_ddmmyyyy(t: DateTime<Utc>, cfg: &PrayerCfg) -> String {
    zoned_date(t, cfg.timezone.0)
}

/// The `DD-MM-YYYY` date in `zone` for an instant.
pub fn zoned_date(t: DateTime<Utc>, zone: Tz) -> String {
    t.with_timezone(&zone).format("%d-%m-%Y").to_string()
}

/// Aladhan's day endpoint for a point on the map (`/v1/timings/{date}` with `latitude`,
/// `longitude`, `method` and `timezonestring`, from its OpenAPI document
/// `https://api.aladhan.com/v1/documentation/openapi/prayer-times/yaml`, read 2026-11-12).
/// The answer has the same shape as `timingsByCity`.
///
/// `school` (0 standard, 1 Hanafi) and `latitude` (`latitudeAdjustmentMethod`: 1 middle of the
/// night, 2 one seventh, 3 angle based) are sent only when not 0, so the default asks exactly
/// what the hub always asked (Aladhan's own defaults are school 0 and angle based).
pub fn timings_at_url(
    lat: f64,
    lon: f64,
    (method, school, latitude): (u32, u8, u8),
    zone: &str,
    date_ddmmyyyy: &str,
) -> String {
    let mut url = format!(
        "https://api.aladhan.com/v1/timings/{date_ddmmyyyy}?latitude={lat}&longitude={lon}&method={method}"
    );
    if school != 0 {
        url.push_str(&format!("&school={school}"));
    }
    if latitude != 0 {
        url.push_str(&format!("&latitudeAdjustmentMethod={latitude}"));
    }
    url.push_str(&format!("&timezonestring={}", pct(zone)));
    url
}

/// One read of `url`, as the prayer widget's payload stamped `t`. Shared by the configured
/// widget and the hub's per-place reads.
pub async fn fetch(
    http: &dyn Http,
    url: &str,
    t: DateTime<Utc>,
) -> Result<WidgetData<Value>, String> {
    let res = http.get(url).await?;
    if !(200..300).contains(&res.status) {
        return Err(format!("Aladhan responded {}", res.status));
    }
    ok_widget("prayer", "Aladhan", t, parse_timings(&res.body)?)
}

/// Aladhan's day endpoint for a date. Exposed so a test can assert the request.
pub fn timings_url(cfg: &PrayerCfg, date_ddmmyyyy: &str) -> String {
    format!(
        "https://api.aladhan.com/v1/timingsByCity/{date_ddmmyyyy}?city={}&country={}&method={}",
        pct(&cfg.city),
        pct(&cfg.country),
        cfg.method
    )
}

pub fn parse_timings(body: &str) -> Result<PrayerPayload, String> {
    let r: Response = serde_json::from_str(body)
        .map_err(|e| format!("Aladhan response failed validation: {e}"))?;
    let _ = (r.code, r.status);
    let (t, d, m) = (r.data.timings, r.data.date, r.data.meta);
    Ok(PrayerPayload {
        // The date Aladhan actually answered for, so a request/answer mismatch is visible.
        date: d.gregorian.date,
        weekday: d.gregorian.weekday.en,
        hijri: Hijri {
            date: d.hijri.date,
            month: d.hijri.month.en,
            year: d.hijri.year,
        },
        // Sunrise is deliberately absent: it is not a prayer.
        prayers: Prayers {
            fajr: t.fajr,
            dhuhr: t.dhuhr,
            asr: t.asr,
            maghrib: t.maghrib,
            isha: t.isha,
        },
        method: PrayerMethod {
            id: m.method.id,
            name: m.method.name,
        },
        timezone: m.timezone,
    })
}

pub fn widget(cfg: PrayerCfg, http: Arc<dyn Http>, now: Clock) -> WidgetDef {
    // Prayer times are fixed for a day: an hour is plenty, and a new day's are asked for at once.
    let day = cfg.timezone.0;
    WidgetDef::new("prayer", "Aladhan", Duration::from_secs(3600), move || {
        let (cfg, http, now) = (cfg.clone(), http.clone(), now.clone());
        async move {
            let t = now();
            fetch(&*http, &timings_url(&cfg, &zoned_ddmmyyyy(t, &cfg)), t).await
        }
    })
    .daily(day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Zone;
    use crate::http::fake::FakeHttp;
    use chrono_tz::Tz;

    const ALADHAN: &str = include_str!("../../fixtures/aladhan-cairo.json");

    fn cfg() -> PrayerCfg {
        PrayerCfg {
            city: "Cairo".into(),
            country: "Egypt".into(),
            timezone: Zone(Tz::Africa__Cairo),
            method: 5,
        }
    }
    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn asks_for_the_zone_date_not_the_utc_date() {
        // 22:30 UTC on the 17th is already 01:30 on the 18th in Cairo (UTC+3).
        assert_eq!(
            zoned_ddmmyyyy(at("2026-10-17T22:30:00Z"), &cfg()),
            "18-10-2026"
        );
        assert_eq!(
            zoned_ddmmyyyy(at("2026-10-18T20:30:00Z"), &cfg()),
            "18-10-2026"
        );
    }

    #[test]
    fn builds_the_timings_by_city_url() {
        assert_eq!(
            timings_url(&cfg(), "18-10-2026"),
            "https://api.aladhan.com/v1/timingsByCity/18-10-2026?city=Cairo&country=Egypt&method=5"
        );
        let mut c = cfg();
        c.city = "New York".into();
        assert!(timings_url(&c, "18-10-2026").contains("city=New%20York"));
    }

    #[test]
    fn by_coordinates_asks_for_the_date_in_the_places_zone() {
        // 23:30 UTC on the 11th is still the 11th in London (UTC+0) and already the 12th in Cairo.
        let t = at("2026-11-11T23:30:00Z");
        assert_eq!(zoned_date(t, chrono_tz::Europe::London), "11-11-2026");
        assert_eq!(zoned_date(t, chrono_tz::Africa::Cairo), "12-11-2026");
        assert_eq!(
            timings_at_url(51.5085, -0.1257, (5, 0, 0), "Europe/London", "11-11-2026"),
            "https://api.aladhan.com/v1/timings/11-11-2026?latitude=51.5085&longitude=-0.1257&method=5&timezonestring=Europe%2FLondon"
        );
        // The Asr school and the high-latitude rule, as the OpenAPI document names them.
        assert_eq!(
            timings_at_url(59.3293, 18.0686, (3, 1, 2), "Europe/Stockholm", "12-11-2026"),
            "https://api.aladhan.com/v1/timings/12-11-2026?latitude=59.3293&longitude=18.0686&method=3&school=1&latitudeAdjustmentMethod=2&timezonestring=Europe%2FStockholm"
        );
    }

    #[test]
    fn a_by_coordinates_answer_maps_like_a_by_city_one() {
        // Recorded 2026-11-12 from /v1/timings/12-11-2026?latitude=51.5085&longitude=-0.1257&method=5.
        let p = parse_timings(include_str!("../../fixtures/aladhan-london-coords.json")).unwrap();
        assert_eq!(
            (p.date.as_str(), p.timezone.as_str()),
            ("12-11-2026", "Europe/London")
        );
        assert_eq!(
            (p.prayers.fajr.as_str(), p.prayers.isha.as_str()),
            ("05:07", "18:08")
        );
        assert_eq!(p.method.id, 5);
    }

    #[test]
    fn a_hanafi_one_seventh_answer_maps_like_any_other() {
        // Recorded 2026-11-12 from /v1/timings/12-11-2026?latitude=59.3293&longitude=18.0686
        // &method=3&school=1&latitudeAdjustmentMethod=2 (meta: HANAFI, ONE_SEVENTH).
        let p = parse_timings(include_str!(
            "../../fixtures/aladhan-stockholm-hanafi-seventh.json"
        ))
        .unwrap();
        assert_eq!(
            (
                p.prayers.fajr.as_str(),
                p.prayers.asr.as_str(),
                p.prayers.isha.as_str()
            ),
            ("05:16", "13:36", "17:46")
        );
        assert_eq!((p.method.id, p.timezone.as_str()), (3, "Europe/Stockholm"));
    }

    #[test]
    fn maps_the_recorded_response() {
        let p = parse_timings(ALADHAN).unwrap();
        assert_eq!(p.date, "18-10-2026");
        assert_eq!(p.weekday, "Sunday");
        assert_eq!(
            (
                p.hijri.date.as_str(),
                p.hijri.month.as_str(),
                p.hijri.year.as_str()
            ),
            ("07-05-1448", "Jumādá al-ūlá", "1448")
        );
        assert_eq!(
            p.prayers,
            Prayers {
                fajr: "05:32".into(),
                dhuhr: "12:40".into(),
                asr: "15:55".into(),
                maghrib: "18:21".into(),
                isha: "19:39".into()
            }
        );
        assert_eq!(
            (p.method.id, p.method.name.as_str()),
            (5, "Egyptian General Authority of Survey")
        );
        assert_eq!(p.timezone, "Africa/Cairo");
    }

    #[test]
    fn exactly_the_five_prayers_never_sunrise() {
        let v = serde_json::to_value(parse_timings(ALADHAN).unwrap()).unwrap();
        let keys: Vec<_> = v["prayers"].as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys.len(), 5);
        assert!(!keys.contains(&"Sunrise".to_owned()));
    }

    #[test]
    fn a_renamed_field_is_a_validation_error_not_a_blank_tile() {
        let e = parse_timings(&ALADHAN.replace("\"Dhuhr\"", "\"Zuhr\"")).unwrap_err();
        assert!(e.starts_with("Aladhan response failed validation"), "{e}");
    }

    #[tokio::test]
    async fn widget_requests_the_zone_date_and_tags_source_and_time() {
        let http = FakeHttp::ok(ALADHAN);
        let t = at("2026-10-17T22:30:00Z");
        let def = widget(cfg(), Arc::new(http.clone()), Arc::new(move || t));
        let d = (def.fetch)().await.unwrap();
        assert_eq!(http.requested(), ["https://api.aladhan.com/v1/timingsByCity/18-10-2026?city=Cairo&country=Egypt&method=5"]);
        assert_eq!(
            (d.source.as_str(), d.updated_at.as_str()),
            ("Aladhan", "2026-10-17T22:30:00.000Z")
        );
        assert_eq!(d.payload["prayers"]["Fajr"], "05:32");
        assert_eq!(def.refresh, Duration::from_secs(3600));
    }

    #[tokio::test]
    async fn non_2xx_is_an_error_the_cache_marks_stale() {
        let def = widget(
            cfg(),
            Arc::new(FakeHttp::status(503)),
            crate::cache::system_clock(),
        );
        assert_eq!((def.fetch)().await.unwrap_err(), "Aladhan responded 503");
    }
}
