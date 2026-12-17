//! AHEAD on a pink field: what is coming up, one big block each.

use super::agenda::{can_say, event_name};
use super::now::cap;
use super::{stack, Ctx, Row, Screen};
use crate::font::{Anchor, Face};
use crate::timez::{self, MONTHS};
use crate::widgets::{Opts, Region, Scope, Widget};
use chrono::{NaiveDate, NaiveTime, TimeZone};
use chrono_tz::Tz;
use vesper_types::{
    CalendarItem, Choice, DataKey, Holiday, HolidayKind, Layout, MarkerColour, OptionSpec, Size,
    WidgetSet,
};

/// Where events come from: the curated list, the hub's calendar and the layout's holidays.
fn sources() -> OptionSpec {
    OptionSpec::multi(
        "sources",
        "Sources",
        &["curated", "calendar", "holidays"],
        vec![
            Choice::new("curated", "Curated").icon("events"),
            Choice::new("calendar", "Calendar").icon("calendar"),
            Choice::new("holidays", "Holidays").icon("holiday"),
        ],
        1,
        3,
    )
}

/// The fetches a list of events needs.
fn source_keys(o: &Opts, l: &Layout) -> Vec<DataKey> {
    let mut out = Vec::new();
    if o.has("sources", "curated") {
        out.push(DataKey::Events);
    }
    if o.has("sources", "calendar") {
        out.push(DataKey::Calendar);
    }
    if o.has("sources", "holidays") {
        out.extend(crate::calendar::holiday_keys(l));
    }
    out
}

/// Whether a list with these sources shows the layout's holidays.
fn lists_holidays(o: &Opts, l: &Layout) -> bool {
    o.has("sources", "holidays") && l.calendar.holidays.any()
}

/// A country's name as it follows "in": "the United Kingdom", "Poland". `name` is one of
/// `calendar::countries`.
fn in_country(name: &str) -> String {
    let the = name.starts_with("United ")
        || (["Islands", "islands", " Is"]
            .iter()
            .any(|e| name.ends_with(e))
            && !["South Georgia", "Heard Island"]
                .iter()
                .any(|s| name.starts_with(s)))
        || name.ends_with("Republic")
        || name.ends_with("Rep.")
        || matches!(
            name,
            "Netherlands"
                | "Caribbean NL"
                | "Philippines"
                | "Bahamas"
                | "Gambia"
                | "Maldives"
                | "Comoros"
                | "Seychelles"
                | "Isle of Man"
                | "DR Congo"
                | "French S. Terr."
                | "British Indian Ocean Territory"
        );
    if the {
        format!("the {name}")
    } else {
        name.to_string()
    }
}

/// What a holiday's row says under its name: how long, where it is a public holiday, and that
/// an Islamic day is expected; for a closure, the holiday it closes for.
fn holiday_detail(h: &Holiday) -> String {
    let mut parts: Vec<String> = Vec::new();
    if h.days > 1 {
        parts.push(format!("{} days", h.days));
    }
    if h.kind == HolidayKind::Market {
        parts.push(h.name.clone());
    } else if !h.countries.is_empty() {
        let names: Vec<String> = h
            .countries
            .iter()
            .map(|c| crate::calendar::country_name(c).map_or(c.clone(), in_country))
            .collect();
        let list = match names.len() {
            1 => names[0].clone(),
            n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
        };
        parts.push(format!("public holiday in {list}"));
    }
    if h.expected {
        parts.push("expected, the moon can move it a day".into());
    }
    let s = parts.join(", ");
    let mut cs = s.chars();
    match cs.next() {
        Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
        None => s,
    }
}

fn days_between(a: &str, b: &str) -> i64 {
    let p = |s: &str| {
        let (y, m, d) = (
            s[0..4].parse::<i64>().unwrap_or(0),
            s[5..7].parse::<i64>().unwrap_or(1),
            s[8..10].parse::<i64>().unwrap_or(1),
        );
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe
    };
    p(b) - p(a)
}

struct Item {
    /// Home-zone date, `YYYY-MM-DD`.
    date: String,
    /// The exact moment, when the item has a time of day.
    at: Option<f64>,
    /// When a calendar event with a time of day ends, if the feed says.
    until: Option<f64>,
    label: String,
    detail: String,
    /// A calendar feed's marker colour.
    marker: Option<MarkerColour>,
}

impl Item {
    /// Begun and not yet over.
    fn running(&self, now: f64) -> bool {
        self.at.is_some_and(|a| a <= now) && self.until.is_some_and(|u| u > now)
    }
}

/// A day and month, short: "23 Oct".
fn day_month(date: &str) -> String {
    let m = date
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 12);
    let d = date.get(8..10).unwrap_or("").trim_start_matches('0');
    format!("{d} {}", cap(&MONTHS[m - 1][..3]))
}

/// The detail line under a calendar event's name: how long it lasts or when it ends, its feed's
/// name when the wall has several feeds, and "Repeats" for a series the hub did not work out.
fn calendar_detail(
    cx: &Ctx,
    e: &CalendarItem,
    at: Option<f64>,
    until: Option<f64>,
    named: bool,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let last = e.last_date.as_deref().unwrap_or(&e.start_date);
    match (at, until) {
        (None, _) if last != e.start_date => {
            parts.push(format!("{} days", days_between(&e.start_date, last) + 1))
        }
        (Some(a), Some(u)) if last == e.start_date => parts.push(format!(
            "{} to {}",
            cx.hm(&timez::local(a, cx.tz)),
            cx.hm(&timez::local(u, cx.tz))
        )),
        // The end's own date: an event ending at midnight ends on the day that midnight begins.
        (Some(_), Some(u)) => {
            let end = timez::local(u, cx.tz);
            parts.push(format!("Until {}, {}", day_month(&end.date()), cx.hm(&end)))
        }
        _ => {}
    }
    if named {
        if let Some(f) = e.feed.as_ref().filter(|f| can_say(cx, f)) {
            parts.push(f.clone());
        }
    }
    if e.recurring {
        parts.push("Repeats".into());
    }
    parts.join(", ")
}

/// The instant of `date` + `time` in `tz`.
fn instant(tz: Tz, date: &str, time: &str) -> Option<f64> {
    let d = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    let t = NaiveTime::parse_from_str(time, "%H:%M").ok()?;
    tz.from_local_datetime(&d.and_time(t))
        .earliest()
        .map(|x| x.timestamp() as f64)
}

/// "IN 42 MIN" inside an hour, "IN 5H 20M" inside a day, "IN 2D 03H" inside a week.
fn countdown(secs: f64) -> String {
    let m = (secs / 60.0).ceil().max(1.0) as i64;
    if m < 60 {
        format!("IN {m} MIN")
    } else if m < 24 * 60 {
        format!("IN {}H {:02}M", m / 60, m % 60)
    } else {
        format!("IN {}D {:02}H", m / 1440, (m % 1440) / 60)
    }
}

/// What is coming, soonest first: the curated events and the calendar. Everything is measured against the clock, not against a cached "today".
fn upcoming(cx: &Ctx, o: &Opts) -> Vec<(f64, Item)> {
    let w = cx.m.widgets;
    let (now, tz) = (cx.m.now, cx.tz);
    let today = cx.home.date();
    let mut out: Vec<(f64, Item)> = Vec::new();
    if let Some(ev) = w.events.as_ref().filter(|_| o.has("sources", "curated")) {
        let etz: Tz = ev.payload.timezone.parse().unwrap_or(tz);
        for e in &ev.payload.events {
            let at = e.time.as_deref().and_then(|t| instant(etz, &e.date, t));
            let (date, key) = match at {
                Some(a) => (timez::local(a, tz).date(), a),
                None => (
                    e.date.clone(),
                    instant(tz, &e.date, "00:00").unwrap_or(f64::MAX),
                ),
            };
            let live = match at {
                Some(a) => a > now,
                None => date.as_str() >= today.as_str(),
            };
            if live {
                out.push((
                    key,
                    Item {
                        date,
                        at,
                        until: None,
                        label: e.label.clone(),
                        detail: e.detail.clone(),
                        marker: None,
                    },
                ));
            }
        }
    }
    if let Some(c) = w.calendar.as_ref().filter(|_| o.has("sources", "calendar")) {
        // A feed's name is worth its room only when there is more than one feed.
        let named = c.payload.feeds.len() > 1;
        for e in &c.payload.items {
            let last = e.last_date.as_deref().unwrap_or(&e.start_date);
            let (at, until) = super::calendar_times(tz, e);
            // Coming, or under way: an event running now and an all-day one that began before
            // today and still covers it are today's.
            let live = match at {
                Some(a) => a > now || until.is_some_and(|u| u > now),
                None => last >= today.as_str(),
            };
            if !live {
                continue;
            }
            let date = if e.start_date.as_str() < today.as_str() {
                today.clone()
            } else {
                e.start_date.clone()
            };
            let Some(key) = at.or_else(|| instant(tz, &date, "00:00")) else {
                continue;
            };
            out.push((
                key,
                Item {
                    detail: calendar_detail(cx, e, at, until, named),
                    date,
                    at,
                    until,
                    label: e.summary.clone(),
                    marker: e.colour,
                },
            ));
        }
    }
    if let Some(h) = w.holidays.as_ref().filter(|_| o.has("sources", "holidays")) {
        for x in &h.payload.items {
            // A holiday of several days stays listed until its last day, dated today once begun.
            if x.last().as_str() < today.as_str() {
                continue;
            }
            let date = if x.date.as_str() < today.as_str() {
                today.clone()
            } else {
                x.date.clone()
            };
            let Some(key) = instant(tz, &date, "00:00") else {
                continue;
            };
            let label = match (&x.kind, &x.exchange) {
                (HolidayKind::Market, Some(ex)) => format!("{ex} closed"),
                _ => x.name.clone(),
            };
            out.push((
                key,
                Item {
                    date,
                    at: None,
                    until: None,
                    label,
                    detail: holiday_detail(x),
                    marker: None,
                },
            ));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Whether there is anything to list: curated events, a calendar or holidays.
fn any_events(w: &WidgetSet, o: &Opts) -> bool {
    (o.has("sources", "curated")
        && w.events
            .as_ref()
            .is_some_and(|e| !e.payload.events.is_empty()))
        || (o.has("sources", "calendar") && w.calendar.is_some())
        || (o.has("sources", "holidays")
            && w.holidays
                .as_ref()
                .is_some_and(|h| !h.payload.items.is_empty()))
}

/// What is coming up, one big block each, soonest first.
pub struct Events;

impl Widget for Events {
    fn kind(&self) -> &'static str {
        "events"
    }
    fn name(&self) -> &'static str {
        "Events"
    }
    fn icon(&self) -> &'static str {
        "events"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Hero, Size::L]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 300.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            sources(),
            OptionSpec::count("rows", "Rows", 7, 3, 7).presets(&[3, 5, 7]),
            OptionSpec::count("near", "Near", 2, 1, 7).presets(&[1, 2, 3, 7]),
            OptionSpec::count("countdown", "Countdown", 7, 1, 7).presets(&[1, 2, 7]),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        source_keys(o, l)
    }
    fn shows_holidays(&self, o: &Opts, l: &Layout, _s: Screen) -> bool {
        lists_holidays(o, l)
    }
    fn has_data(&self, o: &Opts, s: Scope) -> bool {
        any_events(s.widgets, o)
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        draw(cx, r, o);
        r.h
    }
}

/// The next thing coming up, counted down.
pub struct Countdown;

impl Widget for Countdown {
    fn kind(&self) -> &'static str {
        "countdown"
    }
    fn name(&self) -> &'static str {
        "Countdown"
    }
    fn icon(&self) -> &'static str {
        "countdown"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::M, Size::L]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            sources(),
            OptionSpec::text("match", "Match", 24),
            OptionSpec::text("label", "Label", 24),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        source_keys(o, l)
    }
    fn shows_holidays(&self, o: &Opts, l: &Layout, _s: Screen) -> bool {
        lists_holidays(o, l)
    }
    fn has_data(&self, o: &Opts, s: Scope) -> bool {
        any_events(s.widgets, o)
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        // The first thing coming whose name has the `match` words in it (any, when empty).
        let want = o.str("match").unwrap_or("").trim().to_lowercase();
        let items = upcoming(cx, o);
        cx.block(r.x, r.y, r.w, r.h, p.red);
        let first = items
            .iter()
            .find(|(_, e)| want.is_empty() || e.label.to_lowercase().contains(&want));
        let Some((_, e)) = first else {
            let size = cx.fit_size(
                Face::Black,
                36.0,
                22.0,
                0.0,
                r.w - 48.0,
                "Nothing coming up",
            );
            cx.t(
                Face::Black,
                size,
                0.0,
                Anchor::Left,
                r.x + 24.0,
                r.y + (r.h / 2.0 + 0.36 * size).min(120.0),
                p.white,
                1.0,
                "Nothing coming up",
            );
            return r.h;
        };
        let now = cx.m.now;
        let today = cx.home.date();
        let when = match e.at {
            Some(_) if e.running(now) => "NOW".to_string(),
            Some(a) => countdown(a - now),
            None => match days_between(&today, &e.date) {
                0 => "TODAY".to_string(),
                1 => "TOMORROW".to_string(),
                n => format!("IN {n} DAYS"),
            },
        };
        let label = match o.str("label").map(str::trim).filter(|l| !l.is_empty()) {
            Some(l) => l.to_string(),
            None => event_name(cx, &e.label).to_string(),
        };
        // Laid out to fit whatever the region is: the words wrap (never cut), the sizes shrink
        // together toward 22, the label goes last. A calendar event's marker sits on its own
        // black tile before the countdown.
        let inner = r.w - 48.0;
        let tile = if e.marker.is_some() { TILE + 14.0 } else { 0.0 };
        let when_size = cx.fit_size(Face::Black, 62.0, 30.0, 0.0, inner - tile, &when);
        let mut size = 32.0f32;
        let mut lines = super::wrap(cx, Face::Black, size, inner, &label);
        while lines.len() > 2 && size > 22.0 {
            size -= 2.0;
            lines = super::wrap(cx, Face::Black, size, inner, &label);
        }
        let mut rows = vec![
            Row::new("COMING UP", Face::Black, 22.0, 22.0).optional(),
            Row::new(when.clone(), Face::Black, when_size, 30.0f32.min(when_size)),
        ];
        rows.extend(
            lines
                .iter()
                .map(|l| Row::new(l.clone(), Face::Black, size, 22.0)),
        );
        let at = stack(&rows, r.h, 16.0, 8.0);
        for (k, (row, a)) in rows.iter().zip(at).enumerate() {
            if let Some((b, z)) = a {
                let track = if k == 0 { 1.5 } else { 0.0 };
                let x = if k == 1 {
                    r.x + 24.0 + tile
                } else {
                    r.x + 24.0
                };
                cx.t(
                    row.face,
                    z,
                    track,
                    Anchor::Left,
                    x,
                    r.y + b,
                    p.white,
                    1.0,
                    &row.text,
                );
                if let (1, Some(m)) = (k, e.marker) {
                    // Centred on the countdown's capitals.
                    let mid = r.y + b - 0.36 * z;
                    marker_tile(cx, r.x + 24.0, mid - TILE / 2.0, m);
                }
            }
        }
        r.h
    }
}

/// A marker's black tile, square, and the marker inside it.
const TILE: f32 = 32.0;

/// A calendar feed's marker on its own black tile, so it sits on black whatever is around it.
fn marker_tile(cx: &mut Ctx, x: f32, y: f32, m: MarkerColour) {
    let p = cx.pal;
    cx.block(x, y, TILE, TILE, p.black);
    cx.block(x + 8.0, y + 8.0, TILE - 16.0, TILE - 16.0, p.marker(m));
}

/// The room a marker strip takes at the left of a date block: 10 of black, 8 of colour, the
/// rest of black before the date.
const STRIP_ROOM: f32 = 18.0;

fn draw(cx: &mut Ctx, reg: &Region, o: &Opts) {
    let (cx0, cy0, full) = (reg.x, reg.y, reg.w);
    let p = cx.pal;
    let today = cx.home.date();
    let items = upcoming(cx, o);
    // One rule, the hub's: the list is due for a review once it is past its check date and the
    // grace after it (`unverified`).
    let review =
        cx.m.widgets
            .events
            .as_ref()
            .is_some_and(|e| e.payload.unverified);

    if items.is_empty() {
        cx.block(cx0, cy0, full, 200.0, p.paper);
        cx.t(
            Face::Black,
            48.0,
            0.0,
            Anchor::Center,
            cx0 + full / 2.0,
            cy0 + 120.0,
            p.mute,
            1.0,
            "Nothing coming up",
        );
        return;
    }
    let gap = 8.0;
    // Counts down to the minute inside this window; beyond it the days are enough.
    let window = o.int("countdown").unwrap_or(7) as f64 * 86400.0;
    let near_days = o.int("near").unwrap_or(2);
    let rows = o.int("rows").unwrap_or(7).clamp(3, 7) as usize;
    let rows = if review { rows.min(6) } else { rows };
    // A narrow region (an L, or a hero beside cards) takes slimmer date and when blocks and
    // leaves the details out; the names still wrap rather than cut.
    let narrow = full < 1000.0;
    let (date_w, when_w) = if narrow {
        (100.0, 190.0)
    } else {
        (128.0, 280.0)
    };
    let text_x = cx0 + date_w + 24.0;
    let text_w = full - date_w - when_w - 52.0;
    // A calendar event's marker is a strip down the left of its black date block; when any
    // row shown has one, every row's date moves right by the strip's room, so the dates line up.
    let marked = items.iter().take(rows).any(|(_, e)| e.marker.is_some());
    let date_mid = if marked {
        cx0 + STRIP_ROOM + (date_w - STRIP_ROOM) / 2.0
    } else {
        cx0 + date_w / 2.0
    };
    // The review line, wrapped to the region's width (one line on AHEAD).
    let note = "The events list is curated by hand and is due for a review";
    let note_lines = if review {
        super::wrap(cx, Face::Black, 24.0, full - 48.0, note)
    } else {
        Vec::new()
    };
    let note_h = 10.0 + 30.0 * note_lines.len() as f32;
    // Rows stop where the region does, the review line under them included: a row that would
    // not fit whole is left for when the ones above it have passed.
    let bottom = reg.y + reg.h - if review { note_h + gap } else { 0.0 };
    let now = cx.m.now;
    let mut y = cy0;
    for (_, e) in items.iter().take(rows) {
        let (label_size, label) = label_lines(
            cx,
            if narrow { 40.0 } else { 46.0 },
            text_w,
            event_name(cx, &e.label),
        );
        let detail = if e.detail.is_empty() || narrow {
            Vec::new()
        } else {
            super::wrap(cx, Face::Medium, 24.0, text_w, &e.detail)
        };
        // Baselines from the row's top: the name's lines, then the detail's.
        let step = label_size + 4.0;
        let last_label = 50.0 + step * (label.len() as f32 - 1.0);
        let last =
            last_label + 28.0 * detail.len() as f32 + if detail.is_empty() { 0.0 } else { 2.0 };
        let rh = (last + 12.0).max(92.0);
        if y + rh > bottom {
            break;
        }
        let mid = (rh - 92.0) / 2.0;
        cx.block(cx0, y, full, rh, p.paper);
        let days = days_between(&today, &e.date);
        // The date: a black block, the day big, the month under it.
        cx.block(cx0, y, date_w, rh, p.black);
        if let Some(m) = e.marker {
            cx.block(cx0 + 10.0, y + mid + 18.0, 8.0, 56.0, p.marker(m));
        }
        cx.t(
            Face::Black,
            54.0,
            -1.0,
            Anchor::Center,
            date_mid,
            y + mid + 54.0,
            p.white,
            1.0,
            e.date[8..10].trim_start_matches('0'),
        );
        let m = e.date[5..7].parse::<usize>().unwrap_or(1).clamp(1, 12);
        cx.t(
            Face::Black,
            24.0,
            1.0,
            Anchor::Center,
            date_mid,
            y + mid + 84.0,
            p.accent,
            1.0,
            &cap(&MONTHS[m - 1][..3]),
        );
        for (k, line) in label.iter().enumerate() {
            cx.t(
                Face::Black,
                label_size,
                -1.0,
                Anchor::Left,
                text_x,
                y + 50.0 + step * k as f32,
                p.ink,
                1.0,
                line,
            );
        }
        for (k, line) in detail.iter().enumerate() {
            cx.t(
                Face::Medium,
                24.0,
                0.0,
                Anchor::Left,
                text_x + 2.0,
                y + last_label + 30.0 + 28.0 * k as f32,
                p.mute,
                1.0,
                line,
            );
        }
        // When: a coloured block on the right, red when it is near. Anything with a time of day
        // inside the window counts down; the minute hand moves it.
        let (when, clock) = match e.at {
            // Under way: NOW, and when it ends.
            Some(_) if e.running(now) => (
                "NOW".to_string(),
                e.until.map(|u| {
                    let l = timez::local(u, cx.tz);
                    // Its day too, when that is not the one that is on.
                    let end = if u - now > 86400.0 {
                        match days_between(&today, &l.date()) {
                            1..=6 => format!("{} {}", timez::weekday_short(l.weekday), cx.hm(&l)),
                            _ => day_month(&l.date()).to_uppercase(),
                        }
                    } else {
                        cx.hm(&l)
                    };
                    // The end alone when "UNTIL" does not fit even at 22.
                    let words = [format!("UNTIL {end}"), format!("TO {end}"), end];
                    let fits = words.iter().position(|w| {
                        cx.cv.measure(cx.fonts, Face::Bold, 22.0, 0.0, w) <= when_w - 24.0
                    });
                    words[fits.unwrap_or(2)].clone()
                }),
            ),
            Some(a) if a - now < window => {
                (countdown(a - now), Some(cx.hm(&timez::local(a, cx.tz))))
            }
            Some(a) => (
                match days {
                    1 => "TOMORROW".to_string(),
                    n => format!("IN {n} DAYS"),
                },
                Some(cx.hm(&timez::local(a, cx.tz))),
            ),
            None => (
                match days {
                    0 => "TODAY".to_string(),
                    1 => "TOMORROW".to_string(),
                    n => format!("IN {n} DAYS"),
                },
                None,
            ),
        };
        let near = match e.at {
            Some(_) if e.running(now) => true,
            Some(a) => a - now < (near_days + 1) as f64 * 86400.0,
            None => days <= near_days,
        };
        let (wbg, wfg) = if near {
            (p.red, p.white)
        } else {
            (p.yellow, p.ink)
        };
        let wx = cx0 + full - when_w;
        cx.block(wx, y, when_w, rh, wbg);
        let (wy, ty) = if clock.is_some() {
            (44.0, 78.0)
        } else {
            (58.0, 0.0)
        };
        let size = cx.fit_size(Face::Black, 40.0, 24.0, 0.0, when_w - 24.0, &when);
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Center,
            wx + when_w / 2.0,
            y + mid + wy,
            wfg,
            1.0,
            &when,
        );
        if let Some(t) = &clock {
            let z = cx.fit_size(Face::Bold, 26.0, 22.0, 0.0, when_w - 24.0, t);
            cx.t(
                Face::Bold,
                z,
                0.0,
                Anchor::Center,
                wx + when_w / 2.0,
                y + mid + ty,
                wfg,
                1.0,
                t,
            );
        }
        y += rh + gap;
    }
    if review {
        cx.block(cx0, y, full, note_h, p.amber);
        for (k, line) in note_lines.iter().enumerate() {
            cx.t(
                Face::Black,
                24.0,
                0.0,
                Anchor::Left,
                cx0 + 24.0,
                y + 29.0 + 30.0 * k as f32,
                p.ink,
                1.0,
                line,
            );
        }
    }
}

/// An item's name in at most two lines, shrinking from `size` to 32 to get there; a name
/// longer still keeps every word, on more lines at 32.
fn label_lines(cx: &mut Ctx, size: f32, width: f32, text: &str) -> (f32, Vec<String>) {
    let mut size = size;
    loop {
        let lines = super::wrap(cx, Face::Black, size, width, text);
        if lines.len() <= 2 || size <= 32.0 {
            return (size, lines);
        }
        size -= 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::{countdown, in_country};

    #[test]
    fn countdown_moves_with_the_clock() {
        assert_eq!(countdown(42.0 * 60.0), "IN 42 MIN");
        assert_eq!(countdown(78.0 * 60.0), "IN 1H 18M");
        assert_eq!(countdown(61.0), "IN 2 MIN");
        assert_eq!(countdown(0.0), "IN 1 MIN");
        assert_eq!(countdown(26.0 * 3600.0), "IN 1D 02H");
    }

    #[test]
    fn countries_that_take_the_have_it() {
        let with: Vec<&str> = crate::calendar::countries()
            .iter()
            .map(|(_, n)| *n)
            .filter(|n| in_country(n).starts_with("the "))
            .collect();
        assert_eq!(
            with.join(", "),
            "United Arab Emirates, Åland Islands, Caribbean NL, Bahamas, Cocos (Keeling) Islands, \
             DR Congo, Central African Rep., Cook Islands, Czech Republic, Dominican Republic, \
             Falkland Islands, Faroe Islands, United Kingdom, Gambia, Isle of Man, \
             British Indian Ocean Territory, Comoros, Cayman Islands, Marshall Islands, \
             Northern Mariana Islands, Maldives, Netherlands, Philippines, Solomon Islands, \
             Seychelles, Turks & Caicos Is, French S. Terr., US minor outlying islands, \
             United States, British Virgin Islands, US Virgin Islands"
        );
    }
}
