//! Repeating events (RFC 5545 §3.3.10, RRULE), the part feeds use: FREQ DAILY, WEEKLY, MONTHLY
//! and YEARLY with INTERVAL, COUNT, UNTIL (a date or a date-time), BYDAY (with ordinals such as
//! `2MO` and `-1FR` for MONTHLY and YEARLY), BYMONTHDAY (negative counts from the month's end),
//! BYMONTH and WKST. Anything else the RFC allows (BYSETPOS, BYWEEKNO, BYYEARDAY, BYHOUR and
//! finer, HOURLY and finer) is refused by [`parse`] as outside the subset: the reader then shows
//! the event on its first date, marked Repeats, rather than a calendar that looks right and is
//! not (decision W19). A rule that breaks the RFC is refused as malformed, and the reader skips
//! that event and counts it.
//!
//! Expansion works in local time, in the series' own clock: a 09:00 weekly meeting is 09:00 on
//! every date, whatever the clocks did in between. The caller turns each local time into an
//! instant in the series' zone (`ics::resolve`).

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Weekday};

/// How many periods (days, weeks, months or years) one series may walk through before the reader
/// gives up on it, and how many occurrences it may count from its start (COUNT counts from
/// DTSTART, so a long COUNT is walked from the beginning). Past either, the event is shown on its
/// first date only, marked Repeats: never a cut-off series that looks complete.
pub const MAX_STEPS: u32 = 20_000;
pub const MAX_OCCURRENCES: u32 = 10_000;

/// The most values one BYDAY, BYMONTHDAY or BYMONTH list may hold (a year's days). A longer one
/// is malformed; a value written twice is kept once.
pub const MAX_LIST: usize = 366;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// UNTIL, as written: a date, a floating date-time (local time), or a UTC date-time (`...Z`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    Date(NaiveDate),
    Floating(NaiveDateTime),
    Utc(NaiveDateTime),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: u32,
    pub count: Option<u32>,
    pub until: Option<Until>,
    /// (ordinal, weekday); ordinal 0 is every such weekday.
    pub by_day: Vec<(i32, Weekday)>,
    pub by_month_day: Vec<i32>,
    pub by_month: Vec<u32>,
    pub wkst: Weekday,
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}

fn list<T>(v: &str, one: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    if v.split(',').nth(MAX_LIST).is_some() {
        return None;
    }
    v.split(',').map(|x| one(x.trim())).collect()
}

fn until(v: &str) -> Option<Until> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if v.len() == 8 && digits(v) {
        return NaiveDate::parse_from_str(v, "%Y%m%d").ok().map(Until::Date);
    }
    let (body, z) = match v.strip_suffix('Z') {
        Some(b) => (b, true),
        None => (v, false),
    };
    let t = NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M%S").ok()?;
    Some(if z { Until::Utc(t) } else { Until::Floating(t) })
}

/// Why an RRULE value is not worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// A rule RFC 5545 allows that is outside the subset above (`BYSETPOS`, `HOURLY`, ...): the
    /// event shows on its first date only.
    Outside(String),
    /// A value that breaks the RFC (no `FREQ`, an unreadable number, `COUNT` with `UNTIL`, an
    /// ordinal in a daily or weekly rule, a part the RFC does not have): the event is skipped.
    Malformed(String),
}

/// The rule parts RFC 5545 has that the subset does not work out.
const OUTSIDE_PARTS: [&str; 6] = [
    "BYSETPOS",
    "BYWEEKNO",
    "BYYEARDAY",
    "BYHOUR",
    "BYMINUTE",
    "BYSECOND",
];

/// Read an RRULE value; `Err` says why it is not worked out (see `Refused`).
pub fn parse(value: &str) -> Result<Rule, Refused> {
    use Refused::{Malformed, Outside};
    // Every part of a rule is ASCII; anything else is malformed before it is cut up.
    if !value.is_ascii() {
        return Err(Malformed("a character outside ASCII".into()));
    }
    let mut freq = None;
    let mut rule = Rule {
        freq: Freq::Daily,
        interval: 1,
        count: None,
        until: None,
        by_day: Vec::new(),
        by_month_day: Vec::new(),
        by_month: Vec::new(),
        wkst: Weekday::Mon,
    };
    let mut seen: Vec<String> = Vec::new();
    for part in value.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| Malformed(format!("{part} has no value")))?;
        let k = k.trim().to_ascii_uppercase();
        let v = v.trim().to_ascii_uppercase();
        if seen.contains(&k) {
            return Err(Malformed(format!("{k} twice")));
        }
        seen.push(k.clone());
        let shown: String = v.chars().take(40).collect();
        let bad = || Malformed(format!("{k}={shown} is not readable"));
        match k.as_str() {
            "FREQ" => {
                freq = Some(match v.as_str() {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    "HOURLY" | "MINUTELY" | "SECONDLY" => {
                        return Err(Outside(format!("FREQ={v} is not worked out")))
                    }
                    _ => return Err(bad()),
                })
            }
            "INTERVAL" => {
                rule.interval = v.parse().ok().filter(|n| *n >= 1).ok_or_else(bad)?;
            }
            "COUNT" => rule.count = Some(v.parse().ok().filter(|n| *n >= 1).ok_or_else(bad)?),
            "UNTIL" => rule.until = Some(until(&v).ok_or_else(bad)?),
            "BYDAY" => {
                rule.by_day = list(&v, |x| {
                    let split = x.len().checked_sub(2)?;
                    let (n, d) = (x.get(..split)?, x.get(split..)?);
                    let n = match n {
                        "" => 0,
                        n => n.parse::<i32>().ok().filter(|n| *n != 0 && n.abs() <= 53)?,
                    };
                    Some((n, weekday(d)?))
                })
                .ok_or_else(bad)?
            }
            "BYMONTHDAY" => {
                rule.by_month_day = list(&v, |x| {
                    x.parse::<i32>().ok().filter(|n| *n != 0 && n.abs() <= 31)
                })
                .ok_or_else(bad)?
            }
            "BYMONTH" => {
                rule.by_month = list(&v, |x| {
                    x.parse::<u32>().ok().filter(|n| (1..=12).contains(n))
                })
                .ok_or_else(bad)?
            }
            "WKST" => rule.wkst = weekday(&v).ok_or_else(bad)?,
            k if OUTSIDE_PARTS.contains(&k) => {
                return Err(Outside(format!("{k} is not worked out")))
            }
            _ => return Err(Malformed(format!("{k} is not an RRULE part"))),
        }
    }
    rule.freq = freq.ok_or_else(|| Malformed("no FREQ".into()))?;
    rule.by_day
        .sort_by_key(|(n, w)| (*n, w.num_days_from_monday()));
    rule.by_day.dedup();
    rule.by_month_day.sort_unstable();
    rule.by_month_day.dedup();
    rule.by_month.sort_unstable();
    rule.by_month.dedup();
    if rule.count.is_some() && rule.until.is_some() {
        return Err(Malformed("COUNT and UNTIL together".into()));
    }
    let ordinals = rule.by_day.iter().any(|(n, _)| *n != 0);
    match rule.freq {
        Freq::Daily | Freq::Weekly if ordinals => {
            return Err(Malformed(
                "BYDAY with an ordinal is only for MONTHLY and YEARLY".into(),
            ))
        }
        Freq::Monthly if rule.by_day.iter().any(|(n, _)| n.abs() > 5) => {
            return Err(Outside("BYDAY ordinal past 5 in a month".into()))
        }
        Freq::Yearly if ordinals && !rule.by_month_day.is_empty() => {
            return Err(Outside(
                "YEARLY BYDAY with an ordinal and BYMONTHDAY together".into(),
            ))
        }
        _ => {}
    }
    Ok(rule)
}

/// What a series expands to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expanded {
    /// The local-time starts whose date is in the window, in order.
    Starts(Vec<NaiveDateTime>),
    /// It ran past `MAX_STEPS` or `MAX_OCCURRENCES` before leaving the window.
    Capped,
    /// The feed's budget for working out repeats ran out on it (`ics::MAX_FEED_WORK`).
    OverBudget,
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let next = if m == 12 {
        NaiveDate::from_ymd_opt(y + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(y, m + 1, 1)
    };
    match (next, NaiveDate::from_ymd_opt(y, m, 1)) {
        (Some(n), Some(f)) => (n - f).num_days() as u32,
        _ => 0,
    }
}

/// The day a BYMONTHDAY value names in this month (`-1` is the last), if the month has it.
fn month_day(y: i32, m: u32, md: i32) -> Option<NaiveDate> {
    let dim = days_in_month(y, m) as i32;
    let d = if md > 0 { md } else { dim + md + 1 };
    (1..=dim)
        .contains(&d)
        .then(|| NaiveDate::from_ymd_opt(y, m, d as u32))
        .flatten()
}

/// The dates from `first` to `last` that are this weekday: all of them (ordinal 0), the nth, or
/// the nth from the end. Worked out, not walked: a long BYDAY list costs a step per value.
fn nth((first, last): (NaiveDate, NaiveDate), ord: i32, wd: Weekday) -> Vec<NaiveDate> {
    let off = (7 + wd.num_days_from_monday() - first.weekday().num_days_from_monday()) % 7;
    let Some(one) = first.checked_add_signed(Duration::days(i64::from(off))) else {
        return Vec::new();
    };
    if one > last {
        return Vec::new();
    }
    let count = (last - one).num_days() / 7 + 1;
    let at = |i: i64| one.checked_add_signed(Duration::try_weeks(i)?);
    match i64::from(ord) {
        0 => (0..count).filter_map(at).collect(),
        n if n > 0 && n <= count => at(n - 1).into_iter().collect(),
        n if n < 0 && -n <= count => at(count + n).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The first and last dates of a month.
fn month_range(y: i32, m: u32) -> Option<(NaiveDate, NaiveDate)> {
    let first = NaiveDate::from_ymd_opt(y, m, 1)?;
    Some((first, NaiveDate::from_ymd_opt(y, m, days_in_month(y, m))?))
}

/// The first and last dates of a year.
fn year_range(y: i32) -> Option<(NaiveDate, NaiveDate)> {
    Some((
        NaiveDate::from_ymd_opt(y, 1, 1)?,
        NaiveDate::from_ymd_opt(y, 12, 31)?,
    ))
}

fn add_months(y: i32, m: u32, n: i64) -> Option<(i32, u32)> {
    let idx = i64::from(y) * 12 + i64::from(m) - 1 + n;
    let y = i32::try_from(idx.div_euclid(12)).ok()?;
    Some((y, (idx.rem_euclid(12) + 1) as u32))
}

/// The Monday (or WKST) on or before `d`.
fn week_start(d: NaiveDate, wkst: Weekday) -> Option<NaiveDate> {
    let back = (7 + d.weekday().num_days_from_monday() - wkst.num_days_from_monday()) % 7;
    d.checked_sub_signed(Duration::days(i64::from(back)))
}

impl Rule {
    /// Whether `d` passes the rule's limiting parts for this FREQ.
    fn keeps(&self, d: NaiveDate) -> bool {
        if !self.by_month.is_empty() && !self.by_month.contains(&d.month()) {
            return false;
        }
        match self.freq {
            Freq::Daily | Freq::Weekly => {
                let md_ok = self.by_month_day.is_empty()
                    || self
                        .by_month_day
                        .iter()
                        .any(|md| month_day(d.year(), d.month(), *md) == Some(d));
                let wd_ok = self.freq == Freq::Weekly
                    || self.by_day.is_empty()
                    || self.by_day.iter().any(|(_, w)| *w == d.weekday());
                md_ok && wd_ok
            }
            _ => true,
        }
    }

    /// The first date of period `k` (counted from the period holding `start`).
    fn period_start(&self, start: NaiveDate, k: i64) -> Option<NaiveDate> {
        let step = k.checked_mul(i64::from(self.interval))?;
        match self.freq {
            Freq::Daily => start.checked_add_signed(Duration::try_days(step)?),
            Freq::Weekly => {
                week_start(start, self.wkst)?.checked_add_signed(Duration::try_weeks(step)?)
            }
            Freq::Monthly => {
                let (y, m) = add_months(start.year(), start.month(), step)?;
                NaiveDate::from_ymd_opt(y, m, 1)
            }
            Freq::Yearly => {
                NaiveDate::from_ymd_opt(start.year().checked_add(i32::try_from(step).ok()?)?, 1, 1)
            }
        }
    }

    /// The candidate dates of period `k`, sorted, before COUNT and UNTIL.
    fn candidates(&self, start: NaiveDate, k: i64) -> Vec<NaiveDate> {
        let Some(p) = self.period_start(start, k) else {
            return Vec::new();
        };
        let mut out: Vec<NaiveDate> = match self.freq {
            Freq::Daily => vec![p],
            Freq::Weekly => {
                let days: Vec<Weekday> = if self.by_day.is_empty() {
                    vec![start.weekday()]
                } else {
                    self.by_day.iter().map(|(_, w)| *w).collect()
                };
                days.iter()
                    .filter_map(|w| {
                        let off =
                            (7 + w.num_days_from_monday() - self.wkst.num_days_from_monday()) % 7;
                        p.checked_add_signed(Duration::days(i64::from(off)))
                    })
                    .collect()
            }
            Freq::Monthly => self.in_month(start, p.year(), p.month()),
            Freq::Yearly => self.in_year(start, p.year()),
        };
        out.retain(|d| self.keeps(*d));
        out.sort();
        out.dedup();
        out
    }

    fn in_month(&self, start: NaiveDate, y: i32, m: u32) -> Vec<NaiveDate> {
        let Some(range) = month_range(y, m) else {
            return Vec::new();
        };
        let by_md: Vec<NaiveDate> = self
            .by_month_day
            .iter()
            .filter_map(|md| month_day(y, m, *md))
            .collect();
        let by_wd: Vec<NaiveDate> = self
            .by_day
            .iter()
            .flat_map(|(n, w)| nth(range, *n, *w))
            .collect();
        match (self.by_month_day.is_empty(), self.by_day.is_empty()) {
            (false, false) => {
                // The days both name, by day of the month: no list is searched for each day.
                let mut named = [false; 32];
                for d in &by_wd {
                    named[d.day() as usize] = true;
                }
                by_md
                    .into_iter()
                    .filter(|d| named[d.day() as usize])
                    .collect()
            }
            (false, true) => by_md,
            (true, false) => by_wd,
            (true, true) => month_day(y, m, start.day() as i32).into_iter().collect(),
        }
    }

    fn in_year(&self, start: NaiveDate, y: i32) -> Vec<NaiveDate> {
        let months: Vec<u32> = if self.by_month.is_empty() {
            if self.by_month_day.is_empty() && self.by_day.is_empty() {
                vec![start.month()]
            } else {
                (1..=12).collect()
            }
        } else {
            self.by_month.clone()
        };
        if !self.by_month_day.is_empty() {
            return months
                .iter()
                .flat_map(|m| {
                    self.by_month_day
                        .iter()
                        .filter_map(move |md| month_day(y, *m, *md))
                })
                .filter(|d| {
                    self.by_day.is_empty() || self.by_day.iter().any(|(_, w)| *w == d.weekday())
                })
                .collect();
        }
        if !self.by_day.is_empty() {
            // With BYMONTH the ordinals count within each month; without it, within the year.
            if self.by_month.is_empty() {
                let Some(range) = year_range(y) else {
                    return Vec::new();
                };
                return self
                    .by_day
                    .iter()
                    .flat_map(|(n, w)| nth(range, *n, *w))
                    .collect();
            }
            return months
                .iter()
                .filter_map(|m| month_range(y, *m))
                .flat_map(|range| {
                    self.by_day
                        .iter()
                        .flat_map(|(n, w)| nth(range, *n, *w))
                        .collect::<Vec<_>>()
                })
                .collect();
        }
        months
            .iter()
            .filter_map(|m| month_day(y, *m, start.day() as i32))
            .filter(|d| d.day() == start.day())
            .collect()
    }

    /// The period to start walking from: with no COUNT, the one just before `from` (earlier
    /// periods can only hold earlier dates); with a COUNT, the first, as COUNT counts from DTSTART.
    fn first_period(&self, start: NaiveDate, from: NaiveDate) -> i64 {
        if self.count.is_some() || from <= start {
            return 0;
        }
        let i = i64::from(self.interval);
        let periods = match self.freq {
            Freq::Daily => (from - start).num_days() / i,
            Freq::Weekly => {
                (from - week_start(start, self.wkst).unwrap_or(start)).num_days() / 7 / i
            }
            Freq::Monthly => {
                (i64::from(from.year()) * 12 + i64::from(from.month())
                    - i64::from(start.year()) * 12
                    - i64::from(start.month()))
                    / i
            }
            Freq::Yearly => i64::from(from.year() - start.year()) / i,
        };
        (periods - 1).max(0)
    }
}

/// The starts of the series from `dtstart`, in its own local clock, whose date is in
/// `from..=to`. DTSTART is always the first occurrence (RFC 5545: it counts towards COUNT even
/// when the rule would not produce it). `within_until` says whether a start is on or before
/// UNTIL; the caller compares in the right clock (a UTC UNTIL against the instant, a date against
/// the date). Each step costs `budget` one, and one more for each date it makes; when the budget
/// runs out the walk stops with `OverBudget`.
pub fn expand(
    rule: &Rule,
    dtstart: NaiveDateTime,
    from: NaiveDate,
    to: NaiveDate,
    within_until: &dyn Fn(NaiveDateTime) -> bool,
    budget: &mut u64,
) -> Expanded {
    let (start, time) = (dtstart.date(), dtstart.time());
    let mut out = Vec::new();
    if (from..=to).contains(&start) {
        out.push(dtstart);
    }
    let mut counted: u32 = 1;
    let mut k = rule.first_period(start, from);
    let mut steps: u32 = 0;
    loop {
        steps += 1;
        if steps > MAX_STEPS {
            return Expanded::Capped;
        }
        match rule.period_start(start, k) {
            Some(p) if p <= to => {}
            _ => return Expanded::Starts(out),
        }
        let candidates = rule.candidates(start, k);
        let cost = 1 + candidates.len() as u64;
        if *budget < cost {
            *budget = 0;
            return Expanded::OverBudget;
        }
        *budget -= cost;
        for d in candidates {
            let at = d.and_time(time);
            if at <= dtstart {
                continue;
            }
            if !within_until(at) {
                return Expanded::Starts(out);
            }
            counted += 1;
            if rule.count.is_some_and(|c| counted > c) || d > to {
                return Expanded::Starts(out);
            }
            if counted > MAX_OCCURRENCES {
                return Expanded::Capped;
            }
            if d >= from {
                out.push(at);
            }
        }
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn t(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap()
    }
    /// The dates (and times) a rule gives between two dates, with no UNTIL check beyond the
    /// rule's own date one.
    fn run(rule: &str, start: &str, from: &str, to: &str) -> Vec<String> {
        let r = parse(rule).unwrap();
        let u = r.until;
        let within = move |at: NaiveDateTime| match u {
            None => true,
            Some(Until::Date(x)) => at.date() <= x,
            Some(Until::Floating(x)) | Some(Until::Utc(x)) => at <= x,
        };
        let mut budget = u64::MAX;
        match expand(&r, t(start), d(from), d(to), &within, &mut budget) {
            Expanded::Starts(v) => v
                .into_iter()
                .map(|x| x.format("%Y-%m-%d %H:%M").to_string())
                .collect(),
            Expanded::Capped => vec!["capped".into()],
            Expanded::OverBudget => vec!["over budget".into()],
        }
    }

    #[test]
    fn weekly_on_two_days_keeps_its_screen_time() {
        // From Tue 1 September 2026, Tuesdays and Thursdays at 09:00; the fortnight from Thu 22
        // October (London's clocks go back on the 25th: the local time does not move).
        assert_eq!(
            run(
                "FREQ=WEEKLY;BYDAY=TU,TH",
                "2026-09-01T09:00",
                "2026-10-22",
                "2026-11-05"
            ),
            [
                "2026-10-22 09:00",
                "2026-10-27 09:00",
                "2026-10-29 09:00",
                "2026-11-03 09:00",
                "2026-11-05 09:00"
            ]
        );
    }

    #[test]
    fn monthly_by_ordinal_weekday() {
        // The second Monday: 12 Oct, 9 Nov, 14 Dec 2026.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYDAY=2MO",
                "2026-01-12T18:00",
                "2026-10-01",
                "2026-12-31"
            ),
            ["2026-10-12 18:00", "2026-11-09 18:00", "2026-12-14 18:00"]
        );
        // The last Friday: 30 Oct, 27 Nov, 25 Dec 2026.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYDAY=-1FR",
                "2026-01-30T17:00",
                "2026-10-01",
                "2026-12-31"
            ),
            ["2026-10-30 17:00", "2026-11-27 17:00", "2026-12-25 17:00"]
        );
    }

    #[test]
    fn monthly_by_month_day_counts_back_from_the_end() {
        // The last day of each month, and the 31st only where a month has one.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYMONTHDAY=-1",
                "2026-01-31T08:00",
                "2026-10-01",
                "2026-12-31"
            ),
            ["2026-10-31 08:00", "2026-11-30 08:00", "2026-12-31 08:00"]
        );
        assert_eq!(
            run(
                "FREQ=MONTHLY",
                "2026-01-31T08:00",
                "2026-10-01",
                "2026-12-31"
            ),
            ["2026-10-31 08:00", "2026-12-31 08:00"]
        );
        // BYDAY limits BYMONTHDAY: Friday the 13th, in 2026 only February, March and November.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13",
                "2026-02-13T10:00",
                "2026-01-01",
                "2026-12-31"
            ),
            ["2026-02-13 10:00", "2026-03-13 10:00", "2026-11-13 10:00"]
        );
    }

    #[test]
    fn yearly_by_date_by_month_and_by_ordinal() {
        // A birthday from 1990: once a year on its date.
        assert_eq!(
            run(
                "FREQ=YEARLY",
                "1990-11-03T00:00",
                "2026-10-22",
                "2026-11-05"
            ),
            ["2026-11-03 00:00"]
        );
        // The fourth Thursday of November: 26 November 2026.
        assert_eq!(
            run(
                "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH",
                "2020-11-26T12:00",
                "2026-01-01",
                "2026-12-31"
            ),
            ["2026-11-26 12:00"]
        );
        // 29 February comes round only in leap years: after 2024, 2028.
        assert_eq!(
            run(
                "FREQ=YEARLY",
                "2024-02-29T09:00",
                "2025-01-01",
                "2028-12-31"
            ),
            ["2028-02-29 09:00"]
        );
        // BYMONTHDAY with no BYMONTH: that day of every month.
        assert_eq!(
            run(
                "FREQ=YEARLY;BYMONTHDAY=1",
                "2026-01-01T07:00",
                "2026-10-01",
                "2026-12-31"
            ),
            ["2026-10-01 07:00", "2026-11-01 07:00", "2026-12-01 07:00"]
        );
        // An ordinal with no BYMONTH counts within the year: the 20th Monday of 2026 is 18 May.
        assert_eq!(
            run(
                "FREQ=YEARLY;BYDAY=20MO",
                "2026-05-18T09:00",
                "2026-01-01",
                "2027-12-31"
            ),
            ["2026-05-18 09:00", "2027-05-17 09:00"]
        );
    }

    #[test]
    fn count_counts_from_dtstart_even_before_the_window() {
        // Five days from Tue 20 October: the 20th to the 24th; from the 22nd, three are left.
        assert_eq!(
            run(
                "FREQ=DAILY;COUNT=5",
                "2026-10-20T07:30",
                "2026-10-22",
                "2026-11-05"
            ),
            ["2026-10-22 07:30", "2026-10-23 07:30", "2026-10-24 07:30"]
        );
    }

    #[test]
    fn until_as_a_date_and_as_a_date_time_is_inclusive() {
        assert_eq!(
            run(
                "FREQ=WEEKLY;UNTIL=20261028;BYDAY=WE",
                "2026-10-07T00:00",
                "2026-10-22",
                "2026-11-05"
            ),
            ["2026-10-28 00:00"]
        );
        assert_eq!(
            run(
                "FREQ=WEEKLY;UNTIL=20261029T100000;BYDAY=TH",
                "2026-10-01T10:00",
                "2026-10-22",
                "2026-11-05"
            ),
            ["2026-10-22 10:00", "2026-10-29 10:00"]
        );
    }

    #[test]
    fn interval_from_years_back_lands_on_the_right_days() {
        // Every third day from 1 January 2020 (fast-forwarded, not walked from 2020).
        assert_eq!(
            run(
                "FREQ=DAILY;INTERVAL=3",
                "2020-01-01T06:00",
                "2026-10-22",
                "2026-11-05"
            ),
            [
                "2026-10-23 06:00",
                "2026-10-26 06:00",
                "2026-10-29 06:00",
                "2026-11-01 06:00",
                "2026-11-04 06:00"
            ]
        );
        // Every other week, Mondays, from Mon 5 October: 19 Oct, 2 Nov.
        assert_eq!(
            run(
                "FREQ=WEEKLY;INTERVAL=2",
                "2026-10-05T19:00",
                "2026-10-15",
                "2026-11-05"
            ),
            ["2026-10-19 19:00", "2026-11-02 19:00"]
        );
    }

    #[test]
    fn wkst_decides_which_days_share_a_week() {
        // RFC 5545's own example: from Tue 5 August 1997, every other week on Tuesday and
        // Sunday, four times. Weeks from Monday: 5, 10, 19, 24; weeks from Sunday: 5, 17, 19, 31.
        assert_eq!(
            run(
                "FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO",
                "1997-08-05T09:00",
                "1997-08-01",
                "1997-09-30"
            ),
            [
                "1997-08-05 09:00",
                "1997-08-10 09:00",
                "1997-08-19 09:00",
                "1997-08-24 09:00"
            ]
        );
        assert_eq!(
            run(
                "FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU",
                "1997-08-05T09:00",
                "1997-08-01",
                "1997-09-30"
            ),
            [
                "1997-08-05 09:00",
                "1997-08-17 09:00",
                "1997-08-19 09:00",
                "1997-08-31 09:00"
            ]
        );
    }

    #[test]
    fn daily_with_limits_filters_its_days() {
        // Weekdays only, in the week of Thu 22 October.
        assert_eq!(
            run(
                "FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR",
                "2026-10-01T08:00",
                "2026-10-22",
                "2026-10-27"
            ),
            [
                "2026-10-22 08:00",
                "2026-10-23 08:00",
                "2026-10-26 08:00",
                "2026-10-27 08:00"
            ]
        );
    }

    #[test]
    fn a_dtstart_off_the_rule_is_still_the_first_occurrence() {
        // DTSTART on a Monday, the rule on Tuesdays: the Monday counts (RFC 5545), then Tuesdays.
        assert_eq!(
            run(
                "FREQ=WEEKLY;COUNT=3;BYDAY=TU",
                "2026-10-19T09:00",
                "2026-10-19",
                "2026-11-30"
            ),
            ["2026-10-19 09:00", "2026-10-20 09:00", "2026-10-27 09:00"]
        );
    }

    #[test]
    fn a_rule_that_never_matches_or_counts_too_far_is_capped_not_endless() {
        // 31 February never comes: the walk stops at the cap.
        assert_eq!(
            run(
                "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=31",
                "2026-01-31T09:00",
                "2026-10-22",
                "2099-12-31"
            ),
            Vec::<String>::new(),
            "a year walk to 2099 ends at the window"
        );
        assert_eq!(
            run(
                "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=31",
                "2026-01-31T09:00",
                "2026-10-22",
                "9999-12-31"
            ),
            ["capped"]
        );
        // A COUNT walked from 1900 day by day passes the step cap before today.
        assert_eq!(
            run(
                "FREQ=DAILY;COUNT=1000000",
                "1900-01-01T09:00",
                "2026-10-22",
                "2026-11-05"
            ),
            ["capped"]
        );
    }

    #[test]
    fn parts_outside_the_subset_are_refused_by_name() {
        for (rule, why) in [
            ("FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=-1", "BYSETPOS"),
            ("FREQ=YEARLY;BYWEEKNO=20", "BYWEEKNO"),
            ("FREQ=YEARLY;BYYEARDAY=100", "BYYEARDAY"),
            ("FREQ=HOURLY;INTERVAL=4", "HOURLY"),
            ("FREQ=DAILY;BYHOUR=9,17", "BYHOUR"),
            ("FREQ=YEARLY;BYDAY=1MO;BYMONTHDAY=7", "BYMONTHDAY"),
        ] {
            match parse(rule).unwrap_err() {
                Refused::Outside(e) => assert!(e.contains(why), "{rule}: {e}"),
                e => panic!("{rule}: {e:?} should be outside the subset"),
            }
        }
        // A value that breaks the RFC is malformed, not merely outside.
        for (rule, why) in [
            ("FREQ=WEEKLY;BYDAY=2MO", "ordinal"),
            ("FREQ=DAILY;COUNT=3;UNTIL=20261231", "COUNT and UNTIL"),
            ("INTERVAL=2", "FREQ"),
            ("FREQ=WEEKLY;INTERVAL=0", "INTERVAL"),
            ("FREQ=FORTNIGHTLY", "FREQ"),
            ("FREQ=DAILY;COUNT=many", "COUNT"),
            ("FREQ=DAILY;UNTIL=tomorrow", "UNTIL"),
            ("FREQ=WEEKLY;BYDAY=XX", "BYDAY"),
            ("FREQ=DAILY;FOO=1", "FOO"),
            ("FREQ=DAILY;FREQ=WEEKLY", "twice"),
            ("FREQ=DAILY;COUNT", "no value"),
        ] {
            match parse(rule).unwrap_err() {
                Refused::Malformed(e) => assert!(e.contains(why), "{rule}: {e}"),
                e => panic!("{rule}: {e:?} should be malformed"),
            }
        }
        // Case and stray separators are forgiven.
        assert_eq!(
            parse("freq=weekly;byday=mo;").unwrap().by_day,
            [(0, Weekday::Mon)]
        );
    }

    #[test]
    fn a_value_outside_ascii_is_malformed_never_a_panic() {
        for rule in [
            "FREQ=WEEKLY;BYDAY=\u{20ac}",
            "FREQ=WEEKLY;BYDAY=1\u{20ac}",
            "FREQ=MONTHLY;BYDAY=\u{e9}1MO",
            "FREQ=DAILY;BYMONTHDAY=\u{661}",
            "FREQ=DAILY;UNTIL=2026\u{20ac}",
        ] {
            assert!(
                matches!(parse(rule), Err(Refused::Malformed(_))),
                "{rule}: {:?}",
                parse(rule)
            );
        }
    }

    #[test]
    fn a_huge_interval_ends_the_walk_and_never_wraps_back() {
        // 4294967295 periods on is past the last date there is: DTSTART is all there is, and the
        // walk is not capped (a cast that wrapped would walk back a year at a time).
        for freq in ["DAILY", "WEEKLY", "MONTHLY", "YEARLY"] {
            assert_eq!(
                run(
                    &format!("FREQ={freq};INTERVAL=4294967295"),
                    "2026-10-22T09:00",
                    "2020-01-01",
                    "2030-12-31"
                ),
                ["2026-10-22 09:00"],
                "{freq}"
            );
        }
    }

    #[test]
    fn by_lists_are_deduplicated_and_capped() {
        // More values than any real rule has: malformed, not walked.
        for part in ["BYMONTHDAY", "BYMONTH", "BYDAY"] {
            let one = if part == "BYDAY" { "MO" } else { "1" };
            let long = vec![one; MAX_LIST + 1].join(",");
            let rule = format!("FREQ=YEARLY;{part}={long}");
            assert!(
                matches!(parse(&rule), Err(Refused::Malformed(_))),
                "{part}: {:?}",
                parse(&rule).map(|_| ())
            );
            let fits = format!("FREQ=YEARLY;{part}={}", vec![one; MAX_LIST].join(","));
            assert!(parse(&fits).is_ok(), "{part}");
        }
        // A value written twice is one value.
        let r = parse("FREQ=WEEKLY;BYDAY=TU,MO,MO,TU,MO").unwrap();
        assert_eq!(r.by_day, [(0, Weekday::Mon), (0, Weekday::Tue)]);
        let r = parse("FREQ=MONTHLY;BYMONTHDAY=5,5,-1,5;BYMONTH=3,3").unwrap();
        assert_eq!((r.by_month_day, r.by_month), (vec![-1, 5], vec![3]));
    }

    #[test]
    fn ordinals_are_found_without_walking_every_day() {
        // The nth weekday of a month and of a year, from either end, worked out directly.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYDAY=1MO,-1MO,3WE;COUNT=6",
                "2026-10-01T09:00",
                "2026-10-01",
                "2026-12-31"
            ),
            [
                "2026-10-01 09:00",
                "2026-10-05 09:00",
                "2026-10-21 09:00",
                "2026-10-26 09:00",
                "2026-11-02 09:00",
                "2026-11-18 09:00"
            ]
        );
        assert_eq!(
            run(
                "FREQ=YEARLY;BYDAY=1MO,-1FR,53TH",
                "2026-01-01T09:00",
                "2026-01-01",
                "2026-12-31"
            ),
            [
                "2026-01-01 09:00",
                "2026-01-05 09:00",
                "2026-12-25 09:00",
                "2026-12-31 09:00"
            ]
        );
        // A month has no fifth Monday when it has four.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYDAY=5MO",
                "2026-11-30T09:00",
                "2026-12-01",
                "2027-02-28"
            ),
            Vec::<String>::new()
        );
        // BYMONTHDAY and BYDAY together keep the days both name.
        assert_eq!(
            run(
                "FREQ=MONTHLY;BYMONTHDAY=13;BYDAY=FR",
                "2026-01-01T09:00",
                "2026-01-02",
                "2026-12-31"
            ),
            ["2026-02-13 09:00", "2026-03-13 09:00", "2026-11-13 09:00"]
        );
    }

    #[test]
    fn a_feed_budget_stops_the_walk() {
        // Each step costs one, and one more for each date it makes; past the budget, the walk
        // stops and says so.
        let r = parse("FREQ=DAILY").unwrap();
        let mut budget = 10;
        assert_eq!(
            expand(
                &r,
                t("2026-01-01T09:00"),
                d("2026-10-01"),
                d("2026-12-31"),
                &|_| true,
                &mut budget
            ),
            Expanded::OverBudget
        );
        assert_eq!(budget, 0);
        let mut budget = 1_000;
        assert!(matches!(
            expand(
                &r,
                t("2026-01-01T09:00"),
                d("2026-10-01"),
                d("2026-10-07"),
                &|_| true,
                &mut budget
            ),
            Expanded::Starts(v) if v.len() == 7
        ));
        assert!(budget < 1_000 && budget > 950, "{budget}");
    }
}
