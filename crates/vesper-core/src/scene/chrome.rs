//! The frame that stays while screens rotate: one quiet black bar on top (the mark, the name of the
//! screen, the clock with a blinking colon: the colon is the seconds). The homelab's verdict only appears there when something is
//! wrong. There is no bottom bar.

use super::homelab::{self, Level};
use super::{Ctx, Link, Screen};
use crate::font::{Anchor, Face};
use crate::timez;
use crate::widgets::{self, Opts, Region, Scope, Widget};
use vesper_types::{Choice, DataKey, Layout, OptionSpec, Size};

/// The top bar's options: the `top-bar` widget's, as the layout sets them (`Layout::bar`).
pub(crate) fn bar_opts(l: &vesper_types::Layout) -> Opts {
    Opts::new(&TopBar, &l.bar)
}

/// The top bar as a widget (spec "Date and time and the top bar"): on every screen, its options
/// the layout's (`Layout::bar`). It declares no size class, so no template region takes it; the
/// frame draws it (`top`, `seconds`). By default (decision W13, the owner's) the date is beside
/// the clock with the short weekday and no year, in the layout's date format ("Fri 13 November").
/// The weekday and the year are the bar's own, not the layout's: a layout that never set them
/// reads that way, one that saved them keeps what it saved.
pub struct TopBar;

impl Widget for TopBar {
    fn kind(&self) -> &'static str {
        "top-bar"
    }
    fn name(&self) -> &'static str {
        "Top bar"
    }
    fn icon(&self) -> &'static str {
        "bar"
    }
    fn sizes(&self) -> &'static [Size] {
        &[]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::toggle("clock", "Clock", true),
            OptionSpec::toggle("seconds", "Seconds", true),
            OptionSpec::choice("format", "Format", "24h", widgets::clock_choices())
                .inherit("formats.clock"),
            OptionSpec::toggle("date", "Date", true),
            OptionSpec::date_format("dateFormat", "Date format").inherit("formats.date"),
            OptionSpec::choice(
                "weekday",
                "Weekday",
                "short",
                vec![
                    Choice::new("off", "Off"),
                    Choice::new("short", "Short").example("Thu"),
                    Choice::new("full", "Full").example("Thursday"),
                ],
            ),
            OptionSpec::toggle("year", "Year", false),
            OptionSpec::place("secondClock", "Second clock"),
            OptionSpec::toggle("alerts", "Alerts", true),
            OptionSpec::toggle("version", "Version", true),
            OptionSpec::choice(
                "left",
                "Left side",
                "logo",
                vec![
                    Choice::new("logo", "Vesper"),
                    Choice::new("wall", "Wall's name"),
                    Choice::new("screen", "Screen's name"),
                ],
            ),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        Vec::new()
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    fn draw(&self, cx: &mut Ctx, _r: &Region, _o: &Opts) -> f32 {
        top(cx);
        BAR_H
    }
}

/// The bar's height, design units.
pub const BAR_H: f32 = 72.0;

/// What the bar would say, before it is fitted: the words of each part.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarParts {
    /// The wall's or the screen's name in place of the mark and "VESPER".
    pub title: Option<String>,
    pub version: Option<String>,
    /// The verdict and offline chips' words, in order.
    pub chips: Vec<String>,
    /// The clock as the per-second layer writes it.
    pub clock: Option<String>,
    /// The date's forms, longest first (`format::date_forms`): as asked, the month short, then
    /// no weekday ("Thu 22 October", "Thu 22 Oct", "22 Oct"). Drawn as the clock is.
    pub date: Option<Vec<String>>,
    /// "London 14:09".
    pub second: Option<String>,
}

/// Where each part goes once fitted. Right edges, design units.
#[derive(Debug, Clone, PartialEq)]
pub struct BarPlan {
    /// The title and its size; `None` draws the mark and "VESPER".
    pub title: Option<(String, f32)>,
    /// Whether the mark keeps the word "VESPER" beside it.
    pub word: bool,
    pub version: bool,
    /// Where the chips start.
    pub chips_x: f32,
    pub date: Option<(String, f32)>,
    pub second: Option<(String, f32)>,
}

/// The sizes the bar's parts are drawn at. The date is the clock's size, weight, colour and
/// baseline, one unit with it (the owner's, W13); the second clock is quieter.
pub const CLOCK_SIZE: f32 = 46.0;
pub const SECOND_SIZE: f32 = 30.0;
const GAP: f32 = 28.0;
/// Between the date and the clock: a clear gap, no separator.
pub const DATE_GAP: f32 = 34.0;

/// Fit the bar's parts on a canvas `dw` wide, never overlapping: the date shortens first (the
/// month short, then no weekday), then the second clock goes, then the date, then the version,
/// then the title shrinks to 22 and at last gives way to the mark. The date is never drawn
/// smaller than the clock. `measure(face, size, tracking, text)` is the canvas's.
pub fn plan_bar(
    parts: &BarParts,
    dw: f32,
    measure: &mut dyn FnMut(Face, f32, f32, &str) -> f32,
) -> BarPlan {
    let clock_w = parts
        .clock
        .as_ref()
        .map(|c| measure(Face::Black, CLOCK_SIZE, 0.0, c))
        .unwrap_or(0.0);
    let right = dw
        - 20.0
        - if parts.clock.is_some() {
            clock_w + GAP
        } else {
            0.0
        };
    let version_w = |m: &mut dyn FnMut(Face, f32, f32, &str) -> f32| {
        parts
            .version
            .as_ref()
            .map(|v| 10.0 + m(Face::Bold, 22.0, 0.0, v))
            .unwrap_or(0.0)
    };
    let chips_w = |m: &mut dyn FnMut(Face, f32, f32, &str) -> f32| {
        parts
            .chips
            .iter()
            .enumerate()
            .map(|(i, c)| m(Face::Black, 30.0, 0.0, c) + 44.0 + if i > 0 { 12.0 } else { 0.0 })
            .sum::<f32>()
    };
    // The left side's right edge for a title at `size` (or the mark), with or without the version.
    let left_end = |m: &mut dyn FnMut(Face, f32, f32, &str) -> f32,
                    title: Option<(&str, f32)>,
                    word: bool,
                    version: bool| {
        let name = match title {
            Some((t, z)) => 20.0 + m(Face::Black, z, 1.0, t),
            None if word => 82.0 + m(Face::Black, 34.0, 3.0, "VESPER"),
            None => 68.0,
        };
        let v = if version { version_w(m) } else { 0.0 };
        name + v + 24.0 + chips_w(m)
    };
    let date_w = |m: &mut dyn FnMut(Face, f32, f32, &str) -> f32, s: &str| {
        m(Face::Black, CLOCK_SIZE, 0.0, s)
    };
    let second_w = |m: &mut dyn FnMut(Face, f32, f32, &str) -> f32, s: &str| {
        m(Face::Bold, SECOND_SIZE, 0.0, s)
    };
    let forms: &[String] = parts.date.as_deref().unwrap_or(&[]);
    let mut form = 0;
    let mut date = forms.first().cloned();
    let mut second = parts.second.clone();
    let mut version = parts.version.is_some();
    let mut title = parts.title.as_ref().map(|t| (t.clone(), 34.0f32));
    let mut word = true;
    loop {
        let mut x = right;
        let mut date_at = None;
        let mut second_at = None;
        if let Some(d) = &date {
            // The date sits a clear gap from the clock; without it the second clock keeps its place.
            if parts.clock.is_some() {
                x -= DATE_GAP - GAP;
            }
            date_at = Some(x);
            x -= date_w(measure, d) + GAP;
        }
        if let Some(sc) = &second {
            second_at = Some(x);
            x -= second_w(measure, sc) + GAP;
        }
        let left = left_end(
            measure,
            title.as_ref().map(|(t, z)| (t.as_str(), *z)),
            word,
            version,
        );
        // A chip is a block: it keeps off the words after it.
        let clear = if parts.chips.is_empty() { 0.0 } else { 12.0 };
        if left + clear <= x + GAP {
            let name_end = left - 24.0 - chips_w(measure);
            return BarPlan {
                title,
                word,
                version,
                chips_x: name_end + 24.0,
                date: date.zip(date_at),
                second: second.zip(second_at),
            };
        }
        // The date shortens before anything goes or shrinks, never under the clock's size.
        if date.is_some() && form + 1 < forms.len() {
            form += 1;
            date = Some(forms[form].clone());
            continue;
        }
        if second.take().is_some() {
            continue;
        }
        if date.take().is_some() {
            continue;
        }
        if version {
            version = false;
            continue;
        }
        if let Some((_, z)) = &mut title {
            if *z > 22.0 {
                *z = (*z - 2.0).max(22.0);
                continue;
            }
            title = None;
            continue;
        }
        if word {
            word = false;
            continue;
        }
        // Nothing left to give: the chips and the clock as they are.
        let name_end = left - 24.0 - chips_w(measure);
        return BarPlan {
            title,
            word,
            version,
            chips_x: name_end + 24.0,
            date: None,
            second: None,
        };
    }
}

/// "OFFLINE  Mon 14:05": the last contact with the hub, on the bar's own clock and with its day
/// when that was not today. The time goes, then the day, when `room` is too narrow for them.
/// `None` while the hub answers.
fn offline_chip(cx: &mut Ctx, o: &Opts, room: f32) -> Option<String> {
    let Link::Offline { last_ok } = cx.m.link else {
        return None;
    };
    let formats = vesper_types::Formats {
        clock: widgets::clock_of(o, "format", cx.m.layout),
        date: widgets::date_of(o, "dateFormat", cx.m.layout),
        ..cx.m.formats()
    };
    let since = last_ok.map_or(String::new(), |t| {
        crate::format::when(formats, &cx.home, &timez::local(t, cx.tz))
    });
    let day = since
        .split(' ')
        .next()
        .filter(|d| !d.contains(|c: char| c.is_ascii_digit()));
    let words = [since.as_str(), day.unwrap_or_default()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| format!("OFFLINE  {s}"))
        .find(|s| cx.cv.measure(cx.fonts, Face::Black, 30.0, 0.0, s) + 44.0 <= room);
    Some(words.unwrap_or("OFFLINE".to_string()))
}

/// The bar's words for this frame, from its options.
fn bar_parts(cx: &mut Ctx, o: &Opts) -> BarParts {
    let l = cx.home.clone();
    let layout = cx.m.layout;
    let clocking =
        crate::format::Clocking::from(layout.formats).on(widgets::clock_of(o, "format", layout));
    let title = match o.str("left") {
        Some("wall") => {
            cx.m.wall
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(|w| w.to_uppercase())
        }
        Some("screen") => Some(cx.sch.screen.title(layout)),
        _ => None,
    };
    let version = if o.flag("version") {
        version_label(cx)
    } else {
        None
    };
    let clock = o.flag("clock").then(|| {
        if o.flag("seconds") {
            crate::format::hms(clocking, &l)
        } else {
            crate::format::local_hm(clocking, &l)
        }
    });
    let mut chips = Vec::new();
    if !super::offline_empty(cx.m) {
        let st = homelab::status(cx.m.widgets);
        if o.flag("alerts") && matches!(st.level, Level::Warn | Level::Bad) {
            chips.push(st.short.to_uppercase());
        }
        // What the bar has beside its mark, the verdict and the clock, the gaps taken off.
        let mut room = cx.cv.dw - 20.0 - 68.0 - 24.0 - 24.0;
        for c in &chips {
            room -= cx.cv.measure(cx.fonts, Face::Black, 30.0, 0.0, c) + 44.0;
        }
        if let Some(c) = &clock {
            room -= cx.cv.measure(cx.fonts, Face::Black, CLOCK_SIZE, 0.0, c);
        }
        chips.extend(offline_chip(cx, o, room));
    }
    let date = o.flag("date").then(|| {
        let style = crate::format::DateStyle {
            date: widgets::date_of(o, "dateFormat", layout),
            // The bar's own, never the layout's (W13); a stray null reads as the default.
            weekday: serde_json::from_value(o.get("weekday").clone())
                .unwrap_or(vesper_types::WeekdayStyle::Short),
            year: o.get("year").as_bool().unwrap_or(false),
        };
        crate::format::date_forms(style, &l)
    });
    let second = o.place("secondClock").map(|p| {
        let there = timez::local(cx.m.now, timez::zone(&p.zone));
        format!("{} {}", p.name, crate::format::local_hm(clocking, &there))
    });
    BarParts {
        title,
        version,
        chips,
        clock,
        date,
        second,
    }
}

pub fn top(cx: &mut Ctx) {
    let p = cx.pal;
    // The bar runs past the canvas at both ends (edge to edge whatever rounding does).
    let span = cx.cv.dw + 2000.0;
    cx.block(-1000.0, 0.0, span, BAR_H, p.black);
    let o = bar_opts(cx.m.layout);
    let parts = bar_parts(cx, &o);
    let plan = {
        let (cv, fonts) = (&*cx.cv, &mut *cx.fonts);
        plan_bar(&parts, cv.dw, &mut |f, z, t, s| {
            cv.measure(fonts, f, z, t, s)
        })
    };
    let name_right = match &plan.title {
        Some((t, z)) => {
            20.0 + cx.t(
                Face::Black,
                *z,
                1.0,
                Anchor::Left,
                20.0,
                51.0,
                p.white,
                1.0,
                t,
            )
        }
        None => {
            super::logo::draw(cx, 20.0, 12.0, 48.0, p.accent);
            if plan.word {
                82.0 + cx.t(
                    Face::Black,
                    34.0,
                    3.0,
                    Anchor::Left,
                    82.0,
                    51.0,
                    p.white,
                    1.0,
                    "VESPER",
                )
            } else {
                68.0
            }
        }
    };
    let name_right = name_right
        + if plan.version {
            version(cx, name_right)
        } else {
            0.0
        };
    // The date as the clock is drawn (`seconds`): its size, weight, colour and baseline.
    if let Some((d, right)) = &plan.date {
        cx.t(
            Face::Black,
            CLOCK_SIZE,
            0.0,
            Anchor::Right,
            *right,
            54.0,
            p.white,
            1.0,
            d,
        );
    }
    if let Some((sc, right)) = &plan.second {
        cx.t(
            Face::Bold,
            SECOND_SIZE,
            0.0,
            Anchor::Right,
            *right,
            47.0,
            p.white,
            1.0,
            sc,
        );
    }
    if super::offline_empty(cx.m) {
        return;
    }
    // The verdict: a solid colour block you can read from anywhere in the room.
    let st = homelab::status(cx.m.widgets);
    let mut chip_x = name_right + 24.0;
    if o.flag("alerts") && matches!(st.level, Level::Warn | Level::Bad) {
        let bg = match st.level {
            Level::Ok => p.green,
            Level::Warn => p.amber,
            Level::Bad => p.red,
            Level::Unknown => p.paper,
        };
        let fg = cx.on(bg);
        let label = st.short.to_uppercase();
        let w = cx.cv.measure(cx.fonts, Face::Black, 30.0, 0.0, &label) + 44.0;
        cx.block(chip_x, 10.0, w, 52.0, bg);
        cx.t(
            Face::Black,
            30.0,
            0.0,
            Anchor::Left,
            chip_x + 22.0,
            47.0,
            fg,
            1.0,
            &label,
        );
        chip_x += w + 12.0;
    }

    if let (Link::Offline { .. }, Some(text)) = (cx.m.link, parts.chips.last()) {
        let w = cx.cv.measure(cx.fonts, Face::Black, 30.0, 0.0, text) + 44.0;
        cx.block(chip_x, 10.0, w, 52.0, p.red);
        cx.t(
            Face::Black,
            30.0,
            0.0,
            Anchor::Left,
            chip_x + 22.0,
            47.0,
            p.white,
            1.0,
            text,
        );
    }
}

/// The running version's words: "v0.1.26".
fn version_label(cx: &Ctx) -> Option<String> {
    let v = cx.m.version.map(str::trim).filter(|v| !v.is_empty())?;
    Some(if v.starts_with(|c: char| c.is_ascii_digit()) {
        format!("v{v}")
    } else {
        v.to_string()
    })
}

/// The running version, quiet, right after the name; returns the room it took.
fn version(cx: &mut Ctx, x: f32) -> f32 {
    let Some(label) = version_label(cx) else {
        return 0.0;
    };
    let c = cx.pal.quiet_on_black();
    10.0 + cx.t(
        Face::Bold,
        22.0,
        0.0,
        Anchor::Left,
        x + 10.0,
        51.0,
        c,
        1.0,
        &label,
    )
}

/// The clock the bar shows, as this frame writes it, with or without its seconds.
fn bar_clock(cx: &Ctx, with_seconds: bool) -> Option<String> {
    let o = bar_opts(cx.m.layout);
    if !o.flag("clock") {
        return None;
    }
    let l = cx.home.clone();
    let clocking = crate::format::Clocking::from(cx.m.formats()).on(widgets::clock_of(
        &o,
        "format",
        cx.m.layout,
    ));
    Some(if with_seconds && o.flag("seconds") {
        crate::format::hms(clocking, &l)
    } else {
        crate::format::local_hm(clocking, &l)
    })
}

/// Per-second layer: the clock, seconds included, 20 units in from the canvas's right edge.
pub fn seconds(cx: &mut Ctx) {
    let p = cx.pal;
    let right = cx.cv.dw - 20.0;
    let Some(text) = bar_clock(cx, true) else {
        return;
    };
    cx.t(
        Face::Black,
        CLOCK_SIZE,
        0.0,
        Anchor::Right,
        right,
        54.0,
        p.white,
        1.0,
        &text,
    );
}

/// The clock without seconds, for still displays.
pub fn minutes(cx: &mut Ctx) {
    let p = cx.pal;
    let right = cx.cv.dw - 20.0;
    let Some(text) = bar_clock(cx, false) else {
        return;
    };
    cx.t(
        Face::Black,
        CLOCK_SIZE,
        0.0,
        Anchor::Right,
        right,
        54.0,
        p.white,
        1.0,
        &text,
    );
}

/// The tabs: every screen in rotation, the one showing lit, so what comes next is always in view.
pub fn bottom(cx: &mut Ctx) {
    let p = cx.pal;
    if super::offline_empty(cx.m) {
        return;
    }
    let (bar, dw, dh) = (bar_y(cx.cv.dh), cx.cv.dw, cx.cv.dh);
    cx.block(-1000.0, bar, dw + 2000.0, dh - bar, p.black);
    let mut shown: Vec<super::Screen> = Vec::new();
    for t in super::rotation(cx.m.widgets, cx.m.layout) {
        if !shown.contains(&t) {
            shown.push(t);
        }
    }
    let n = shown.len().max(1) as f32;
    let tw = cx.content_w() / n;
    let size = if shown.len() > 7 { 22.0 } else { 24.0 };
    let names: Vec<String> = shown.iter().map(|s| s.title(cx.m.layout)).collect();
    let fits = names
        .iter()
        .all(|nm| cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.0, nm) <= tw - 12.0);
    if !fits {
        return tabs_from_here(cx, &shown, &names, bar);
    }
    for (i, s) in shown.iter().enumerate() {
        let x = 20.0 + tw * i as f32;
        let on = *s == cx.sch.screen;
        if on {
            cx.block(x + 4.0, bar + 6.0, tw - 8.0, 44.0, p.yellow);
        }
        let c = if on { p.ink } else { p.white };
        let name = &names[i];
        let size = cx.fit_size(Face::Black, size, 22.0, 1.0, tw - 12.0, name);
        cx.t(
            Face::Black,
            size,
            1.0,
            Anchor::Center,
            x + tw / 2.0,
            bar + 37.0,
            c,
            1.0,
            name,
        );
    }
}

/// Tabs on a bar too narrow for equal tabs at 22 (a bigger text size on a narrow screen): each
/// as wide as its name, the spare room shared out, in the rotation's order. When even that does
/// not fit, the screen on now comes first, lit, then the ones after it in turn, and "+N" for
/// those that did not fit: what comes next is still in view.
fn tabs_from_here(cx: &mut Ctx, shown: &[super::Screen], names: &[String], bar: f32) {
    let p = cx.pal;
    let right = 20.0 + cx.content_w();
    let widths: Vec<f32> = names
        .iter()
        .map(|nm| cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.0, nm) + 28.0)
        .collect();
    let total: f32 = widths.iter().sum();
    if total <= right - 20.0 {
        let spare = (right - 20.0 - total) / widths.len() as f32;
        let mut x = 20.0;
        for (i, s) in shown.iter().enumerate() {
            let w = widths[i] + spare;
            let on = *s == cx.sch.screen;
            if on {
                cx.block(x + 4.0, bar + 6.0, w - 8.0, 44.0, p.yellow);
            }
            let c = if on { p.ink } else { p.white };
            cx.t(
                Face::Black,
                22.0,
                1.0,
                Anchor::Center,
                x + w / 2.0,
                bar + 37.0,
                c,
                1.0,
                &names[i],
            );
            x += w;
        }
        return;
    }
    let start = shown.iter().position(|s| *s == cx.sch.screen).unwrap_or(0);
    let more_w = |cx: &mut Ctx, n: usize| {
        cx.cv
            .measure(cx.fonts, Face::Black, 22.0, 1.0, &format!("+{n}"))
            + 28.0
    };
    let mut x = 20.0;
    for k in 0..shown.len() {
        let i = (start + k) % shown.len();
        let w = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.0, &names[i]) + 28.0;
        let left = shown.len() - k - 1;
        let reserve = if left > 0 { more_w(cx, left) } else { 0.0 };
        if x + w + reserve > right && k > 0 {
            let label = format!("+{}", shown.len() - k);
            cx.t(
                Face::Black,
                22.0,
                1.0,
                Anchor::Left,
                x + 14.0,
                bar + 37.0,
                p.white,
                1.0,
                &label,
            );
            return;
        }
        let on = k == 0;
        if on {
            cx.block(x + 4.0, bar + 6.0, w - 8.0, 44.0, p.yellow);
        }
        let c = if on { p.ink } else { p.white };
        cx.t(
            Face::Black,
            22.0,
            1.0,
            Anchor::Left,
            x + 14.0,
            bar + 37.0,
            c,
            1.0,
            &names[i],
        );
        x += w;
    }
}

/// Top of the tab bar on a canvas `dh` units tall: its last 56 units (744 on 16:10). Screens
/// keep their content above this.
pub fn bar_y(dh: f32) -> f32 {
    dh - 56.0
}

/// Server unreachable and nothing cached: one big red block that says so, in the middle of the
/// canvas.
pub fn offline(cx: &mut Ctx) {
    let p = cx.pal;
    let (w, h) = (cx.content_w(), cx.cv.dh - 108.0);
    let (mx, dy) = (cx.mid_x(), cx.extra_dy());
    cx.block(20.0, 88.0, w, h, p.red);
    super::logo::draw(cx, mx - 80.0, 190.0 + dy, 160.0, p.white);
    let big = cx.fit_size(Face::Black, 130.0, 60.0, 0.0, w - 40.0, "NO SIGNAL");
    cx.t(
        Face::Black,
        big,
        0.0,
        Anchor::Center,
        mx,
        470.0 + dy,
        p.white,
        1.0,
        "NO SIGNAL",
    );
    cx.t(
        Face::Bold,
        38.0,
        0.0,
        Anchor::Center,
        mx,
        540.0 + dy,
        p.white,
        1.0,
        "Waiting for the Vesper server",
    );
    let ep = cx.m.endpoint.to_string();
    cx.t(
        Face::Medium,
        28.0,
        0.0,
        Anchor::Center,
        mx,
        590.0 + dy,
        p.white,
        1.0,
        &ep,
    );
}
