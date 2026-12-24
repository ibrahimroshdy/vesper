//! A small, read-only ICS reader (RFC 5545). It reads VEVENTs, works out repeating ones within a
//! window (`rrule`), and says honestly what it could not: a rule outside the subset is shown on
//! its first date only, marked Repeats; an event in a time zone it does not know, or with a value
//! it cannot read, is left out and counted. Only a body that is not an iCalendar at all fails the
//! read. Never a calendar that looks right and is not.
//!
//! The shapes of a DATE-TIME and the all-day DATE:
//!
//!   `19970714T133000Z`  a UTC instant.
//!   `19970714T133000`   floating: local time in the calendar's home zone.
//!   `TZID=…:19970714T133000`  local time in a named zone: an IANA name, or a Windows name
//!                       (Outlook, Exchange) read through CLDR's table.
//!   `19970714`          an all-day DATE: a calendar day, never an instant, so it is never
//!                       shifted by any zone.
//!
//! Screen times that do not exist or exist twice (decision W20): a time in a spring-forward gap is
//! read with the offset in force before the gap, so 02:30 on that night is 03:30 after it (RFC
//! 5545 §3.3.5); a time that comes round twice when the clocks go back is the first of the two.
//! A repeating event keeps its local time in its own zone on every date (a 09:00 meeting is 09:00
//! in its zone after the clocks change), and its length is the same on every date.
//!
//! A feed is read from the network, so nothing in it is trusted to be small (decision W28): an
//! event longer than about ten years is malformed, a long SUMMARY or UID is cut, every date is
//! offset with checked arithmetic, and one feed's window stops after so many occurrences and so
//! much work on its repeating events, skipping and counting the rest.

use crate::rrule::{self, Expanded, Rule, Until};
use chrono::{
    DateTime, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Utc,
};
use chrono_tz::Tz;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The longest an event may last, in days (ten years and their leap days). A DURATION or DTEND
/// that makes it longer is malformed: the event is skipped and counted.
pub const MAX_LENGTH_DAYS: i64 = 3653;
/// How far back, in days, a repeating event's length makes its window look for an occurrence
/// still under way. A series whose occurrences last longer than a year is not looked for past it.
pub const MAX_LOOKBACK_DAYS: i64 = 366;
/// The most characters of a SUMMARY and of a UID kept; the rest is cut.
pub const MAX_SUMMARY_CHARS: usize = 200;
pub const MAX_UID_CHARS: usize = 255;
/// What one feed may give one window: occurrences, and work on its repeating events (a step of
/// a rule costs one, and one more for each date it makes). Past either, the feed's other events
/// are skipped and counted.
pub const MAX_FEED_OCCURRENCES: u32 = 10_000;
pub const MAX_FEED_WORK: u64 = 1_000_000;

/// The first `n` characters of `s`.
pub fn clip(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("ics date error at {value}: {message}")]
pub struct IcsError {
    pub value: String,
    pub message: String,
}

fn err(value: &str, message: impl Into<String>) -> IcsError {
    IcsError {
        value: value.to_owned(),
        message: message.into(),
    }
}

/// CLDR's Windows zone names and the IANA zone each stands for (territory 001), baked from
/// `common/supplemental/windowsZones.xml` at CLDR release-49
/// (https://github.com/unicode-org/cldr/blob/release-49/common/supplemental/windowsZones.xml) by
/// `tools/make_windows_zones.py`. Unicode License v3: `assets/cldr-LICENSE`.
const WINDOWS_ZONES: &str = include_str!("../assets/windows-zones.tsv");

/// The zone a TZID names: an IANA name as it is, else a Windows name through CLDR's table.
/// `None` for anything else (an Outlook "Customized Time Zone", a made-up name): the caller
/// leaves the event out and counts it, never guessing a zone.
pub fn zone(tzid: &str) -> Option<Tz> {
    let name = tzid.trim();
    if let Ok(tz) = name.parse::<Tz>() {
        return Some(tz);
    }
    WINDOWS_ZONES
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|l| {
            let (windows, iana) = l.split_once('\t')?;
            (windows == name).then(|| iana.parse().ok()).flatten()
        })
}

/// A DTSTART, DTEND, EXDATE or RECURRENCE-ID value, read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// An all-day date.
    Day(NaiveDate),
    /// A local time on the clock of a zone (`Tz::UTC` for a `Z` value, the home zone when
    /// floating).
    At(NaiveDateTime, Tz),
}

impl When {
    fn date(self) -> NaiveDate {
        match self {
            When::Day(d) => d,
            When::At(w, _) => w.date(),
        }
    }
}

/// The instant a local time is in `tz`, by the rules in the module notes (decision W20).
pub fn resolve(screen: NaiveDateTime, tz: Tz) -> DateTime<Utc> {
    match tz.from_local_datetime(&screen) {
        LocalResult::Single(t) => t.with_timezone(&Utc),
        LocalResult::Ambiguous(a, b) => a.min(b).with_timezone(&Utc),
        LocalResult::None => {
            // In a gap: the offset in force before it, from the nearest earlier local time that
            // exists.
            let before = (1..=48).find_map(|h| {
                match tz.from_local_datetime(&screen.checked_sub_signed(Duration::hours(h))?) {
                    LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => {
                        Some(t.offset().fix().local_minus_utc())
                    }
                    LocalResult::None => None,
                }
            });
            let offset = Duration::seconds(i64::from(before.unwrap_or(0)));
            Utc.from_utc_datetime(&screen.checked_sub_signed(offset).unwrap_or(screen))
        }
    }
}

/// The calendar date (`YYYY-MM-DD`) an instant falls on in `tz`.
pub fn date_in_zone(i: DateTime<Utc>, tz: Tz) -> String {
    i.with_timezone(&tz).format("%Y-%m-%d").to_string()
}

/// Why a value was not read: it breaks the format, or names a zone the hub does not know.
/// Either way only that event is left out, and counted (decision W22).
enum Unread {
    Bad(IcsError),
    Zone,
}

fn digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

fn read_when(value: &str, tzid: Option<&str>, home: Tz) -> Result<When, Unread> {
    let v = value.trim();
    if v.len() == 8 && digits(v) {
        return NaiveDate::parse_from_str(v, "%Y%m%d")
            .map(When::Day)
            .map_err(|_| Unread::Bad(err(v, "not a real calendar date")));
    }
    let bad = || Unread::Bad(err(v, "expected YYYYMMDD or YYYYMMDDTHHMMSS[Z]"));
    let (body, z) = match v.strip_suffix('Z') {
        Some(b) => (b, true),
        None => (v, false),
    };
    if body.len() != 15 || body.as_bytes()[8] != b'T' || !digits(&body[..8]) || !digits(&body[9..])
    {
        return Err(bad());
    }
    let screen = NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M%S")
        .map_err(|_| Unread::Bad(err(v, "not a real calendar instant")))?;
    if z {
        return Ok(When::At(screen, Tz::UTC));
    }
    match tzid {
        Some(name) => zone(name)
            .map(|tz| When::At(screen, tz))
            .ok_or(Unread::Zone),
        None => Ok(When::At(screen, home)),
    }
}

/// How long each occurrence lasts: whole days (nominal: a day is a calendar day, whatever the
/// clocks do) plus exact seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Length {
    pub days: i64,
    pub secs: i64,
}

impl Length {
    /// The days it reaches across at most: its whole days, and its seconds rounded up to days.
    pub fn span_days(self) -> i64 {
        self.days
            .saturating_add(self.secs.saturating_add(86_399) / 86_400)
    }

    /// Within `MAX_LENGTH_DAYS`.
    fn fits(self) -> bool {
        self.days <= MAX_LENGTH_DAYS
            && self.secs <= MAX_LENGTH_DAYS * 86_400
            && self.span_days() <= MAX_LENGTH_DAYS
    }
}

/// A DURATION value (`P1D`, `PT45M`, `P1DT2H`, `P2W`). A negative one is read as zero. One
/// longer than `MAX_LENGTH_DAYS`, or too big to count, is not read.
pub fn duration(v: &str) -> Option<Length> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v.strip_prefix('+').unwrap_or(v)),
    };
    let v = v.strip_prefix('P')?;
    let (date, time) = match v.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (v, None),
    };
    let mut out = Length::default();
    let mut num = String::new();
    // Each part, times its unit, added: `None` past what an i64 holds.
    let add =
        |to: i64, unit: i64, num: &str| to.checked_add(num.parse::<i64>().ok()?.checked_mul(unit)?);
    for c in date.chars() {
        match c {
            '0'..='9' => num.push(c),
            'W' => out.days = add(out.days, 7, &num)?,
            'D' => out.days = add(out.days, 1, &num)?,
            _ => return None,
        }
        if !c.is_ascii_digit() {
            num.clear();
        }
    }
    if !num.is_empty() {
        return None;
    }
    if let Some(t) = time {
        for c in t.chars() {
            match c {
                '0'..='9' => num.push(c),
                'H' => out.secs = add(out.secs, 3600, &num)?,
                'M' => out.secs = add(out.secs, 60, &num)?,
                'S' => out.secs = add(out.secs, 1, &num)?,
                _ => return None,
            }
            if !c.is_ascii_digit() {
                num.clear();
            }
        }
        if !num.is_empty() {
            return None;
        }
    }
    if !out.fits() {
        return None;
    }
    Some(if neg { Length::default() } else { out })
}

/// How an event repeats, as far as the reader works it out.
#[derive(Debug, Clone, PartialEq)]
enum Repeat {
    Once,
    Rule(Rule),
    /// RRULE outside the subset, more than one RRULE, or RDATE: its first date only (W19).
    FirstOnly,
}

/// Occurrences named by EXDATE or RECURRENCE-ID, kept to be looked up, never searched: instants
/// for timed values, dates for all-day ones, and the date when a feed mixes the two.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Marks {
    instants: HashSet<DateTime<Utc>>,
    days: HashSet<NaiveDate>,
    timed_dates: HashSet<NaiveDate>,
}

impl Marks {
    fn insert(&mut self, w: When) {
        match w {
            When::Day(d) => {
                self.days.insert(d);
            }
            When::At(screen, tz) => {
                self.instants.insert(resolve(screen, tz));
                self.timed_dates.insert(screen.date());
            }
        }
    }

    /// The occurrence starting at `w` is one of these.
    fn has(&self, w: When) -> bool {
        match w {
            When::Day(d) => self.days.contains(&d) || self.timed_dates.contains(&d),
            When::At(screen, tz) => {
                self.days.contains(&screen.date()) || self.instants.contains(&resolve(screen, tz))
            }
        }
    }
}

/// One event: a single one, a series, or one moved occurrence of a series (kept as its own
/// single event; the series leaves that occurrence out).
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub uid: String,
    pub summary: String,
    pub start: When,
    length: Length,
    repeat: Repeat,
    exdates: Marks,
}

impl Event {
    /// Whether it repeats in a way the reader does not work out.
    pub fn first_only(&self) -> bool {
        self.repeat == Repeat::FirstOnly
    }
}

/// A whole feed, read once; its occurrences are worked out afresh for each window, so a feed
/// that fails its next read still moves on with the days.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Calendar {
    pub events: Vec<Event>,
    /// Occurrences of a series that were moved or cancelled, by UID (their RECURRENCE-IDs).
    replaced: HashMap<String, Marks>,
    /// Events left out: a time zone they name is not one the hub knows, or a value in them
    /// cannot be read (no DTSTART, a malformed date, duration or RRULE).
    pub skipped: u32,
}

/// When an occurrence happens, in the form the screen needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// All day, from the first date to the last, inclusive.
    Days(NaiveDate, NaiveDate),
    /// From one instant to another (equal when the event gives no end).
    Timed(DateTime<Utc>, DateTime<Utc>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub uid: String,
    pub summary: String,
    pub span: Span,
    /// Its series repeats in a way not worked out: this is the first date only.
    pub first_only: bool,
}

/// What one window of a calendar holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Window {
    pub items: Vec<Occurrence>,
    /// Series that ran past the reader's caps (`rrule::MAX_STEPS`, `MAX_OCCURRENCES`) and so
    /// are shown on their first date only.
    pub capped: u32,
    /// Events not worked out because the feed's budget for the window ran out
    /// (`MAX_FEED_OCCURRENCES`, `MAX_FEED_WORK`).
    pub skipped: u32,
}

/// RFC 5545 §3.1 unfolding, a line at a time: a line starting with a space or tab continues the
/// previous one; a line ends at CRLF, LF or CR; empty lines are left out. A line that is not
/// folded is the text's own, not a copy, so a feed of any shape costs no memory here, and time
/// in step with its length. `Err` when the first line continues nothing.
pub fn unfold(text: &str) -> Result<Unfolded<'_>, IcsError> {
    let mut rest = Some(text);
    let mut first = next_raw(&mut rest);
    while first == Some("") {
        first = next_raw(&mut rest);
    }
    match first {
        Some(raw) if continues(raw) => Err(err(raw, "continuation line with nothing to join")),
        _ => Ok(Unfolded { next: first, rest }),
    }
}

/// The lines [`unfold`] gives.
pub struct Unfolded<'a> {
    /// The raw line the next one begins with.
    next: Option<&'a str>,
    rest: Option<&'a str>,
}

impl<'a> Iterator for Unfolded<'a> {
    type Item = Cow<'a, str>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let mut line = Cow::Borrowed(self.next.take()?);
            self.next = next_raw(&mut self.rest);
            while let Some(raw) = self.next.filter(|r| continues(r)) {
                line.to_mut().push_str(raw.get(1..).unwrap_or_default());
                self.next = next_raw(&mut self.rest);
            }
            if !line.is_empty() {
                return Some(line);
            }
        }
    }
}

fn continues(raw: &str) -> bool {
    raw.starts_with([' ', '\t'])
}

/// Take the next line off `rest`, its CRLF, LF or CR left out; `None` after the last.
fn next_raw<'a>(rest: &mut Option<&'a str>) -> Option<&'a str> {
    let text = (*rest)?;
    let Some((line, after)) = text
        .find(['\n', '\r'])
        .and_then(|i| Some((text.get(..i)?, text.get(i..)?)))
    else {
        *rest = None;
        return Some(text);
    };
    *rest = after.strip_prefix("\r\n").or_else(|| after.get(1..));
    Some(line)
}

/// (NAME, [(PARAM, value)], value)
pub type Line = (String, Vec<(String, String)>, String);

/// Split a content line into (NAME, params, value). The value follows the first unquoted ':'
/// (a quoted parameter may itself hold one).
pub fn parse_line(line: &str) -> Result<Line, IcsError> {
    let mut in_quote = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            ':' if !in_quote => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon.ok_or_else(|| err(line, "no value separator ':'"))?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next().unwrap_or("").to_ascii_uppercase();
    let params = parts
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            let v = if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
                &v[1..v.len() - 1]
            } else {
                v
            };
            Some((k.to_ascii_uppercase(), v.to_owned()))
        })
        .collect();
    Ok((name, params, value.to_owned()))
}

/// A TEXT value as written for people: `\,` `\;` `\\` unescaped, and a line break (`\n`) read as
/// a space, since the screen shows one line.
pub fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') | Some('N') => out.push(' '),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

/// One VEVENT's lines, before it is judged.
#[derive(Default)]
struct Raw {
    uid: String,
    summary: String,
    start: Option<When>,
    end: Option<When>,
    duration: Option<Length>,
    rrules: Vec<String>,
    rdate: bool,
    exdates: Vec<When>,
    recurrence_id: Option<When>,
    cancelled: bool,
    unknown_zone: bool,
    /// The first value in it that could not be read: the event is skipped and counted.
    bad: Option<String>,
}

impl Raw {
    /// How long each occurrence lasts; `None` when that is longer than `MAX_LENGTH_DAYS`.
    fn length(&self) -> Option<Length> {
        let Some(start) = self.start else {
            return Some(Length::default());
        };
        let len = match (start, self.end, self.duration) {
            (When::Day(s), Some(end), _) => Length {
                days: (end.date() - s).num_days(),
                secs: 0,
            },
            (When::Day(_), None, Some(d)) => Length {
                days: d.days + i64::from(d.secs > 0),
                secs: 0,
            },
            (When::Day(_), None, None) => Length { days: 1, secs: 0 },
            (When::At(sw, sz), Some(end), _) => {
                let to = match end {
                    When::At(ew, ez) => resolve(ew, ez),
                    When::Day(d) => resolve(d.and_time(NaiveTime::MIN), sz),
                };
                Length {
                    days: 0,
                    secs: (to - resolve(sw, sz)).num_seconds(),
                }
            }
            (When::At(..), None, Some(d)) => d,
            (When::At(..), None, None) => Length::default(),
        };
        let len = match start {
            // An all-day event lasts at least its own day (DTEND is exclusive).
            When::Day(_) => Length {
                days: len.days.max(1),
                secs: 0,
            },
            When::At(..) => Length {
                days: len.days.max(0),
                secs: len.secs.max(0),
            },
        };
        len.fits().then_some(len)
    }
}

/// Read a whole VCALENDAR. Only a body that is not an iCalendar at all fails the read (`Err`):
/// it does not begin with BEGIN:VCALENDAR, or its first line is a continuation. Inside it, an
/// event in a zone the hub does not know, or with a value it cannot read (no DTSTART, a malformed
/// date, duration, EXDATE or RRULE, a line with no value), is left out and counted in `skipped`;
/// the other events are read. A line it cannot read outside any event is passed over.
pub fn read(text: &str, home: Tz) -> Result<Calendar, IcsError> {
    let mut cal = Calendar::default();
    let mut stack: Vec<String> = Vec::new();
    let mut raw = Raw::default();

    let mut lines = unfold(text)?.peekable();
    let first = lines
        .peek()
        .map(|l| l.trim_start_matches('\u{feff}').trim())
        .unwrap_or_default();
    if !first.eq_ignore_ascii_case("BEGIN:VCALENDAR") {
        // A few characters of what came instead (a sign-in page, an error), never the body.
        let shown: String = clip(first, 32)
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        return Err(err(
            &shown,
            "not an iCalendar: it does not begin with BEGIN:VCALENDAR",
        ));
    }
    for line in lines {
        let in_event = stack.last().map(String::as_str) == Some("VEVENT");
        let (name, params, value) = match parse_line(&line) {
            Ok(l) => l,
            Err(e) => {
                if in_event {
                    raw.bad.get_or_insert(e.to_string());
                }
                continue;
            }
        };
        if name == "BEGIN" {
            let comp = value.trim().to_ascii_uppercase();
            if comp == "VEVENT" {
                raw = Raw::default();
            }
            stack.push(comp);
            continue;
        }
        if name == "END" {
            let comp = value.trim().to_ascii_uppercase();
            if stack.last() == Some(&comp) {
                stack.pop();
                if comp == "VEVENT" {
                    take(std::mem::take(&mut raw), &mut cal);
                }
            }
            continue;
        }
        // Only the event's own lines: an alarm or a zone inside has DTSTART and SUMMARY too.
        if !in_event {
            continue;
        }
        let param = |k: &str| params.iter().find(|(p, _)| p == k).map(|(_, v)| v.as_str());
        let mut when = |v: &str| match read_when(v, param("TZID"), home) {
            Ok(w) => Some(w),
            Err(Unread::Zone) => {
                raw.unknown_zone = true;
                None
            }
            Err(Unread::Bad(e)) => {
                raw.bad.get_or_insert(e.to_string());
                None
            }
        };
        match name.as_str() {
            "DTSTART" => raw.start = when(&value),
            "DTEND" => raw.end = when(&value),
            "RECURRENCE-ID" => raw.recurrence_id = when(&value),
            "EXDATE" => {
                for v in value.split(',') {
                    if let Some(w) = when(v) {
                        raw.exdates.push(w);
                    }
                }
            }
            "DURATION" => match duration(&value) {
                Some(d) => raw.duration = Some(d),
                None => {
                    raw.bad
                        .get_or_insert(err(&value, "not a DURATION").to_string());
                }
            },
            "UID" => raw.uid = clip(value.trim(), MAX_UID_CHARS).to_owned(),
            // Cut before unescaping (an escape is two characters for one), then to size.
            "SUMMARY" => {
                let text = unescape(clip(&value, 2 * MAX_SUMMARY_CHARS));
                raw.summary = clip(&text, MAX_SUMMARY_CHARS).to_owned();
            }
            "RRULE" => raw.rrules.push(value),
            "RDATE" => raw.rdate = true,
            "STATUS" => raw.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }
    // An event the feed never closed is not read, and is counted.
    if stack.iter().any(|c| c == "VEVENT") {
        cal.skipped += 1;
    }
    Ok(cal)
}

/// Judge one event: keep it, or leave it out and count it in `skipped`.
fn take(raw: Raw, cal: &mut Calendar) {
    // A zone nobody knows, or a value that cannot be read: never placed at a guessed time.
    // An event with no DTSTART cannot be placed either: inventing a start is not honest. (A
    // cancelled one is only read to be left out.)
    // An event longer than MAX_LENGTH_DAYS is malformed too.
    let length = raw.length();
    // A moved or cancelled occurrence: the series leaves it out, even when where it went cannot
    // be read, and a moved one that can stands on its own.
    if let Some(rid) = raw.recurrence_id.filter(|_| !raw.uid.is_empty()) {
        cal.replaced.entry(raw.uid.clone()).or_default().insert(rid);
    }
    if raw.unknown_zone || raw.bad.is_some() || (raw.start.is_none() && !raw.cancelled) {
        cal.skipped += 1;
        return;
    }
    let Some(length) = length else {
        cal.skipped += 1;
        return;
    };
    if raw.cancelled {
        return;
    }
    let Some(start) = raw.start else {
        return;
    };
    let repeat = if raw.recurrence_id.is_some() || (raw.rrules.is_empty() && !raw.rdate) {
        Repeat::Once
    } else if raw.rdate || raw.rrules.len() > 1 {
        Repeat::FirstOnly
    } else {
        match rrule::parse(&raw.rrules[0]) {
            Ok(rule) => Repeat::Rule(rule),
            Err(rrule::Refused::Outside(_)) => Repeat::FirstOnly,
            // A rule that breaks the RFC: the event is not worked out at all.
            Err(rrule::Refused::Malformed(_)) => {
                cal.skipped += 1;
                return;
            }
        }
    };
    let mut exdates = Marks::default();
    for x in raw.exdates {
        exdates.insert(x);
    }
    cal.events.push(Event {
        length,
        uid: raw.uid,
        summary: raw.summary,
        start,
        repeat,
        exdates,
    });
}

/// When an occurrence starting at `start` happens; `None` past the dates there are.
fn span(start: When, len: Length) -> Option<Span> {
    Some(match start {
        When::Day(d) => Span::Days(d, d.checked_add_signed(Duration::try_days(len.days - 1)?)?),
        When::At(w, tz) => {
            let from = resolve(w, tz);
            let end = w.checked_add_signed(Duration::try_days(len.days)?)?;
            let to = resolve(end, tz).checked_add_signed(Duration::try_seconds(len.secs)?)?;
            Span::Timed(from, to.max(from))
        }
    })
}

impl Calendar {
    /// Events in the feed (a moved occurrence is not counted again; a cancelled event is not
    /// counted).
    pub fn event_count(&self) -> u32 {
        let moved: HashSet<&str> = self.replaced.keys().map(String::as_str).collect();
        let series: HashSet<&str> = self
            .events
            .iter()
            .filter(|e| e.repeat != Repeat::Once)
            .map(|e| e.uid.as_str())
            .collect();
        self.events
            .iter()
            .filter(|e| {
                !(e.repeat == Repeat::Once
                    && moved.contains(e.uid.as_str())
                    && series.contains(e.uid.as_str()))
            })
            .count() as u32
    }

    /// Series shown on their first date only because their rule is not worked out.
    pub fn first_only(&self) -> u32 {
        self.events.iter().filter(|e| e.first_only()).count() as u32
    }

    fn replaced(&self, uid: &str, at: When) -> bool {
        !uid.is_empty() && self.replaced.get(uid).is_some_and(|m| m.has(at))
    }

    /// Every occurrence that may touch the dates `from..=to`. Each event is looked for in its own
    /// zone's dates with a day's margin either side, and back by its length (so one that began
    /// before `from` and is still running is there; for a series, back `MAX_LOOKBACK_DAYS` at
    /// most); the caller keeps what touches its dates in its own zone. Past the feed's budget
    /// (`MAX_FEED_OCCURRENCES`, `MAX_FEED_WORK`) the other events are skipped and counted.
    pub fn window(&self, from: NaiveDate, to: NaiveDate) -> Window {
        let mut out = Window::default();
        let mut work = MAX_FEED_WORK;
        let mut left = MAX_FEED_OCCURRENCES;
        // Once the budget is spent, every event that may touch the window is skipped and counted.
        let mut spent = false;
        let day = |n: i64| Duration::try_days(n).unwrap_or(Duration::MAX);
        let hi = to.checked_add_signed(day(1)).unwrap_or(to);
        for e in &self.events {
            let back = e.length.span_days() + 1;
            let one = |start: When, first_only: bool| {
                Some(Occurrence {
                    uid: e.uid.clone(),
                    summary: e.summary.clone(),
                    span: span(start, e.length)?,
                    first_only,
                })
            };
            let starts: Vec<When> = match &e.repeat {
                Repeat::Once | Repeat::FirstOnly => {
                    // Only one that may touch the window: a feed's past costs nothing.
                    let lo = from.checked_sub_signed(day(back)).unwrap_or(from);
                    if !(lo..=hi).contains(&e.start.date()) {
                        continue;
                    }
                    if spent {
                        out.skipped += 1;
                        continue;
                    }
                    vec![e.start]
                }
                Repeat::Rule(_) if spent => {
                    out.skipped += 1;
                    continue;
                }
                Repeat::Rule(rule) => {
                    let back = back.min(MAX_LOOKBACK_DAYS);
                    let lo = from.checked_sub_signed(day(back)).unwrap_or(from);
                    match expand(rule, e.start, lo, hi, &mut work) {
                        Walk::Starts(v) => v,
                        Walk::Capped => {
                            out.capped += 1;
                            if !self.replaced(&e.uid, e.start) {
                                if let Some(o) = one(e.start, true) {
                                    out.items.push(o);
                                    left = left.saturating_sub(1);
                                    spent = left == 0;
                                }
                            }
                            continue;
                        }
                        Walk::OverBudget => {
                            spent = true;
                            out.skipped += 1;
                            continue;
                        }
                    }
                }
            };
            let first_only = e.repeat == Repeat::FirstOnly;
            let is_series = e.repeat != Repeat::Once;
            let mut kept = Vec::new();
            for s in starts {
                if is_series && self.replaced(&e.uid, s) {
                    continue;
                }
                if e.exdates.has(s) {
                    continue;
                }
                if let Some(o) = one(s, first_only) {
                    kept.push(o);
                }
            }
            if kept.len() > left as usize {
                // Its occurrences would run past the budget: it is skipped, and so are the rest.
                spent = true;
                out.skipped += 1;
                continue;
            }
            left -= kept.len() as u32;
            spent = left == 0;
            out.items.extend(kept);
        }
        out
    }
}

/// What walking a series gave: its starts, or that it ran past the caps (`rrule::MAX_STEPS`,
/// `MAX_OCCURRENCES`) or past the feed's work budget.
enum Walk {
    Starts(Vec<When>),
    Capped,
    OverBudget,
}

/// The starts of a series whose date (in its own zone) is in `lo..=hi`, spending `work`.
fn expand(rule: &Rule, start: When, lo: NaiveDate, hi: NaiveDate, work: &mut u64) -> Walk {
    let (dtstart, tz) = match start {
        When::Day(d) => (d.and_time(NaiveTime::MIN), None),
        When::At(w, tz) => (w, Some(tz)),
    };
    let until = rule.until;
    let within = move |at: NaiveDateTime| match (until, tz) {
        (None, _) => true,
        (Some(Until::Date(d)), _) => at.date() <= d,
        // A date-time UNTIL on an all-day series is read by its date.
        (Some(Until::Floating(t)) | Some(Until::Utc(t)), None) => at.date() <= t.date(),
        (Some(Until::Floating(t)), Some(_)) => at <= t,
        (Some(Until::Utc(t)), Some(tz)) => resolve(at, tz) <= Utc.from_utc_datetime(&t),
    };
    match rrule::expand(rule, dtstart, lo, hi, &within, work) {
        Expanded::Capped => Walk::Capped,
        Expanded::OverBudget => Walk::OverBudget,
        Expanded::Starts(v) => Walk::Starts(
            v.into_iter()
                .map(|w| match tz {
                    None => When::Day(w.date()),
                    Some(tz) => When::At(w, tz),
                })
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    const CAIRO: Tz = Tz::Africa__Cairo;
    const NY: Tz = Tz::America__New_York;
    const LONDON: Tz = Tz::Europe__London;
    const SAMPLE: &str = include_str!("../fixtures/sample.ics");
    const OUTLOOK: &str = include_str!("../fixtures/calendar/outlook.ics");
    const GOOGLE: &str = include_str!("../fixtures/calendar/google.ics");

    /// One date or date-time value read on its own, to check `read_when` value by value.
    #[derive(Debug)]
    struct IcsInstant {
        /// The resolved instant. `None` for all-day values.
        at: Option<DateTime<Utc>>,
        /// The IANA zone the value is in ("UTC" for a Z value, the home zone when floating), `None`
        /// for all-day.
        zone: Option<String>,
        all_day: bool,
        raw: String,
    }

    /// Parse one ICS date or date-time value. `tzid` is the TZID parameter, if any; `home` resolves
    /// floating values.
    fn parse_ics_datetime(
        value: &str,
        tzid: Option<&str>,
        home: Tz,
    ) -> Result<IcsInstant, IcsError> {
        let raw = value.trim().to_owned();
        match read_when(value, tzid, home) {
            Ok(When::Day(_)) => Ok(IcsInstant {
                at: None,
                zone: None,
                all_day: true,
                raw,
            }),
            Ok(When::At(screen, tz)) => Ok(IcsInstant {
                at: Some(resolve(screen, tz)),
                zone: Some(tz.name().to_owned()),
                all_day: false,
                raw,
            }),
            Err(Unread::Bad(e)) => Err(e),
            Err(Unread::Zone) => Err(err(
                &raw,
                format!("unknown TZID zone \"{}\"", tzid.unwrap_or("")),
            )),
        }
    }

    fn iso(i: &IcsInstant) -> String {
        i.at.unwrap()
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }
    fn screen(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap()
    }
    fn z(t: DateTime<Utc>) -> String {
        t.format("%Y-%m-%dT%H:%MZ").to_string()
    }
    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn cal(lines: &[&str]) -> String {
        let mut v = vec!["BEGIN:VCALENDAR"];
        v.extend_from_slice(lines);
        v.push("END:VCALENDAR");
        v.join("\r\n")
    }

    #[test]
    fn utc_value_is_that_exact_instant() {
        let r = parse_ics_datetime("20260105T140000Z", None, CAIRO).unwrap();
        assert!(!r.all_day);
        assert_eq!(r.zone.as_deref(), Some("UTC"));
        assert_eq!(iso(&r), "2026-01-05T14:00:00.000Z");
    }

    #[test]
    fn tzid_value_is_the_instant_that_screen_time_represents() {
        let r = parse_ics_datetime("20260105T093000", Some("America/New_York"), CAIRO).unwrap();
        assert_eq!(r.zone.as_deref(), Some("America/New_York"));
        assert_eq!(iso(&r), "2026-01-05T14:30:00.000Z");
    }

    #[test]
    fn floating_value_is_in_the_home_zone() {
        let r = parse_ics_datetime("20260105T180000", None, CAIRO).unwrap();
        assert_eq!(r.zone.as_deref(), Some("Africa/Cairo"));
        assert_eq!(iso(&r), "2026-01-05T16:00:00.000Z");
    }

    #[test]
    fn all_day_date_stays_a_date_never_an_instant() {
        let r = parse_ics_datetime("20260107", Some("America/New_York"), CAIRO).unwrap();
        assert!(r.all_day && r.at.is_none() && r.zone.is_none());
        assert_eq!(r.raw, "20260107");
    }

    #[test]
    fn malformed_values_are_rejected_by_name() {
        assert!(parse_ics_datetime("2026-01-05", None, CAIRO).is_err());
        assert!(parse_ics_datetime("20260105T0930", None, CAIRO).is_err());
        assert!(parse_ics_datetime("20260230T093000Z", None, CAIRO).is_err());
        assert!(parse_ics_datetime("20260230", None, CAIRO).is_err());
    }

    #[test]
    fn unknown_tzid_is_an_error_not_a_host_zone_fallback() {
        let e = parse_ics_datetime("20260105T093000", Some("America/Atlanta"), CAIRO).unwrap_err();
        assert!(e.to_string().contains("unknown TZID"), "{e}");
    }

    #[test]
    fn windows_zone_names_read_through_cldrs_table() {
        // As CLDR release-49 maps them (territory 001).
        for (windows, iana) in [
            ("Eastern Standard Time", "America/New_York"),
            ("W. Europe Standard Time", "Europe/Berlin"),
            ("GMT Standard Time", "Europe/London"),
            ("Tokyo Standard Time", "Asia/Tokyo"),
            ("AUS Eastern Standard Time", "Australia/Sydney"),
            ("Egypt Standard Time", "Africa/Cairo"),
        ] {
            assert_eq!(zone(windows).map(|t| t.name()), Some(iana), "{windows}");
        }
        assert_eq!(zone("Europe/London"), Some(LONDON), "IANA first");
        assert_eq!(zone(" America/New_York "), Some(NY));
        assert_eq!(zone("Customized Time Zone"), None);
        assert_eq!(zone("Eastern"), None, "no guessing from part of a name");
        let r =
            parse_ics_datetime("20260105T093000", Some("Eastern Standard Time"), CAIRO).unwrap();
        assert_eq!(iso(&r), "2026-01-05T14:30:00.000Z");
        assert_eq!(r.zone.as_deref(), Some("America/New_York"));
    }

    #[test]
    fn the_baked_table_names_its_cldr_release_and_only_real_zones() {
        let head = WINDOWS_ZONES.lines().next().unwrap();
        assert!(head.starts_with("# CLDR release-49 "), "{head}");
        let rows: Vec<&str> = WINDOWS_ZONES.lines().skip(1).collect();
        assert_eq!(rows.len(), 142);
        for r in rows {
            let (_, iana) = r.split_once('\t').unwrap();
            assert!(
                iana.parse::<Tz>().is_ok(),
                "{iana} is not a zone chrono-tz knows"
            );
        }
    }

    #[test]
    fn spring_forward_and_fall_back_resolve_from_the_instant() {
        assert_eq!(
            iso(&parse_ics_datetime("20260308T133000", Some("America/New_York"), CAIRO).unwrap()),
            "2026-03-08T17:30:00.000Z"
        );
        assert_eq!(
            iso(&parse_ics_datetime("20260308T013000", Some("America/New_York"), CAIRO).unwrap()),
            "2026-03-08T06:30:00.000Z"
        );
        assert_eq!(
            iso(&parse_ics_datetime("20261101T013000", Some("America/New_York"), CAIRO).unwrap()),
            "2026-11-01T05:30:00.000Z"
        );
        assert_eq!(
            iso(&parse_ics_datetime("20260308T033000", Some("America/New_York"), CAIRO).unwrap()),
            "2026-03-08T07:30:00.000Z"
        );
    }

    #[test]
    fn a_screen_time_in_a_gap_moves_forward_and_one_in_an_overlap_is_the_first() {
        // 02:30 on 8 March 2026 does not exist in New York: read with EST (-5), 07:30Z, which
        // the clocks there show as 03:30 EDT.
        assert_eq!(
            z(resolve(screen("2026-03-08T02:30"), NY)),
            "2026-03-08T07:30Z"
        );
        // 01:30 on 1 November 2026 happens twice: the first, in EDT (-4).
        assert_eq!(
            z(resolve(screen("2026-11-01T01:30"), NY)),
            "2026-11-01T05:30Z"
        );
        // London: 01:30 on 29 March 2026 does not exist (GMT to BST at 01:00), 01:30Z; 01:30
        // on 25 October 2026 is first in BST, 00:30Z.
        assert_eq!(
            z(resolve(screen("2026-03-29T01:30"), LONDON)),
            "2026-03-29T01:30Z"
        );
        assert_eq!(
            z(resolve(screen("2026-10-25T01:30"), LONDON)),
            "2026-10-25T00:30Z"
        );
    }

    #[test]
    fn cairo_screen_times_across_egypts_2026_transitions() {
        assert_eq!(
            iso(&parse_ics_datetime("20260423T120000", None, CAIRO).unwrap()),
            "2026-04-23T10:00:00.000Z"
        );
        assert_eq!(
            iso(&parse_ics_datetime("20260425T120000", None, CAIRO).unwrap()),
            "2026-04-25T09:00:00.000Z"
        );
    }

    #[test]
    fn date_in_zone_buckets_by_the_zone_day() {
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
        assert_eq!(
            date_in_zone(at("2026-01-05T14:00:00Z"), CAIRO),
            "2026-01-05"
        );
        assert_eq!(
            date_in_zone(at("2026-01-06T02:00:00Z"), CAIRO),
            "2026-01-06"
        );
        assert_eq!(
            date_in_zone(at("2026-01-05T22:00:00Z"), CAIRO),
            "2026-01-06"
        );
        assert_eq!(date_in_zone(at("2026-01-05T22:00:00Z"), NY), "2026-01-05");
    }

    #[test]
    fn durations_read_days_weeks_and_clock_parts() {
        assert_eq!(
            duration("PT45M"),
            Some(Length {
                days: 0,
                secs: 2700
            })
        );
        assert_eq!(
            duration("P1DT2H"),
            Some(Length {
                days: 1,
                secs: 7200
            })
        );
        assert_eq!(duration("P2W"), Some(Length { days: 14, secs: 0 }));
        assert_eq!(
            duration("+PT1H30M15S"),
            Some(Length {
                days: 0,
                secs: 5415
            })
        );
        assert_eq!(duration("-PT15M"), Some(Length::default()));
        assert_eq!(duration("P1H"), None);
        assert_eq!(duration("PT5"), None);
        assert_eq!(duration("45M"), None);
    }

    #[test]
    fn text_is_unescaped_for_people() {
        assert_eq!(unescape("Parents\\, teachers"), "Parents, teachers");
        assert_eq!(unescape("a\\;b\\\\c\\nd"), "a;b\\c d");
    }

    #[test]
    fn reads_every_vevent_in_the_sample_feed() {
        let c = read(SAMPLE, CAIRO).unwrap();
        assert_eq!(c.events.len(), 6);
        assert_eq!(c.skipped, 0);
        let a = c
            .events
            .iter()
            .find(|e| e.uid == "all-day-birthday@vesper.test")
            .unwrap();
        assert_eq!(a.start, When::Day(d("2026-01-07")));
    }

    #[test]
    fn unfolds_a_continuation_line() {
        let folded = cal(&[
            "BEGIN:VEVENT",
            "UID:folded@vesper.test",
            "DTSTART:20260105T120000Z",
            "SUMMARY:a very long summary that",
            "  was folded across two lines",
            "END:VEVENT",
        ]);
        assert_eq!(
            read(&folded, CAIRO).unwrap().events[0].summary,
            "a very long summary that was folded across two lines"
        );
    }

    #[test]
    fn an_alarm_or_a_zone_inside_never_overwrites_the_event() {
        let c = read(GOOGLE, LONDON).unwrap();
        let m = c
            .events
            .iter()
            .find(|e| e.uid == "meeting@calendar.example.com")
            .unwrap();
        assert_eq!(m.summary, "Parents, teachers meeting");
        // The VTIMEZONE's own DTSTART (1970) is not an event.
        assert!(c.events.iter().all(|e| e.start.date().year() > 2000));
    }

    #[test]
    fn a_malformed_event_is_skipped_and_counted_never_the_whole_feed() {
        let good = [
            "BEGIN:VEVENT",
            "UID:good@calendar.example.com",
            "DTSTART:20261022T090000Z",
            "DTEND:20261022T100000Z",
            "SUMMARY:Stand-up",
            "END:VEVENT",
        ];
        for (why, bad) in [
            ("no DTSTART", vec!["SUMMARY:x"]),
            ("a DTSTART that is no date", vec!["DTSTART:2026-10-22"]),
            (
                "a date that does not exist",
                vec!["DTSTART:20260230T090000Z"],
            ),
            (
                "a DTEND that is no date",
                vec!["DTSTART:20261022T090000Z", "DTEND:soon"],
            ),
            (
                "a DURATION that is no duration",
                vec!["DTSTART:20261022T090000Z", "DURATION:an hour"],
            ),
            (
                "an EXDATE that is no date",
                vec![
                    "DTSTART:20261022T090000Z",
                    "RRULE:FREQ=DAILY",
                    "EXDATE:20261023,never",
                ],
            ),
            (
                "a RECURRENCE-ID that is no date",
                vec!["DTSTART:20261022T090000Z", "RECURRENCE-ID:x"],
            ),
            (
                "an RRULE that breaks the RFC",
                vec!["DTSTART:20261022T090000Z", "RRULE:FREQ=DAILY;COUNT=many"],
            ),
            (
                "an RRULE with no FREQ",
                vec!["DTSTART:20261022T090000Z", "RRULE:INTERVAL=2"],
            ),
            (
                "a line with no value",
                vec!["DTSTART:20261022T090000Z", "SUMMARY Swimming"],
            ),
        ] {
            let mut lines = vec!["BEGIN:VEVENT", "UID:bad@calendar.example.com"];
            lines.extend(bad);
            lines.push("END:VEVENT");
            lines.extend(good);
            let c = read(&cal(&lines), CAIRO).unwrap_or_else(|e| panic!("{why}: {e}"));
            assert_eq!(c.skipped, 1, "{why}");
            let names: Vec<&str> = c.events.iter().map(|e| e.summary.as_str()).collect();
            assert_eq!(names, ["Stand-up"], "{why}");
        }
        // A rule the RFC allows but the subset does not work out still shows, on its first date.
        let c = read(
            &cal(&[
                "BEGIN:VEVENT",
                "UID:x",
                "DTSTART:20261022T090000Z",
                "RRULE:FREQ=HOURLY;INTERVAL=4",
                "SUMMARY:Backup check",
                "END:VEVENT",
            ]),
            CAIRO,
        )
        .unwrap();
        assert_eq!((c.events.len(), c.skipped, c.first_only()), (1, 0, 1));
        // An event the feed never closes is counted too.
        let c = read(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261022T090000Z\r\nSUMMARY:x",
            CAIRO,
        )
        .unwrap();
        assert_eq!((c.events.len(), c.skipped), (0, 1));
        // A line it cannot read outside any event is passed over.
        let c = read(
            &cal(&[
                "X-JUNK",
                "BEGIN:VEVENT",
                "DTSTART:20261022",
                "SUMMARY:y",
                "END:VEVENT",
            ]),
            CAIRO,
        )
        .unwrap();
        assert_eq!((c.events.len(), c.skipped), (1, 0));
    }

    #[test]
    fn only_a_body_that_is_not_an_icalendar_fails_the_read() {
        for body in [
            "<!DOCTYPE html><html><body>Sign in</body></html>",
            "",
            "BEGIN:VEVENT\nDTSTART:20261022\nEND:VEVENT",
            "{\"error\": \"not found\"}",
        ] {
            let e = read(body, CAIRO).unwrap_err().to_string();
            assert!(e.contains("not an iCalendar"), "{body}: {e}");
        }
        // Unfolding that cannot be done: the first line continues nothing.
        assert!(read(" BEGIN:VCALENDAR", CAIRO).is_err());
        // A byte-order mark and blank lines before it are forgiven.
        let c = read(
            "\u{feff}BEGIN:VCALENDAR\r\n\r\nBEGIN:VEVENT\r\nDTSTART:20261022\r\nSUMMARY:z\r\nEND:VEVENT\r\nEND:VCALENDAR",
            CAIRO,
        )
        .unwrap();
        assert_eq!(c.events.len(), 1);
    }

    #[test]
    fn quoted_parameter_with_a_colon_does_not_split_early() {
        let (n, p, v) = parse_line("DTSTART;TZID=\"America/New_York\":20260105T093000").unwrap();
        assert_eq!(n, "DTSTART");
        assert_eq!(p, vec![("TZID".to_owned(), "America/New_York".to_owned())]);
        assert_eq!(v, "20260105T093000");
        let (_, _, v) =
            parse_line("X-APPLE-STRUCTURED-LOCATION;X-TITLE=\"Park: north gate\":geo:40.0,-74.0")
                .unwrap();
        assert_eq!(v, "geo:40.0,-74.0");
    }

    #[test]
    fn an_unknown_zone_skips_that_event_and_counts_it() {
        let c = read(OUTLOOK, Tz::Europe__Berlin).unwrap();
        assert_eq!(c.skipped, 1, "the Customized Time Zone event");
        assert!(c.events.iter().all(|e| e.summary != "Supplier call"));
        assert_eq!(c.events.len(), 6);
        // An EXDATE or RECURRENCE-ID in an unknown zone leaves that event out too.
        let x = cal(&[
            "BEGIN:VEVENT",
            "UID:x",
            "DTSTART:20261022T090000Z",
            "RRULE:FREQ=DAILY",
            "EXDATE;TZID=Nowhere Standard Time:20261023T090000",
            "END:VEVENT",
        ]);
        let c = read(&x, CAIRO).unwrap();
        assert_eq!((c.events.len(), c.skipped), (0, 1));
    }

    /// Moved to a time nobody can place: not shown there, and not at the time it left either.
    #[test]
    fn an_occurrence_moved_to_an_unknown_zone_is_gone_from_its_old_time() {
        let x = cal(&[
            "BEGIN:VEVENT",
            "UID:class",
            "DTSTART:20261022T090000Z",
            "RRULE:FREQ=DAILY;COUNT=3",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:class",
            "RECURRENCE-ID:20261023T090000Z",
            "DTSTART;TZID=Nowhere Standard Time:20261023T150000",
            "END:VEVENT",
        ]);
        let c = read(&x, CAIRO).unwrap();
        assert_eq!((c.events.len(), c.skipped), (1, 1));
        let w = c.window(d("2026-10-22"), d("2026-10-30"));
        assert_eq!(w.items.len(), 2, "the 22nd and the 24th");
    }

    #[test]
    fn rules_outside_the_subset_and_rdate_are_first_date_only() {
        let c = read(OUTLOOK, Tz::Europe__Berlin).unwrap();
        let mut first: Vec<&str> = c
            .events
            .iter()
            .filter(|e| e.first_only())
            .map(|e| e.summary.as_str())
            .collect();
        first.sort();
        assert_eq!(
            first,
            ["Backup check", "Month-end report", "Volunteer shift"]
        );
        assert_eq!(c.first_only(), 3);
        let w = c.window(d("2026-10-22"), d("2026-11-05"));
        let month_end: Vec<_> = w
            .items
            .iter()
            .filter(|o| o.summary == "Month-end report")
            .collect();
        assert_eq!(month_end.len(), 1);
        assert!(month_end[0].first_only);
    }

    #[test]
    fn exdate_and_moved_and_cancelled_occurrences() {
        let c = read(GOOGLE, LONDON).unwrap();
        let w = c.window(d("2026-10-22"), d("2026-11-05"));
        let mut swims: Vec<String> = w
            .items
            .iter()
            .filter(|o| o.uid == "swim@calendar.example.com")
            .map(|o| match o.span {
                Span::Timed(a, _) => format!("{} {}", z(a), o.summary),
                Span::Days(..) => unreachable!(),
            })
            .filter(|s| s.as_str() >= "2026-10-22")
            .collect();
        swims.sort();
        assert_eq!(
            swims,
            [
                // 17:00 BST, then 17:00 GMT after the clocks go back on the 25th.
                "2026-10-22T16:00Z Swimming lesson",
                // The 27th is an EXDATE; the 29th moved to 16:00 on the 30th.
                "2026-10-30T16:00Z Swimming lesson (moved)",
                "2026-11-03T17:00Z Swimming lesson",
                "2026-11-05T17:00Z Swimming lesson",
            ]
        );
        // The cancelled bake sale is gone, and is not counted as an event.
        assert!(w.items.iter().all(|o| o.summary != "Bake sale"));
        assert_eq!(c.event_count(), 7);
    }

    #[test]
    fn a_series_that_runs_past_the_caps_is_shown_once_marked() {
        let x = cal(&[
            "BEGIN:VEVENT",
            "UID:never",
            "SUMMARY:Never",
            "DTSTART;VALUE=DATE:20260131",
            "RRULE:FREQ=DAILY;COUNT=5;BYMONTH=2;BYMONTHDAY=31",
            "END:VEVENT",
        ]);
        let c = read(&x, CAIRO).unwrap();
        // COUNT counts from DTSTART, so a window far from it walks every day from 2026, past
        // MAX_STEPS, without a match.
        let w = c.window(d("2099-01-01"), d("2099-01-14"));
        assert_eq!(w.capped, 1);
        assert_eq!(w.items.len(), 1);
        assert!(w.items[0].first_only);
        assert_eq!(
            w.items[0].span,
            Span::Days(d("2026-01-31"), d("2026-01-31"))
        );
    }

    /// One event's lines in a feed of its own.
    fn one_event(lines: &[&str]) -> String {
        let mut v = vec!["BEGIN:VEVENT", "UID:x@calendar.example.com", "SUMMARY:x"];
        v.extend_from_slice(lines);
        v.push("END:VEVENT");
        cal(&v)
    }

    #[test]
    fn a_hostile_value_skips_its_event_and_never_panics() {
        let long_byday = format!("RRULE:FREQ=WEEKLY;BYDAY={}", vec!["MO"; 400].join(","));
        for (why, lines) in [
            (
                "a DURATION of 100,000,000 days",
                vec!["DTSTART:20261022T090000Z", "DURATION:P100000000D"],
            ),
            (
                "more seconds than a duration holds",
                vec!["DTSTART:20261022T090000Z", "DURATION:PT9999999999999999S"],
            ),
            (
                "weeks that overflow when made days",
                vec!["DTSTART:20261022T090000Z", "DURATION:P2000000000000000000W"],
            ),
            (
                "hours that overflow when made seconds",
                vec!["DTSTART:20261022T090000Z", "DURATION:PT3000000000000000H"],
            ),
            (
                "a day over ten years",
                vec!["DTSTART:20261022T090000Z", "DURATION:P3654D"],
            ),
            (
                "an all-day DURATION over ten years",
                vec!["DTSTART;VALUE=DATE:20261022", "DURATION:P600W"],
            ),
            (
                "a DTEND a century on",
                vec!["DTSTART:20261022T090000Z", "DTEND:21261022T090000Z"],
            ),
            (
                "an all-day DTEND millennia on",
                vec!["DTSTART;VALUE=DATE:20261022", "DTEND;VALUE=DATE:99991231"],
            ),
            (
                "a BYDAY outside ASCII",
                vec![
                    "DTSTART:20261022T090000Z",
                    "RRULE:FREQ=WEEKLY;BYDAY=1\u{20ac}",
                ],
            ),
            (
                "a BYDAY list longer than a year",
                vec!["DTSTART:20261022T090000Z", long_byday.as_str()],
            ),
        ] {
            let c = read(&one_event(&lines), CAIRO).unwrap_or_else(|e| panic!("{why}: {e}"));
            assert_eq!((c.events.len(), c.skipped), (0, 1), "{why}");
            // And the window over what is left is worked out.
            assert!(c.window(d("2026-10-22"), d("2026-11-05")).items.is_empty());
        }
        // Ten years exactly is still an event, and every day of it is there.
        let c = read(
            &one_event(&["DTSTART;VALUE=DATE:20261022", "DURATION:P3653D"]),
            CAIRO,
        )
        .unwrap();
        assert_eq!(c.skipped, 0);
        let w = c.window(d("2036-10-20"), d("2036-10-20"));
        assert_eq!(
            w.items[0].span,
            Span::Days(d("2026-10-22"), d("2036-10-21"))
        );
    }

    #[test]
    fn a_long_weekly_event_is_there_on_every_day_it_runs() {
        // Monday 09:00 to Friday 17:00, every week: under way on Thursday and Friday too.
        let c = read(
            &one_event(&[
                "DTSTART;TZID=Africa/Cairo:20261019T090000",
                "DTEND;TZID=Africa/Cairo:20261023T170000",
                "RRULE:FREQ=WEEKLY",
            ]),
            CAIRO,
        )
        .unwrap();
        for (day, noon) in [
            ("2026-10-29", "2026-10-29T10:00Z"),
            ("2026-10-30", "2026-10-30T10:00Z"),
        ] {
            let w = c.window(d(day), d(day));
            let running = w.items.iter().any(|o| match o.span {
                Span::Timed(a, b) => z(a).as_str() <= noon && noon < z(b).as_str(),
                Span::Days(..) => false,
            });
            assert!(running, "{day}: {:?}", w.items);
        }
    }

    #[test]
    fn a_long_event_widens_the_look_back_only_so_far() {
        // Every day an occurrence that lasts 3000 days: the ones begun in the last year or so are
        // looked for, not the 2,400 that began since 2020.
        let c = read(
            &one_event(&[
                "DTSTART:20200101T090000Z",
                "DURATION:P3000D",
                "RRULE:FREQ=DAILY",
            ]),
            CAIRO,
        )
        .unwrap();
        let n = c.window(d("2026-10-22"), d("2026-10-22")).items.len();
        assert!(
            (MAX_LOOKBACK_DAYS as usize..MAX_LOOKBACK_DAYS as usize + 5).contains(&n),
            "{n}"
        );
    }

    #[test]
    fn a_long_summary_and_uid_are_cut_to_size() {
        let summary = format!("SUMMARY:{}", "\u{e9}".repeat(10_000));
        let uid = format!("UID:{}", "u".repeat(10_000));
        let c = read(
            &cal(&[
                "BEGIN:VEVENT",
                &uid,
                &summary,
                "DTSTART:20261022T090000Z",
                "END:VEVENT",
            ]),
            CAIRO,
        )
        .unwrap();
        let e = &c.events[0];
        assert_eq!(e.summary.chars().count(), MAX_SUMMARY_CHARS);
        assert_eq!(e.uid.chars().count(), MAX_UID_CHARS);
        assert!(e.summary.chars().all(|ch| ch == '\u{e9}'));
    }

    #[test]
    fn many_exdates_are_looked_up_not_searched() {
        // A daily series with 300,000 EXDATEs, none of them its own: each of the window's 366
        // occurrences is one lookup, so this takes milliseconds (searching them all took seconds).
        let ex: Vec<String> = (0..300_000)
            .map(|i| {
                let day = d("2000-01-01") + Duration::days(i % 9000);
                format!("{}T1{}0000Z", day.format("%Y%m%d"), i % 10)
            })
            .collect();
        let exdate = format!("EXDATE:{}", ex.join(","));
        let c = read(
            &one_event(&[
                "DTSTART:20250101T090000Z",
                "DURATION:P365D",
                "RRULE:FREQ=DAILY",
                &exdate,
                "EXDATE:20261020T090000Z",
                "EXDATE;VALUE=DATE:20261021",
            ]),
            CAIRO,
        )
        .unwrap();
        let t = std::time::Instant::now();
        let w = c.window(d("2026-10-22"), d("2026-10-22"));
        assert!(t.elapsed().as_secs_f64() < 0.5, "{:?}", t.elapsed());
        // The two that are its own are left out: by instant, and by date.
        let starts: Vec<String> = w
            .items
            .iter()
            .filter_map(|o| match o.span {
                Span::Timed(a, _) => Some(z(a)),
                Span::Days(..) => None,
            })
            .collect();
        assert!(!starts.contains(&"2026-10-20T09:00Z".to_owned()));
        assert!(!starts.contains(&"2026-10-21T09:00Z".to_owned()));
        assert!(starts.contains(&"2026-10-19T09:00Z".to_owned()));
        assert!(starts.contains(&"2026-10-22T09:00Z".to_owned()));
    }

    #[test]
    fn a_feed_gives_a_window_so_many_occurrences_then_skips_the_rest() {
        // More one-off events on one day than the budget: the rest are skipped and counted.
        let mut lines = Vec::new();
        for i in 0..MAX_FEED_OCCURRENCES + 50 {
            lines.extend([
                "BEGIN:VEVENT".to_owned(),
                format!("UID:{i}@calendar.example.com"),
                "SUMMARY:Family".to_owned(),
                "DTSTART:20261022T090000Z".to_owned(),
                "END:VEVENT".to_owned(),
            ]);
        }
        // An event far from the window costs nothing.
        lines.extend(
            [
                "BEGIN:VEVENT",
                "UID:old@calendar.example.com",
                "SUMMARY:School",
                "DTSTART:20101022T090000Z",
                "END:VEVENT",
            ]
            .map(str::to_owned),
        );
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let c = read(&cal(&refs), CAIRO).unwrap();
        let w = c.window(d("2026-10-22"), d("2026-10-22"));
        assert_eq!(w.items.len(), MAX_FEED_OCCURRENCES as usize);
        assert_eq!(w.skipped, 50);

        // Repeating events that each walk thousands of steps run the feed's work budget out.
        let mut lines = Vec::new();
        for i in 0..80 {
            lines.extend([
                "BEGIN:VEVENT".to_owned(),
                format!("UID:{i}@calendar.example.com"),
                "SUMMARY:Work".to_owned(),
                "DTSTART:19900101T090000Z".to_owned(),
                "RRULE:FREQ=DAILY;COUNT=9000".to_owned(),
                "END:VEVENT".to_owned(),
            ]);
        }
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let c = read(&cal(&refs), CAIRO).unwrap();
        let w = c.window(d("2026-10-22"), d("2026-10-22"));
        assert!(w.skipped > 0 && w.skipped < 80, "{}", w.skipped);
        assert_eq!(w.capped, 0);
    }

    /// Lines joined the plain way, to compare with.
    fn unfold_plainly(text: &str) -> Vec<String> {
        let norm = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut out: Vec<String> = Vec::new();
        for raw in norm.split('\n') {
            if raw.starts_with([' ', '\t']) {
                let prev = out.pop().unwrap();
                out.push(format!("{prev}{}", &raw[1..]));
            } else if !raw.is_empty() || !out.is_empty() {
                out.push(raw.to_owned());
            }
        }
        out.retain(|l| !l.is_empty());
        out
    }

    #[test]
    fn unfolding_joins_the_same_lines_as_ever() {
        for text in [
            "",
            "A:1",
            "A:1\r\n 2\r\n\t3\r\nB:4\r\n",
            "\r\n\r\nA:1\n 2\r 3\rB:4",
            "A:1\n\n 2\n\n\nB:4\n ",
            "A:\u{e9}\r\n \u{e8}\u{1f600}\r\n  two spaces\r\n",
        ] {
            let lines: Vec<_> = unfold(text).unwrap().collect();
            assert_eq!(lines, unfold_plainly(text), "{text:?}");
        }
        for text in [SAMPLE, OUTLOOK, GOOGLE] {
            let lines: Vec<_> = unfold(text).unwrap().collect();
            assert_eq!(lines, unfold_plainly(text));
        }
        assert!(unfold(" A:1").is_err() && unfold("\n\n\tA:1").is_err());
    }

    #[test]
    fn a_feed_of_continuation_lines_unfolds_in_no_time() {
        // 4.8 MB, one line folded into 1.6 million pieces of one character.
        let text = format!("SUMMARY:{}", "\n a".repeat(1_600_000));
        let start = std::time::Instant::now();
        let lines: Vec<_> = unfold(&text).unwrap().collect();
        let took = start.elapsed();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 8 + 1_600_000);
        assert!(took.as_secs_f64() < 2.0, "{took:?}");
    }
}
