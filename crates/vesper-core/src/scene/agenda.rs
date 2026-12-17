//! The agenda: the hub's calendar feeds, today and the next days, grouped by day. Each event
//! has its time (or "ALL DAY") on a black block with its feed's marker down the left, its name
//! in ink and, with several feeds and the room, the feed's name. An event over several days is
//! listed on each day it covers; today's events that are over have gone (decision W21).

use super::Ctx;
use crate::font::{Anchor, Face};
use crate::timez::{self, MONTHS};
use crate::widgets::{Opts, Region, Scope, Widget};
use chrono::{Datelike, Duration, NaiveDate};
use vesper_types::{CalendarItem, DataKey, Layout, OptionSpec, Size};

use super::Screen;

/// Room around things: the gap between rows, between days, and the text's inset.
const GAP: f32 = 6.0;
const DAY_GAP: f32 = 12.0;
const INSET: f32 = 18.0;
const HEADER_H: f32 = 44.0;
/// The "+3 more" line.
const MORE_H: f32 = 44.0;

pub struct Agenda;

fn ymd(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// An event's name as the wall can say it: a name with no letter or digit the fonts have (in
/// Arabic, say, or an emoji alone) is an event all the same.
pub(super) fn event_name<'a>(cx: &Ctx, summary: &'a str) -> &'a str {
    if can_say(cx, summary) {
        summary
    } else {
        "Event"
    }
}

/// Whether anything readable is left of `text` in the fonts' letters.
pub(super) fn can_say(cx: &Ctx, text: &str) -> bool {
    cx.fonts.shown(text).chars().any(char::is_alphanumeric)
}

/// One line of the agenda, worked out for the day it is listed under.
struct Line<'a> {
    item: &'a CalendarItem,
    /// What the black block says: a time, "NOW", "ALL DAY" or when a long event ends.
    when: Vec<String>,
}

/// The day heading: "TODAY", "TOMORROW", then "SAT 24 OCT".
fn heading(today: NaiveDate, d: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => "TODAY".into(),
        1 => "TOMORROW".into(),
        _ => format!(
            "{} {} {}",
            timez::weekday_short(d.weekday().num_days_from_sunday()),
            d.day(),
            &MONTHS[d.month0() as usize][..3]
        ),
    }
}

/// The events to list on each of `days` days from today, from the feeds `o` picks.
fn days_of<'a>(cx: &Ctx, items: &'a [CalendarItem], o: &Opts) -> Vec<(NaiveDate, Vec<Line<'a>>)> {
    let (now, tz) = (cx.m.now, cx.tz);
    let Some(today) = ymd(&cx.home.date()) else {
        return Vec::new();
    };
    let picked = o.strs("feeds");
    let days = o.int("days").unwrap_or(3).clamp(1, 7);
    let hm = |cx: &Ctx, t: f64| cx.hm(&timez::local(t, tz));
    (0..days)
        .map(|k| today + Duration::days(k))
        .map(|d| {
            let lines = items
                .iter()
                .filter(|e| match (&picked, &e.feed) {
                    (None, _) => true,
                    (Some(names), Some(f)) => names.iter().any(|n| n == f),
                    (Some(_), None) => false,
                })
                .filter_map(|e| {
                    let first = ymd(&e.start_date)?;
                    let last = e.last_date.as_deref().and_then(ymd).unwrap_or(first);
                    if d < first || d > last {
                        return None;
                    }
                    if e.all_day {
                        return Some(Line {
                            item: e,
                            when: vec!["ALL DAY".into()],
                        });
                    }
                    let (start, end) = super::calendar_times(tz, e);
                    // Over: gone from the list (an event with no end is over once it starts).
                    let over = end.or(start).is_some_and(|t| t <= now);
                    if over {
                        return None;
                    }
                    // Under way is today's news: on the days after, it is still to come.
                    let running = d == today && start.is_some_and(|s| s <= now);
                    let when = if running {
                        vec!["NOW".into()]
                    } else if d > first && d < last {
                        vec!["ALL DAY".into()]
                    } else if d > first {
                        // The last day of an event that began before it: when it ends.
                        let e = end.map(|t| hm(cx, t)).unwrap_or_default();
                        vec![format!("UNTIL {e}"), format!("TO {e}"), e]
                    } else {
                        vec![start.map(|t| hm(cx, t)).unwrap_or_default()]
                    };
                    Some(Line { item: e, when })
                })
                .collect();
            (d, lines)
        })
        .filter(|(_, l): &(NaiveDate, Vec<Line>)| !l.is_empty())
        .collect()
}

/// A name in at most two lines, from `size` down to 24 to get there; longer still keeps every
/// word, on more lines.
fn title_lines(cx: &mut Ctx, size: f32, width: f32, text: &str) -> (f32, Vec<String>) {
    let mut size = size;
    loop {
        let lines = super::wrap(cx, Face::Black, size, width, text);
        if lines.len() <= 2 || size <= 24.0 {
            return (size, lines);
        }
        size -= 2.0;
    }
}

impl Widget for Agenda {
    fn kind(&self) -> &'static str {
        "agenda"
    }
    fn name(&self) -> &'static str {
        "Agenda"
    }
    fn icon(&self) -> &'static str {
        "calendar"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Hero, Size::L, Size::M]
    }
    fn min_size(&self, size: Size) -> (f32, f32) {
        match size {
            Size::M => (300.0, 180.0),
            _ => (400.0, 260.0),
        }
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::feeds("feeds", "Feeds"),
            OptionSpec::count("days", "Days", 3, 1, 7).presets(&[1, 3, 5, 7]),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Calendar]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets.calendar.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let Some(cal) = cx.m.widgets.calendar.as_ref() else {
            return empty(cx, r, "No calendar feed");
        };
        let groups = days_of(cx, &cal.payload.items, o);
        if groups.is_empty() {
            return empty(cx, r, "Nothing on the calendar");
        }
        let picked = o.strs("feeds").map(|f| f.len());
        // A feed's name is worth its room only when more than one feed shows.
        let named = cal.payload.feeds.len() > 1 && picked.is_none_or(|n| n > 1);
        let today = ymd(&cx.home.date()).unwrap_or_default();
        let narrow = r.w < 560.0;
        let time_w = if narrow { 124.0 } else { 160.0 };
        let text_x = r.x + time_w + INSET;
        let text_w = r.w - time_w - 2.0 * INSET;
        let title_max = if r.w >= 1000.0 { 36.0 } else { 30.0 };
        let total: usize = groups.iter().map(|(_, l)| l.len()).sum();
        let mut shown = 0usize;
        let bottom = r.y + r.h;
        let mut y = r.y;
        'days: for (gi, (d, lines)) in groups.iter().enumerate() {
            // A heading only with at least one of its events under it.
            let first_row = row_layout(cx, lines[0].item, named, title_max, text_w);
            let more_room = if shown + 1 < total { MORE_H + GAP } else { 0.0 };
            if y + HEADER_H + GAP + first_row.h + more_room > bottom {
                break;
            }
            if gi > 0 {
                // The gap was added after the last row; a day takes a little more.
                y += DAY_GAP - GAP;
            }
            cx.block(r.x, y, r.w, HEADER_H, p.black);
            cx.t(
                Face::Black,
                24.0,
                1.5,
                Anchor::Left,
                r.x + INSET,
                y + 31.0,
                p.white,
                1.0,
                &heading(today, *d),
            );
            y += HEADER_H + GAP;
            for (k, line) in lines.iter().enumerate() {
                let row = if k == 0 {
                    first_row.clone()
                } else {
                    row_layout(cx, line.item, named, title_max, text_w)
                };
                let more_room = if shown + 1 < total { MORE_H + GAP } else { 0.0 };
                if y + row.h + more_room > bottom {
                    break 'days;
                }
                draw_row(cx, r, y, time_w, text_x, line, &row);
                y += row.h + GAP;
                shown += 1;
            }
        }
        if shown < total {
            let more = format!("+{} MORE", total - shown);
            cx.block(r.x, y, r.w, MORE_H, p.paper);
            cx.t(
                Face::Black,
                24.0,
                1.0,
                Anchor::Left,
                r.x + INSET,
                y + 31.0,
                p.mute,
                1.0,
                &more,
            );
            y += MORE_H + GAP;
        }
        (y - GAP - r.y).max(0.0)
    }
}

#[derive(Clone)]
struct RowLayout {
    h: f32,
    size: f32,
    title: Vec<String>,
    feed: Option<String>,
}

fn row_layout(
    cx: &mut Ctx,
    e: &CalendarItem,
    named: bool,
    title_max: f32,
    text_w: f32,
) -> RowLayout {
    let (size, title) = title_lines(cx, title_max, text_w, event_name(cx, &e.summary));
    let mut sub: Vec<String> = Vec::new();
    if named {
        if let Some(f) = e.feed.as_ref().filter(|f| can_say(cx, f)) {
            sub.push(f.clone());
        }
    }
    if e.recurring {
        sub.push("Repeats".into());
    }
    let feed = (!sub.is_empty()).then(|| sub.join(", "));
    let step = size + 4.0;
    let last = 14.0 + 0.78 * size + step * (title.len() as f32 - 1.0);
    let last = last + if feed.is_some() { 30.0 } else { 0.0 };
    RowLayout {
        h: (last + 16.0).max(64.0),
        size,
        title,
        feed,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    cx: &mut Ctx,
    r: &Region,
    y: f32,
    time_w: f32,
    text_x: f32,
    line: &Line,
    row: &RowLayout,
) {
    let p = cx.pal;
    cx.block(r.x, y, r.w, row.h, p.paper);
    cx.block(r.x, y, time_w, row.h, p.black);
    // The feed's marker: a strip down the left of the black block.
    if let Some(m) = line.item.colour {
        cx.block(r.x + 10.0, y + 12.0, 8.0, row.h - 24.0, p.marker(m));
    }
    // The time, as big as fits in what is left of the block; the short form when the long one
    // does not fit at 22.
    let room = time_w - 18.0 - 12.0;
    let mid = r.x + 18.0 + (time_w - 18.0) / 2.0;
    let when = line
        .when
        .iter()
        .find(|w| cx.cv.measure(cx.fonts, Face::Bold, 22.0, 0.0, w) <= room)
        .or(line.when.last())
        .cloned()
        .unwrap_or_default();
    let face = if when.chars().any(|c| c.is_ascii_digit()) {
        Face::Bold
    } else {
        Face::Black
    };
    let z = cx.fit_size(face, 28.0, 22.0, 0.0, room, &when);
    cx.t(
        face,
        z,
        0.0,
        Anchor::Center,
        mid,
        y + row.h / 2.0 + 0.36 * z,
        p.white,
        1.0,
        &when,
    );
    let step = row.size + 4.0;
    let first = y + 14.0 + 0.78 * row.size;
    for (k, l) in row.title.iter().enumerate() {
        cx.t(
            Face::Black,
            row.size,
            -0.5,
            Anchor::Left,
            text_x,
            first + step * k as f32,
            p.ink,
            1.0,
            l,
        );
    }
    if let Some(f) = &row.feed {
        let z = cx.fit_size(Face::Medium, 24.0, 22.0, 0.0, r.x + r.w - INSET - text_x, f);
        cx.t(
            Face::Medium,
            z,
            0.0,
            Anchor::Left,
            text_x + 2.0,
            first + step * (row.title.len() as f32 - 1.0) + 30.0,
            p.mute,
            1.0,
            f,
        );
    }
}

/// Says why there is nothing, on paper, as tall as it needs.
fn empty(cx: &mut Ctx, r: &Region, text: &str) -> f32 {
    let p = cx.pal;
    let h = r.h.min(140.0);
    cx.block(r.x, r.y, r.w, h, p.paper);
    let z = cx.fit_size(Face::Black, 36.0, 22.0, 0.0, r.w - 2.0 * INSET, text);
    let lines = super::wrap(cx, Face::Black, z, r.w - 2.0 * INSET, text);
    let top = r.y + h / 2.0 - (lines.len() as f32 - 1.0) * (z + 4.0) / 2.0 + 0.36 * z;
    for (k, l) in lines.iter().enumerate() {
        cx.t(
            Face::Black,
            z,
            0.0,
            Anchor::Left,
            r.x + INSET,
            top + (z + 4.0) * k as f32,
            p.mute,
            1.0,
            l,
        );
    }
    h
}

#[cfg(test)]
mod tests {
    use super::heading;
    use chrono::NaiveDate;

    #[test]
    fn days_are_headed_today_tomorrow_then_by_date() {
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let today = d("2026-10-22");
        assert_eq!(heading(today, today), "TODAY");
        assert_eq!(heading(today, d("2026-10-23")), "TOMORROW");
        assert_eq!(heading(today, d("2026-10-24")), "SAT 24 OCT");
        assert_eq!(heading(today, d("2026-11-02")), "MON 2 NOV");
    }
}
