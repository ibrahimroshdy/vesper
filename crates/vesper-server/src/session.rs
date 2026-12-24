//! A clock's parts in an IANA zone: its date, weekday, minutes and offset at an instant. DST is
//! the tz database's problem, not ours (it is exercised across US and Egypt shifts). The market
//! session state that lived here fed clock fields no screen drew; it went on 2026-12-06.

use chrono::{DateTime, Datelike, Offset, Timelike, Utc};
use chrono_tz::Tz;

/// What a clock in `tz` shows at an instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// `YYYY-MM-DD` in the zone.
    pub date: String,
    /// 0 = Sunday … 6 = Saturday.
    pub weekday: u32,
    /// Minutes past local midnight.
    pub minutes: u32,
    pub seconds: u32,
    /// UTC offset, east positive.
    pub offset_minutes: i32,
}

pub fn zoned_parts(instant: DateTime<Utc>, tz: Tz) -> Parts {
    let l = instant.with_timezone(&tz);
    Parts {
        date: l.format("%Y-%m-%d").to_string(),
        weekday: l.weekday().num_days_from_sunday(),
        minutes: l.hour() * 60 + l.minute(),
        seconds: l.second(),
        offset_minutes: l.offset().fix().local_minus_utc() / 60,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const NY: Tz = Tz::America__New_York;
    const CAIRO: Tz = Tz::Africa__Cairo;

    fn utc(date: &str, h: u32, m: u32) -> DateTime<Utc> {
        let d = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
        Utc.from_utc_datetime(&d.and_hms_opt(h, m, 0).unwrap())
    }

    #[test]
    fn zoned_parts_gives_the_date_in_the_zone_not_the_host() {
        // 02:00 UTC on the 20th is still the 19th in New York (UTC-4), already the 20th in Cairo.
        assert_eq!(zoned_parts(utc("2026-07-20", 2, 0), NY).date, "2026-07-19");
        assert_eq!(
            zoned_parts(utc("2026-07-20", 2, 0), CAIRO).date,
            "2026-07-20"
        );
    }

    #[test]
    fn weekday_is_sunday_zero() {
        assert_eq!(zoned_parts(utc("2026-07-20", 12, 0), NY).weekday, 1);
        assert_eq!(zoned_parts(utc("2026-07-19", 12, 0), NY).weekday, 0);
    }

    #[test]
    fn midnight_is_zero_not_24() {
        assert_eq!(zoned_parts(utc("2026-07-20", 4, 0), NY).minutes, 0);
    }

    #[test]
    fn offsets_are_east_positive() {
        assert_eq!(
            zoned_parts(utc("2026-10-22", 12, 0), CAIRO).offset_minutes,
            180
        );
        assert_eq!(
            zoned_parts(utc("2026-07-20", 12, 0), NY).offset_minutes,
            -240
        );
        assert_eq!(
            zoned_parts(utc("2026-01-20", 12, 0), NY).offset_minutes,
            -300
        );
    }
}
