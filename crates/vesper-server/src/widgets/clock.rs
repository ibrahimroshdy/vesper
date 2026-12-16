//! The clock widget: computed from the machine clock and the config, no
//! upstream, so nothing to go stale. Polled every second to keep the seconds live.

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::config::Config;
use crate::session::zoned_parts;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use std::time::Duration;
use vesper_types::{ClockPayload, ZoneTime};

#[derive(Debug, Clone)]
pub struct ClockConfig {
    pub home: Tz,
    pub strip: Vec<Tz>,
}

impl ClockConfig {
    pub fn from_config(c: &Config) -> Self {
        Self {
            home: c.zones.home.0,
            strip: c.zones.strip.iter().map(|z| z.0).collect(),
        }
    }
}

pub fn clock_payload(now: DateTime<Utc>, cfg: &ClockConfig) -> ClockPayload {
    let build = |tz: Tz| {
        let p = zoned_parts(now, tz);
        ZoneTime {
            zone: tz.name().to_owned(),
            hhmm: format!("{:02}:{:02}", p.minutes / 60, p.minutes % 60),
            seconds: p.seconds,
            offset_minutes: p.offset_minutes,
            date: p.date,
            weekday: p.weekday,
        }
    };
    ClockPayload {
        home: build(cfg.home),
        strip: cfg.strip.iter().map(|z| build(*z)).collect(),
    }
}

pub fn widget(cfg: ClockConfig, now: Clock) -> WidgetDef {
    WidgetDef::new("clock", "system clock", Duration::from_secs(1), move || {
        let t = now();
        let r = ok_widget("clock", "system clock", t, clock_payload(t, &cfg));
        async move { r }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse_config;
    use chrono::TimeZone;

    fn cfg() -> ClockConfig {
        ClockConfig::from_config(
            &parse_config(
                r#"timezone: Africa/Cairo
zones: {home: America/New_York, strip: [Africa/Cairo, Europe/London]}"#,
            )
            .unwrap(),
        )
    }

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn one_home_clock_and_one_per_strip_zone_in_order() {
        let p = clock_payload(at("2026-07-20T16:00:05Z"), &cfg());
        assert_eq!(p.home.zone, "America/New_York");
        assert_eq!(
            p.strip.iter().map(|z| z.zone.as_str()).collect::<Vec<_>>(),
            ["Africa/Cairo", "Europe/London"]
        );
    }

    #[test]
    fn formats_hhmm_seconds_offset_and_date_per_zone() {
        let p = clock_payload(at("2026-07-20T16:00:05Z"), &cfg());
        assert_eq!(
            (p.home.hhmm.as_str(), p.home.seconds, p.home.offset_minutes),
            ("12:00", 5, -240)
        );
        assert_eq!(p.home.date, "2026-07-20");
        assert_eq!(p.home.weekday, 1);
        let cairo = &p.strip[0];
        assert_eq!((cairo.hhmm.as_str(), cairo.offset_minutes), ("19:00", 180));
        assert_eq!(p.strip[1].offset_minutes, 60); // London in BST
    }

    #[tokio::test]
    async fn widget_declares_id_source_and_a_one_second_poll() {
        let t = chrono::Utc
            .with_ymd_and_hms(2026, 10, 22, 12, 0, 0)
            .unwrap();
        let def = widget(cfg(), std::sync::Arc::new(move || t));
        assert_eq!(
            (def.id.as_str(), def.source.as_str(), def.refresh),
            ("clock", "system clock", Duration::from_secs(1))
        );
        let d = (def.fetch)().await.unwrap();
        assert_eq!(d.updated_at, "2026-10-22T12:00:00.000Z");
        assert_eq!(d.payload["home"]["zone"], "America/New_York");
        assert_eq!(
            d.payload["home"]["minutesUntilClose"],
            serde_json::Value::Null
        );
    }
}
