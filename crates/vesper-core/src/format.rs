//! Dates, times and temperatures as a layout's `Formats` asks for them. The defaults (day month
//! year, 24-hour, Celsius) print exactly the strings the screen printed before layouts existed.

use crate::timez::{Local, MONTHS, WEEKDAYS};
use vesper_types::{ClockFormat, DateFormat, Formats, MeridiemCase, TempUnit, WeekdayStyle};

fn month(m: u32) -> String {
    crate::scene::cap(MONTHS[(m as usize + 11) % 12])
}

/// The date written out: "22 October 2026", "22/10/2026", "October 22, 2026", "2026-10-22",
/// "22 Oct 2026", "10/22/2026", "22.10.2026".
pub fn long_date(f: DateFormat, l: &Local) -> String {
    let mon = || month(l.month)[..3].to_string();
    match f {
        DateFormat::WeekdayDayMonth => format!("{} {} {}", l.day, month(l.month), l.year),
        DateFormat::DayMonthYear => format!("{:02}/{:02}/{}", l.day, l.month, l.year),
        DateFormat::MonthDayYear => format!("{} {}, {}", month(l.month), l.day, l.year),
        DateFormat::Iso => l.date(),
        DateFormat::DayMonYear => format!("{} {} {}", l.day, mon(), l.year),
        DateFormat::MonthDaySlash => format!("{:02}/{:02}/{}", l.month, l.day, l.year),
        DateFormat::DayMonthDot => format!("{:02}.{:02}.{}", l.day, l.month, l.year),
    }
}

/// A day of the year, no year: "22 Oct", "22/10", "Oct 22", "10-22", "22 Oct", "10/22",
/// "22.10.".
pub fn short_date(f: DateFormat, l: &Local) -> String {
    let mon = || month(l.month)[..3].to_string();
    match f {
        DateFormat::WeekdayDayMonth | DateFormat::DayMonYear => format!("{} {}", l.day, mon()),
        DateFormat::DayMonthYear => format!("{:02}/{:02}", l.day, l.month),
        DateFormat::MonthDayYear => format!("{} {}", mon(), l.day),
        DateFormat::Iso => format!("{:02}-{:02}", l.month, l.day),
        DateFormat::MonthDaySlash => format!("{:02}/{:02}", l.month, l.day),
        DateFormat::DayMonthDot => format!("{:02}.{:02}.", l.day, l.month),
    }
}

/// How a one-line date is written: its pattern, the weekday before it and whether it has its
/// year (an ISO date always keeps its year).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateStyle {
    pub date: DateFormat,
    pub weekday: WeekdayStyle,
    pub year: bool,
}

impl From<Formats> for DateStyle {
    fn from(f: Formats) -> Self {
        Self {
            date: f.date,
            weekday: f.weekday,
            year: f.year,
        }
    }
}

/// A date on one line: "Thursday 12 November 2026", "Thu 12 Nov", "12/11/2026",
/// "Thursday, November 12".
pub fn date_line(s: impl Into<DateStyle>, l: &Local) -> String {
    let s = s.into();
    let mon = || month(l.month);
    let date = if s.year || s.date == DateFormat::Iso {
        long_date(s.date, l)
    } else {
        match s.date {
            DateFormat::WeekdayDayMonth => format!("{} {}", l.day, mon()),
            DateFormat::MonthDayYear => format!("{} {}", mon(), l.day),
            f => short_date(f, l),
        }
    };
    let day = WEEKDAYS[(l.weekday % 7) as usize];
    let weekday = match s.weekday {
        WeekdayStyle::Off => return date,
        WeekdayStyle::Short => &day[..3],
        WeekdayStyle::Full => day,
    };
    // "Thursday, November 12" after a month written first; a space everywhere else.
    match s.date {
        DateFormat::MonthDayYear => format!("{weekday}, {date}"),
        _ => format!("{weekday} {date}"),
    }
}

/// A one-line date and the shorter ways to write it, longest first and none twice: as asked, then
/// the month short ("Thu 22 October" to "Thu 22 Oct"), then the month short with no weekday and
/// no year ("22 Oct"). The top bar steps down these before it gives up anything else (W13).
pub fn date_forms(s: impl Into<DateStyle>, l: &Local) -> Vec<String> {
    let s = s.into();
    let full = month(l.month);
    let short = |t: String| t.replace(&full, &full[..3]);
    let asked = date_line(s, l);
    let bare = DateStyle {
        weekday: WeekdayStyle::Off,
        year: false,
        ..s
    };
    let mut out = vec![asked.clone()];
    for f in [short(asked), short(date_line(bare, l))] {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// How a time is written: the clock, the case of AM and PM, and the hours' leading zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clocking {
    pub clock: ClockFormat,
    pub meridiem: MeridiemCase,
    /// `None`: the clock's own (24-hour yes, 12-hour no).
    pub leading_zero: Option<bool>,
}

impl Clocking {
    /// The same, on another clock (a widget's own 12 or 24 hours).
    pub fn on(self, clock: ClockFormat) -> Self {
        Self { clock, ..self }
    }

    fn zero(self) -> bool {
        self.leading_zero.unwrap_or(self.clock == ClockFormat::H24)
    }

    fn mer(self, upper: &'static str) -> &'static str {
        match (self.meridiem, upper) {
            (MeridiemCase::Upper, s) => s,
            (MeridiemCase::Lower, "AM") => "am",
            (MeridiemCase::Lower, _) => "pm",
        }
    }
}

impl From<ClockFormat> for Clocking {
    fn from(clock: ClockFormat) -> Self {
        Self {
            clock,
            meridiem: MeridiemCase::Upper,
            leading_zero: None,
        }
    }
}

impl From<Formats> for Clocking {
    fn from(f: Formats) -> Self {
        Self {
            clock: f.clock,
            meridiem: f.meridiem,
            leading_zero: f.leading_zero,
        }
    }
}

fn h12(h: u32) -> (u32, &'static str) {
    let suffix = if h < 12 { "AM" } else { "PM" };
    (if h % 12 == 0 { 12 } else { h % 12 }, suffix)
}

/// The hours as the clock writes them: "14", "09", "2", "02".
fn hours(c: Clocking, h: u32) -> String {
    let h = match c.clock {
        ClockFormat::H24 => h,
        ClockFormat::H12 => h12(h).0,
    };
    if c.zero() {
        format!("{h:02}")
    } else {
        h.to_string()
    }
}

/// Hours and minutes: "14:05" or "2:05 PM".
pub fn hm(f: impl Into<Clocking>, h: u32, m: u32) -> String {
    let c = f.into();
    match c.clock {
        ClockFormat::H24 => format!("{}:{m:02}", hours(c, h)),
        ClockFormat::H12 => format!("{}:{m:02} {}", hours(c, h), c.mer(h12(h).1)),
    }
}

/// Hours and minutes without the AM / PM ("14:05" or "2:05"), for a clock that prints the
/// marker on its own (`meridiem`).
pub fn hm_bare(f: impl Into<Clocking>, h: u32, m: u32) -> String {
    let c = f.into();
    format!("{}:{m:02}", hours(c, h))
}

/// "AM" or "PM" (or "am", "pm") on a 12-hour clock; nothing on a 24-hour one.
pub fn meridiem(f: impl Into<Clocking>, h: u32) -> Option<&'static str> {
    let c = f.into();
    match c.clock {
        ClockFormat::H24 => None,
        ClockFormat::H12 => Some(c.mer(h12(h).1)),
    }
}

/// With the seconds: "14:05:09" or "2:05:09 PM".
pub fn hms(f: impl Into<Clocking>, l: &Local) -> String {
    let c = f.into();
    match c.clock {
        ClockFormat::H24 => format!("{}:{:02}:{:02}", hours(c, l.h), l.m, l.s),
        ClockFormat::H12 => format!(
            "{}:{:02}:{:02} {}",
            hours(c, l.h),
            l.m,
            l.s,
            c.mer(h12(l.h).1)
        ),
    }
}

/// A local time's hours and minutes in the format.
pub fn local_hm(f: impl Into<Clocking>, l: &Local) -> String {
    hm(f, l.h, l.m)
}

/// When something happened, read at `now`: "14:05" today, "Mon 14:05" within the last six days,
/// "15 Oct" before that (a week back the weekday would be today's own).
pub fn when(f: Formats, now: &Local, t: &Local) -> String {
    let day = |l: &Local| chrono::NaiveDate::from_ymd_opt(l.year, l.month, l.day);
    let days = day(now)
        .zip(day(t))
        .map_or(0, |(a, b)| (a - b).num_days().abs());
    match days {
        0 => local_hm(f, t),
        1..=6 => format!(
            "{} {}",
            &WEEKDAYS[(t.weekday % 7) as usize][..3],
            local_hm(f, t)
        ),
        _ => short_date(f.date, t),
    }
}

/// An `HH:MM` string from a feed (prayer times) in the format. On a 24-hour clock with its
/// leading zero, or when it does not parse, it is returned as it came.
pub fn hm_str(f: impl Into<Clocking>, s: &str) -> String {
    let c = f.into();
    if c.clock == ClockFormat::H24 && c.zero() {
        return s.to_string();
    }
    let parsed = s
        .split_once(':')
        .and_then(|(h, m)| Some((h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?)))
        .filter(|(h, m)| *h < 24 && *m < 60);
    match parsed {
        Some((h, m)) => hm(c, h, m),
        None => s.to_string(),
    }
}

/// An hour on an axis: "06:00" or "6 AM".
pub fn hour(f: impl Into<Clocking>, h: u32) -> String {
    let c = f.into();
    match c.clock {
        ClockFormat::H24 => format!("{}:00", hours(c, h)),
        ClockFormat::H12 => format!("{} {}", hours(c, h), c.mer(h12(h).1)),
    }
}

/// A Celsius reading in the unit, unrounded (the scenes round as they always have).
pub fn temp(u: TempUnit, celsius: f64) -> f64 {
    match u {
        TempUnit::C => celsius,
        TempUnit::F => celsius * 9.0 / 5.0 + 32.0,
    }
}

/// "°C" or "°F".
pub fn unit(u: TempUnit) -> &'static str {
    match u {
        TempUnit::C => "°C",
        TempUnit::F => "°F",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timez::{local, zone};

    /// 2026-10-22 14:05:09 in Cairo.
    fn l() -> Local {
        local(1792667109.0, zone("Africa/Cairo"))
    }

    #[test]
    fn a_past_time_says_its_day_unless_it_is_today() {
        let (f, day, now) = (Formats::default(), 86_400.0, 1792667109.0);
        let at = |t: f64| {
            when(
                f,
                &local(now, zone("Africa/Cairo")),
                &local(t, zone("Africa/Cairo")),
            )
        };
        assert_eq!(at(now), "14:05");
        assert_eq!(at(now - 14.0 * 3600.0), "00:05");
        assert_eq!(at(now - 15.0 * 3600.0), "Wed 23:05");
        assert_eq!(at(now - 6.0 * day), "Fri 14:05");
        // A week back the weekday would be today's own: the date, and no time.
        assert_eq!(at(now - 7.0 * day), "15 Oct");
        // A clock that jumped back is no reason to leave the day out.
        assert_eq!(at(now + day), "Fri 14:05");
        let us = Formats {
            clock: ClockFormat::H12,
            date: DateFormat::MonthDaySlash,
            ..f
        };
        let now_l = local(now, zone("Africa/Cairo"));
        let at = |t: f64| when(us, &now_l, &local(t, zone("Africa/Cairo")));
        assert_eq!(at(now - day), "Wed 2:05 PM");
        assert_eq!(at(now - 30.0 * day), "09/22");
    }

    #[test]
    fn the_defaults_are_the_old_strings() {
        let l = l();
        assert_eq!((l.h, l.m, l.s), (14, 5, 9));
        assert_eq!(long_date(DateFormat::default(), &l), "22 October 2026");
        assert_eq!(short_date(DateFormat::default(), &l), "22 Oct");
        assert_eq!(local_hm(ClockFormat::default(), &l), l.hhmm());
        assert_eq!(hm_bare(ClockFormat::default(), 9, 3), "09:03");
        assert_eq!(meridiem(ClockFormat::default(), 15), None);
        assert_eq!(hms(ClockFormat::default(), &l), "14:05:09");
        assert_eq!(hm_str(ClockFormat::default(), "05:34"), "05:34");
        assert_eq!(hour(ClockFormat::default(), 6), "06:00");
        assert_eq!(temp(TempUnit::default(), 21.4), 21.4);
        assert_eq!(unit(TempUnit::default()), "°C");
    }

    #[test]
    fn every_date_format() {
        let l = l();
        let all = [
            (DateFormat::WeekdayDayMonth, "22 October 2026", "22 Oct"),
            (DateFormat::DayMonthYear, "22/10/2026", "22/10"),
            (DateFormat::MonthDayYear, "October 22, 2026", "Oct 22"),
            (DateFormat::Iso, "2026-10-22", "10-22"),
        ];
        for (f, long, short) in all {
            assert_eq!(long_date(f, &l), long);
            assert_eq!(short_date(f, &l), short);
        }
    }

    #[test]
    fn a_twelve_hour_clock() {
        let f = ClockFormat::H12;
        assert_eq!(hms(f, &l()), "2:05:09 PM");
        assert_eq!(hm(f, 0, 7), "12:07 AM");
        assert_eq!(hm(f, 12, 0), "12:00 PM");
        assert_eq!(hm(f, 11, 59), "11:59 AM");
        assert_eq!(hm_bare(f, 23, 1), "11:01");
        assert_eq!(meridiem(f, 23), Some("PM"));
        assert_eq!(hm_str(f, "05:34"), "5:34 AM");
        assert_eq!(hm_str(f, "17:02"), "5:02 PM");
        assert_eq!(hm_str(f, "--:--"), "--:--");
        assert_eq!(hour(f, 0), "12 AM");
        assert_eq!(hour(f, 18), "6 PM");
    }

    #[test]
    fn the_new_date_patterns() {
        let l = l();
        let all = [
            (DateFormat::DayMonYear, "22 Oct 2026", "22 Oct"),
            (DateFormat::MonthDaySlash, "10/22/2026", "10/22"),
            (DateFormat::DayMonthDot, "22.10.2026", "22.10."),
        ];
        for (f, long, short) in all {
            assert_eq!(long_date(f, &l), long);
            assert_eq!(short_date(f, &l), short);
        }
    }

    #[test]
    fn the_presets_the_owner_picks_by_example() {
        // 2026-11-12, a Thursday, as the owner's list has them.
        let l = local(1794477600.0, zone("Africa/Cairo"));
        let st = |date, weekday, year| DateStyle {
            date,
            weekday,
            year,
        };
        use DateFormat::*;
        use WeekdayStyle::*;
        let want = [
            (st(WeekdayDayMonth, Full, true), "Thursday 12 November 2026"),
            (st(DayMonYear, Short, true), "Thu 12 Nov 2026"),
            (st(WeekdayDayMonth, Off, false), "12 November"),
            (st(DayMonYear, Off, false), "12 Nov"),
            (st(DayMonthYear, Off, true), "12/11/2026"),
            (st(MonthDaySlash, Off, true), "11/12/2026"),
            (st(Iso, Off, true), "2026-11-12"),
            (st(DayMonthDot, Off, true), "12.11.2026"),
            (st(MonthDayYear, Full, false), "Thursday, November 12"),
            (st(DayMonYear, Short, false), "Thu 12 Nov"),
            (st(Iso, Off, false), "2026-11-12"),
        ];
        for (s, text) in want {
            assert_eq!(date_line(s, &l), text, "{s:?}");
        }
        assert_eq!(date_line(Formats::default(), &l), "12 November 2026");
    }

    #[test]
    fn a_date_shortens_its_month_then_drops_its_weekday() {
        // 2026-10-22, a Thursday.
        let l = local(1792663200.0, zone("Africa/Cairo"));
        let st = |date, weekday, year| DateStyle {
            date,
            weekday,
            year,
        };
        use DateFormat::*;
        use WeekdayStyle::*;
        let want: [(DateStyle, &[&str]); 6] = [
            (
                st(WeekdayDayMonth, Short, false),
                &["Thu 22 October", "Thu 22 Oct", "22 Oct"],
            ),
            (
                st(WeekdayDayMonth, Full, true),
                &["Thursday 22 October 2026", "Thursday 22 Oct 2026", "22 Oct"],
            ),
            (
                st(MonthDayYear, Full, false),
                &["Thursday, October 22", "Thursday, Oct 22", "Oct 22"],
            ),
            (st(DayMonYear, Short, false), &["Thu 22 Oct", "22 Oct"]),
            (st(DayMonthYear, Short, true), &["Thu 22/10/2026", "22/10"]),
            (st(Iso, Off, true), &["2026-10-22"]),
        ];
        for (s, forms) in want {
            assert_eq!(date_forms(s, &l), forms, "{s:?}");
        }
        // May is short already: nothing to shorten but the weekday.
        let may = local(1779444000.0, zone("Africa/Cairo"));
        assert_eq!(
            date_forms(st(WeekdayDayMonth, Short, false), &may),
            ["Fri 22 May", "22 May"]
        );
    }

    #[test]
    fn times_with_their_case_and_leading_zero() {
        let l = l();
        let f = |clock, meridiem, leading_zero| Formats {
            clock,
            meridiem,
            leading_zero,
            ..Formats::default()
        };
        assert_eq!(local_hm(Formats::default(), &l), "14:05");
        assert_eq!(hms(Formats::default(), &l), "14:05:09");
        assert_eq!(
            local_hm(f(ClockFormat::H12, MeridiemCase::Upper, None), &l),
            "2:05 PM"
        );
        assert_eq!(
            hms(f(ClockFormat::H12, MeridiemCase::Upper, None), &l),
            "2:05:09 PM"
        );
        assert_eq!(
            local_hm(f(ClockFormat::H12, MeridiemCase::Lower, None), &l),
            "2:05 pm"
        );
        assert_eq!(
            local_hm(f(ClockFormat::H12, MeridiemCase::Upper, Some(true)), &l),
            "02:05 PM"
        );
        assert_eq!(
            hm(f(ClockFormat::H24, MeridiemCase::Upper, Some(false)), 9, 3),
            "9:03"
        );
        assert_eq!(
            hm_str(
                f(ClockFormat::H24, MeridiemCase::Upper, Some(false)),
                "05:34"
            ),
            "5:34"
        );
        assert_eq!(
            hm_str(f(ClockFormat::H12, MeridiemCase::Lower, None), "17:02"),
            "5:02 pm"
        );
        assert_eq!(
            hour(f(ClockFormat::H12, MeridiemCase::Lower, None), 18),
            "6 pm"
        );
        assert_eq!(
            meridiem(f(ClockFormat::H12, MeridiemCase::Lower, None), 9),
            Some("am")
        );
        assert_eq!(
            hm_bare(f(ClockFormat::H12, MeridiemCase::Upper, Some(true)), 9, 3),
            "09:03"
        );
    }

    #[test]
    fn fahrenheit() {
        assert_eq!(temp(TempUnit::F, 100.0), 212.0);
        assert_eq!(temp(TempUnit::F, -40.0), -40.0);
        assert_eq!(unit(TempUnit::F), "°F");
    }
}
