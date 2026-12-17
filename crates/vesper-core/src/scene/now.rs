//! NOW's widgets: the day at a glance, as a poster. A yellow slab with the date, an enormous
//! clock and the sun's day; the next prayer and the moon in blocks beside it (the weather card
//! is `weather::WeatherNow`). SKY reuses the sun's times, the next prayer and the moon.
//!
//! Every position is an offset from the region, so in the regions of the `now` and `sky`
//! templates each widget draws exactly what the screens drew before they were widgets.

use super::icons;
use super::{ascii_fold, stack, Ctx, Row, Screen, NO_PLACE};
use crate::astro;
use crate::calendar;
use crate::font::{Anchor, Face, Fonts};
use crate::format;
use crate::gfx::Canvas;
use crate::palette::Rgb;
use crate::timez::{self, Local, WEEKDAYS};
use crate::widgets::{self, Opts, Rect, Region, Scope, Widget};
use vesper_types::{Choice, DataKey, HolidayKind, Layout, OptionSpec, Rhythm, Size};

const TIME_SIZE: f32 = 188.0;
/// The clock's left edge and baseline, from the region's corner.
const TIME_DX: f32 = 26.0;
const TIME_DY: f32 = 162.0;
const SEC_SIZE: f32 = 72.0;
const MERIDIEM_SIZE: f32 = 40.0;

/// The weekday, the date and the Hijri date.
pub struct Date;

impl Widget for Date {
    fn kind(&self) -> &'static str {
        "date"
    }
    fn name(&self) -> &'static str {
        "Date"
    }
    fn icon(&self) -> &'static str {
        "calendar"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::L, Size::M, Size::Strip]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::toggle("weekday", "Weekday", true),
            OptionSpec::date_format("format", "Format").inherit("formats.date"),
            OptionSpec::toggle("hijri", "Hijri", true).inherit("calendar.hijri"),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        // The Hijri date comes with the prayer times.
        if hijri_on(o, l) {
            calendar::prayer_key(l, None).into_iter().collect()
        } else {
            Vec::new()
        }
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (400.0, 170.0)
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let l = cx.home.clone();
        let date = widgets::date_of(o, "format", cx.m.layout);
        cx.block(r.x, r.y, r.w, r.h, p.yellow);
        // Designed for 202 units of height: shorter regions scale it down, taller ones centre it.
        let k = (r.h / 202.0).min(1.0);
        let top = r.y + ((r.h - 202.0) / 2.0).max(0.0);
        let width = r.w - 48.0;
        // Without the weekday the date and the Hijri line move up into its place.
        let lift = if o.flag("weekday") {
            let day = WEEKDAYS[(l.weekday % 7) as usize];
            let size = cx.fit_size(Face::Black, 96.0 * k, 44.0, -2.0, width, day);
            cx.t(
                Face::Black,
                size,
                -2.0,
                Anchor::Left,
                r.x + 24.0,
                top + 92.0 * k,
                p.ink,
                1.0,
                day,
            );
            0.0
        } else {
            84.0 * k
        };
        // The weekday is the headline: the line under it is the date, with or without its year.
        let long = format::date_line(
            format::DateStyle {
                date,
                weekday: vesper_types::WeekdayStyle::Off,
                year: cx.m.layout.formats.year,
            },
            &l,
        );
        let size = cx.fit_size(Face::Black, 42.0 * k, 26.0, 0.0, width, &long);
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Left,
            r.x + 28.0,
            top + 144.0 * k - lift,
            p.ink,
            1.0,
            &long,
        );
        if !hijri_on(o, cx.m.layout) {
            return r.h;
        }
        // Another day's would be a wrong date: none is drawn until today's is in.
        let prayer = cx.m.widgets.prayer.as_ref();
        if let Some(pr) = prayer.filter(|w| super::prayer_age(&w.payload, &l) == Some(0)) {
            let h = &pr.payload.hijri;
            let day = h
                .date
                .split('-')
                .next()
                .unwrap_or("")
                .trim_start_matches('0');
            let s = ascii_fold(&format!("{} {} {} AH", day, h.month, h.year));
            let size = cx.fit_size(Face::Bold, (30.0 * k).max(22.0), 22.0, 0.0, width, &s);
            cx.t(
                Face::Bold,
                size,
                0.0,
                Anchor::Left,
                r.x + 28.0,
                top + 184.0 * k - lift,
                p.mute,
                1.0,
                &s,
            );
        }
        r.h
    }
}

/// Whether the date shows the Hijri date: its own option, else the layout's (on with prayer
/// times, off with the sun or nothing).
fn hijri_on(o: &Opts, l: &Layout) -> bool {
    o.get("hijri")
        .as_bool()
        .unwrap_or_else(|| l.calendar.hijri_on())
}

/// The time, enormous, with the seconds beside it.
pub struct Clock;

impl Widget for Clock {
    fn kind(&self) -> &'static str {
        "clock"
    }
    fn name(&self) -> &'static str {
        "Clock"
    }
    fn icon(&self) -> &'static str {
        "clock"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Hero, Size::L]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::toggle("seconds", "Seconds", true),
            OptionSpec::choice("format", "Clock", "24h", widgets::clock_choices())
                .inherit("formats.clock"),
            OptionSpec::toggle("meridiem", "AM/PM", true),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        Vec::new()
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    fn min_size(&self, size: Size) -> (f32, f32) {
        match size {
            Size::L => (440.0, 160.0),
            _ => (0.0, 0.0),
        }
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let l = cx.home.clone();
        let clock = crate::format::Clocking::from(cx.m.formats()).on(widgets::clock_of(
            o,
            "format",
            cx.m.layout,
        ));
        cx.block(r.x, r.y, r.w, r.h, p.yellow);
        let c = clock_layout(cx, r, o);
        cx.t(
            Face::Black,
            c.size,
            c.track,
            Anchor::Left,
            c.x,
            c.base,
            p.ink,
            1.0,
            &format::hm_bare(clock, l.h, l.m),
        );
        // A 12-hour clock's AM / PM sits above the seconds; it changes with the minute.
        if let Some(mer) = format::meridiem(clock, l.h).filter(|_| o.flag("meridiem")) {
            cx.t(
                Face::Black,
                MERIDIEM_SIZE * c.k,
                0.0,
                Anchor::Left,
                c.x + c.w + 12.0 * c.k,
                c.base - 84.0 * c.k,
                p.ink,
                1.0,
                mer,
            );
        }
        r.h
    }
    fn seconds_box(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> Option<Rect> {
        if !o.flag("seconds") {
            return None;
        }
        let c = clock_layout(cx, r, o);
        let x = c.x + c.w + 10.0 * c.k;
        Some((
            x - 6.0 * c.k,
            c.base - 102.0 * c.k,
            200.0 * c.k,
            110.0 * c.k,
        ))
    }
    fn draw_seconds(&self, cx: &mut Ctx, r: &Region, o: &Opts) {
        if !o.flag("seconds") {
            return;
        }
        let p = cx.pal;
        let l = cx.home.clone();
        let c = clock_layout(cx, r, o);
        cx.t(
            Face::Black,
            SEC_SIZE * c.k,
            0.0,
            Anchor::Left,
            c.x + c.w + 10.0 * c.k,
            c.base,
            p.hot,
            1.0,
            &format!("{:02}", l.s),
        );
    }
}

/// Where the clock goes in a region: its size (and `k`, that size over the native 188), its
/// left edge, baseline, tracking and the width of its hours and minutes.
struct ClockLayout {
    size: f32,
    k: f32,
    x: f32,
    base: f32,
    track: f32,
    w: f32,
}

/// NOW's slot keeps the clock exactly where it always was; anywhere else it is as big as the
/// region lets it be (up to 188 in an L, 320 in a hero) with room for its seconds, centred.
fn clock_layout(cx: &mut Ctx, r: &Region, o: &Opts) -> ClockLayout {
    let l = cx.home.clone();
    let clock = crate::format::Clocking::from(cx.m.formats()).on(widgets::clock_of(
        o,
        "format",
        cx.m.layout,
    ));
    let text = format::hm_bare(clock, l.h, l.m);
    if (r.w, r.h) == (780.0, 180.0) {
        let w = clock_width(cx.cv, cx.fonts, clock, &l);
        return ClockLayout {
            size: TIME_SIZE,
            k: 1.0,
            x: r.x + TIME_DX,
            base: r.y + TIME_DY,
            track: -4.0,
            w,
        };
    }
    let max: f32 = if r.size == Size::Hero {
        320.0
    } else {
        TIME_SIZE
    };
    let width_at = |cx: &mut Ctx, s: f32| {
        let k = s / TIME_SIZE;
        let w = cx.cv.measure(cx.fonts, Face::Black, s, -4.0 * k, &text);
        let side = if o.flag("seconds") || format::meridiem(clock, l.h).is_some() {
            cx.cv
                .measure(cx.fonts, Face::Black, SEC_SIZE * k, 0.0, "00")
                + 12.0 * k
        } else {
            0.0
        };
        (w, w + side)
    };
    let mut s = max.min((r.h - 30.0) / 0.73);
    while s > 104.0 && width_at(cx, s).1 + 52.0 > r.w {
        s -= 4.0;
    }
    let s = s.max(104.0);
    let (w, total) = width_at(cx, s);
    ClockLayout {
        size: s,
        k: s / TIME_SIZE,
        x: r.x + (r.w - total) / 2.0,
        base: r.y + (r.h + 0.73 * s) / 2.0,
        track: -4.0 * s / TIME_SIZE,
        w,
    }
}

/// Width of the big clock's hours and minutes, design units.
fn clock_width(cv: &Canvas, fonts: &mut Fonts, clock: crate::format::Clocking, l: &Local) -> f32 {
    cv.measure(
        fonts,
        Face::Black,
        TIME_SIZE,
        -4.0,
        &format::hm_bare(clock, l.h, l.m),
    )
}

/// The sun's day: as a bar with sunrise, daylight and sunset under it (a strip, NOW), or as
/// three columns, sunrise, noon and sunset, with the daylight under them (M, SKY).
pub struct SunBar;

impl Widget for SunBar {
    fn kind(&self) -> &'static str {
        "sun-bar"
    }
    fn name(&self) -> &'static str {
        "Sun"
    }
    fn icon(&self) -> &'static str {
        "sunrise"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Strip, Size::M]
    }
    fn min_size(&self, size: Size) -> (f32, f32) {
        match size {
            Size::M => (400.0, 170.0),
            _ => (500.0, 180.0),
        }
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::toggle("sunrise", "Sunrise", true),
            OptionSpec::toggle("daylight", "Daylight", true),
            OptionSpec::toggle("sunset", "Sunset", true),
            OptionSpec::toggle("noon", "Noon", true),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, s: Screen) -> Vec<DataKey> {
        // The strip's place line says what holiday today is.
        if self.shows_holidays(o, l, s) {
            calendar::holiday_keys(l)
        } else {
            Vec::new()
        }
    }
    fn shows_holidays(&self, _o: &Opts, l: &Layout, _s: Screen) -> bool {
        let h = &l.calendar.holidays;
        h.public || h.islamic || h.christian
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        match r.size {
            Size::M => sun_times(cx, r, o),
            _ => sun_bar(cx, r, o),
        }
        r.h
    }
}

/// "10h 17m".
fn hours_minutes(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    format!("{}h {:02}m", m / 60, m % 60)
}

/// The sun's day the wall tells: today's, or yesterday's until its last moment has passed.
/// `None` without a place.
fn sun_today(cx: &Ctx) -> Option<astro::SunDay> {
    let (lat, lon) = cx.spot?;
    let start = calendar::sun_start(cx.m.now, cx.tz, lat, lon);
    Some(astro::sun_day(start, lat, lon))
}

/// A rise or a set in the layout's clock; a day at the edge of a polar season has only one.
fn sun_time(cx: &Ctx, at: Option<f64>) -> String {
    at.map_or("None".into(), |t| cx.hm(&timez::local(t, cx.tz)))
}

fn sun_bar(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    let l = cx.home.clone();
    cx.block(r.x, r.y, r.w, r.h, p.yellow);
    // Today as a bar: black night, white wherever the sun is up (past midnight too), a red
    // marker for now. Without a place nothing knows where the night is, so there is no bar.
    let start = timez::day_start(cx.m.now, cx.tz);
    let (bx, by, bw, bh) = (r.x + 28.0, r.y + 18.0, r.w - 64.0, 30.0);
    if let Some((lat, lon)) = cx.spot {
        cx.block(bx, by, bw, bh, p.black);
        let f = |t: f64| ((t - start) / 86400.0) as f32;
        let end = start + 86400.0;
        for (rise, set) in astro::up_spans(start, end, lat, lon) {
            let (mut x, mut w) = (bx + bw * f(rise), bw * (f(set) - f(rise)));
            if set == end {
                // To the bar's very edge: a block's corner and its width are floored apart.
                x = x.floor();
                w = bx + bw - x;
            }
            cx.block(x, by, w, bh, p.land);
        }
        let nx = bx + bw * f(cx.m.now).min(1.0);
        cx.block(nx - 7.0, by - 12.0, 14.0, bh + 24.0, p.hot);
    }

    let sd = sun_today(cx);
    let words = sd.map_or(Some(NO_PLACE), |sd| sd.polar());
    let facts: Vec<(Anchor, f32, &str, String)> = match (words, sd) {
        (Some(words), _) => vec![(Anchor::Left, bx, "DAYLIGHT", words.to_string())],
        (None, None) => Vec::new(),
        (None, Some(sd)) => [
            (
                "sunrise",
                Anchor::Left,
                bx,
                "SUNRISE",
                sun_time(cx, sd.sunrise),
            ),
            (
                "daylight",
                Anchor::Center,
                bx + bw / 2.0,
                "DAYLIGHT",
                hours_minutes(sd.daylight()),
            ),
            (
                "sunset",
                Anchor::Right,
                bx + bw,
                "SUNSET",
                sun_time(cx, sd.sunset),
            ),
        ]
        .into_iter()
        .filter(|(id, ..)| o.flag(id))
        .map(|(_, anchor, x, label, value)| (anchor, x, label, value))
        .collect(),
    };
    // A shorter strip (a bigger text size) draws them in what is left under the bar.
    let vy = (r.h - 12.0).min(152.0);
    let ly = (vy - 48.0).max(84.0);
    // One size for the three, as big as keeps them apart (a 12-hour clock's "7:36 AM" is wide).
    let mut size = ((vy - ly - 8.0) / 0.73).clamp(22.0, 46.0);
    while size > 22.0 {
        let mut half = [0.0f32; 2];
        for (anchor, _, _, v) in &facts {
            let w = cx.cv.measure(cx.fonts, Face::Black, size, 0.0, v);
            match anchor {
                Anchor::Left => half[0] += w,
                Anchor::Center => half = half.map(|h| h + w / 2.0 + 24.0),
                Anchor::Right => half[1] += w,
            }
        }
        let room = if words.is_some() { bw } else { bw / 2.0 };
        if half[0] <= room && half[1] <= room {
            break;
        }
        size -= 2.0;
    }
    for (anchor, x, label, value) in &facts {
        cx.label(*anchor, *x, r.y + ly, label, p.ink);
        cx.t(
            Face::Black,
            size,
            0.0,
            *anchor,
            *x,
            r.y + vy,
            p.ink,
            1.0,
            value,
        );
    }
    // The place line under the times, where the strip is tall enough for it (NOW's is).
    if r.h < 250.0 {
        return;
    }
    let city = cx.home_name();
    let off = l.offset_min;
    let utc = format!(
        "UTC{}{}",
        if off >= 0 { "+" } else { "-" },
        if off % 60 == 0 {
            format!("{}", off.abs() / 60)
        } else {
            format!("{}:{:02}", off.abs() / 60, off.abs() % 60)
        }
    );
    // A long name shrinks, then goes without its offset.
    let mut place = match cx.spot {
        // A zone that is only an offset ("UTC", "GMT+3") is no name to put before it.
        None if city == city.to_uppercase() => utc,
        _ => format!("{city}, {utc}"),
    };
    let mut place_size = cx.fit_size(Face::Bold, 28.0, 22.0, 0.0, bw, &place);
    let mut place_w = cx.cv.measure(cx.fonts, Face::Bold, place_size, 0.0, &place);
    if place_w > bw {
        place = city;
        place_size = cx.fit_size(Face::Bold, 28.0, 22.0, 0.0, bw, &place);
        place_w = cx.cv.measure(cx.fonts, Face::Bold, place_size, 0.0, &place);
    }
    // On a holiday the line ends with it ("Today: Coptic Christmas"); the place gives way when
    // both do not fit.
    let today = today_holiday(cx).map(|n| format!("Today: {n}"));
    let show_place = match &today {
        Some(t) => {
            let size = cx.fit_size(Face::Bold, 28.0, 22.0, 0.0, bw, t);
            let w = cx.cv.measure(cx.fonts, Face::Bold, size, 0.0, t);
            let fits = place_w + 32.0 + w <= bw;
            cx.t(
                Face::Bold,
                size,
                0.0,
                if fits { Anchor::Right } else { Anchor::Left },
                if fits { bx + bw } else { bx },
                r.y + 226.0,
                p.mute,
                1.0,
                t,
            );
            fits
        }
        None => true,
    };
    if show_place {
        cx.t(
            Face::Bold,
            place_size,
            0.0,
            Anchor::Left,
            bx,
            r.y + 226.0,
            p.mute,
            1.0,
            &place,
        );
    }
}

/// The holiday today is at the layout's place, if any (market closures are the boards' business).
pub(crate) fn today_holiday(cx: &Ctx) -> Option<String> {
    let h = cx.m.widgets.holidays.as_ref()?;
    let today = cx.home.date();
    h.payload
        .items
        .iter()
        .find(|x| x.kind != HolidayKind::Market && x.covers(&today))
        .map(|x| x.name.clone())
}

/// The sun's times as labelled figures, and the line of daylight under them. A polar day or
/// night has one figure, its words, and no daylight to add.
fn sun_facts(cx: &Ctx, o: &Opts) -> (Vec<(&'static str, String)>, Option<String>) {
    let Some(sd) = sun_today(cx) else {
        return (vec![("DAYLIGHT", NO_PLACE.to_string())], None);
    };
    let noon = || ("noon", "NOON", sun_time(cx, Some(sd.noon)));
    if let Some(words) = sd.polar() {
        // Where the sun is up all day, its highest still says something; below it, nothing.
        let line = (o.flag("noon") && sd.noon_elevation >= astro::HORIZON)
            .then(|| format!("Highest at {}", noon().2));
        return (vec![("DAYLIGHT", words.to_string())], line);
    }
    let facts = [
        ("sunrise", "SUNRISE", sun_time(cx, sd.sunrise)),
        noon(),
        ("sunset", "SUNSET", sun_time(cx, sd.sunset)),
    ]
    .into_iter()
    .filter(|(id, _, _)| o.flag(id))
    .map(|(_, label, value)| (label, value))
    .collect();
    let line = o
        .flag("daylight")
        .then(|| format!("{} of daylight", hours_minutes(sd.daylight())));
    (facts, line)
}

fn sun_times(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    cx.block(r.x, r.y, r.w, r.h, p.paper);
    let (facts, line) = sun_facts(cx, o);
    if r.h < 179.5 || r.w < 400.0 {
        return sun_times_compact(cx, r, facts, line);
    }
    // Three columns, 166 units each where there is room (SKY), narrower in a card. One size
    // for the three, as big as their columns let it be (a 12-hour clock's "12:39 PM" is wider
    // than "12:39").
    let col = match facts.len() {
        1 => r.w - 48.0,
        _ if r.w >= 520.0 => 166.0,
        _ => (r.w - 48.0) / 3.0,
    };
    let mut size = 42.0;
    while size > 22.0
        && facts
            .iter()
            .any(|(_, v)| cx.cv.measure(cx.fonts, Face::Black, size, 0.0, v) > col - 24.0)
    {
        size -= 2.0;
    }
    for (i, (lab, v)) in facts.into_iter().enumerate() {
        let x = r.x + 24.0 + i as f32 * col;
        cx.label(Anchor::Left, x, r.y + 54.0, lab, p.mute);
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Left,
            x,
            r.y + 112.0,
            p.ink,
            1.0,
            &v,
        );
    }
    if let Some(line) = line {
        cx.t(
            Face::Bold,
            28.0,
            0.0,
            Anchor::Left,
            r.x + 24.0,
            r.y + 156.0,
            p.mute,
            1.0,
            &line,
        );
    }
}

/// The sun's times in a block smaller than SKY's (a bigger text size): the columns' labels and
/// times as big as the width and height allow, the daylight line while there is room. Columns
/// too narrow for equal shares take what each needs; where even that is too much, noon goes.
fn sun_times_compact(
    cx: &mut Ctx,
    r: &Region,
    mut facts: Vec<(&'static str, String)>,
    daylight: Option<String>,
) {
    let p = cx.pal;
    let inner = r.w - 40.0;
    // Where each column starts with the times at `size`, a clear gap after each; `None` when
    // they do not fit.
    let columns = |cx: &mut Ctx, facts: &[(&str, String)], size: f32| -> Option<Vec<f32>> {
        let wide: Vec<f32> = facts
            .iter()
            .map(|(lab, v)| {
                let label = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, lab);
                label.max(cx.cv.measure(cx.fonts, Face::Black, size, 0.0, v))
            })
            .collect();
        let share = inner / facts.len().max(1) as f32;
        if wide.iter().all(|w| w + 16.0 <= share) {
            return Some((0..facts.len()).map(|i| share * i as f32).collect());
        }
        let gaps = facts.len().saturating_sub(1).max(1) as f32;
        let gap = (inner - wide.iter().sum::<f32>()) / gaps;
        (gap >= 16.0).then(|| {
            let next = |x: &mut f32, w: &f32| Some(std::mem::replace(x, *x + w + gap));
            wide.iter().scan(0.0, next).collect()
        })
    };
    if columns(cx, &facts, 22.0).is_none() {
        facts.retain(|(lab, _)| *lab != "NOON");
    }
    let mut size = 42.0f32;
    while size > 22.0 && columns(cx, &facts, size).is_none() {
        size -= 2.0;
    }
    let at = columns(cx, &facts, size).unwrap_or_else(|| vec![0.0; facts.len()]);
    let mut rows = vec![
        Row::new("SUNRISE", Face::Black, 22.0, 22.0),
        Row::new("00:00", Face::Black, size, 22.0f32.min(size)),
    ];
    if let Some(d) = &daylight {
        let ds = cx.fit_size(Face::Bold, 28.0, 22.0, 0.0, r.w - 40.0, d);
        if cx.cv.measure(cx.fonts, Face::Bold, ds, 0.0, d) <= r.w - 40.0 {
            rows.push(Row::new(d.clone(), Face::Bold, ds, 22.0).optional());
        }
    }
    let pos = stack(&rows, r.h, 14.0, 6.0);
    for ((lab, v), dx) in facts.iter().zip(at) {
        let x = r.x + 20.0 + dx;
        if let Some((b, _)) = pos[0] {
            cx.label(Anchor::Left, x, r.y + b, lab, p.mute);
        }
        if let Some((b, s)) = pos[1] {
            cx.t(Face::Black, s, 0.0, Anchor::Left, x, r.y + b, p.ink, 1.0, v);
        }
    }
    if let (Some((b, s)), Some(d)) = (pos.get(2).copied().flatten(), &daylight) {
        cx.t(
            Face::Bold,
            s,
            0.0,
            Anchor::Left,
            r.x + 20.0,
            r.y + b,
            p.mute,
            1.0,
            d,
        );
    }
}

/// The next prayer, its time and how long until it, on black.
pub struct NextPrayer;

/// One card's measures, from the region's top: the label's baseline, the name and time's size
/// and baseline, the countdown's size and baseline.
struct PrayerCard {
    label_dy: f32,
    size: f32,
    name_dy: f32,
    count_size: f32,
    count_dy: f32,
}

/// NOW's card (448 wide); SKY's is wider and its type bigger.
const NOW_CARD: PrayerCard = PrayerCard {
    label_dy: 40.0,
    size: 62.0,
    name_dy: 116.0,
    count_size: 38.0,
    count_dy: 170.0,
};
const WIDE_CARD: PrayerCard = PrayerCard {
    label_dy: 42.0,
    size: 70.0,
    name_dy: 122.0,
    count_size: 40.0,
    count_dy: 176.0,
};

fn card_of(r: &Region) -> PrayerCard {
    if r.w >= 500.0 {
        WIDE_CARD
    } else {
        NOW_CARD
    }
}

impl Widget for NextPrayer {
    fn kind(&self) -> &'static str {
        "next-prayer"
    }
    fn name(&self) -> &'static str {
        "Next prayer"
    }
    fn icon(&self) -> &'static str {
        "prayer"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::M, Size::L]
    }
    fn min_size(&self, size: Size) -> (f32, f32) {
        match size {
            Size::M => (440.0, 180.0),
            _ => (440.0, 200.0),
        }
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::choice("method", "Method", "5", prayer_methods())
                .inherit("calendar.prayer.method"),
            OptionSpec::toggle("countdown", "Countdown", true),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        if l.calendar.rhythm != Rhythm::Prayer {
            return Vec::new();
        }
        calendar::prayer_key(l, o.str("method").and_then(|m| m.parse().ok()))
            .into_iter()
            .collect()
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.layout.calendar.rhythm != Rhythm::Prayer || s.widgets.prayer.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        cx.block(r.x, r.y, r.w, r.h, p.black);
        if cx.m.layout.calendar.rhythm == Rhythm::Sun {
            sun_card(cx, r, o);
            return r.h;
        }
        let found = cx.prayer_at(cx.m.layout.home.as_ref());
        let next = found
            .as_ref()
            .ok()
            .and_then(|pr| super::sky::next_prayer_in(&pr.payload, cx.m.now));
        if let Some((name, hhmm, secs)) = next {
            let at = format::hm_str(cx.m.formats(), &hhmm);
            let line = o
                .flag("countdown")
                .then(|| format!("in {}", hm_words(secs)));
            rhythm_card(cx, r, "NEXT PRAYER", &name, &at, line.as_deref());
        } else {
            let text = match found {
                Err(Some(elsewhere)) => format!("No prayer times for {elsewhere}"),
                _ if cx.spot.is_none() => NO_PLACE.to_string(),
                _ => "No prayer times".to_string(),
            };
            notice(cx, &in_middle(r), "NEXT PRAYER", p.accent, &text, p.white);
        }
        r.h
    }
}

/// A tall region holds a card's lines in its middle.
fn in_middle(r: &Region) -> Region {
    let dy = if r.h > 240.0 {
        (r.h - 200.0) / 2.0
    } else {
        0.0
    };
    Region {
        y: r.y + dy,
        h: r.h - 2.0 * dy,
        ..*r
    }
}

/// `text` over as many lines as it takes at `size`, a place's name on lines of its own ("No
/// weather for" over "San Francisco").
pub(super) fn lines_of(cx: &mut Ctx, face: Face, size: f32, width: f32, text: &str) -> Vec<String> {
    if cx.cv.measure(cx.fonts, face, size, 0.0, text) <= width {
        return vec![text.to_string()];
    }
    match text.split_once(" for ") {
        Some((what, place)) => {
            let mut lines = super::wrap(cx, face, size, width, &format!("{what} for"));
            lines.extend(super::wrap(cx, face, size, width, place));
            lines
        }
        None => super::wrap(cx, face, size, width, text),
    }
}

/// A card with nothing to show: its label and why ("No weather for London"), on one line where
/// that fits, else on more, as big as its longest word lets it be: a long place name stays whole
/// and inside.
pub(super) fn notice(cx: &mut Ctx, r: &Region, label: &str, lc: Rgb, text: &str, tc: Rgb) {
    let card = r.h >= 199.5;
    let side = if card { 24.0 } else { 22.0 };
    let (x, inner) = (r.x + side, r.w - 2.0 * side);
    // A little smaller keeps it on one line; past that, its longest word sets the size.
    let mut size = cx.fit_size(Face::Bold, 30.0, 26.0, 0.0, inner, text);
    if cx.cv.measure(cx.fonts, Face::Bold, size, 0.0, text) > inner {
        size = text.split_whitespace().fold(30.0, |s, word| {
            cx.fit_size(Face::Bold, s, 22.0, 0.0, inner, word)
        });
    }
    let lines = lines_of(cx, Face::Bold, size, inner, text);
    if card && lines.len() <= 3 {
        let dy = card_of(r).label_dy;
        cx.label(Anchor::Left, x, r.y + dy, label, lc);
        let first = r.y + 120.0 - 19.0 * (lines.len() - 1) as f32;
        for (i, l) in lines.iter().enumerate() {
            let y = first + 38.0 * i as f32;
            cx.t(Face::Bold, size, 0.0, Anchor::Left, x, y, tc, 1.0, l);
        }
        return;
    }
    let mut rows = vec![Row::new(label, Face::Black, 22.0, 22.0).optional()];
    rows.extend(
        lines
            .into_iter()
            .map(|l| Row::new(l, Face::Bold, size, 22.0)),
    );
    let at = stack(&rows, r.h, 14.0, 6.0);
    for (i, (row, a)) in rows.iter().zip(at).enumerate() {
        if let Some((b, s)) = a {
            let (c, track) = if i == 0 { (lc, 1.5) } else { (tc, 0.0) };
            let y = r.y + b;
            cx.t(row.face, s, track, Anchor::Left, x, y, c, 1.0, &row.text);
        }
    }
}

/// The next of the sun's moments in the prayer card's place (the `sun` rhythm): "Golden hour
/// 16:32", then the daylight left while the sun is up, else how long until it. A polar day or
/// night says so.
fn sun_card(cx: &mut Ctx, r: &Region, o: &Opts) {
    let (now, tz) = (cx.m.now, cx.tz);
    let Some((lat, lon)) = cx.spot else {
        return rhythm_card(cx, r, "SUN", NO_PLACE, "", None);
    };
    let polar = sun_today(cx).and_then(|sd| sd.polar());
    let Some(next) = calendar::next_sun(now, tz, lat, lon) else {
        let words = polar.unwrap_or("No sunrise or sunset today");
        return rhythm_card(cx, r, "SUN", words, "", None);
    };
    let at = cx.hm(&timez::local(next.at, tz));
    let line = match (calendar::daylight_left(now, tz, lat, lon), polar) {
        (Some(left), _) => format!("Daylight left {}", hm_words(left)),
        (None, Some(words)) if next.name == "Golden hour" => words.to_string(),
        _ => format!("in {}", hm_words(next.at - now)),
    };
    let line = o.flag("countdown").then_some(line);
    rhythm_card(cx, r, "SUN", next.name, &at, line.as_deref());
}

/// "3 h 10 m".
fn hm_words(secs: f64) -> String {
    let m = (secs.max(0.0) / 60.0) as u32;
    format!("{} h {:02} m", m / 60, m % 60)
}

/// A moment's name when there is no room for all of it.
pub(super) fn short_name(name: &str) -> &str {
    match name {
        "Golden hour" => "Golden",
        _ => name,
    }
}

/// A card for any label, name, time and line: as NOW's or SKY's where the region is that size,
/// stacked to fit where it is smaller. The name and the time shrink together until they stand
/// apart; where they would be too small to read from the sofa each takes its own line, and where
/// there is no height for that the name is a shorter one.
fn rhythm_card(cx: &mut Ctx, r: &Region, label: &str, name: &str, at: &str, line: Option<&str>) {
    let p = cx.pal;
    let c = card_of(r);
    let card = r.h >= 199.5 && r.w >= 440.0;
    let side = if card { 24.0 } else { 22.0 };
    let (x, right, inner) = (r.x + side, r.x + r.w - side, r.w - 2.0 * side);
    let big = if card { c.size } else { 62.0 };
    let pair = cx.fit_pair(big, 30.0, inner, name, at);
    if let (true, Some(size)) = (card, pair) {
        let y = in_middle(r).y;
        let line_size = line.map(|l| cx.fit_size(Face::Black, c.count_size, 22.0, 0.0, inner, l));
        cx.label(Anchor::Left, x, y + c.label_dy, label, p.accent);
        let name_y = y + c.name_dy;
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Left,
            x,
            name_y,
            p.white,
            1.0,
            name,
        );
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Right,
            right,
            name_y,
            p.accent,
            1.0,
            at,
        );
        if let (Some(l), Some(s)) = (line, line_size) {
            let line_y = y + c.count_dy;
            cx.t(
                Face::Black,
                s,
                0.0,
                Anchor::Left,
                x,
                line_y,
                p.white,
                1.0,
                l,
            );
        }
        return;
    }
    let r = &in_middle(r);
    // What each row says, left and right, and its size.
    let name_size = cx.fit_size(Face::Black, big, 22.0, 0.0, inner, name);
    let at_size = cx.fit_size(Face::Black, big, 22.0, 0.0, inner, at);
    let short = short_name(name);
    let short_pair = cx.fit_pair(big, 22.0, inner, short, at);
    let mut ways: Vec<Vec<(&str, &str, f32)>> = Vec::new();
    match pair {
        Some(s) => ways.push(vec![(name, at, s)]),
        None => {
            ways.push(vec![(name, "", name_size), ("", at, at_size)]);
            ways.extend(short_pair.map(|s| vec![(short, at, s)]));
        }
    }
    let last = ways.len() - 1;
    for (i, way) in ways.iter().enumerate() {
        let mut rows = vec![Row::new(label, Face::Black, 22.0, 22.0)];
        rows.extend(way.iter().map(|(n, a, s)| {
            let least = if way.len() > 1 { 30.0 } else { 22.0 };
            Row::new(format!("{n}{a}"), Face::Black, *s, least)
        }));
        if let Some(l) = line {
            let s = cx.fit_size(Face::Black, 38.0, 22.0, 0.0, inner, l);
            rows.push(Row::new(l, Face::Black, s, 22.0).optional());
        }
        let at = stack(&rows, r.h, 14.0, 6.0);
        if i < last && at.iter().any(|a| a.is_none()) {
            continue;
        }
        if let Some((b, _)) = at[0] {
            cx.label(Anchor::Left, x, r.y + b, label, p.accent);
        }
        for ((n, a, _), pos) in way.iter().zip(&at[1..]) {
            if let Some((b, s)) = *pos {
                let y = r.y + b;
                cx.t(Face::Black, s, 0.0, Anchor::Left, x, y, p.white, 1.0, n);
                // Its own line reads from the left, as the name above it does.
                let (anchor, ax) = if n.is_empty() {
                    (Anchor::Left, x)
                } else {
                    (Anchor::Right, right)
                };
                cx.t(Face::Black, s, 0.0, anchor, ax, y, p.accent, 1.0, a);
            }
        }
        if let (Some((b, s)), Some(l)) = (at.get(way.len() + 1).copied().flatten(), line) {
            cx.t(
                Face::Black,
                s,
                0.0,
                Anchor::Left,
                x,
                r.y + b,
                p.white,
                1.0,
                l,
            );
        }
        return;
    }
}

/// The moon: its disc, phase, how much is lit and the next full or new moon (M), or the disc and
/// the percentage (S).
pub struct Moon;

impl Widget for Moon {
    fn kind(&self) -> &'static str {
        "moon"
    }
    fn name(&self) -> &'static str {
        "Moon"
    }
    fn icon(&self) -> &'static str {
        "moon"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::M, Size::S]
    }
    fn min_size(&self, size: Size) -> (f32, f32) {
        match size {
            Size::S => (180.0, 180.0),
            _ => (440.0, 180.0),
        }
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![OptionSpec::toggle("next", "Next phase", true)]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        Vec::new()
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        match r.size {
            Size::S => moon_small(cx, r, o),
            _ => moon_card(cx, r, o),
        }
        r.h
    }
}

fn moon_card(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    let fmt = cx.m.formats();
    let tz = cx.tz;
    cx.block(r.x, r.y, r.w, r.h, p.blue);
    let m = astro::moon(cx.m.now);
    if r.h < 201.5 || r.w < 440.0 {
        // Shorter or narrower than NOW's card (a bigger text size): the disc as big as the
        // height allows, the words stacked beside it; the phase's name goes first, then the
        // next full or new moon.
        let disc = ((r.h - 40.0) / 2.0).clamp(24.0, 58.0);
        let (dx, dy) = (r.x + 24.0 + disc, r.y + r.h / 2.0);
        icons::moon_disc(cx, dx, dy, disc, m.elongation as f32, m.waxing);
        let tx = dx + disc + 26.0;
        let inner = r.x + r.w - 20.0 - tx;
        let next = o.flag("next").then(|| {
            let (t, label) = if m.waxing {
                (astro::next_phase(cx.m.now, 180.0), "Full moon")
            } else {
                (astro::next_phase(cx.m.now, 0.0), "New moon")
            };
            let date = t
                .map(|t| format::short_date(fmt.date, &timez::local(t, tz)))
                .unwrap_or_else(|| "—".into());
            format!("{label} {date}")
        });
        let mut rows = vec![
            Row::new(title(sky_phase(m.elongation)), Face::Black, 26.0, 22.0).optional(),
            Row::new(
                format!("{:.0}% lit", m.illumination * 100.0),
                Face::Black,
                66.0,
                30.0,
            ),
        ];
        if let Some(n) = &next {
            rows.push(Row::new(n.clone(), Face::Bold, 26.0, 22.0).optional());
        }
        let at = cx.stack_in(inner, r.h, 16.0, 6.0, &mut rows);
        let fits = |cx: &mut Ctx, row: &Row, s: f32| {
            cx.cv.measure(cx.fonts, row.face, s, 0.0, &row.text) <= inner + 0.5
        };
        for (row, a) in rows.iter().zip(at) {
            if let Some((b, s)) = a {
                if fits(cx, row, s) {
                    cx.t(
                        row.face,
                        s,
                        0.0,
                        Anchor::Left,
                        tx,
                        r.y + b,
                        p.white,
                        1.0,
                        &row.text,
                    );
                }
            }
        }
        return;
    }
    icons::moon_disc(
        cx,
        r.x + 86.0,
        r.y + 101.0,
        58.0,
        m.elongation as f32,
        m.waxing,
    );
    cx.t(
        Face::Black,
        26.0,
        0.0,
        Anchor::Left,
        r.x + 174.0,
        r.y + 64.0,
        p.white,
        1.0,
        &title(sky_phase(m.elongation)),
    );
    cx.t(
        Face::Black,
        66.0,
        0.0,
        Anchor::Left,
        r.x + 174.0,
        r.y + 130.0,
        p.white,
        1.0,
        &format!("{:.0}% lit", m.illumination * 100.0),
    );
    if !o.flag("next") {
        return;
    }
    let (next, label) = if m.waxing {
        (astro::next_phase(cx.m.now, 180.0), "Full moon")
    } else {
        (astro::next_phase(cx.m.now, 0.0), "New moon")
    };
    let date = next
        .map(|t| format::short_date(fmt.date, &timez::local(t, tz)))
        .unwrap_or_else(|| "—".into());
    cx.t(
        Face::Bold,
        26.0,
        0.0,
        Anchor::Left,
        r.x + 174.0,
        r.y + 178.0,
        p.white,
        1.0,
        &format!("{label} {date}"),
    );
}

fn moon_small(cx: &mut Ctx, r: &Region, _o: &Opts) {
    let p = cx.pal;
    cx.block(r.x, r.y, r.w, r.h, p.blue);
    let m = astro::moon(cx.m.now);
    let mid = r.x + r.w / 2.0;
    if r.h < 179.5 || r.w < 180.0 {
        // A smaller tile: the figure at its size, the disc in what height is left above it.
        let text = format!("{:.0}%", m.illumination * 100.0);
        let size = cx.fit_size(Face::Black, 36.0, 26.0, 0.0, r.w - 24.0, &text);
        let base = r.y + r.h - 14.0 - 0.24 * size;
        let room = base - 0.74 * size - 10.0 - r.y - 10.0;
        let disc = (room / 2.0).min((r.w - 24.0) / 2.0).clamp(10.0, 40.0);
        icons::moon_disc(
            cx,
            mid,
            r.y + 10.0 + disc,
            disc,
            m.elongation as f32,
            m.waxing,
        );
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Center,
            mid,
            base,
            p.white,
            1.0,
            &text,
        );
        return;
    }
    // Designed for 180 units of height; a taller tile centres it.
    let r = &Region {
        y: r.y + ((r.h - 180.0) / 2.0).max(0.0),
        ..*r
    };
    icons::moon_disc(cx, mid, r.y + 70.0, 40.0, m.elongation as f32, m.waxing);
    cx.t(
        Face::Black,
        36.0,
        0.0,
        Anchor::Center,
        mid,
        r.y + 148.0,
        p.white,
        1.0,
        &format!("{:.0}%", m.illumination * 100.0),
    );
}

/// The prayer-times calculation methods a layout may ask for, by Aladhan's id, with the full
/// name as the example. Read from `https://api.aladhan.com/v1/methods` on 2026-11-12 (99, a
/// custom method, is left out: it needs angles the panel does not ask for).
pub fn prayer_methods() -> Vec<Choice> {
    [
        ("3", "World League", "Muslim World League"),
        ("2", "ISNA", "Islamic Society of North America (ISNA)"),
        ("5", "Egypt", "Egyptian General Authority of Survey"),
        ("4", "Umm Al-Qura", "Umm Al-Qura University, Makkah"),
        ("1", "Karachi", "University of Islamic Sciences, Karachi"),
        (
            "7",
            "Tehran",
            "Institute of Geophysics, University of Tehran",
        ),
        ("0", "Qum", "Shia Ithna-Ashari, Leva Institute, Qum"),
        ("8", "Gulf", "Gulf Region"),
        ("9", "Kuwait", "Kuwait"),
        ("10", "Qatar", "Qatar"),
        ("11", "Singapore", "Majlis Ugama Islam Singapura, Singapore"),
        ("12", "France", "Union Organization Islamic de France"),
        (
            "13",
            "Turkey",
            "Diyanet İşleri Başkanlığı, Turkey (experimental)",
        ),
        (
            "14",
            "Russia",
            "Spiritual Administration of Muslims of Russia",
        ),
        ("15", "Moonsighting", "Moonsighting Committee Worldwide"),
        ("16", "Dubai", "Dubai (experimental)"),
        ("17", "Malaysia", "Jabatan Kemajuan Islam Malaysia (JAKIM)"),
        ("18", "Tunisia", "Tunisia"),
        ("19", "Algeria", "Algeria"),
        ("20", "Indonesia", "Kementerian Agama Republik Indonesia"),
        ("21", "Morocco", "Morocco"),
        ("22", "Lisbon", "Comunidade Islamica de Lisboa"),
        (
            "23",
            "Jordan",
            "Ministry of Awqaf, Islamic Affairs and Holy Places, Jordan",
        ),
    ]
    .into_iter()
    .map(|(id, label, name)| Choice::new(id, label).example(name))
    .collect()
}

/// "OCTOBER" → "October".
pub(crate) fn cap(s: &str) -> String {
    let mut cs = s.chars();
    match cs.next() {
        Some(f) => f.to_string() + &cs.as_str().to_lowercase(),
        None => String::new(),
    }
}

pub(crate) fn title(s: &str) -> String {
    s.split(' ').map(cap).collect::<Vec<_>>().join(" ")
}

pub(crate) fn sky_phase(e: f64) -> &'static str {
    match e {
        e if !(10.0..350.0).contains(&e) => "NEW MOON",
        e if e < 80.0 => "WAXING CRESCENT",
        e if e < 100.0 => "FIRST QUARTER",
        e if e < 170.0 => "WAXING GIBBOUS",
        e if e < 190.0 => "FULL MOON",
        e if e < 260.0 => "WANING GIBBOUS",
        e if e < 280.0 => "LAST QUARTER",
        _ => "WANING CRESCENT",
    }
}
