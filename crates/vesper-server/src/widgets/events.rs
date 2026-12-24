//! The events widget: Fed meetings and CPI/jobs releases from a CURATED list
//! committed to the repo. The load-bearing rule: the list carries a
//! `checkAfter` date; more than `VERIFIED_GRACE_DAYS` past it the widget says
//! its own contents are UNVERIFIED rather than quietly showing a date that may
//! have moved.

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::config::EventsCfg;
use crate::events_data::{CHECK_AFTER, EVENTS, FILE_TIMEZONE};
use crate::ics::date_in_zone;
use chrono::{Duration, NaiveDate};
use chrono_tz::Tz;
use vesper_types::{EventItem, EventsPayload};

/// Days past `checkAfter` during which the list is still treated as current. The only grace
/// rule: the screen flags the list for a review when the payload says `unverified`.
pub const VERIFIED_GRACE_DAYS: i64 = 30;
/// How often the list is built again: nothing is fetched, but `today`, the window and
/// `unverified` follow the clock.
pub const REBUILD_EVERY: std::time::Duration = std::time::Duration::from_secs(3600);

pub fn curated() -> Vec<EventItem> {
    EVENTS
        .iter()
        .map(|(id, label, detail, date, time, source)| EventItem {
            id: (*id).into(),
            label: (*label).into(),
            detail: (*detail).into(),
            date: (*date).into(),
            time: time.map(Into::into),
            source: (*source).into(),
        })
        .collect()
}

fn parse(d: &str) -> NaiveDate {
    NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap_or(NaiveDate::MIN)
}

/// Shift a `YYYY-MM-DD` string by whole days.
pub fn shift_days(date: &str, days: i64) -> String {
    (parse(date) + Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

/// Days from `check_after` to `today`, clamped at 0.
pub fn days_overdue(check_after: &str, today: &str) -> i64 {
    (parse(today) - parse(check_after)).num_days().max(0)
}

/// Everything from `today - past_days` forward (no forward limit), sorted by date.
pub fn select_events(events: &[EventItem], today: &str, past_days: u32) -> Vec<EventItem> {
    let limit = shift_days(today, -i64::from(past_days));
    let mut v: Vec<EventItem> = events.iter().filter(|e| e.date >= limit).cloned().collect();
    v.sort_by(|a, b| a.date.cmp(&b.date));
    v
}

pub fn widget(cfg: EventsCfg, now: Clock) -> WidgetDef {
    let tz: Tz = cfg.timezone.0;
    // The list is curated, not fetched (a deploy is when it changes), but its day moves: built
    // again every hour so `today` and `unverified` never freeze at the hub's start.
    WidgetDef::new("events", "curated calendar", REBUILD_EVERY, move || {
        let t = now();
        let today = date_in_zone(t, tz);
        let overdue = days_overdue(CHECK_AFTER, &today);
        let r = ok_widget(
            "events",
            "curated calendar",
            t,
            EventsPayload {
                events: select_events(&curated(), &today, cfg.past_days),
                today,
                check_after: CHECK_AFTER.into(),
                unverified: overdue > VERIFIED_GRACE_DAYS,
                days_overdue: overdue,
                timezone: FILE_TIMEZONE.into(),
            },
        );
        async move { r }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Zone;
    use chrono::{DateTime, Utc};
    use std::sync::Arc;

    fn clock_at(s: &str) -> Clock {
        let t = DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
        Arc::new(move || t)
    }

    fn cfg() -> EventsCfg {
        EventsCfg {
            timezone: Zone(Tz::America__New_York),
            past_days: 7,
        }
    }

    async fn payload_at(now: &str) -> serde_json::Value {
        (widget(cfg(), clock_at(now)).fetch)()
            .await
            .unwrap()
            .payload
    }

    #[test]
    fn the_curated_list_is_well_formed() {
        let all = curated();
        assert_eq!(all.len(), 43);
        let mut ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "ids are unique");
        for e in &all {
            assert!(!e.id.is_empty() && !e.label.is_empty() && !e.detail.is_empty());
            assert!(
                !e.source.is_empty(),
                "every date stays verifiable: {}",
                e.id
            );
            assert!(
                NaiveDate::parse_from_str(&e.date, "%Y-%m-%d").is_ok(),
                "{}",
                e.date
            );
            if let Some(t) = &e.time {
                assert!(
                    t.len() == 5 && chrono::NaiveTime::parse_from_str(t, "%H:%M").is_ok(),
                    "{t}"
                );
            }
        }
        // The Fed's 2026 statement pages say "Released ... at 2:00 p.m." (US Eastern) on the
        // second day; no 2027 statement is out to say, so those rows carry no time.
        for e in all.iter().filter(|e| e.label == "FOMC") {
            let want = e.date.starts_with("2026").then_some("14:00");
            assert_eq!(e.time.as_deref(), want, "{}", e.id);
        }
        // The BLS releases are on its schedules at 08:30, a jobs report on a Friday.
        for e in all.iter().filter(|e| e.label != "FOMC") {
            assert_eq!(e.time.as_deref(), Some("08:30"), "{}", e.id);
        }
        use chrono::Datelike;
        for e in all.iter().filter(|e| e.label == "Jobs") {
            assert_eq!(parse(&e.date).weekday(), chrono::Weekday::Fri, "{}", e.id);
        }
    }

    #[test]
    fn shift_days_crosses_month_and_year_boundaries() {
        assert_eq!(shift_days("2026-10-31", 1), "2026-11-01");
        assert_eq!(shift_days("2026-11-01", -1), "2026-10-31");
        assert_eq!(shift_days("2026-12-31", 1), "2027-01-01");
        assert_eq!(shift_days("2027-01-01", -1), "2026-12-31");
    }

    #[test]
    fn days_overdue_counts_and_never_goes_negative() {
        assert_eq!(days_overdue("2026-10-18", "2026-10-18"), 0);
        assert_eq!(days_overdue("2026-10-25", "2026-10-18"), 0);
        assert_eq!(days_overdue("2026-10-01", "2026-10-18"), 17);
        assert_eq!(days_overdue("2026-10-18", "2026-10-25"), 7);
        assert_eq!(days_overdue("2026-09-30", "2026-10-01"), 1);
        assert_eq!(days_overdue("2026-10-18", "2026-10-01"), 0);
    }

    #[test]
    fn select_keeps_the_window_sorted_ascending() {
        let picked = select_events(&curated(), "2026-10-20", 7);
        let dates: Vec<_> = picked.iter().map(|e| e.date.clone()).collect();
        let mut sorted = dates.clone();
        sorted.sort();
        assert_eq!(dates, sorted);
        assert!(!picked.iter().any(|e| e.date == "2026-09-16"));
        assert!(picked.iter().any(|e| e.date == "2026-10-28"));
    }

    #[test]
    fn a_past_event_is_kept_inside_the_window_and_dropped_one_day_outside() {
        assert!(select_events(&curated(), "2026-09-20", 7)
            .iter()
            .any(|e| e.id == "fomc-2026-09"));
        assert!(!select_events(&curated(), "2026-09-24", 7)
            .iter()
            .any(|e| e.id == "fomc-2026-09"));
    }

    #[test]
    fn there_is_no_forward_limit() {
        assert!(select_events(&curated(), "2026-10-18", 0)
            .iter()
            .any(|e| e.id == "fomc-2026-12"));
    }

    #[tokio::test]
    async fn serves_today_in_the_configured_zone_and_the_windowed_events() {
        let p = payload_at("2026-10-18T12:00:00-04:00").await;
        assert_eq!(p["today"], "2026-10-18");
        assert_eq!(p["checkAfter"], CHECK_AFTER);
        assert_eq!(p["unverified"], false);
        assert_eq!(p["daysOverdue"], 0);
        assert_eq!(p["timezone"], "America/New_York");
        let ids: Vec<_> = p["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect();
        assert!(
            ids.contains(&"fomc-2026-10".to_owned()) && ids.contains(&"jobs-2026-10".to_owned())
        );
        assert!(!ids.contains(&"fomc-2026-09".to_owned()));
        assert!(p["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["date"].as_str().unwrap() >= "2026-10-11"));
    }

    #[tokio::test]
    async fn flags_the_list_unverified_once_it_is_past_the_grace_window() {
        let noon = |days: i64| format!("{}T12:00:00-05:00", shift_days(CHECK_AFTER, days));
        let p = payload_at(&noon(VERIFIED_GRACE_DAYS + 1)).await;
        assert_eq!(p["unverified"], true);
        assert!(p["daysOverdue"].as_i64().unwrap() > 30);
        // Inside the grace window it is overdue but still trusted.
        let p = payload_at(&noon(23)).await;
        assert_eq!(p["unverified"], false);
        assert_eq!(p["daysOverdue"], 23);
    }

    /// The list is read again through the day, so its `today`, its window and `unverified` follow
    /// the clock instead of freezing at the hub's start.
    #[tokio::test]
    async fn the_list_is_read_again_through_the_day_so_today_never_freezes() {
        let now = Arc::new(std::sync::Mutex::new(
            DateTime::parse_from_rfc3339("2026-12-06T12:00:00-05:00")
                .unwrap()
                .with_timezone(&Utc),
        ));
        let n = now.clone();
        let def = widget(cfg(), Arc::new(move || *n.lock().unwrap()));
        assert!(
            !def.refresh.is_zero() && def.refresh <= std::time::Duration::from_secs(86_400),
            "read again at least daily: {:?}",
            def.refresh
        );
        let reg = crate::cache::Registry::new(vec![def]);
        reg.refresh("events").await;
        assert_eq!(reg.one("events").unwrap().payload["today"], "2026-12-06");
        *now.lock().unwrap() += chrono::Duration::days(40);
        reg.refresh("events").await;
        let p = reg.one("events").unwrap().payload;
        assert_eq!(
            (p["today"].as_str(), p["unverified"].as_bool()),
            (Some("2027-01-15"), Some(true))
        );
    }

    #[tokio::test]
    async fn today_is_the_zone_date_not_the_utc_date() {
        // 2026-10-19T01:00 in New York is still 2026-10-19 there but 05:00 UTC; and
        // 2026-10-19T03:00Z is still the 18th in New York.
        assert_eq!(
            payload_at("2026-10-19T03:00:00Z").await["today"],
            "2026-10-18"
        );
        assert_eq!(
            payload_at("2026-10-19T01:00:00-04:00").await["today"],
            "2026-10-19"
        );
    }
}
