//! Local time in a zone, from a unix instant. The wall owns its clock: it never
//! trusts a server-rendered time for the digits it draws.

use chrono::{DateTime, Datelike, LocalResult, NaiveDate, Offset, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    pub h: u32,
    pub m: u32,
    pub s: u32,
    /// 0 = Sunday … 6 = Saturday.
    pub weekday: u32,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub offset_min: i32,
}

pub fn zone(name: &str) -> Tz {
    name.parse().unwrap_or(chrono_tz::UTC)
}

pub fn local(unix: f64, tz: Tz) -> Local {
    let dt = DateTime::<Utc>::from_timestamp(unix.floor() as i64, 0)
        .unwrap_or_default()
        .with_timezone(&tz);
    Local {
        h: dt.hour(),
        m: dt.minute(),
        s: dt.second(),
        weekday: dt.weekday().num_days_from_sunday(),
        year: dt.year(),
        month: dt.month(),
        day: dt.day(),
        offset_min: dt.offset().fix().local_minus_utc() / 60,
    }
}

impl Local {
    pub fn hhmm(&self) -> String {
        format!("{:02}:{:02}", self.h, self.m)
    }
    /// `YYYY-MM-DD`.
    pub fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    pub fn minutes(&self) -> f64 {
        self.h as f64 * 60.0 + self.m as f64 + self.s as f64 / 60.0
    }
}

/// Unix seconds of local midnight starting the day that contains `unix`.
pub fn day_start(unix: f64, tz: Tz) -> f64 {
    let l = local(unix, tz);
    tz.with_ymd_and_hms(l.year, l.month, l.day, 0, 0, 0)
        .earliest()
        .map(|d| d.timestamp() as f64)
        .unwrap_or(unix - l.minutes() * 60.0)
}

/// Unix seconds for `HH:MM` on the local date of `unix` in `tz`, read on that day's own clock:
/// on a day the clocks change, a time after the change is counted from the new offset, not
/// from midnight. A time repeated when the clocks go back is its first occurrence; a time the
/// clocks skip reads as that many minutes past the start of the day, which lands after the jump.
pub fn at_hhmm(unix: f64, tz: Tz, hhmm: &str) -> Option<f64> {
    let l = local(unix, tz);
    on_date(NaiveDate::from_ymd_opt(l.year, l.month, l.day)?, tz, hhmm)
}

/// [`at_hhmm`] on the calendar day after the one that contains `unix` (tomorrow's Fajr, say),
/// which is 23 or 25 hours away on the night the clocks change, not always 24.
pub fn at_hhmm_tomorrow(unix: f64, tz: Tz, hhmm: &str) -> Option<f64> {
    let l = local(unix, tz);
    on_date(
        NaiveDate::from_ymd_opt(l.year, l.month, l.day)?.succ_opt()?,
        tz,
        hhmm,
    )
}

fn on_date(date: NaiveDate, tz: Tz, hhmm: &str) -> Option<f64> {
    let (h, m) = hhmm.split_once(':')?;
    let (h, m) = (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?);
    let wall = date.and_hms_opt(h, m, 0)?;
    match tz.from_local_datetime(&wall) {
        LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => Some(t.timestamp() as f64),
        LocalResult::None => {
            let midnight = date.and_hms_opt(0, 0, 0)?;
            let start = tz
                .from_local_datetime(&midnight)
                .earliest()
                .map(|t| t.timestamp())
                .unwrap_or_else(|| tz.from_utc_datetime(&midnight).timestamp());
            Some((start + i64::from(h) * 3600 + i64::from(m) * 60) as f64)
        }
    }
}

pub const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
pub const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

pub fn weekday_short(w: u32) -> &'static str {
    ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][(w % 7) as usize]
}

/// Parse an ISO-8601 instant (`2026-10-21T21:58:11.966Z`) to unix seconds.
pub fn parse_iso(s: &str) -> Option<f64> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.timestamp() as f64)
}

/// `5s` / `3m` / `2h` / `4d` — how long ago, for the "updated" tags.
pub fn ago(secs: f64) -> String {
    let s = secs.max(0.0);
    if s < 90.0 {
        format!("{}S", s.round() as i64)
    } else if s < 5400.0 {
        format!("{}M", (s / 60.0).round() as i64)
    } else if s < 129600.0 {
        format!("{}H", (s / 3600.0).round() as i64)
    } else {
        format!("{}D", (s / 86400.0).round() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cairo_is_utc_plus_3_in_late_october_2026() {
        // The live pod's clock widget reported offsetMinutes 180 for 2026-10-22.
        let t = Utc
            .with_ymd_and_hms(2026, 10, 21, 21, 58, 11)
            .unwrap()
            .timestamp() as f64;
        let l = local(t, zone("Africa/Cairo"));
        assert_eq!((l.h, l.m, l.s, l.offset_min), (0, 58, 11, 180));
        assert_eq!(l.date(), "2026-10-22");
        assert_eq!(l.weekday, 4); // Thursday
    }

    #[test]
    fn day_start_is_local_midnight() {
        let t = Utc
            .with_ymd_and_hms(2026, 10, 21, 21, 58, 11)
            .unwrap()
            .timestamp() as f64;
        let tz = zone("Africa/Cairo");
        let s = day_start(t, tz);
        assert_eq!(local(s, tz).minutes(), 0.0);
        assert_eq!(local(s, tz).date(), "2026-10-22");
    }

    #[test]
    fn hhmm_resolves_on_the_local_date() {
        let t = Utc
            .with_ymd_and_hms(2026, 10, 21, 21, 58, 11)
            .unwrap()
            .timestamp() as f64;
        let tz = zone("Africa/Cairo");
        let fajr = at_hhmm(t, tz, "05:34").unwrap();
        assert_eq!(local(fajr, tz).hhmm(), "05:34");
        assert_eq!(local(fajr, tz).date(), "2026-10-22");
    }

    #[test]
    fn age_labels() {
        assert_eq!(ago(30.0), "30S");
        assert_eq!(ago(600.0), "10M");
        assert_eq!(ago(7200.0), "2H");
        assert_eq!(parse_iso("2026-10-21T21:58:11.966Z"), Some(1792619891.0));
    }

    fn utc(s: &str) -> f64 {
        parse_iso(s).unwrap()
    }

    #[test]
    fn a_wall_clock_time_is_right_on_the_day_the_clocks_change() {
        // London springs forward at 01:00 GMT on 29 March 2026: noon that day is 11:00 UTC.
        let tz = zone("Europe/London");
        let morning = utc("2026-03-29T07:00:00Z");
        assert_eq!(
            at_hhmm(morning, tz, "12:00"),
            Some(utc("2026-03-29T11:00:00Z"))
        );
        // And falls back on 25 October 2026: noon that day is 12:00 UTC.
        let morning = utc("2026-10-25T07:00:00Z");
        assert_eq!(
            at_hhmm(morning, tz, "12:00"),
            Some(utc("2026-10-25T12:00:00Z"))
        );
        // Before the change, 00:30 is still on summer time.
        assert_eq!(
            at_hhmm(morning, tz, "00:30"),
            Some(utc("2026-10-24T23:30:00Z"))
        );
    }

    #[test]
    fn the_hour_skipped_at_a_change_reads_as_after_it() {
        // 01:30 does not exist in London on 29 March 2026.
        let tz = zone("Europe/London");
        let t = at_hhmm(utc("2026-03-29T07:00:00Z"), tz, "01:30").unwrap();
        assert_eq!(t, utc("2026-03-29T01:30:00Z"));
    }

    #[test]
    fn the_next_day_is_the_next_calendar_day_across_a_change() {
        // Cairo goes back an hour at the end of Thursday 29 October 2026. From that evening,
        // 04:50 tomorrow is 04:50 winter time, 02:50 UTC.
        let tz = zone("Africa/Cairo");
        let evening = utc("2026-10-29T17:00:00Z");
        assert_eq!(
            at_hhmm_tomorrow(evening, tz, "04:50"),
            Some(utc("2026-10-30T02:50:00Z"))
        );
        // Cairo goes forward at the start of Friday 24 April 2026: 03:40 that day is 00:40 UTC.
        let evening = utc("2026-04-23T17:00:00Z");
        assert_eq!(
            at_hhmm_tomorrow(evening, tz, "03:40"),
            Some(utc("2026-04-24T00:40:00Z"))
        );
    }

    #[test]
    fn a_time_that_is_not_hh_mm_is_none() {
        let tz = zone("Africa/Cairo");
        for s in ["", "12", "aa:bb", "24:00", "12:60"] {
            assert_eq!(at_hhmm(0.0, tz, s), None, "{s:?}");
        }
    }
}
