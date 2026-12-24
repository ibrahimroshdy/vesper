//! The calendar widget: every calendar feed, read together every five minutes but each on its
//! own (decision W17). A feed that fails keeps its last good events, marked stale in `feeds`, and
//! never blanks the others; only when no feed reads at all is the whole read an error (and the
//! hub keeps the last good payload, as for any widget).
//!
//! Feeds come from the config file (`widgets.calendars`, or the old one-feed `widgets.calendar`)
//! and, with the hub on, from the panel (decisions W34 and D48): links pasted there and calendars
//! on CalDAV accounts, kept in the hub's database with their secrets sealed. The hub's
//! [`Live`] reads the panel's list again every round, so a calendar added, changed or removed
//! there reaches the screens without a restart; with no feed of either kind there is no calendar
//! widget at all, exactly as before the panel could add one.
//!
//! Items are events, and occurrences of repeating ones, that touch today or the next N days in
//! the home zone: one running since yesterday is today's too. All-day events are calendar DATES
//! taken from their literal DTSTART and DTEND, so a birthday can never slide to the wrong day.
//! A feed's last good read is kept parsed, so its occurrences move on with the days even while
//! it fails.
//!
//! A feed is someone else's server (decision W28): its body is read up to `MAX_FEED_BYTES`, it
//! is parsed and worked out on a blocking thread (never on the runtime that serves the screens),
//! and its error reaches the panel and the screens cut to `MAX_ERROR_CHARS`.

use crate::cache::{iso, ok_widget, retry_in, Clock, WidgetDef};
use crate::caldav;
use crate::config::{Calendars, FEEDS_MAX};
use crate::http::Http;
use crate::ics::{self, Calendar, Span};
use crate::secret::{aad, Hidden, Secrets};
use crate::store::{PanelSource, Store};
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Timelike, Utc};
use chrono_tz::Tz;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;
use vesper_types::{CalendarItem, CalendarPayload, FeedStatus, MarkerColour, WidgetData};

/// One feed's wait, under the hub's 30 s ceiling for a whole widget read.
const FEED_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);
/// A whole round's wait (the registry's ceiling for any widget).
const ROUND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
/// How often every feed is read again.
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(300);
/// How long a request waits for the first round after start.
const PRIME_WAIT: std::time::Duration = std::time::Duration::from_secs(8);

/// The largest feed body read: a bigger one is an error, and the feed keeps its last good read.
pub const MAX_FEED_BYTES: usize = 5_000_000;

/// The longest a feed's error is, in characters, on the panel and the screens.
pub const MAX_ERROR_CHARS: usize = 120;

/// What a panel link feed says when its sealed link does not open (the key changed or was lost).
pub const UNREADABLE_LINK: &str = "Can't read the saved link: add it again";
/// What a CalDAV feed says when its account's sealed password does not open.
pub const UNREADABLE_PASSWORD: &str = "Can't read the saved password: sign in again";
/// What a panel feed past the hub's limit says: feeds added to the config file since may have
/// taken its place (the config's come first).
pub const OVER_LIMIT: &str = "Over the hub's 8 calendars: remove one to have this read";

/// An error cut to `MAX_ERROR_CHARS`.
fn short(e: &str) -> String {
    if e.chars().count() <= MAX_ERROR_CHARS {
        return e.to_owned();
    }
    format!("{}...", ics::clip(e, MAX_ERROR_CHARS - 3))
}

/// What the hub knows of one feed between reads.
#[derive(Debug, Clone, Default)]
pub struct FeedRead {
    /// The last good read: when, and the feed as read (shared, so a round's payload is built
    /// off the lock without copying it).
    pub good: Option<(DateTime<Utc>, Arc<Calendar>)>,
    /// Why the last read failed; `None` after a good one.
    pub error: Option<String>,
}

fn hm(t: DateTime<Utc>, tz: Tz) -> String {
    t.with_timezone(&tz).format("%H:%M").to_string()
}

fn ymd(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// What one feed gives between `today` and `today + horizon_days` in `home`.
pub struct FeedItems {
    /// What the screens are sent, yesterday's all-day events too.
    pub items: Vec<CalendarItem>,
    /// How many of them are today's or to come.
    pub upcoming: u32,
    /// Series that ran past the reader's caps (shown once, marked Repeats).
    pub capped: u32,
    /// Events not worked out because the feed's budget for the window ran out.
    pub skipped: u32,
}

/// The items one feed gives between `today` and `today + horizon_days` in `home`.
fn items_of(
    cal: &Calendar,
    name: &str,
    colour: MarkerColour,
    home: Tz,
    today: NaiveDate,
    horizon_days: u32,
) -> FeedItems {
    let to = today
        .checked_add_signed(Duration::days(i64::from(horizon_days)))
        .unwrap_or(today);
    let yesterday = today.pred_opt().unwrap_or(today);
    let mut upcoming = 0;
    let day_start = ics::resolve(today.and_time(NaiveTime::MIN), home);
    let w = cal.window(today, to);
    let items = w
        .items
        .into_iter()
        .filter_map(|o| {
            let (start_date, start_time, last_date, end_time, all_day) = match o.span {
                Span::Days(first, last) => {
                    // Yesterday's too: it is still that day west of here ([`in_zone`]).
                    if first > to || last < yesterday {
                        return None;
                    }
                    upcoming += u32::from(last >= today);
                    (first, None, (last != first).then_some(last), None, true)
                }
                Span::Timed(a, b) => {
                    let (first, start, last, end) = placed(a, (b > a).then_some(b), home);
                    if first > to || (b <= day_start && a < day_start) {
                        return None;
                    }
                    upcoming += 1;
                    (first, Some(start), last, end, false)
                }
            };
            Some(CalendarItem {
                uid: o.uid,
                summary: o.summary,
                start_date: ymd(start_date),
                start_time,
                all_day,
                recurring: o.first_only,
                feed: Some(name.to_owned()),
                colour: Some(colour),
                last_date: last_date.map(ymd),
                end_time,
            })
        })
        .collect();
    FeedItems {
        items,
        upcoming,
        capped: w.capped,
        skipped: w.skipped,
    }
}

/// One feed in a payload: its name and colour, and how its reads went.
struct Slot<'a> {
    name: &'a str,
    colour: MarkerColour,
    read: &'a FeedRead,
}

/// A timed event's `startDate`, `startTime`, `lastDate` and `endTime` in `tz`.
fn placed(
    start: DateTime<Utc>,
    end: Option<DateTime<Utc>>,
    tz: Tz,
) -> (NaiveDate, String, Option<NaiveDate>, Option<String>) {
    let first = start.with_timezone(&tz).date_naive();
    // The last day it runs into: the end's own date, but an end at midnight runs into none of
    // that day, and its "00:00" is the midnight closing the day before (the screen reads it so).
    let last = end.map(|b| {
        let b = b.with_timezone(&tz);
        match b.date_naive().pred_opt() {
            Some(before) if b.time().num_seconds_from_midnight() == 0 => before,
            _ => b.date_naive(),
        }
    });
    (
        first,
        hm(start, tz),
        last.filter(|l| *l > first),
        end.map(|b| hm(b, tz)),
    )
}

/// `p` with every date and time in `to`, for a screen whose layout's place is there. An all-day
/// event is its calendar day everywhere. A payload that does not say its zone is left as it is.
pub fn in_zone(mut p: CalendarPayload, to: Tz, now: DateTime<Utc>) -> CalendarPayload {
    let Some(from) = p.zone.as_deref().and_then(|z| z.parse::<Tz>().ok()) else {
        return p;
    };
    if from == to {
        return p;
    }
    let utc = |t: f64| DateTime::<Utc>::from_timestamp(t as i64, 0);
    for e in &mut p.items {
        let (start, end) = vesper_core::scene::calendar_times(from, e);
        let Some(start) = start.and_then(utc) else {
            continue;
        };
        let (first, time, last, end) = placed(start, end.and_then(utc), to);
        e.start_date = ymd(first);
        e.start_time = Some(time);
        e.last_date = last.map(ymd);
        e.end_time = end;
    }
    // Stable: what falls together keeps the feeds' order.
    p.items.sort_by(by_day);
    p.today = ymd(now.with_timezone(&to).date_naive());
    p.zone = Some(to.name().to_owned());
    p
}

/// By day; all-day events lead their day; then by clock time.
fn by_day(a: &CalendarItem, b: &CalendarItem) -> std::cmp::Ordering {
    a.start_date
        .cmp(&b.start_date)
        .then(b.all_day.cmp(&a.all_day))
        .then(a.start_time.cmp(&b.start_time))
}

fn build(home: Tz, horizon_days: u32, slots: &[Slot], now: DateTime<Utc>) -> CalendarPayload {
    let today = now.with_timezone(&home).date_naive();
    let mut items: Vec<(usize, CalendarItem)> = Vec::new();
    let mut feeds = Vec::new();
    for (i, s) in slots.iter().enumerate() {
        let read = s.read;
        let mut status = FeedStatus {
            name: s.name.to_owned(),
            colour: s.colour,
            updated_at: None,
            stale: read.error.is_some() || read.good.is_none(),
            error: read.error.clone(),
            events: 0,
            upcoming: 0,
            skipped: 0,
            first_only: 0,
        };
        if read.good.is_none() && read.error.is_none() {
            status.error = Some("not read yet".into());
        }
        if let Some((at, cal)) = &read.good {
            let mine = items_of(cal, s.name, s.colour, home, today, horizon_days);
            status.updated_at = Some(iso(*at));
            status.events = cal.event_count();
            status.upcoming = mine.upcoming;
            status.skipped = cal.skipped.saturating_add(mine.skipped);
            status.first_only = cal.first_only().saturating_add(mine.capped);
            items.extend(mine.items.into_iter().map(|it| (i, it)));
        }
        feeds.push(status);
    }
    // Then the feeds' order, title.
    items.sort_by(|(fa, a), (fb, b)| {
        by_day(a, b)
            .then(fa.cmp(fb))
            .then(a.summary.cmp(&b.summary))
    });
    CalendarPayload {
        zone: Some(home.name().to_owned()),
        today: ymd(today),
        horizon_days,
        items: items.into_iter().map(|(_, it)| it).collect(),
        feeds,
    }
}

/// The payload from every config feed's state at `now`.
pub fn payload(cals: &Calendars, reads: &[FeedRead], now: DateTime<Utc>) -> CalendarPayload {
    let none = FeedRead::default();
    let slots: Vec<Slot> = cals
        .feeds
        .iter()
        .enumerate()
        .map(|(i, f)| Slot {
            name: &f.name,
            colour: f.colour,
            read: reads.get(i).unwrap_or(&none),
        })
        .collect();
    build(cals.home_zone, cals.horizon_days, &slots, now)
}

/// Read one ICS feed: fetch (at most `MAX_FEED_BYTES`), judge the status, parse on a blocking
/// thread.
async fn read_feed(http: &dyn Http, url: &str, home: Tz) -> Result<Calendar, String> {
    let res = http.get_limited(url, MAX_FEED_BYTES).await.map_err(|e| {
        // reqwest's whole word for a name that does not resolve, a refused connection, no TLS.
        if e.contains("error sending request") {
            "the hub cannot reach that address".to_owned()
        } else {
            e
        }
    })?;
    match res.status {
        200..300 => {}
        n @ (401 | 403) => return Err(format!("{LINK_REFUSED} ({n})")),
        n @ (404 | 410) => return Err(format!("{NO_CALENDAR_THERE} ({n})")),
        n => return Err(format!("calendar feed responded {n}")),
    }
    tokio::task::spawn_blocking(move || {
        ics::read(&res.body, home).map_err(|_| {
            let page = res.body.trim_start_matches('\u{feff}').trim_start();
            if page.starts_with('<') {
                WEB_PAGE
            } else {
                GIVES_NONE
            }
            .to_owned()
        })
    })
    .await
    .unwrap_or_else(|_| Err("calendar read stopped".into()))
}

/// Why a link gives no calendar, when it is the link that is wrong: [`wrong_link`].
const LINK_REFUSED: &str = "that link was refused";
const NO_CALENDAR_THERE: &str = "there is no calendar at that link";
const WEB_PAGE: &str = "that link gives a web page, not a calendar";
const GIVES_NONE: &str = "that link gives no calendar";

/// Whether a read failed for the link itself, so that another link is what helps.
pub fn wrong_link(error: &str) -> bool {
    [LINK_REFUSED, NO_CALENDAR_THERE, WEB_PAGE, GIVES_NONE]
        .iter()
        .any(|w| error.starts_with(w))
}

/// The span a CalDAV calendar is asked for: from the start of yesterday in `home` to the start
/// of the day `horizon_days + 2` days ahead, in UTC. It covers every day the widget shows, an
/// event running since yesterday, and the zones either side of the home zone.
pub fn caldav_window(
    now: DateTime<Utc>,
    home: Tz,
    horizon_days: u32,
) -> (DateTime<Utc>, DateTime<Utc>) {
    let today = now.with_timezone(&home).date_naive();
    let day = |n: i64| {
        let d = today.checked_add_signed(Duration::days(n)).unwrap_or(today);
        ics::resolve(d.and_time(NaiveTime::MIN), home)
    };
    (day(-1), day(i64::from(horizon_days) + 2))
}

/// Where one feed's events come from, as a round reads it.
#[derive(Debug, Clone)]
pub enum Source {
    /// An ICS address: the config's, or a link pasted in the panel.
    Link(Hidden),
    /// A calendar on a CalDAV account.
    CalDav {
        account: caldav::Account,
        calendar: String,
    },
    /// A panel feed whose sealed secret does not open: shown with these words, never read.
    Unreadable(String),
}

/// A feed as a round reads it. `key` names it across rounds: `config:N` for the config's Nth
/// feed, `panel:ID` for the panel's.
#[derive(Debug, Clone)]
pub struct LiveFeed {
    pub key: String,
    pub name: String,
    pub colour: MarkerColour,
    pub source: Source,
}

/// Read one feed, whatever its source.
pub async fn read_source(
    http: &dyn Http,
    source: &Source,
    home: Tz,
    horizon_days: u32,
    now: DateTime<Utc>,
) -> Result<Calendar, String> {
    match source {
        Source::Link(url) => read_feed(http, url.expose(), home).await,
        Source::CalDav { account, calendar } => {
            let (start, end) = caldav_window(now, home, horizon_days);
            let text = account
                .read(http, calendar, start, end, MAX_FEED_BYTES)
                .await
                .map_err(|e| e.message().to_owned())?;
            tokio::task::spawn_blocking(move || ics::read(&text, home).map_err(|e| e.to_string()))
                .await
                .unwrap_or_else(|_| Err("calendar read stopped".into()))
        }
        Source::Unreadable(why) => Err(why.clone()),
    }
}

/// How the config's feeds' keys begin.
const CONFIG_KEY: &str = "config:";

/// The config's feeds as a round reads them.
fn config_feeds(cals: &Calendars) -> Vec<LiveFeed> {
    cals.feeds
        .iter()
        .enumerate()
        .map(|(i, f)| LiveFeed {
            key: format!("{CONFIG_KEY}{i}"),
            name: f.name.clone(),
            colour: f.colour,
            source: Source::Link(Hidden::new(f.url.clone())),
        })
        .collect()
}

/// Which feeds a round reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Every feed (the five-minute round).
    All,
    /// Only feeds never read or marked due (after a change in the panel): the rest are kept.
    Due,
    /// Those, and the ones whose last read failed.
    Failed,
}

/// One feed as the hub keeps it between rounds.
#[derive(Debug, Default)]
struct Kept {
    read: FeedRead,
    /// Reads failed in a row.
    failures: u32,
    /// Read it at the next round, whatever the mode (a new password).
    due: bool,
    /// Moved on by every change from the panel (a new link, a new password, a removal). A round
    /// under way notes it first, and drops what it read for a feed changed since.
    change: u64,
    /// Removed in the panel: a round that began before leaves it out of what it makes.
    removed: bool,
}

/// Every feed's reads, by key.
#[derive(Debug, Default)]
pub struct Reads(Mutex<HashMap<String, Kept>>);

/// Where each feed stood when a round began.
type Marks = HashMap<String, u64>;

impl Reads {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Kept>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Taken before a round lists its feeds, so a change made from then on is seen as one.
    fn marks(&self) -> Marks {
        self.lock()
            .iter()
            .map(|(k, v)| (k.clone(), v.change))
            .collect()
    }

    /// Change what is kept of `key`, so a round under way leaves it alone.
    fn changed(&self, key: &str, f: impl FnOnce(&mut Kept)) {
        let mut kept = self.lock();
        let k = kept.entry(key.to_owned()).or_default();
        k.change = k.change.wrapping_add(1);
        f(k);
    }

    /// How soon to try the feeds that failed again: what the latest to fail waits.
    fn retry_in(&self) -> Option<std::time::Duration> {
        self.lock()
            .values()
            .filter_map(|k| retry_in(EVERY, k.failures))
            .min()
    }
}

/// What one round made.
struct Made {
    /// Every feed there is now, with its last good events and how its last read went.
    payload: CalendarPayload,
    /// Each of them by its key, in the payload's order.
    keys: Vec<String>,
    /// The oldest good read (now, with none).
    at: DateTime<Utc>,
    /// Whether any feed has a good read.
    read: bool,
    /// Why, when every feed's last read failed.
    failed: Option<String>,
    /// The envelope's `source`.
    source: String,
}

/// Whether the hub reads just the one feed of the old one-feed config form: its error and label
/// carry no name then, as before.
fn only_one(cals: &Calendars, feeds: &[&LiveFeed]) -> bool {
    cals.single && feeds.len() == 1
}

/// One round over `feeds`, listed after `marks` were taken: read those `mode` picks, each on its
/// own and all at once, keep what each gave unless the panel changed it meanwhile, and build the
/// payload off the async thread. `Err` only when that build stopped.
async fn run(
    cals: &Calendars,
    feeds: &[LiveFeed],
    reads: &Reads,
    marks: &Marks,
    mode: Mode,
    http: Arc<dyn Http>,
    now: &Clock,
) -> Result<Made, String> {
    let (home, horizon_days) = (cals.home_zone, cals.horizon_days);
    let start = now();
    let picked: Vec<&LiveFeed> = {
        let kept = reads.lock();
        feeds
            .iter()
            .filter(|f| !matches!(f.source, Source::Unreadable(_)))
            .filter(|f| {
                mode == Mode::All
                    || kept.get(&f.key).is_none_or(|k| {
                        k.due
                            || (k.read.good.is_none() && k.read.error.is_none())
                            || (mode == Mode::Failed && k.failures > 0)
                    })
            })
            .collect()
    };
    let handles: Vec<_> = picked
        .iter()
        .map(|f| {
            let (http, source) = (http.clone(), f.source.clone());
            tokio::spawn(async move {
                tokio::time::timeout(
                    FEED_TIMEOUT,
                    read_source(&*http, &source, home, horizon_days, start),
                )
                .await
                .unwrap_or_else(|_| Err("calendar feed did not answer in time".into()))
            })
        })
        .collect();
    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        results.push(
            h.await
                .unwrap_or_else(|_| Err("calendar read stopped".into())),
        );
    }
    let t = now();
    let current: Vec<(&LiveFeed, FeedRead)> = {
        let mut kept = reads.lock();
        for (f, result) in picked.iter().zip(results) {
            let k = kept.entry(f.key.clone()).or_default();
            if k.change != marks.get(&f.key).copied().unwrap_or_default() {
                // Read for the link or the password it had: the next round reads the new one.
                continue;
            }
            match result {
                Ok(cal) => {
                    k.read.good = Some((t, Arc::new(cal)));
                    k.read.error = None;
                    k.failures = 0;
                }
                // Whatever the feed or the network said, no longer than a line.
                Err(e) => {
                    k.read.error = Some(short(&e));
                    k.failures = k.failures.saturating_add(1);
                }
            }
            k.due = false;
        }
        // Feeds gone are forgotten; one added since this round began is the next one's.
        kept.retain(|key, k| {
            feeds.iter().any(|f| &f.key == key) || marks.get(key) != Some(&k.change)
        });
        feeds
            .iter()
            .filter(|f| !kept.get(&f.key).is_some_and(|k| k.removed))
            .map(|f| {
                let mut read = kept.get(&f.key).map(|k| k.read.clone()).unwrap_or_default();
                // Said here and not kept: the round it can be read again, it is.
                if let Source::Unreadable(why) = &f.source {
                    read.error = Some(why.clone());
                }
                (f, read)
            })
            .collect()
    };
    let listed: Vec<&LiveFeed> = current.iter().map(|(f, _)| *f).collect();
    let single = only_one(cals, &listed);
    let source = label(&listed);
    let errors: Vec<String> = current
        .iter()
        .filter_map(|(f, r)| {
            r.error.as_ref().map(|e| {
                if single {
                    e.clone()
                } else {
                    format!("{}: {e}", f.name)
                }
            })
        })
        .collect();
    let failed = (!current.is_empty() && errors.len() == current.len()).then(|| errors.join("; "));
    let oldest = current
        .iter()
        .filter_map(|(_, r)| r.good.as_ref().map(|(at, _)| *at))
        .min();
    let keys = listed.iter().map(|f| f.key.clone()).collect();
    // Working out every feed's occurrences is the slow part: off the runtime, as the parse is.
    let parts: Vec<(String, MarkerColour, FeedRead)> = current
        .into_iter()
        .map(|(f, read)| (f.name.clone(), f.colour, read))
        .collect();
    let payload = tokio::task::spawn_blocking(move || {
        let slots: Vec<Slot> = parts
            .iter()
            .map(|(name, colour, read)| Slot {
                name,
                colour: *colour,
                read,
            })
            .collect();
        build(home, horizon_days, &slots, t)
    })
    .await
    .map_err(|_| "calendar read stopped".to_owned())?;
    Ok(Made {
        payload,
        keys,
        at: oldest.unwrap_or(t),
        read: oldest.is_some(),
        failed,
        source,
    })
}

/// One round over the config's feeds: read every one at once, keep what each gave, and build
/// the payload, dated by the oldest feed's last good read. `Err` only when no feed read.
pub async fn round(
    cals: &Calendars,
    reads: &Reads,
    http: Arc<dyn Http>,
    now: &Clock,
) -> Result<(DateTime<Utc>, CalendarPayload), String> {
    config_round(cals, reads, http, now)
        .await
        .map(|m| (m.at, m.payload))
}

async fn config_round(
    cals: &Calendars,
    reads: &Reads,
    http: Arc<dyn Http>,
    now: &Clock,
) -> Result<Made, String> {
    let feeds = config_feeds(cals);
    let made = run(cals, &feeds, reads, &reads.marks(), Mode::All, http, now).await?;
    match made.failed {
        Some(why) => Err(why),
        None => Ok(made),
    }
}

/// The envelope's `source`: the one feed's host in the old one-feed form, else every feed's
/// name.
fn label(feeds: &[&LiveFeed]) -> String {
    if feeds.is_empty() {
        return "calendar".into();
    }
    let names: Vec<&str> = feeds.iter().map(|f| f.name.as_str()).collect();
    names.join(", ")
}

/// The calendar widget for a server without the hub: the config's feeds, in the registry.
pub fn widget(cals: Calendars, http: Arc<dyn Http>, now: Clock) -> WidgetDef {
    let reads: Arc<Reads> = Arc::default();
    let cals = Arc::new(cals);
    // Five minutes: calendars change on the scale of hours.
    WidgetDef::new("calendar", "calendar", EVERY, move || {
        let (cals, reads, http, now) = (cals.clone(), reads.clone(), http.clone(), now.clone());
        async move {
            let m = config_round(&cals, &reads, http, &now).await?;
            ok_widget("calendar", &m.source, m.at, m.payload)
        }
    })
}

/// The panel's side of the hub's calendars: where they are kept, and the key that opens them.
#[derive(Clone)]
pub struct Panel {
    pub store: Store,
    pub secrets: Secrets,
}

impl Panel {
    /// Every panel feed as a round reads it, its secret opened (on a blocking thread).
    async fn feeds(&self) -> Result<Vec<LiveFeed>, String> {
        let (store, secrets) = (self.store.clone(), self.secrets.clone());
        tokio::task::spawn_blocking(move || {
            let rows = store.calendar_feeds().map_err(|e| e.to_string())?;
            Ok(rows
                .into_iter()
                .map(|f| {
                    let source = match f.source {
                        PanelSource::Link(sealed) => {
                            match secrets.open(&aad("calendar_feeds", f.id, "link"), &sealed) {
                                Ok(url) => Source::Link(url),
                                Err(_) => Source::Unreadable(UNREADABLE_LINK.into()),
                            }
                        }
                        PanelSource::CalDav { account, calendar } => {
                            let opened = secrets.open(
                                &aad("calendar_accounts", account.id, "password"),
                                &account.password,
                            );
                            match opened {
                                Ok(pw) => {
                                    let provider = caldav::Provider::parse(&account.provider)
                                        .unwrap_or(caldav::Provider::Caldav);
                                    match caldav::Account::new(
                                        provider,
                                        &account.server,
                                        &account.username,
                                        pw,
                                    ) {
                                        Ok(account) => Source::CalDav { account, calendar },
                                        Err(e) => Source::Unreadable(e.message().to_owned()),
                                    }
                                }
                                Err(_) => Source::Unreadable(UNREADABLE_PASSWORD.into()),
                            }
                        }
                    };
                    LiveFeed {
                        key: panel_key(f.id),
                        name: f.name,
                        colour: f.colour,
                        source,
                    }
                })
                .collect())
        })
        .await
        .map_err(|_| "reading the saved calendars stopped".to_owned())?
    }
}

/// The key a panel feed's reads are kept under.
pub fn panel_key(id: i64) -> String {
    format!("panel:{id}")
}

/// The calendar widget as the screens have it.
#[derive(Default)]
struct Entry {
    /// The last widget with a payload, and whether every feed in it was the config's.
    last: Option<(WidgetData<Value>, bool)>,
    current: Option<WidgetData<Value>>,
    /// Feeds in the last round that saw the list (`None` before one): with none there is no
    /// calendar.
    feeds: Option<usize>,
    /// A calendar with no feeds, for the screens that may still hold an old one; `Some` only while
    /// there is no feed and the hub has had one.
    cleared: Option<WidgetData<Value>>,
    /// A feed was removed since the hub started.
    removed: bool,
}

impl Entry {
    /// The last widget, marked stale: its payload as it was and its own time, as the registry
    /// keeps any widget whose read failed.
    fn stale(&self, why: String) -> WidgetData<Value> {
        match &self.last {
            Some((w, _)) => WidgetData {
                ok: false,
                stale: true,
                error: Some(why),
                ..w.clone()
            },
            None => WidgetData::failed("calendar", "calendar", None, &why),
        }
    }

    /// Take a round's outcome.
    ///
    /// When every feed failed the screens still get what the round built (the feeds there are now,
    /// each with its last good events), not ok and stale: a calendar removed, renamed or
    /// recoloured in the panel must show even then. Two cases keep the last payload instead:
    /// the config's feeds alone, which change only with a restart (as before the panel), and a
    /// hub that has read nothing since it started, whose screens may hold good events it does not
    /// know (a payload without them would blank those), until a removal must reach them.
    fn take(&mut self, made: Result<Made, String>) {
        let made = match made {
            Ok(m) => m,
            Err(why) => {
                self.current = Some(self.stale(why));
                return;
            }
        };
        self.feeds = Some(made.keys.len());
        if made.keys.is_empty() {
            self.last = None;
            self.current = None;
            return;
        }
        let config_only = made.keys.iter().all(|k| k.starts_with(CONFIG_KEY));
        let kept = match &self.last {
            Some((_, was_config_only)) => config_only && *was_config_only,
            None => !made.read && !self.removed,
        };
        let built = ok_widget("calendar", &made.source, made.at, made.payload);
        self.current = Some(match (made.failed, built) {
            (None, Ok(w)) => {
                self.last = Some((w.clone(), config_only));
                w
            }
            (Some(why), Ok(w)) if !kept => {
                let w = WidgetData {
                    ok: false,
                    stale: true,
                    error: Some(why),
                    updated_at: if made.read {
                        w.updated_at
                    } else {
                        vesper_types::EPOCH.into()
                    },
                    ..w
                };
                self.last = Some((w.clone(), config_only));
                w
            }
            (Some(why), _) | (None, Err(why)) => self.stale(why),
        });
    }
}

/// The hub's calendars: the config's feeds and the panel's, read on their own schedule with the
/// registry's stale-on-error rules, and read again (only what is new) whenever the panel changes
/// them.
pub struct Live {
    cals: Calendars,
    panel: Option<Panel>,
    http: Arc<dyn Http>,
    now: Clock,
    reads: Reads,
    statuses: Mutex<HashMap<String, FeedStatus>>,
    entry: Mutex<Entry>,
    /// One round at a time, so a change's round and the five-minute one never interleave.
    turn: tokio::sync::Mutex<()>,
    started: AtomicBool,
    primed: (watch::Sender<bool>, watch::Receiver<bool>),
}

impl Live {
    /// `cals` holds the config's feeds (maybe none) and the zone and horizon every feed is read
    /// for; `panel` the panel's, when the hub is on.
    pub fn new(cals: Calendars, panel: Option<Panel>, http: Arc<dyn Http>, now: Clock) -> Self {
        Self {
            cals,
            panel,
            http,
            now,
            reads: Reads::default(),
            statuses: Mutex::default(),
            entry: Mutex::default(),
            turn: tokio::sync::Mutex::new(()),
            started: AtomicBool::new(false),
            primed: watch::channel(false),
        }
    }

    /// The config's feeds and the window every feed is read for.
    pub fn config(&self) -> &Calendars {
        &self.cals
    }

    pub fn panel(&self) -> Option<&Panel> {
        self.panel.as_ref()
    }

    pub fn http(&self) -> Arc<dyn Http> {
        self.http.clone()
    }

    pub fn now(&self) -> DateTime<Utc> {
        (self.now)()
    }

    /// How many of the panel's feeds the hub reads: what the config's leave of its limit.
    pub fn room(&self) -> usize {
        FEEDS_MAX.saturating_sub(self.cals.feeds.len())
    }

    /// Every feed, config first, as the next round reads them.
    async fn feeds(&self) -> Result<Vec<LiveFeed>, String> {
        let mut feeds = config_feeds(&self.cals);
        if let Some(p) = &self.panel {
            let room = self.room();
            let panel = p.feeds().await?;
            feeds.extend(panel.into_iter().enumerate().map(|(i, mut f)| {
                if i >= room {
                    f.source = Source::Unreadable(OVER_LIMIT.into());
                }
                f
            }));
        }
        Ok(feeds)
    }

    /// One round (`Err`: the panel's list could not be read, or the round stopped).
    async fn round(&self, mode: Mode) -> Result<Made, String> {
        // Before the list, so a change made once the list is read is never overwritten.
        let marks = self.reads.marks();
        let feeds = self.feeds().await?;
        run(
            &self.cals,
            &feeds,
            &self.reads,
            &marks,
            mode,
            self.http.clone(),
            &self.now,
        )
        .await
    }

    /// Whether this hub has ever had a calendar of any kind, kept in its database; `now` notes
    /// that it has one.
    async fn had_calendar(&self, now: bool) -> bool {
        let Some(p) = &self.panel else { return now };
        let store = p.store.clone();
        let r = tokio::task::spawn_blocking(move || store.had_calendar(now)).await;
        match r {
            Ok(Ok(had)) => had || now,
            Ok(Err(e)) => {
                crate::log::warn_!("calendars: the database cannot be read: {e}");
                now
            }
            Err(_) => now,
        }
    }

    /// Read now and keep the outcome: a good read replaces the widget; a failed one is marked
    /// stale and keeps the events last read (`Entry::take`).
    pub async fn refresh(&self, mode: Mode) {
        let _turn = self.turn.lock().await;
        let made = match tokio::time::timeout(ROUND_TIMEOUT, self.round(mode)).await {
            Ok(r) => r,
            Err(_) => Err("upstream timed out".to_owned()),
        };
        // Noted before a screen can have the calendar, so the hub knows to clear it later.
        let had = match &made {
            Ok(m) => self.had_calendar(!m.keys.is_empty()).await,
            Err(_) => false,
        };
        if let Ok(m) = &made {
            *self.statuses.lock().unwrap_or_else(|e| e.into_inner()) = m
                .keys
                .iter()
                .cloned()
                .zip(m.payload.feeds.iter().cloned())
                .collect();
        }
        let mut e = self.entry.lock().unwrap_or_else(|e| e.into_inner());
        let (seen, had) = (made.is_ok(), had || e.last.is_some());
        e.take(made);
        if seen {
            e.cleared = match e.feeds {
                // One and the same until there is a calendar again, so a screen has nothing new to
                // draw or to write.
                Some(0) if had => Some(e.cleared.take().unwrap_or_else(|| self.no_calendar())),
                _ => None,
            };
        }
        if let (true, Some(why)) = (
            e.feeds != Some(0),
            e.current.as_ref().and_then(|w| w.error.as_deref()),
        ) {
            crate::log::warn_!("widget calendar read failed: {why}");
        }
    }

    /// A calendar with no feeds: to a screen, that there is no calendar.
    fn no_calendar(&self) -> WidgetData<Value> {
        let now = self.now();
        WidgetData::ok(
            "calendar",
            "calendar",
            &iso(now),
            // `feeds` written out, though empty: a payload without it is an older hub's.
            serde_json::json!({
                "zone": self.cals.home_zone.name(),
                "today": ymd(now.with_timezone(&self.cals.home_zone).date_naive()),
                "horizonDays": self.cals.horizon_days,
                "items": [],
                "feeds": [],
            }),
        )
    }

    /// The `calendar` widget, when there is any feed; `None` (no widget at all, as before the
    /// panel could add calendars) when there is none. Before the first round the config's feeds
    /// are a widget not read yet, as the registry has for any other.
    pub fn widget(&self) -> Option<WidgetData<Value>> {
        let e = self.entry.lock().unwrap_or_else(|e| e.into_inner());
        if e.feeds.unwrap_or(self.cals.feeds.len()) == 0 {
            return None;
        }
        Some(
            e.current.clone().unwrap_or_else(|| {
                WidgetData::failed("calendar", "calendar", None, "not read yet")
            }),
        )
    }

    /// What a claimed screen gets for its calendar. A screen keeps what it is not told about, on disk
    /// too, so once there is no feed any more it gets a calendar with none (W34). `None` while
    /// the hub has never had one: there is nothing to clear, and a 0.4.0 screen would take an empty
    /// calendar for one with nothing on it and show AHEAD for it.
    pub fn screen_widget(&self) -> Option<WidgetData<Value>> {
        self.widget().or_else(|| {
            self.entry
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .cleared
                .clone()
        })
    }

    /// Each feed's status from the last round, by key.
    pub fn statuses(&self) -> HashMap<String, FeedStatus> {
        self.statuses
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Keep `cal`, read at `at`, as the feed `key`'s last good read (a link just tested), so the
    /// next round need not read it again, and one under way does not overwrite it.
    pub fn seed(&self, key: &str, cal: Arc<Calendar>, at: DateTime<Utc>) {
        self.reads.changed(key, |k| {
            k.read = FeedRead {
                good: Some((at, cal)),
                error: None,
            };
            k.failures = 0;
            k.due = false;
        });
    }

    /// Read these feeds at the next round even when it reads only what is due (a new password).
    pub fn mark_due(&self, keys: impl IntoIterator<Item = String>) {
        for key in keys {
            self.reads.changed(&key, |k| k.due = true);
        }
    }

    /// The feed `key` was removed: nothing made from now on has it, even by a round under way.
    pub fn forget(&self, key: &str) {
        self.reads.changed(key, |k| {
            *k = Kept {
                change: k.change,
                removed: true,
                ..Kept::default()
            };
        });
        self.entry.lock().unwrap_or_else(|e| e.into_inner()).removed = true;
    }

    /// Read now, then every five minutes; feeds that failed are tried again sooner, without the
    /// others. Call once.
    pub fn start(self: &Arc<Self>) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            me.refresh(Mode::All).await;
            me.primed.0.send_replace(true);
            let mut every = tokio::time::interval_at(tokio::time::Instant::now() + EVERY, EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                let retry = me.reads.retry_in();
                tokio::select! {
                    biased;
                    _ = every.tick() => me.refresh(Mode::All).await,
                    _ = tokio::time::sleep(retry.unwrap_or_default()), if retry.is_some() => {
                        me.refresh(Mode::Failed).await;
                    }
                }
            }
        });
    }

    /// After `start`, wait (bounded) for the first round, so the first request after boot has
    /// the calendar. A no-op when it was never started.
    pub async fn wait_primed(&self) {
        if !self.started.load(Ordering::Acquire) {
            return;
        }
        let mut rx = self.primed.1.clone();
        let _ = tokio::time::timeout(PRIME_WAIT, rx.wait_for(|v| *v)).await;
    }

    /// A link the panel would add, read once with every feed's limits: the feed as read and how
    /// many items it gives in the widget's window. Nothing is kept.
    pub async fn test_link(&self, url: &str) -> Result<(Arc<Calendar>, u32), String> {
        let home = self.cals.home_zone;
        let cal = tokio::time::timeout(FEED_TIMEOUT, read_feed(&*self.http, url, home))
            .await
            .unwrap_or_else(|_| Err("calendar feed did not answer in time".into()))
            .map_err(|e| short(&e))?;
        let cal = Arc::new(cal);
        let (c, now, horizon) = (cal.clone(), self.now(), self.cals.horizon_days);
        let n = tokio::task::spawn_blocking(move || {
            let today = now.with_timezone(&home).date_naive();
            items_of(&c, "", MarkerColour::Blue, home, today, horizon).upcoming
        })
        .await
        .map_err(|_| "calendar read stopped".to_owned())?;
        Ok((cal, n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::Registry;
    use crate::config::parse_config_with;
    use crate::config::Feed;
    use crate::http::fake::FakeHttp;
    use crate::http::HttpResponse;
    use vesper_types::MarkerColour;

    const CAIRO: Tz = Tz::Africa__Cairo;
    const SAMPLE: &str = include_str!("../../fixtures/sample.ics");
    const GOOGLE: &str = include_str!("../../fixtures/calendar/google.ics");
    const ICLOUD: &str = include_str!("../../fixtures/calendar/icloud.ics");
    const OUTLOOK: &str = include_str!("../../fixtures/calendar/outlook.ics");

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }
    fn feed(name: &str, colour: MarkerColour) -> Feed {
        Feed {
            name: name.into(),
            url: format!("https://calendar.example.com/{}.ics", name.to_lowercase()),
            colour,
        }
    }
    fn cals(home: Tz, horizon_days: u32, feeds: Vec<Feed>, single: bool) -> Calendars {
        Calendars {
            home_zone: home,
            horizon_days,
            feeds,
            single,
        }
    }
    /// The payload one feed body gives, read at `now`.
    fn one(body: &str, home: Tz, horizon: u32, now: &str) -> CalendarPayload {
        let c = cals(
            home,
            horizon,
            vec![feed("Family", MarkerColour::Blue)],
            false,
        );
        let read = FeedRead {
            good: Some((at(now), Arc::new(ics::read(body, home).unwrap()))),
            error: None,
        };
        payload(&c, &[read], at(now))
    }
    /// Each item as "date time-end summary" (or "date all-day summary"), in order.
    fn lines(p: &CalendarPayload) -> Vec<String> {
        p.items
            .iter()
            .map(|i| {
                let mut s = i.start_date.clone();
                match &i.start_time {
                    Some(t) => {
                        s += &format!(" {t}");
                        if let Some(e) = &i.end_time {
                            s += &format!("-{e}");
                        }
                    }
                    None => s += " all-day",
                }
                if let Some(l) = &i.last_date {
                    s += &format!(" to {l}");
                }
                s += &format!(" {}", i.summary);
                if i.recurring {
                    s += " (repeats)";
                }
                s
            })
            .collect()
    }
    fn clock(t: &str) -> Clock {
        let t = at(t);
        Arc::new(move || t)
    }

    /// Said in the panel under the calendar, so in words its owner can act on.
    #[tokio::test]
    async fn a_failed_read_says_what_to_do_about_it() {
        let said = |status: u16, body: &'static str| async move {
            let http = FakeHttp::new(move |_| {
                Ok(HttpResponse {
                    status,
                    body: body.into(),
                })
            });
            let url = "https://calendar.example.com/a.ics";
            read_feed(&http, url, CAIRO).await.map(|_| ()).unwrap_err()
        };
        let page = "<!DOCTYPE html><html><body>Sign in</body></html>";
        assert_eq!(
            said(200, page).await,
            "that link gives a web page, not a calendar"
        );
        assert_eq!(said(200, "nope").await, "that link gives no calendar");
        assert_eq!(
            said(404, "").await,
            "there is no calendar at that link (404)"
        );
        assert_eq!(
            said(410, "").await,
            "there is no calendar at that link (410)"
        );
        assert_eq!(said(401, page).await, "that link was refused (401)");
        assert_eq!(said(503, page).await, "calendar feed responded 503");
        // Nothing answers: a closed port on this machine.
        let http = crate::http::ReqwestHttp::new();
        let e = read_feed(&http, "http://127.0.0.1:1/a.ics", CAIRO).await;
        assert_eq!(
            e.map(|_| ()).unwrap_err(),
            "the hub cannot reach that address"
        );
    }

    #[test]
    fn filters_to_the_horizon_and_orders_all_day_first() {
        // Monday 2026-01-05 in Cairo; a 3-day horizon reaches Thursday the 8th.
        let p = one(SAMPLE, CAIRO, 3, "2026-01-05T08:00:00Z");
        assert_eq!(p.today, "2026-01-05");
        assert_eq!(p.horizon_days, 3);
        let uids: Vec<_> = p.items.iter().map(|i| i.uid.as_str()).collect();
        assert_eq!(
            uids,
            [
                // 2026-01-05 by Cairo clock: 16:00, 16:30, 18:00; then the 6th; then the all-day 7th.
                "utc-launch@vesper.test",
                "daily-standup@vesper.test",
                "floating-sync@vesper.test",
                "recurring-review@vesper.test",
                "all-day-birthday@vesper.test",
            ]
        );
        assert!(!uids.contains(&"far-future@vesper.test"));
    }

    /// The hub reads every calendar in its own zone, but a screen shows the clock of its layout's
    /// place: an event at 15:00 in London is at 10:00 on a screen in New York.
    #[test]
    fn a_screen_elsewhere_gets_every_time_in_its_own_zone() {
        let item =
            |uid: &str, date: &str, span: Option<(&str, &str)>, last: Option<&str>| CalendarItem {
                uid: uid.into(),
                summary: uid.into(),
                start_date: date.into(),
                start_time: span.map(|s| s.0.into()),
                all_day: span.is_none(),
                recurring: false,
                feed: None,
                colour: None,
                last_date: last.map(String::from),
                end_time: span.map(|s| s.1.into()).filter(|e: &String| !e.is_empty()),
            };
        let p = CalendarPayload {
            zone: Some("Europe/London".into()),
            today: "2026-12-17".into(),
            horizon_days: 7,
            items: vec![
                item("birthday", "2026-12-17", None, None),
                item("tea", "2026-12-17", Some(("15:00", "16:00")), None),
                item("show", "2026-12-17", Some(("20:00", "00:00")), None),
                item("early", "2026-12-18", Some(("02:00", "03:30")), None),
                item("flight", "2026-12-18", Some(("03:00", "09:00")), None),
                item("call", "2026-12-18", Some(("04:30", "05:00")), None),
                item("open", "2026-12-18", Some(("12:00", "")), None),
                item(
                    "night",
                    "2026-12-18",
                    Some(("22:00", "06:00")),
                    Some("2026-12-19"),
                ),
            ],
            feeds: vec![],
        };
        let now = at("2026-12-18T03:30:00Z");
        let line = |i: &CalendarItem| {
            format!(
                "{} {} {} to {} {}",
                i.uid,
                i.start_date,
                i.start_time.as_deref().unwrap_or("-"),
                i.last_date.as_deref().unwrap_or("-"),
                i.end_time.as_deref().unwrap_or("-")
            )
        };
        let ny = in_zone(p.clone(), chrono_tz::America::New_York, now);
        assert_eq!(
            (ny.zone.as_deref(), &*ny.today),
            (Some("America/New_York"), "2026-12-17")
        );
        assert_eq!(
            ny.items.iter().map(line).collect::<Vec<_>>(),
            [
                "birthday 2026-12-17 - to - -",
                "tea 2026-12-17 10:00 to - 11:00",
                "show 2026-12-17 15:00 to - 19:00",
                "early 2026-12-17 21:00 to - 22:30",
                "flight 2026-12-17 22:00 to 2026-12-18 04:00",
                // Midnight in New York closes the 17th.
                "call 2026-12-17 23:30 to - 00:00",
                "open 2026-12-18 07:00 to - -",
                "night 2026-12-18 17:00 to 2026-12-19 01:00",
            ]
        );
        // And back: the same times as they came, the order too.
        let back = in_zone(ny, chrono_tz::Europe::London, now);
        assert_eq!(back.items, p.items);
        assert_eq!(back.today, "2026-12-18");
        // A payload that does not say its zone is left as it is.
        let old = CalendarPayload { zone: None, ..p };
        assert_eq!(in_zone(old.clone(), chrono_tz::Asia::Tokyo, now), old);
    }

    /// West of the hub a day ends later than the hub's: its all-day events are still sent, and
    /// each screen drops what is over in its own zone.
    #[test]
    fn an_all_day_event_is_sent_until_its_day_is_over_everywhere() {
        const BODY: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20261217\r\nSUMMARY:Birthday\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let on = |now: &str| {
            let p = one(BODY, chrono_tz::Europe::London, 7, now);
            (p.items.len(), p.feeds[0].upcoming)
        };
        assert_eq!(on("2026-12-17T12:00:00Z"), (1, 1));
        let next = on("2026-12-18T04:00:00Z");
        assert_eq!(next, (1, 0), "sent, no longer counted as to come");
        assert_eq!(on("2026-12-19T01:00:00Z"), (0, 0));
    }

    #[test]
    fn times_are_in_the_home_zone_and_all_day_has_none() {
        let p = one(SAMPLE, CAIRO, 3, "2026-01-05T08:00:00Z");
        let by = |u: &str| {
            p.items
                .iter()
                .find(|i| i.uid.starts_with(u))
                .unwrap()
                .clone()
        };
        // 09:30 New York (EST) = 14:30Z = 16:30 Cairo (EET, +2), to 09:45 = 16:45.
        assert_eq!(by("daily-standup").start_time.as_deref(), Some("16:30"));
        assert_eq!(by("daily-standup").end_time.as_deref(), Some("16:45"));
        assert_eq!(by("utc-launch").start_time.as_deref(), Some("16:00"));
        assert_eq!(by("floating-sync").start_time.as_deref(), Some("18:00"));
        assert_eq!(by("floating-sync").end_time, None, "no DTEND, no end");
        let b = by("all-day-birthday");
        assert!(b.all_day && b.start_time.is_none() && b.last_date.is_none());
        assert_eq!(
            b.start_date, "2026-01-07",
            "an all-day date is never shifted"
        );
    }

    #[test]
    fn a_weekly_event_is_now_worked_out_on_each_date() {
        // Tuesdays at 11:00 Berlin (CET, +1) = 12:00 Cairo, from the 6th. Fourteen days from
        // Monday the 5th reach the 19th: the 6th and the 13th.
        let p = one(SAMPLE, CAIRO, 14, "2026-01-05T08:00:00Z");
        let rec: Vec<_> = p
            .items
            .iter()
            .filter(|i| i.uid.starts_with("recurring-review"))
            .map(|i| (i.start_date.as_str(), i.start_time.as_deref(), i.recurring))
            .collect();
        assert_eq!(
            rec,
            [
                ("2026-01-06", Some("12:00"), false),
                ("2026-01-13", Some("12:00"), false),
            ]
        );
    }

    #[test]
    fn today_is_the_home_zone_date() {
        // 22:30Z on the 5th is 00:30 on the 6th in Cairo.
        assert_eq!(
            one(SAMPLE, CAIRO, 0, "2026-01-05T22:30:00Z").today,
            "2026-01-06"
        );
    }

    #[test]
    fn a_google_feed_in_london_across_the_clocks_going_back() {
        // Thursday 22 October 2026, 09:00 BST; two weeks ahead. Hand-worked from the fixture:
        // the trip began yesterday and runs to Friday; the 27th's swim is an EXDATE; the 29th's
        // moved to 16:00 on the 30th; piano is six Thursdays from 8 October (the 22nd, 29th and
        // 5 November are left); book club is the last Friday; the anniversary comes round on
        // 3 November; the cancelled bake sale and the past harvest festival are not there.
        let p = one(GOOGLE, Tz::Europe__London, 14, "2026-10-22T08:00:00Z");
        assert_eq!(
            lines(&p),
            [
                "2026-10-21 all-day to 2026-10-23 School trip",
                "2026-10-22 16:00-16:30 Piano lesson",
                "2026-10-22 17:00-18:00 Swimming lesson",
                "2026-10-29 16:00-16:30 Piano lesson",
                "2026-10-30 16:00-17:00 Swimming lesson (moved)",
                "2026-10-30 19:00-21:00 Book club",
                "2026-11-03 all-day Anniversary",
                "2026-11-03 17:00-18:00 Swimming lesson",
                "2026-11-04 18:30-20:00 Parents, teachers meeting",
                "2026-11-05 16:00-16:30 Piano lesson",
                "2026-11-05 17:00-18:00 Swimming lesson",
            ]
        );
        let f = &p.feeds[0];
        assert_eq!(
            (f.events, f.upcoming, f.skipped, f.first_only),
            (7, 11, 0, 0)
        );
    }

    #[test]
    fn the_same_london_feed_seen_from_new_york_keeps_londons_screen_time() {
        // London's clocks go back on 25 October, New York's on 1 November: in the week between,
        // London is four hours ahead, not five. Every lesson keeps London's local time.
        let p = one(GOOGLE, Tz::America__New_York, 14, "2026-10-22T08:00:00Z");
        let swims: Vec<String> = lines(&p)
            .into_iter()
            .filter(|l| l.contains("Swimming lesson"))
            .collect();
        assert_eq!(
            swims,
            [
                "2026-10-22 12:00-13:00 Swimming lesson",
                "2026-10-30 12:00-13:00 Swimming lesson (moved)",
                "2026-11-03 12:00-13:00 Swimming lesson",
                "2026-11-05 12:00-13:00 Swimming lesson",
            ]
        );
        let piano: Vec<String> = lines(&p)
            .into_iter()
            .filter(|l| l.contains("Piano"))
            .collect();
        // 16:00 London: 11:00 New York on the 22nd (BST/EDT), 12:00 on the 29th (GMT/EDT),
        // 11:00 on 5 November (GMT/EST).
        assert_eq!(
            piano,
            [
                "2026-10-22 11:00-11:30 Piano lesson",
                "2026-10-29 12:00-12:30 Piano lesson",
                "2026-11-05 11:00-11:30 Piano lesson",
            ]
        );
    }

    #[test]
    fn an_icloud_feed_in_new_york_across_the_clocks_going_back() {
        // Thursday 22 October 2026, 04:00 EDT. The run is daily at 06:30 New York until
        // 10:30Z on 4 November: that day's 06:30 EST is 11:30Z, past it, so the 3rd is the last.
        // The 24th, 25th and 31st are EXDATEs (a comma list and a second line). Lunch on the
        // 28th is cancelled. Bills fall on the last day of the month; the dentist lasts 45
        // minutes (DURATION); the conference runs from yesterday to tomorrow.
        let p = one(ICLOUD, Tz::America__New_York, 14, "2026-10-22T08:00:00Z");
        assert_eq!(
            lines(&p),
            [
                "2026-10-21 09:00-17:00 to 2026-10-23 Conference",
                "2026-10-22 06:30-07:15 Morning run",
                "2026-10-23 06:30-07:15 Morning run",
                "2026-10-23 15:00-15:45 Dentist",
                "2026-10-26 06:30-07:15 Morning run",
                "2026-10-27 06:30-07:15 Morning run",
                "2026-10-28 06:30-07:15 Morning run",
                "2026-10-29 06:30-07:15 Morning run",
                "2026-10-30 06:30-07:15 Morning run",
                "2026-10-31 all-day Pay bills",
                "2026-11-01 06:30-07:15 Morning run",
                "2026-11-02 06:30-07:15 Morning run",
                "2026-11-03 06:30-07:15 Morning run",
                "2026-11-04 12:00-13:00 Team lunch",
            ]
        );
        // The supper is the fourth Thursday of November: 26 November 2026, past this horizon.
        let late = one(ICLOUD, Tz::America__New_York, 7, "2026-11-20T12:00:00Z");
        assert!(lines(&late).contains(&"2026-11-26 18:00-21:00 Harvest supper".to_owned()));
    }

    #[test]
    fn an_outlook_feed_with_windows_zones_unknown_zones_and_rules_it_does_not_work_out() {
        // Thursday 22 October 2026, 10:00 CEST in Berlin. Stand-up every weekday at 09:15
        // "W. Europe Standard Time" (Europe/Berlin). The review is 14:00 "GMT Standard Time"
        // (London, GMT by then) = 15:00 Berlin (CET). The supplier call's zone is Outlook's
        // "Customized Time Zone": left out and counted. Month-end (BYSETPOS), the backup check
        // (HOURLY) and the volunteer shift (RDATE) are on their first date only, marked.
        let p = one(OUTLOOK, Tz::Europe__Berlin, 14, "2026-10-22T08:00:00Z");
        let s = |d: &str| format!("{d} 09:15-09:30 Stand-up");
        assert_eq!(
            lines(&p),
            [
                s("2026-10-22"),
                s("2026-10-23"),
                "2026-10-26 08:00-08:15 Backup check (repeats)".into(),
                s("2026-10-26"),
                s("2026-10-27"),
                s("2026-10-28"),
                "2026-10-28 10:00-12:00 Volunteer shift (repeats)".into(),
                s("2026-10-29"),
                s("2026-10-30"),
                "2026-10-30 16:00-17:00 Month-end report (repeats)".into(),
                "2026-11-02 all-day Office closed".into(),
                s("2026-11-02"),
                "2026-11-02 15:00-16:00 Quarter review".into(),
                s("2026-11-03"),
                s("2026-11-04"),
                s("2026-11-05"),
            ]
        );
        let f = &p.feeds[0];
        assert_eq!((f.events, f.skipped, f.first_only), (6, 1, 3));
    }

    #[test]
    fn a_running_event_is_todays_and_one_that_ended_at_midnight_is_not() {
        let ics = [
            "BEGIN:VCALENDAR",
            "BEGIN:VEVENT",
            "UID:late",
            "SUMMARY:Late film",
            "DTSTART:20261021T210000Z",
            "DTEND:20261022T010000Z",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:done",
            "SUMMARY:Ended at midnight",
            "DTSTART:20261021T200000Z",
            "DTEND:20261022T000000Z",
            "END:VEVENT",
            "END:VCALENDAR",
        ]
        .join("\r\n");
        let p = one(&ics, Tz::UTC, 0, "2026-10-22T00:30:00Z");
        assert_eq!(
            lines(&p),
            ["2026-10-21 21:00-01:00 to 2026-10-22 Late film"]
        );
    }

    /// A feed of timed events in Cairo: (uid, summary, start, end), local times `YYYYMMDDTHHMMSS`.
    fn cairo_feed(events: &[(&str, &str, &str, &str)]) -> String {
        let mut v = vec!["BEGIN:VCALENDAR".to_owned()];
        for (uid, summary, start, end) in events {
            v.extend([
                "BEGIN:VEVENT".to_owned(),
                format!("UID:{uid}@calendar.example.com"),
                format!("SUMMARY:{summary}"),
                format!("DTSTART;TZID=Africa/Cairo:{start}"),
                format!("DTEND;TZID=Africa/Cairo:{end}"),
                "END:VEVENT".to_owned(),
            ]);
        }
        v.push("END:VCALENDAR".to_owned());
        v.join("\r\n")
    }

    #[test]
    fn an_end_at_midnight_is_sent_as_the_midnight_closing_its_last_day() {
        // 20:00 to midnight is one day, ending "00:00": the midnight that closes that day.
        // From Wednesday 18:00 to Friday's midnight, its last day is Thursday.
        let ics = cairo_feed(&[
            ("late", "Late show", "20261022T200000", "20261023T000000"),
            ("shift", "Night shift", "20261021T180000", "20261023T000000"),
        ]);
        let p = one(&ics, CAIRO, 0, "2026-10-22T08:00:00Z");
        assert_eq!(
            lines(&p),
            [
                "2026-10-21 18:00-00:00 to 2026-10-22 Night shift",
                "2026-10-22 20:00-00:00 Late show"
            ]
        );
        // Cairo's clocks go from 00:00 to 01:00 on Friday 24 April 2026, so that day begins at
        // 01:00. An event ending then ends on the 24th: its "01:00" is the 24th's, not the 23rd's.
        use chrono::TimeZone;
        let gap = NaiveDate::from_ymd_opt(2026, 4, 24)
            .unwrap()
            .and_time(NaiveTime::MIN);
        assert!(CAIRO.from_local_datetime(&gap).single().is_none());
        let ics = cairo_feed(&[("spring", "Spring", "20260423T200000", "20260424T010000")]);
        let p = one(&ics, CAIRO, 0, "2026-04-23T08:00:00Z");
        assert_eq!(lines(&p), ["2026-04-23 20:00-01:00 to 2026-04-24 Spring"]);
    }

    #[test]
    fn a_week_long_repeating_event_is_there_on_thursday_and_friday() {
        // Monday 09:00 to Friday 17:00, every week from Monday 2 November (after the clocks
        // went back, so every occurrence lasts what the first did): Thursday and Friday of the
        // next week.
        let mut ics = cairo_feed(&[("week", "Work week", "20261102T090000", "20261106T170000")]);
        ics = ics.replacen("END:VEVENT", "RRULE:FREQ=WEEKLY\r\nEND:VEVENT", 1);
        for now in ["2026-11-12T08:00:00Z", "2026-11-13T08:00:00Z"] {
            let p = one(&ics, CAIRO, 0, now);
            assert_eq!(
                lines(&p),
                ["2026-11-09 09:00-17:00 to 2026-11-13 Work week"],
                "{now}"
            );
        }
    }

    #[test]
    fn a_feed_past_its_budget_shows_what_fits_and_counts_the_rest() {
        let many: Vec<(String, String)> = (0..ics::MAX_FEED_OCCURRENCES + 3)
            .map(|i| (format!("e{i}"), format!("Event {i}")))
            .collect();
        let events: Vec<(&str, &str, &str, &str)> = many
            .iter()
            .map(|(u, s)| (u.as_str(), s.as_str(), "20261022T100000", "20261022T110000"))
            .collect();
        let p = one(&cairo_feed(&events), CAIRO, 0, "2026-10-22T08:00:00Z");
        let f = &p.feeds[0];
        assert_eq!(
            (f.upcoming, f.skipped, p.items.len()),
            (
                ics::MAX_FEED_OCCURRENCES,
                3,
                ics::MAX_FEED_OCCURRENCES as usize
            )
        );
    }

    #[test]
    fn every_item_names_its_feed_and_colour() {
        let p = one(GOOGLE, Tz::Europe__London, 14, "2026-10-22T08:00:00Z");
        assert!(p
            .items
            .iter()
            .all(|i| i.feed.as_deref() == Some("Family") && i.colour == Some(MarkerColour::Blue)));
    }

    fn by_url(url: &str) -> Result<HttpResponse, String> {
        let body = if url.contains("family") {
            GOOGLE
        } else if url.contains("school") {
            ICLOUD
        } else {
            return Ok(HttpResponse {
                status: 503,
                body: String::new(),
            });
        };
        Ok(HttpResponse {
            status: 200,
            body: body.into(),
        })
    }

    #[tokio::test]
    async fn a_failing_feed_never_blanks_the_others() {
        let c = cals(
            Tz::Europe__London,
            14,
            vec![
                feed("Family", MarkerColour::Blue),
                feed("School", MarkerColour::Green),
                feed("Work", MarkerColour::Orange),
            ],
            false,
        );
        let reads = Reads::default();
        let http = Arc::new(FakeHttp::new(by_url));
        let (updated, p) = round(&c, &reads, http.clone(), &clock("2026-10-22T08:00:00Z"))
            .await
            .unwrap();
        assert_eq!(updated, at("2026-10-22T08:00:00Z"));
        let status: Vec<(&str, bool, Option<&str>)> = p
            .feeds
            .iter()
            .map(|f| (f.name.as_str(), f.stale, f.error.as_deref()))
            .collect();
        assert_eq!(
            status,
            [
                ("Family", false, None),
                ("School", false, None),
                ("Work", true, Some("calendar feed responded 503")),
            ]
        );
        assert!(p.items.iter().any(|i| i.feed.as_deref() == Some("Family")));
        assert!(p.items.iter().any(|i| i.feed.as_deref() == Some("School")));
        assert_eq!(p.feeds[2].updated_at, None, "never read");
        assert_eq!(http.requested().len(), 3, "each feed read once");
    }

    #[tokio::test]
    async fn a_feed_that_fails_later_keeps_its_last_good_events_marked_stale() {
        let c = cals(
            Tz::Europe__London,
            14,
            vec![
                feed("Family", MarkerColour::Blue),
                feed("School", MarkerColour::Green),
            ],
            false,
        );
        let reads = Reads::default();
        round(
            &c,
            &reads,
            Arc::new(FakeHttp::new(by_url)),
            &clock("2026-10-22T08:00:00Z"),
        )
        .await
        .unwrap();
        // The next day School's server is down; Family still reads.
        let down = Arc::new(FakeHttp::new(|url: &str| {
            if url.contains("school") {
                Err("connection refused".into())
            } else {
                by_url(url)
            }
        }));
        let (updated, p) = round(&c, &reads, down, &clock("2026-10-23T08:00:00Z"))
            .await
            .unwrap();
        // As old as the oldest good read: School's, yesterday.
        assert_eq!(updated, at("2026-10-22T08:00:00Z"));
        let school = &p.feeds[1];
        assert!(school.stale);
        assert_eq!(school.error.as_deref(), Some("connection refused"));
        assert_eq!(
            school.updated_at.as_deref(),
            Some("2026-10-22T08:00:00.000Z")
        );
        // Its events are still there, worked out for the new today.
        let runs: Vec<&str> = p
            .items
            .iter()
            .filter(|i| i.summary == "Morning run")
            .map(|i| i.start_date.as_str())
            .collect();
        assert_eq!(runs.first(), Some(&"2026-10-23"));
        assert!(!p.feeds[0].stale);
    }

    #[tokio::test]
    async fn when_no_feed_reads_the_round_fails_naming_each() {
        let c = cals(
            Tz::Europe__London,
            7,
            vec![
                feed("Work", MarkerColour::Blue),
                feed("Club", MarkerColour::Green),
            ],
            false,
        );
        let e = round(
            &c,
            &Reads::default(),
            Arc::new(FakeHttp::status(500)),
            &clock("2026-10-22T08:00:00Z"),
        )
        .await
        .unwrap_err();
        assert_eq!(
            e,
            "Work: calendar feed responded 500; Club: calendar feed responded 500"
        );
    }

    #[tokio::test]
    async fn the_old_one_feed_form_is_named_by_its_host_alone() {
        let cfg = parse_config_with(
            "timezone: Africa/Cairo\nzones: {home: Africa/Cairo, strip: []}\nwidgets:\n  calendar: {url: 'https://cal.example.com/feed.ics?token=sekrit', homeZone: Africa/Cairo}\n",
            &|_| None,
        )
        .unwrap();
        let cals = cfg.widgets.calendars().unwrap();
        let def = widget(
            cals.clone(),
            Arc::new(FakeHttp::ok(SAMPLE)),
            clock("2026-01-05T08:00:00Z"),
        );
        let w = Registry::new(vec![def]).refresh("calendar").await.unwrap();
        assert!(w.ok && !w.stale);
        // Its host, as the docs say: the path of a private link is the secret itself.
        assert_eq!(w.source, "cal.example.com");
        assert_eq!(w.updated_at, "2026-01-05T08:00:00.000Z");
        assert_eq!(w.payload["horizonDays"], 7);
        assert_eq!(w.payload["feeds"][0]["name"], "cal.example.com");
        assert!(!w.payload.to_string().contains("sekrit"));
        // And a failing feed is the same error as before.
        let bad = widget(
            cals,
            Arc::new(FakeHttp::status(500)),
            clock("2026-01-05T08:00:00Z"),
        );
        let w = Registry::new(vec![bad]).refresh("calendar").await.unwrap();
        assert!(!w.ok);
        assert_eq!(w.error.as_deref(), Some("calendar feed responded 500"));
    }

    #[tokio::test]
    async fn a_feed_error_is_one_short_line_never_the_body() {
        let c = cals(
            Tz::Europe__London,
            14,
            vec![
                feed("Family", MarkerColour::Blue),
                feed("School", MarkerColour::Green),
                feed("Work", MarkerColour::Orange),
            ],
            false,
        );
        // Family answers with a sign-in page on one long line; Work's network error is long too.
        let page = format!("<html><body>{}</body></html>", "Sign in ".repeat(2_000));
        let http = Arc::new(FakeHttp::new(move |url: &str| {
            if url.contains("family") {
                Ok(HttpResponse {
                    status: 200,
                    body: page.clone(),
                })
            } else if url.contains("work") {
                Err(format!("connection reset {}", "again ".repeat(1_000)))
            } else {
                by_url(url)
            }
        }));
        let (_, p) = round(&c, &Reads::default(), http, &clock("2026-10-22T08:00:00Z"))
            .await
            .unwrap();
        for f in [&p.feeds[0], &p.feeds[2]] {
            let e = f.error.as_deref().unwrap();
            assert!(e.chars().count() <= MAX_ERROR_CHARS, "{}: {e}", f.name);
        }
        let family = p.feeds[0].error.as_deref().unwrap();
        assert_eq!(family, "that link gives a web page, not a calendar");
        assert!(p.feeds[2].error.as_deref().unwrap().ends_with("..."));
        assert!(p.feeds[1].error.is_none());
        // When every feed fails, the round's error is the feeds' short ones together.
        let e = round(
            &c,
            &Reads::default(),
            Arc::new(FakeHttp::new(|_| Err("refused ".repeat(500)))),
            &clock("2026-10-22T08:00:00Z"),
        )
        .await
        .unwrap_err();
        assert!(e.chars().count() < 3 * (MAX_ERROR_CHARS + 10), "{e}");
    }

    #[tokio::test]
    async fn a_body_past_the_size_limit_is_an_error_and_the_last_good_read_stays() {
        let c = cals(
            Tz::Europe__London,
            14,
            vec![
                feed("Family", MarkerColour::Blue),
                feed("School", MarkerColour::Green),
            ],
            false,
        );
        let reads = Reads::default();
        round(
            &c,
            &reads,
            Arc::new(FakeHttp::new(by_url)),
            &clock("2026-10-22T08:00:00Z"),
        )
        .await
        .unwrap();
        // Family's next read is the same feed padded past MAX_FEED_BYTES.
        let pad = format!("X-PAD:{}\r\n", "x".repeat(72)).repeat(MAX_FEED_BYTES / 80 + 1);
        let huge = GOOGLE.replacen("END:VCALENDAR", &format!("{pad}END:VCALENDAR"), 1);
        assert!(huge.len() > MAX_FEED_BYTES);
        let http = Arc::new(FakeHttp::new(move |url: &str| {
            if !url.contains("family") {
                return by_url(url);
            }
            Ok(HttpResponse {
                status: 200,
                body: huge.clone(),
            })
        }));
        let (_, p) = round(&c, &reads, http, &clock("2026-10-22T08:05:00Z"))
            .await
            .unwrap();
        let f = &p.feeds[0];
        assert!(f.stale);
        assert_eq!(f.error.as_deref(), Some("the response is larger than 5 MB"));
        assert_eq!(f.updated_at.as_deref(), Some("2026-10-22T08:00:00.000Z"));
        assert!(p.items.iter().any(|i| i.summary == "Swimming lesson"));
    }

    #[test]
    fn a_body_that_is_not_an_icalendar_is_an_error() {
        assert!(ics::read("BEGIN:VEVENT\nSUMMARY:x\nEND:VEVENT", CAIRO).is_err());
        assert!(ics::read("<html><body>Sign in</body></html>", CAIRO).is_err());
    }

    #[tokio::test]
    async fn a_malformed_event_is_skipped_and_counted_and_the_feed_still_reads() {
        // Family's export with one broken event added: a DTSTART that is no date.
        let broken = GOOGLE.replacen(
            "END:VCALENDAR",
            "BEGIN:VEVENT\r\nUID:broken@calendar.example.com\r\nDTSTART:2026-10-24 10:00\r\nSUMMARY:Broken\r\nEND:VEVENT\r\nEND:VCALENDAR",
            1,
        );
        let c = cals(
            Tz::Europe__London,
            14,
            vec![feed("Family", MarkerColour::Blue)],
            false,
        );
        let reads = Reads::default();
        let http = Arc::new(FakeHttp::new(move |_| {
            Ok(HttpResponse {
                status: 200,
                body: broken.clone(),
            })
        }));
        let (_, p) = round(&c, &reads, http, &clock("2026-10-22T08:00:00Z"))
            .await
            .unwrap();
        let f = &p.feeds[0];
        assert!(!f.stale && f.error.is_none());
        assert_eq!((f.events, f.skipped), (7, 1));
        assert!(p.items.iter().any(|i| i.summary == "Swimming lesson"));
        assert!(p.items.iter().all(|i| i.summary != "Broken"));
    }
}
