//! The weather widget: Open-Meteo, keyless. One request carries the current
//! conditions, the hourly line and today's high/low (v2).
//!
//! The response is parsed strictly for the v1 fields: a field Open-Meteo
//! renames or drops becomes a stale read that keeps the last good payload,
//! never a tile showing a value the upstream did not return. The v2 additions
//! (`hourly`, `highC`/`lowC`) are lenient: if they are missing or malformed
//! they are omitted, and the v1 fields still serve.

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::config::WeatherCfg;
use crate::http::{pct, Http};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use vesper_types::{
    HourlyPoint, RainUnit, Units, WeatherPayload, WeatherUnits, WidgetData, WindUnit,
};

#[derive(Deserialize)]
struct Current {
    time: String,
    temperature_2m: f64,
    relative_humidity_2m: f64,
    apparent_temperature: f64,
    is_day: u32,
    precipitation: f64,
    weather_code: u32,
    wind_speed_10m: f64,
}

#[derive(Deserialize)]
struct CurrentUnits {
    temperature_2m: String,
    relative_humidity_2m: String,
    precipitation: String,
    wind_speed_10m: String,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<String>,
    temperature_2m: Vec<Option<f64>>,
    #[serde(default)]
    weather_code: Vec<Option<u32>>,
}

#[derive(Deserialize)]
struct Daily {
    time: Vec<String>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
}

fn lenient<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    Ok(Option::<serde_json::Value>::deserialize(d)?.and_then(|v| serde_json::from_value(v).ok()))
}

#[derive(Deserialize)]
struct Response {
    latitude: f64,
    longitude: f64,
    timezone: String,
    current_units: CurrentUnits,
    current: Current,
    #[serde(default, deserialize_with = "lenient")]
    hourly: Option<Hourly>,
    #[serde(default, deserialize_with = "lenient")]
    daily: Option<Daily>,
}

/// The one request Open-Meteo answers for current + hourly + daily. Exposed so
/// a test can assert the request.
pub fn forecast_url(cfg: &WeatherCfg) -> String {
    forecast_url_at(
        cfg.latitude,
        cfg.longitude,
        cfg.timezone.0.name(),
        Units::default(),
    )
}

/// The same request for any place, with wind and rain in `units` (Open-Meteo's
/// `wind_speed_unit` kmh or mph, `precipitation_unit` mm or inch, read from its docs
/// 2026-11-12). Temperature stays Celsius: the screen converts it itself.
pub fn forecast_url_at(lat: f64, lon: f64, zone: &str, units: Units) -> String {
    let wind = match units.wind {
        WindUnit::Kmh => "kmh",
        WindUnit::Mph => "mph",
    };
    let rain = match units.rain {
        RainUnit::Mm => "mm",
        RainUnit::In => "inch",
    };
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,wind_speed_10m\
&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&forecast_days=2\
&temperature_unit=celsius&wind_speed_unit={wind}&precipitation_unit={rain}&timezone={}",
        pct(zone)
    )
}

/// One read of `url`, as the weather widget's payload. Shared by the configured widget and the
/// hub's per-place reads.
pub async fn fetch(http: &dyn Http, url: &str, now: &Clock) -> Result<WidgetData<Value>, String> {
    let res = http.get(url).await?;
    if !(200..300).contains(&res.status) {
        return Err(format!("Open-Meteo responded {}", res.status));
    }
    ok_widget("weather", "Open-Meteo", now(), parse_forecast(&res.body)?)
}

const HOURS: usize = 24;

/// The next 24 hours starting at the current hour. `current_time` is the
/// local `YYYY-MM-DDTHH:MM` Open-Meteo stamped on the current block. Stops at
/// the first missing temperature rather than bridging a gap.
fn hourly_from(current_time: &str, h: &Hourly) -> Option<Vec<HourlyPoint>> {
    let hour_key = format!("{}:00", current_time.get(..13)?);
    let start = h.time.iter().position(|t| *t == hour_key)?;
    let out: Vec<HourlyPoint> = h
        .time
        .iter()
        .enumerate()
        .skip(start)
        .take(HOURS)
        .map_while(|(i, t)| {
            Some(HourlyPoint {
                time: t.clone(),
                temperature_c: (*h.temperature_2m.get(i)?)?,
                weather_code: h.weather_code.get(i).copied().flatten(),
            })
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// Today's (high, low): the daily row whose date is the current local date.
fn high_low(current_time: &str, d: &Daily) -> Option<(f64, f64)> {
    let today = current_time.get(..10)?;
    let i = d.time.iter().position(|t| t == today)?;
    Some((
        (*d.temperature_2m_max.get(i)?)?,
        (*d.temperature_2m_min.get(i)?)?,
    ))
}

pub fn parse_forecast(body: &str) -> Result<WeatherPayload, String> {
    let r: Response = serde_json::from_str(body)
        .map_err(|e| format!("Open-Meteo response failed validation: {e}"))?;
    let hourly = r
        .hourly
        .as_ref()
        .and_then(|h| hourly_from(&r.current.time, h));
    let hl = r.daily.as_ref().and_then(|d| high_low(&r.current.time, d));
    let c = &r.current;
    Ok(WeatherPayload {
        latitude: r.latitude,
        longitude: r.longitude,
        timezone: r.timezone,
        temperature_c: c.temperature_2m,
        humidity_pct: c.relative_humidity_2m,
        apparent_c: c.apparent_temperature,
        is_day: c.is_day == 1,
        precipitation_mm: c.precipitation,
        weather_code: c.weather_code,
        wind_kmh: c.wind_speed_10m,
        units: WeatherUnits {
            temperature: r.current_units.temperature_2m,
            humidity: r.current_units.relative_humidity_2m,
            precipitation: r.current_units.precipitation,
            wind: r.current_units.wind_speed_10m,
        },
        hourly,
        high_c: hl.map(|x| x.0),
        low_c: hl.map(|x| x.1),
    })
}

pub fn widget(cfg: WeatherCfg, http: Arc<dyn Http>, now: Clock) -> WidgetDef {
    // Ten minutes: the sky does not move faster on a screen, and every request is
    // one the Pi does not have to make.
    WidgetDef::new(
        "weather",
        "Open-Meteo",
        Duration::from_secs(600),
        move || {
            let (url, http, now) = (forecast_url(&cfg), http.clone(), now.clone());
            async move { fetch(&*http, &url, &now).await }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::system_clock;
    use crate::config::Zone;
    use crate::http::fake::FakeHttp;
    use chrono_tz::Tz;

    const V1: &str = include_str!("../../fixtures/open-meteo-current.json");
    const V2: &str = include_str!("../../fixtures/open-meteo-v2.json");

    fn cfg() -> WeatherCfg {
        WeatherCfg {
            name: None,
            latitude: 30.0444,
            longitude: 31.2357,
            timezone: Zone(Tz::Africa__Cairo),
        }
    }

    #[test]
    fn requests_current_hourly_and_daily_in_one_call() {
        let u = forecast_url(&cfg());
        assert!(u.starts_with(
            "https://api.open-meteo.com/v1/forecast?latitude=30.0444&longitude=31.2357"
        ));
        for part in [
            "current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,wind_speed_10m",
            "hourly=temperature_2m,weather_code",
            "daily=temperature_2m_max,temperature_2m_min",
            "forecast_days=2",
            "temperature_unit=celsius",
            "wind_speed_unit=kmh",
            "precipitation_unit=mm",
            "timezone=Africa%2FCairo",
        ] {
            assert!(u.contains(part), "missing {part} in {u}");
        }
    }

    #[test]
    fn the_request_follows_the_units_and_the_place() {
        use vesper_types::{RainUnit, Units, WindUnit};
        let u = forecast_url_at(
            51.5085,
            -0.1257,
            "Europe/London",
            Units {
                wind: WindUnit::Mph,
                rain: RainUnit::In,
            },
        );
        assert!(u.starts_with(
            "https://api.open-meteo.com/v1/forecast?latitude=51.5085&longitude=-0.1257"
        ));
        for part in [
            "temperature_unit=celsius",
            "wind_speed_unit=mph",
            "precipitation_unit=inch",
            "timezone=Europe%2FLondon",
        ] {
            assert!(u.contains(part), "missing {part} in {u}");
        }
        // The default units are what the config's widget has always asked for.
        assert_eq!(
            forecast_url_at(30.0444, 31.2357, "Africa/Cairo", Units::default()),
            forecast_url(&cfg())
        );
    }

    #[test]
    fn the_payload_records_the_units_the_upstream_answered_in() {
        // Recorded 2026-11-12 for London with wind_speed_unit=mph&precipitation_unit=inch.
        let p = parse_forecast(include_str!(
            "../../fixtures/open-meteo-london-mph-inch.json"
        ))
        .unwrap();
        assert_eq!(p.timezone, "Europe/London");
        assert_eq!(
            (p.units.wind.as_str(), p.units.precipitation.as_str()),
            ("mp/h", "inch")
        );
        assert_eq!(
            p.wind_kmh, 5.6,
            "the number is in the unit the payload names"
        );
    }

    #[test]
    fn maps_the_recorded_v1_response_field_for_field() {
        let p = parse_forecast(V1).unwrap();
        assert_eq!(
            (p.latitude, p.longitude, p.timezone.as_str()),
            (30.02866, 31.219194, "Africa/Cairo")
        );
        assert_eq!(
            (p.temperature_c, p.humidity_pct, p.apparent_c),
            (24.6, 57.0, 24.3)
        );
        assert!(!p.is_day);
        assert_eq!(
            (p.precipitation_mm, p.weather_code, p.wind_kmh),
            (0.0, 3, 15.5)
        );
        assert_eq!(
            p.units,
            WeatherUnits {
                temperature: "°C".into(),
                humidity: "%".into(),
                precipitation: "mm".into(),
                wind: "km/h".into()
            }
        );
        // A v1 response has no hourly or daily: the v2 fields are simply absent.
        assert!(p.hourly.is_none() && p.high_c.is_none() && p.low_c.is_none());
    }

    #[test]
    fn v2_response_gives_the_next_24_hours_from_the_current_hour() {
        let p = parse_forecast(V2).unwrap();
        // The recording was taken at current.time 2026-10-22T01:00.
        let h = p.hourly.unwrap();
        assert_eq!(h.len(), 24);
        assert_eq!(h[0].time, "2026-10-22T01:00");
        assert_eq!(h[0].temperature_c, 19.9);
        assert_eq!(h[0].weather_code, Some(2));
        assert_eq!(h[23].time, "2026-10-23T00:00");
        // Consecutive hours, no gaps.
        for w in h.windows(2) {
            assert!(w[0].time < w[1].time);
        }
    }

    #[test]
    fn v2_response_gives_todays_high_and_low() {
        let p = parse_forecast(V2).unwrap();
        assert_eq!((p.high_c, p.low_c), (Some(29.8), Some(18.7)));
    }

    #[test]
    fn a_quarter_hour_current_time_still_anchors_on_its_hour() {
        let body = V2.replace(
            "\"time\":\"2026-10-22T01:00\",\"interval\"",
            "\"time\":\"2026-10-22T01:15\",\"interval\"",
        );
        assert_ne!(body, V2, "fixture shape changed; update this replacement");
        let h = parse_forecast(&body).unwrap().hourly.unwrap();
        assert_eq!(h[0].time, "2026-10-22T01:00");
    }

    #[test]
    fn near_midnight_the_line_runs_into_tomorrow_but_never_past_the_data() {
        let body = V2.replace(
            "\"time\":\"2026-10-22T01:00\",\"interval\"",
            "\"time\":\"2026-10-23T20:00\",\"interval\"",
        );
        let p = parse_forecast(&body).unwrap();
        let h = p.hourly.unwrap();
        // 48 hourly rows exist; from 2026-10-23T20:00 only 4 remain.
        assert_eq!(h.len(), 4);
        assert_eq!(h.last().unwrap().time, "2026-10-23T23:00");
        assert_eq!((p.high_c, p.low_c), (Some(30.8), Some(19.6)));
    }

    #[test]
    fn malformed_v2_blocks_are_omitted_not_fatal() {
        let mut v: serde_json::Value = serde_json::from_str(V2).unwrap();
        v["hourly"] = serde_json::json!({"time": "nope"});
        v["daily"] = serde_json::json!(7);
        let p = parse_forecast(&v.to_string()).unwrap();
        assert!(p.hourly.is_none() && p.high_c.is_none());
        assert_eq!(p.temperature_c, 19.9);
    }

    #[test]
    fn a_null_hour_ends_the_line_instead_of_bridging_the_gap() {
        let mut v: serde_json::Value = serde_json::from_str(V2).unwrap();
        v["hourly"]["temperature_2m"][5] = serde_json::Value::Null;
        let h = parse_forecast(&v.to_string()).unwrap().hourly.unwrap();
        assert_eq!(h.len(), 4); // hours 01..04; index 5 (05:00) is missing
    }

    #[test]
    fn a_renamed_v1_field_is_an_error_naming_the_upstream() {
        let e = parse_forecast(&V1.replace("temperature_2m", "temp_2m")).unwrap_err();
        assert!(
            e.starts_with("Open-Meteo response failed validation"),
            "{e}"
        );
    }

    #[tokio::test]
    async fn widget_fetches_once_and_tags_the_source() {
        let http = FakeHttp::ok(V2);
        let def = widget(cfg(), Arc::new(http.clone()), system_clock());
        assert_eq!(
            (def.id.as_str(), def.source.as_str(), def.refresh),
            ("weather", "Open-Meteo", Duration::from_secs(600))
        );
        let d = (def.fetch)().await.unwrap();
        assert_eq!(d.source, "Open-Meteo");
        assert_eq!(d.payload["temperatureC"], 19.9);
        assert_eq!(d.payload["hourly"].as_array().unwrap().len(), 24);
        assert_eq!(d.payload["highC"], 29.8);
        assert_eq!(
            http.requested().len(),
            1,
            "one request for current, hourly and daily"
        );
    }

    #[tokio::test]
    async fn v1_payload_serialises_without_v2_keys() {
        let def = widget(cfg(), Arc::new(FakeHttp::ok(V1)), system_clock());
        let d = (def.fetch)().await.unwrap();
        assert!(d.payload.get("hourly").is_none() && d.payload.get("highC").is_none());
        assert_eq!(d.payload["isDay"], false);
    }

    #[tokio::test]
    async fn http_errors_become_errors_the_cache_marks_stale() {
        let def = widget(cfg(), Arc::new(FakeHttp::status(500)), system_clock());
        assert_eq!((def.fetch)().await.unwrap_err(), "Open-Meteo responded 500");
        let def = widget(
            cfg(),
            Arc::new(FakeHttp::new(|_| Err("connection refused".into()))),
            system_clock(),
        );
        assert_eq!((def.fetch)().await.unwrap_err(), "connection refused");
    }
}
