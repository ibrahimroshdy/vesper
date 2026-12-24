//! The screen. A rotating set of full-screen views (NOW, HOMELAB, WORLD, SKY, WEATHER, MARKETS, MONEY, AHEAD)
//! behind a quiet top bar (clock with seconds) and a tab bar below. Which page shows, and how far through the slide between two pages we
//! are, is a pure function of the clock (`schedule`), so the screen is deterministic and testable.
//!
//! Designed for low vision: a light palette at every hour, nothing under 22 design units, heavy
//! weights, big numerals, large status blocks.

mod agenda;
mod ahead;
mod chrome;
mod claim;
mod homelab;
mod icons;
mod logo;
mod markets;
pub mod message;
mod names;
mod now;
mod photos;
mod sky;
mod weather;
mod world;

use crate::font::{Anchor, Face, Fonts};
use crate::geo;
use crate::gfx::Canvas;
pub use crate::gfx::TextBox;
use crate::palette::{Palette, Rgb, Theme};
use crate::timez::{self, Local};
use crate::widgets::{self, Placed, Region, Scope, Widget};
use chrono_tz::Tz;
use std::borrow::Cow;
use vesper_types::{Formats, Layout, Poster, WidgetSet, DEFAULT_DWELL_SECS};

pub use chrome::{plan_bar, BarParts, BarPlan, TopBar, BAR_H, CLOCK_SIZE, DATE_GAP, SECOND_SIZE};
pub use claim::{
    calibration_mode, claim_qr, claim_url, panel_address, plan as card_plan,
    plan_on as card_plan_on, ruler_px, Card, CardLine, ClaimQr, BRACKET, CODE_MIN, OPEN_PANEL,
    QR_MIN,
};
pub use icons::weather_label;
pub(crate) use now::cap;
pub use now::prayer_methods;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Link {
    Live,
    /// The server has not answered. `last_ok` is when it last did (unix seconds).
    Offline {
        last_ok: Option<f64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Now,
    Homelab,
    World,
    Sky,
    Weather,
    Markets,
    Money,
    Ahead,
    /// A page made on the phone, `custom-<n>` (`vesper_types::CustomPage`).
    Custom(u16),
}

/// Every widget the screen can draw, in catalog order.
pub(crate) static WIDGETS: &[&dyn Widget] = &[
    &now::Clock,
    &now::Date,
    &now::SunBar,
    &weather::WeatherNow,
    &weather::WeatherTiles,
    &weather::Weather24h,
    &now::NextPrayer,
    &sky::PrayerList,
    &sky::SunArc,
    &now::Moon,
    &world::WorldMap,
    &world::CityClocks,
    &homelab::HomelabStatus,
    &homelab::Machines,
    &homelab::NeedsALook,
    &homelab::ServiceChecks,
    &markets::Ticker,
    &markets::TickerBoard,
    &ahead::Events,
    &ahead::Countdown,
    &agenda::Agenda,
    &photos::PhotoView,
    &chrome::TopBar,
];

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Now,
        Page::Homelab,
        Page::World,
        Page::Sky,
        Page::Weather,
        Page::Markets,
        Page::Money,
        Page::Ahead,
    ];

    /// A built-in page's tab name; a custom page's is in its layout (`title`).
    pub fn name(self) -> &'static str {
        match self {
            Page::Now => "NOW",
            Page::Homelab => "HOMELAB",
            Page::World => "WORLD",
            Page::Sky => "SKY",
            Page::Weather => "WEATHER",
            Page::Markets => "MARKETS",
            Page::Money => "MONEY",
            Page::Ahead => "AHEAD",
            Page::Custom(_) => "CUSTOM",
        }
    }

    /// The tab name in this layout: a custom page's own name, in capitals.
    pub fn title(self, layout: &Layout) -> String {
        match self {
            Page::Custom(_) => layout
                .custom_page(&self.id())
                .map(|c| c.name.trim().to_uppercase())
                .unwrap_or_else(|| self.id().to_uppercase()),
            s => s.name().to_string(),
        }
    }

    /// A built-in page by name, any case (`--page sky`), or a custom id (`custom-2`).
    pub fn parse(s: &str) -> Option<Page> {
        Page::ALL
            .into_iter()
            .find(|x| x.name().eq_ignore_ascii_case(s))
            .or_else(|| vesper_types::custom_number(s).map(Page::Custom))
    }

    /// The wire id a layout names it by: `"now"`, `"homelab"`, ... (`vesper_types::PAGES`),
    /// or `"custom-<n>"`.
    pub fn id(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Page::Now => "now",
            Page::Homelab => "homelab",
            Page::World => "world",
            Page::Sky => "sky",
            Page::Weather => "weather",
            Page::Markets => "markets",
            Page::Money => "money",
            Page::Ahead => "ahead",
            Page::Custom(n) => {
                return Cow::Owned(format!("{}{n}", vesper_types::CUSTOM_PREFIX));
            }
        })
    }

    /// The page a layout's id names, exactly.
    pub fn from_id(id: &str) -> Option<Page> {
        Page::ALL
            .into_iter()
            .find(|x| x.id() == id)
            .or_else(|| vesper_types::custom_number(id).map(Page::Custom))
    }
}

#[derive(Clone, Copy)]
pub struct Model<'a> {
    /// Unix seconds, fractional.
    pub now: f64,
    /// Bumped by the caller whenever `widgets` changes, so unchanged data is not re-laid-out.
    /// Bump it too when `layout` changes.
    pub rev: u64,
    /// What to show and how: rotation, dwell per page, colours, theme, formats, zones.
    pub layout: &'a Layout,
    pub widgets: &'a WidgetSet,
    pub link: Link,
    /// The running version, drawn small and quiet after "VESPER" in the top bar; `None` draws
    /// nothing (tests and the golden frames).
    pub version: Option<&'a str>,
    /// Where the kiosk is looking for data (shown only on the offline page).
    pub endpoint: &'a str,
    /// The screen's name, for a top bar that shows it; `None` (a layout's own picture) shows the
    /// mark instead.
    pub screen: Option<&'a str>,
    /// Hold one page (previews, `/frame.png?page=`), no rotation.
    pub pin: Option<Page>,
    /// Show this card instead of the pages (a screen talking to the hub: its claim code, its
    /// name, or that it is looking for the hub). Wins over `pin`; the clock keeps ticking.
    pub card: Option<Card<'a>>,
    /// The photos the photo pages draw, one per visit (`photo::Photo::visit`, the rotation
    /// slot); empty when the screen has none (the photo widget then says so).
    pub photos: &'a [crate::photo::Photo],
}

impl<'a> Model<'a> {
    /// A live model: no pin, version and endpoint blank.
    pub fn new(now: f64, layout: &'a Layout, widgets: &'a WidgetSet) -> Self {
        Self {
            now,
            rev: 0,
            layout,
            widgets,
            link: Link::Live,
            version: None,
            endpoint: "",
            screen: None,
            pin: None,
            card: None,
            photos: &[],
        }
    }

    /// Follow the sun (`Auto`), or the look the layout pins.
    pub fn theme(&self) -> Theme {
        self.layout.theme.into()
    }

    pub fn formats(&self) -> Formats {
        self.layout.formats
    }
}

/// Seconds a page stays up when its layout does not say.
pub const DEFAULT_DWELL: f64 = DEFAULT_DWELL_SECS as f64;
/// The slide between two pages, then the settle (bars grow, numbers count up).
pub const SLIDE_SECS: f64 = 0.9;
pub const SETTLE_SECS: f64 = 1.2;

/// Where the rotation is at a given instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Schedule {
    pub page: Page,
    pub prev: Page,
    /// Seconds into this page's dwell.
    pub phase: f64,
    /// How long this page stays up, seconds.
    pub dwell: f64,
    /// 0..1 progress of the slide in, `None` once it is done.
    pub slide: Option<f64>,
    /// 0..1 progress of the entrance animation (1 = at rest).
    pub enter: f32,
    pub index: i64,
}

/// Whether a page has anything to show: one of its widgets does. NOW, WORLD and SKY always
/// do (the clock and the sky); a MARKETS or MONEY board the layout gives no tickers has nothing.
/// Nor has HOMELAB with no Prometheus and no Gatus: the hub's own machine, the one reading every
/// hub has, does not make a homelab. It still shows when that machine is too hot.
fn has_content(s: Page, w: &WidgetSet, layout: &Layout) -> bool {
    let scope = Scope {
        layout,
        widgets: w,
        page: s,
    };
    let hub_alone = s == Page::Homelab && homelab::hub_alone(w);
    widgets::placements(layout, s).iter().any(|p| {
        p.widget.has_data(&p.opts, scope)
            && !(hub_alone && matches!(p.widget.kind(), "machines" | "needs-a-look"))
    })
}

/// The pages in rotation: the layout's enabled pages in its order, skipping those with
/// nothing to show (if that leaves none, its first enabled page stays, so the screen is never
/// blank). While the homelab has a problem it comes round after every other page. Every
/// reading counts as news here; a screen goes by `turns`.
pub fn rotation(w: &WidgetSet, layout: &Layout) -> Vec<Page> {
    turns(&Model::new(0.0, layout, w))
}

/// `rotation` at `m.now`: a problem last heard of too long ago no longer brings HOMELAB round.
pub fn turns(m: &Model) -> Vec<Page> {
    let (w, layout) = (m.widgets, m.layout);
    let enabled: Vec<Page> = layout
        .rotation
        .iter()
        .filter(|s| s.enabled)
        .filter_map(|s| Page::from_id(&s.page))
        .filter(|s| !matches!(s, Page::Custom(_)) || layout.custom_page(&s.id()).is_some())
        .collect();
    let mut base: Vec<Page> = enabled
        .iter()
        .copied()
        .filter(|s| has_content(*s, w, layout))
        .collect();
    if base.is_empty() {
        base.push(enabled.first().copied().unwrap_or(Page::Now));
    }
    if homelab::status(m).level == homelab::Level::Bad && base.contains(&Page::Homelab) {
        let mut out = Vec::new();
        for s in base {
            out.push(s);
            if s != Page::Homelab {
                out.push(Page::Homelab);
            }
        }
        out.dedup();
        // Round the wrap too: a rotation that starts on HOMELAB does not end on it.
        if out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        return out;
    }
    base
}

/// Seconds a page stays up in this layout.
pub fn dwell_of(layout: &Layout, s: Page) -> f64 {
    layout
        .slot(&s.id())
        .map(|x| x.dwell.max(1) as f64)
        .unwrap_or(DEFAULT_DWELL)
}

/// Server away and nothing cached: one calm "no signal" card, no rotation.
pub(crate) fn offline_empty(m: &Model) -> bool {
    matches!(m.link, Link::Offline { .. }) && m.widgets == &WidgetSet::default()
}

/// The instant `w` was read, when nothing has been read since for over `after` seconds: the hub
/// marked it stale, or the screen cannot reach the hub.
pub(crate) fn old_at<P>(m: &Model, w: &vesper_types::WidgetData<P>, after: f64) -> Option<f64> {
    let out = w.stale || matches!(m.link, Link::Offline { .. });
    timez::parse_iso(&w.updated_at).filter(|t| out && m.now - t > after)
}

/// How many days before `today` the prayer times are for: 0 is today's, `None` a date nobody can
/// read.
pub(crate) fn prayer_age(p: &vesper_types::PrayerPayload, today: &Local) -> Option<i64> {
    let of = chrono::NaiveDate::parse_from_str(&p.date, "%d-%m-%Y").ok()?;
    let today = chrono::NaiveDate::from_ymd_opt(today.year, today.month, today.day)?;
    Some((today - of).num_days())
}

/// Which page shows at `m.now`, how far into its dwell, and the slide. Each page stays for
/// its own dwell; the rotation repeats every sum of them, counted on the rotation's clock
/// (`message::rotation_now`: the screen's own, less the time messages held it).
pub fn schedule(m: &Model) -> Schedule {
    let held = if m.card.is_some() {
        Some(Page::Now)
    } else {
        m.pin.or_else(|| offline_empty(m).then_some(Page::Now))
    };
    if let Some(s) = held {
        let dwell = dwell_of(m.layout, s);
        return Schedule {
            page: s,
            prev: s,
            phase: dwell,
            dwell,
            slide: None,
            enter: 1.0,
            index: 0,
        };
    }
    let list = turns(m);
    let dwells: Vec<f64> = list.iter().map(|s| dwell_of(m.layout, *s)).collect();
    let n = list.len() as i64;
    // The rotation's own clock: the screen's, less the time it stood still under messages (W24).
    let now = message::rotation_now(m.widgets, m.now);
    let (slot, phase) = if dwells.iter().all(|d| *d == dwells[0]) {
        // Every page the same: the plain division (and the same floating point as ever).
        let d = dwells[0];
        let slot = (now / d).floor() as i64;
        (slot, now - slot as f64 * d)
    } else {
        let total: f64 = dwells.iter().sum();
        let turn = (now / total).floor();
        let mut t = now - turn * total;
        let mut i = 0;
        while i + 1 < dwells.len() && t >= dwells[i] {
            t -= dwells[i];
            i += 1;
        }
        (turn as i64 * n + i as i64, t)
    };
    let i = slot.rem_euclid(n);
    let page = list[i as usize];
    let prev = list[(i - 1).rem_euclid(n) as usize];
    let dwell = dwells[i as usize];
    let slide = (phase < SLIDE_SECS).then(|| phase / SLIDE_SECS);
    let enter = if phase < SLIDE_SECS {
        0.0
    } else {
        ((phase - SLIDE_SECS) / SETTLE_SECS).clamp(0.0, 1.0) as f32
    };
    Schedule {
        page,
        prev,
        phase,
        dwell,
        slide,
        enter,
        index: slot,
    }
}

/// Whether `page` shows a photo (one of its widgets is the photo).
pub fn shows_photo(layout: &Layout, page: Page) -> bool {
    widgets::placements(layout, page)
        .iter()
        .any(|p| p.widget.kind() == "photo")
}

/// The photos a picture of `m` needs, by visit (W31).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PhotoVisits {
    /// What this picture draws: the page up now when it shows a photo, and the one sliding
    /// out while it slides in. [`crate::photo::ANY`] when the page is held (named, or under a
    /// card) on a photo page: it shows whichever photo is current.
    pub drawn: Vec<i64>,
    /// The next visit to a photo page after this one (to fetch ahead); `None` while held.
    pub next: Option<i64>,
}

/// The visits `m` draws and the next one, from the same schedule the renderer keeps (a screen,
/// its mirror and a picture frame on one layout ask for the same visits at the same moment).
pub fn photo_visits(m: &Model) -> PhotoVisits {
    let s = schedule(m);
    let held = m.card.is_some() || m.pin.is_some() || offline_empty(m);
    if held {
        return PhotoVisits {
            drawn: if m.card.is_none() && shows_photo(m.layout, s.page) {
                vec![crate::photo::ANY]
            } else {
                Vec::new()
            },
            next: None,
        };
    }
    let list = turns(m);
    let n = list.len() as i64;
    let at = |slot: i64| list[slot.rem_euclid(n) as usize];
    let mut drawn = Vec::new();
    if s.slide.is_some() && shows_photo(m.layout, s.prev) {
        drawn.push(s.index - 1);
    }
    if shows_photo(m.layout, s.page) {
        drawn.push(s.index);
    }
    let next = (1..=n)
        .map(|k| s.index + k)
        .find(|slot| shows_photo(m.layout, at(*slot)));
    PhotoVisits { drawn, next }
}

fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Entrance easing for bars and counters.
pub(crate) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// How long a drawing took, for `last_draw_ms`. A web page (the demo) has no such clock: 0 there.
struct Stopwatch(#[cfg(not(target_arch = "wasm32"))] std::time::Instant);

impl Stopwatch {
    fn start() -> Self {
        Self(
            #[cfg(not(target_arch = "wasm32"))]
            std::time::Instant::now(),
        )
    }
    fn ms(&self) -> f64 {
        #[cfg(not(target_arch = "wasm32"))]
        return self.0.elapsed().as_secs_f64() * 1000.0;
        #[cfg(target_arch = "wasm32")]
        0.0
    }
}

/// What changed since the previous `render`, in device pixels (x, y, w, h).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damage {
    pub full: bool,
    pub rects: Vec<(u32, u32, u32, u32)>,
}

pub struct Renderer {
    /// The frame the display shows.
    cv: Canvas,
    /// The current page at rest, without the per-second layer.
    base: Canvas,
    /// Scratch pixmaps for the slide: the page leaving and the page arriving.
    from_pm: Canvas,
    to_pm: Canvas,
    fonts: Fonts,
    key: Option<(Page, i64, u64, u8, Theme, u64, u64)>,
    /// The widgets of the last full draw where they went: a part that follows another moves with
    /// what that one drew, and the seconds go with it.
    placed: Vec<Placed>,
    /// (slot, minute, rev) the two slide pictures were drawn for: the slot of the page ARRIVING.
    slide_key: Option<(i64, i64, u64)>,
    pal: Option<Palette>,
    anim_until: f64,
    /// Flat colour of the page arriving in a slide (the gap behind the leaving one).
    slide_bg: Rgb,
    /// How long the last full-screen draw took. On slow hardware (a Pi) the entrance animation
    /// would be a slideshow, so it is skipped when this is over `SLOW_DRAW_MS`.
    last_draw_ms: f64,
    /// Draw the seconds (the top-bar clock's and NOW's). Off for still displays (e-paper):
    /// the frame then changes once a minute.
    seconds: bool,
    /// The text scale the pages are drawn at (cards are always drawn at 1.0).
    scale: f32,
}

/// Full-screen draws slower than this skip the entrance animation (the slide itself is cheap: it
/// composes two cached pictures).
pub const SLOW_DRAW_MS: f64 = 140.0;

/// What a widget draws with: the canvas, the fonts, the palette at this minute, the model and
/// the home place. Made by the renderer only.
pub struct Ctx<'a> {
    pub(crate) cv: &'a mut Canvas,
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) pal: Palette,
    pub(crate) m: &'a Model<'a>,
    pub(crate) tz: Tz,
    pub(crate) home: Local,
    /// Where home is (latitude, longitude); `None` when the layout does not say.
    pub(crate) spot: Option<(f64, f64)>,
    /// 0..1 entrance animation of the page being drawn.
    pub(crate) enter: f32,
    pub(crate) sch: Schedule,
    /// How many animated elements have asked for their staggered progress so far.
    pub(crate) prog_n: u32,
    /// The page's field colour (what is drawn straight onto the field must read on it).
    pub(crate) field: Rgb,
}

/// The content area under the top bar, design units: its left edge and top (its width and
/// height follow the canvas, `Ctx::content_w`, `Ctx::content_h`).
pub(crate) const CX: f32 = 20.0;
pub(crate) const CY: f32 = 88.0;

/// What a widget says in the place of a figure that needs to know where home is.
pub(crate) const NO_PLACE: &str = "No place set";

/// How far (degrees) a weather reading's grid point may sit from the place it is for.
const PLACE_SLACK: f64 = 0.25;

impl<'a> Ctx<'a> {
    /// The content area's width: the canvas less 20 units at each side (1240 on 16:10).
    pub(crate) fn content_w(&self) -> f32 {
        self.cv.dw - 2.0 * CX
    }

    /// Where the content area ends: 62 above the bottom (738 on 16:10), the tab bar's 56 and a
    /// gap.
    pub(crate) fn content_bottom(&self) -> f32 {
        self.cv.dh - widgets::CONTENT_BELOW
    }

    /// The canvas's middle across, and how far its content sits below where a 1280 by 800 design
    /// put it (half of the extra height, so a taller panel centres what does not grow).
    pub(crate) fn mid_x(&self) -> f32 {
        self.cv.dw / 2.0
    }

    pub(crate) fn extra_dy(&self) -> f32 {
        (self.cv.dh - crate::gfx::DESIGN_H) / 2.0
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn t(
        &mut self,
        face: Face,
        size: f32,
        track: f32,
        anchor: Anchor,
        x: f32,
        y: f32,
        c: Rgb,
        a: f32,
        s: &str,
    ) -> f32 {
        self.cv
            .text(self.fonts, face, size, track, anchor, x, y, c, a, s)
    }

    /// Secondary label: heavy, tracked a little. Never under 22.
    pub(crate) fn label(&mut self, anchor: Anchor, x: f32, y: f32, s: &str, c: Rgb) {
        self.t(Face::Black, 22.0, 1.5, anchor, x, y, c, 1.0, s);
    }

    /// A local time's hours and minutes in the layout's clock format.
    pub(crate) fn hm(&self, l: &Local) -> String {
        crate::format::local_hm(self.m.formats(), l)
    }

    /// When `w` was read ("14:05", "Mon 14:05", "15 Oct"), if it is too old to pass for now: the
    /// hub could not read it again, or the screen cannot reach the hub, for over `after` seconds.
    pub(crate) fn old_since<P>(
        &self,
        w: &vesper_types::WidgetData<P>,
        after: f64,
    ) -> Option<String> {
        old_at(self.m, w, after).map(|t| {
            let local = |t: f64| timez::local(t, self.tz);
            crate::format::when(self.m.formats(), &local(self.m.now), &local(t))
        })
    }

    /// A Celsius reading in the layout's unit.
    pub(crate) fn temp(&self, celsius: f64) -> f64 {
        crate::format::temp(self.m.formats().temperature, celsius)
    }

    /// The size, from `size` down to `min`, at which `left` and `right` fit side by side in
    /// `width` with a gap between them (a prayer's name and its time on one line); `None` when
    /// they do not at `min`.
    pub(crate) fn fit_pair(
        &mut self,
        size: f32,
        min: f32,
        width: f32,
        left: &str,
        right: &str,
    ) -> Option<f32> {
        let mut s = size;
        while s >= min {
            let w = self.cv.measure(self.fonts, Face::Black, s, 0.0, left)
                + self.cv.measure(self.fonts, Face::Black, s, 0.0, right);
            if w + 24.0 <= width {
                return Some(s);
            }
            s -= 2.0;
        }
        None
    }

    /// What to call home: the layout's place's name ("London"), else its home zone's city.
    pub(crate) fn home_name(&self) -> String {
        match &self.m.layout.home {
            Some(p) => p.name.clone(),
            None => world::city(&geo::label_for_zone(&self.m.layout.zones.home)),
        }
    }

    /// The weather to draw for `place`: `Err(Some(name))` when what the screen holds is another
    /// place's, `Err(None)` when it holds none. Never the wrong city's weather.
    pub(crate) fn weather_at(
        &self,
        place: Option<&vesper_types::Place>,
    ) -> Result<&'a vesper_types::WidgetData<vesper_types::WeatherPayload>, Option<String>> {
        let w = self.m.widgets.weather.as_ref().ok_or(None)?;
        match place {
            Some(p)
                if (w.payload.latitude - p.lat).abs() > PLACE_SLACK
                    || (w.payload.longitude - p.lon).abs() > PLACE_SLACK =>
            {
                Err(Some(p.name.clone()))
            }
            _ => Ok(w),
        }
    }

    /// The prayer times for `place`, the same way: matched by the place's zone (the payload
    /// carries no coordinates). Yesterday's stand in until the hub reads again (they are a minute
    /// or two out); older ones are no prayer times at all.
    pub(crate) fn prayer_at(
        &self,
        place: Option<&vesper_types::Place>,
    ) -> Result<&'a vesper_types::WidgetData<vesper_types::PrayerPayload>, Option<String>> {
        let w = self.m.widgets.prayer.as_ref().ok_or(None)?;
        let there = timez::local(self.m.now, timez::zone(&w.payload.timezone));
        match place {
            Some(p) if w.payload.timezone != p.zone => Err(Some(p.name.clone())),
            // A screen's clock a little behind the hub's holds tomorrow's for a moment.
            _ if matches!(prayer_age(&w.payload, &there), Some(-1..=1)) => Ok(w),
            _ => Err(None),
        }
    }

    /// `stack` for rows whose sizes are fitted to `width` first (from their `max` down, never
    /// under their `min`).
    pub(crate) fn stack_in(
        &mut self,
        width: f32,
        h: f32,
        pad: f32,
        gap: f32,
        rows: &mut [Row],
    ) -> Vec<Option<(f32, f32)>> {
        for r in rows.iter_mut() {
            r.max = self.fit_size(r.face, r.max, r.min, 0.0, width, &r.text);
        }
        stack(rows, h, pad, gap)
    }

    /// The size from `size` down to `min`, in steps of 2, at which `s` is no wider than `width`
    /// (at `min` when even that is too wide: the caller's region is too small for it).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fit_size(
        &mut self,
        face: Face,
        size: f32,
        min: f32,
        track: f32,
        width: f32,
        s: &str,
    ) -> f32 {
        let mut z = size;
        while z > min && self.cv.measure(self.fonts, face, z, track, s) > width {
            z = (z - 2.0).max(min);
        }
        z
    }

    /// Black or white text, whichever reads on `bg`.
    pub(crate) fn on(&self, bg: Rgb) -> Rgb {
        if bg.contrast(self.pal.ink) >= bg.contrast(self.pal.white) {
            self.pal.ink
        } else {
            self.pal.white
        }
    }

    /// A flat block.
    pub(crate) fn block(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        self.cv.rect(x, y, w, h, c, 1.0);
    }

    /// Staggered entrance progress (0..1, eased) for the next animated element: bars fill and
    /// counters count up one after another after the slide lands.
    pub(crate) fn prog(&mut self) -> f32 {
        let i = self.prog_n as f32;
        self.prog_n += 1;
        ease_out(((self.enter - i * 0.05) / 0.65).clamp(0.0, 1.0))
    }
}

/// A page's widgets in their regions, in template order. A region that follows another
/// (`Region::after`) starts below what that one drew. A page that says what it shows when it
/// has nothing (WEATHER, and every custom page) does so in one block when none of its widgets
/// has data. Returns the widgets with the regions they drew in, for the per-second layer.
pub(crate) fn draw_widgets(cx: &mut Ctx, mut placed: Vec<Placed>) -> Vec<Placed> {
    let scope = Scope {
        layout: cx.m.layout,
        widgets: cx.m.widgets,
        page: cx.sch.page,
    };
    let empty = match cx.sch.page {
        // A widget that says what it lacks in its own words (the photo: "No photos to show").
        Page::Custom(_) => Some(
            placed
                .iter()
                .find_map(|p| p.widget.empty())
                .unwrap_or("Nothing to show yet"),
        ),
        Page::Weather if cx.spot.is_none() => Some(NO_PLACE),
        s => widgets::builtin(&s.id()).and_then(|b| b.empty),
    };
    if let Some(text) = empty {
        if !placed.is_empty() && !placed.iter().any(|p| p.widget.has_data(&p.opts, scope)) {
            let p = cx.pal;
            // The block reaches 18 units short of the content's end (720 on 16:10), as it did.
            let (w, h) = (cx.content_w(), cx.content_bottom() - 18.0 - CY);
            let (mx, dy) = (cx.mid_x(), (h - 632.0) / 2.0);
            cx.block(CX, CY, w, h, p.paper);
            cx.t(
                Face::Black,
                48.0,
                0.0,
                Anchor::Center,
                mx,
                420.0 + dy,
                p.mute,
                1.0,
                text,
            );
            return Vec::new();
        }
    }
    let mut used: Vec<(&str, f32)> = Vec::new();
    for p in &mut placed {
        if let Some((id, gap)) = p.region.after {
            if let Some((_, bottom)) = used.iter().find(|(u, _)| *u == id) {
                p.region = p.region.from_y(bottom + gap);
            }
        }
        let r = p.region;
        cx.cv.region = Some((r.x, r.y, r.w, r.h));
        let h = p.widget.draw(cx, &r, &p.opts);
        cx.cv.region = None;
        used.push((r.id, r.y + h));
    }
    placed
}

/// One line of a block laid out top to bottom by `stack`: what it says and how big it may be.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub text: String,
    pub face: Face,
    /// The size it wants (already fitted to its width) and the least it may shrink to.
    pub max: f32,
    pub min: f32,
    /// Dropped (the last such row first) when even the least sizes do not fit the height.
    pub optional: bool,
}

impl Row {
    pub fn new(text: impl Into<String>, face: Face, max: f32, min: f32) -> Row {
        Row {
            text: text.into(),
            face,
            max,
            min: min.min(max),
            optional: false,
        }
    }

    pub fn optional(mut self) -> Row {
        self.optional = true;
        self
    }
}

/// Lay `rows` out down a box `h` units tall: `pad` above the first and below the last, `gap`
/// between. Each row is as big as it may be; when they are too tall together, the ones that can
/// shrink shrink together (never under their least), and when even that does not fit, the last
/// optional row goes and the rest try again from their full sizes. What is left is placed from
/// the top. Returns each row's baseline (from the box's top) and size, `None` for a dropped row.
/// The widgets' compact layouts use this when a text scale makes their region shorter than the
/// one they were drawn for.
pub(crate) fn stack(rows: &[Row], h: f32, pad: f32, gap: f32) -> Vec<Option<(f32, f32)>> {
    // A line takes 0.74 of its size above the baseline and 0.24 below.
    let height = |sizes: &[(usize, f32)]| -> f32 {
        let n = sizes.len();
        2.0 * pad
            + sizes
                .iter()
                .enumerate()
                .map(|(i, (_, s))| 0.74 * s + if i + 1 < n { 0.24 * s + gap } else { 0.0 })
                .sum::<f32>()
    };
    let mut keep: Vec<usize> = (0..rows.len()).collect();
    loop {
        let at = |f: f32| -> Vec<(usize, f32)> {
            keep.iter()
                .map(|&i| {
                    let r = &rows[i];
                    (i, (r.max * f).max(r.min).min(r.max))
                })
                .collect()
        };
        let fits_at = |f: f32| height(&at(f)) <= h + 0.01;
        let chosen = if fits_at(1.0) {
            Some(at(1.0))
        } else if fits_at(0.0) {
            // The largest common shrink that fits, to a hundredth.
            let (mut lo, mut hi) = (0.0f32, 1.0f32);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if fits_at(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            Some(
                at(lo)
                    .into_iter()
                    .map(|(i, s)| (i, (s * 2.0).floor() / 2.0))
                    .collect(),
            )
        } else {
            None
        };
        if let Some(sizes) = chosen {
            let mut out = vec![None; rows.len()];
            let mut y = pad;
            for (i, s) in sizes {
                y += 0.74 * s;
                out[i] = Some((y, s));
                y += 0.24 * s + gap;
            }
            return out;
        }
        match keep.iter().rposition(|&i| rows[i].optional) {
            Some(j) => {
                keep.remove(j);
            }
            // Nothing left to drop: the rows that still do not fit go from the bottom.
            None if keep.len() > 1 => {
                keep.pop();
            }
            None => {
                let mut out = vec![None; rows.len()];
                if let Some(&i) = keep.first() {
                    let s = rows[i].min;
                    out[i] = Some((pad + 0.74 * s, s));
                }
                return out;
            }
        }
    }
}

/// `text` in lines no wider than `width` at this size, broken between words; a word wider than
/// a line is broken between letters. Never cut short: every character is in the lines.
pub(crate) fn wrap(cx: &mut Ctx, face: Face, size: f32, width: f32, text: &str) -> Vec<String> {
    // What is drawn is what is wrapped: no line of its own for an emoji nobody will see.
    let text = &*cx.fonts.shown(text);
    let fits = |cx: &mut Ctx, s: &str| cx.cv.measure(cx.fonts, face, size, 0.0, s) <= width;
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let tried = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if fits(cx, &tried) {
            line = tried;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        if fits(cx, word) {
            line = word.to_string();
            continue;
        }
        for ch in word.chars() {
            let mut next = line.clone();
            next.push(ch);
            if !line.is_empty() && !fits(cx, &next) {
                lines.push(std::mem::take(&mut line));
                next = ch.to_string();
            }
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Strip diacritics the embedded Latin subset has no glyph for.
/// When a timed calendar item starts and ends, as instants, for every widget that shows one
/// (decision W21). `endTime` is on `lastDate` (else `startDate`), and "00:00" there is the
/// midnight that closes that day: the hub sends the last day an event runs into, so one ending at
/// midnight ends as the next day begins. Both `None` for an all-day item.
pub fn calendar_times(tz: Tz, e: &vesper_types::CalendarItem) -> (Option<f64>, Option<f64>) {
    use chrono::{NaiveDate, NaiveTime, TimeZone};
    if e.all_day {
        return (None, None);
    }
    let date = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    let time = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").ok();
    let at = |d: NaiveDate, t: NaiveTime| {
        tz.from_local_datetime(&d.and_time(t))
            .earliest()
            .map(|x| x.timestamp() as f64)
    };
    let first = date(&e.start_date);
    let last = e.last_date.as_deref().and_then(date).or(first);
    let start = first
        .zip(e.start_time.as_deref().and_then(time))
        .and_then(|(d, t)| at(d, t));
    let end = last
        .zip(e.end_time.as_deref().and_then(time))
        .and_then(|(d, t)| {
            at(
                if t == NaiveTime::MIN {
                    d.succ_opt()?
                } else {
                    d
                },
                t,
            )
        });
    (start, end)
}

pub(crate) fn ascii_fold(s: &str) -> String {
    s.chars()
        .filter_map(|c| {
            Some(match c {
                'ā' | 'á' | 'à' | 'â' | 'ă' => 'a',
                'Ā' | 'Á' => 'A',
                'ī' | 'í' | 'ì' => 'i',
                'ū' | 'ú' | 'ù' => 'u',
                'ē' | 'é' => 'e',
                'ō' | 'ó' => 'o',
                'ḥ' => 'h',
                'ṣ' => 's',
                'ṭ' => 't',
                'ḍ' => 'd',
                'ẓ' => 'z',
                'ʿ' | 'ʾ' | '‘' | '’' => return None,
                c => c,
            })
        })
        .collect()
}

/// Which card is up (0 for none), so a new code or name redraws the frame.
fn card_key(m: &Model) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(c) = m.card else {
        return 0;
    };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    c.hash(&mut h);
    h.finish() | 1
}

/// The palette at this minute, the home zone and the home place's coordinates. With no place the
/// colours follow the zone's clock, as on the equator in the middle of the zone: light from six to
/// six. Nothing printed comes from that.
fn frame_env(m: &Model) -> (Palette, Tz, Option<(f64, f64)>) {
    let tz = timez::zone(m.layout.home_zone());
    let spot = match &m.layout.home {
        Some(p) => Some((p.lat, p.lon)),
        None => geo::place_for_zone(m.layout.home_zone()).map(|p| (p.lat, p.lon)),
    };
    let (lat, lon) = spot.unwrap_or_else(|| {
        let l = timez::local(m.now, tz);
        (0.0, l.offset_min as f64 / 4.0)
    });
    let minute_now = (m.now / 60.0).floor() * 60.0;
    let pal = Palette::at(
        m.theme()
            .elevation(crate::astro::solar_elevation(minute_now, lat, lon)),
    );
    (pal, tz, spot)
}

/// The box the per-second layer touches in the top bar (design units): the clock, right-aligned
/// 20 units from the canvas's edge. Widgets add their own (`Widget::seconds_box`).
fn top_clock(dw: f32) -> (f32, f32, f32, f32) {
    (dw - 440.0, 6.0, 420.0, 60.0)
}

/// A page's widgets on this canvas.
fn placed_on(m: &Model, page: Page, cv: &Canvas) -> Vec<Placed> {
    widgets::placements_on(m.layout, page, cv.dw, cv.dh)
}

impl Renderer {
    pub fn new(w: u32, h: u32) -> Self {
        Self::with_scale(w, h, 1.0)
    }

    /// A renderer whose pages draw `scale` times bigger (`gfx::Stage`; 1.15 and 1.3 are the
    /// screen's "bigger for far away" sizes).
    pub fn with_scale(w: u32, h: u32, scale: f32) -> Self {
        Self {
            cv: Canvas::with_scale(w, h, scale),
            base: Canvas::with_scale(w, h, scale),
            from_pm: Canvas::with_scale(w, h, scale),
            to_pm: Canvas::with_scale(w, h, scale),
            fonts: Fonts::new(),
            key: None,
            placed: Vec::new(),
            slide_key: None,
            pal: None,
            anim_until: 0.0,
            slide_bg: Rgb(0, 0, 0),
            last_draw_ms: 0.0,
            seconds: true,
            scale,
        }
    }

    /// Whether the seconds are drawn (`set_seconds`).
    pub fn seconds(&self) -> bool {
        self.seconds
    }

    /// Forget what was drawn: the next `render` is a full frame.
    pub fn invalidate(&mut self) {
        self.key = None;
        self.slide_key = None;
        self.pal = None;
    }

    /// Draw the pages at another text scale from the next frame.
    pub fn set_scale(&mut self, scale: f32) {
        if self.scale != scale {
            self.scale = scale;
            self.key = None;
            self.slide_key = None;
            self.pal = None;
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Put every canvas at the scale this frame draws at: the pages' own, or 1.0 for a card
    /// (claim, identify and seeking cards are laid out at 100%; they are huge already).
    fn use_scale(&mut self, m: &Model) {
        let s = if m.card.is_some() { 1.0 } else { self.scale };
        for c in [
            &mut self.cv,
            &mut self.base,
            &mut self.from_pm,
            &mut self.to_pm,
        ] {
            c.set_scale(s);
        }
    }

    /// Whether to draw the seconds. Off, the top bar shows hours and minutes and NOW has no
    /// seconds beside its clock.
    pub fn set_seconds(&mut self, on: bool) {
        if self.seconds != on {
            self.seconds = on;
            self.key = None;
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.cv.pm.width(), self.cv.pm.height())
    }

    /// True while a slide or entrance animation is running; the caller should render at ~15 fps
    /// until it is false, then drop back to one frame per second.
    pub fn animating(&self, now: f64) -> bool {
        now < self.anim_until
    }

    /// The pixels of a photo page's field on this renderer: the size the screen asks the hub to
    /// prepare its photos at ([`crate::photo::field_px`]).
    pub fn photo_field(&self) -> (u32, u32) {
        crate::photo::field_px(self.cv.pm.width(), self.cv.pm.height(), self.scale)
    }

    /// Raw RGBA bytes of the last rendered frame.
    pub fn rgba(&self) -> &[u8] {
        self.cv.pm.data()
    }

    pub fn png(&self) -> Result<Vec<u8>, String> {
        self.cv.pm.encode_png().map_err(|e| e.to_string())
    }

    /// Smallest text drawn since the last `reset_min_text`, in design units (accessibility test).
    pub fn min_text_size(&self) -> f32 {
        self.cv.min_text
    }

    pub fn reset_min_text(&mut self) {
        self.cv.min_text = f32::MAX;
        self.base.min_text = f32::MAX;
        self.from_pm.min_text = f32::MAX;
        self.to_pm.min_text = f32::MAX;
    }

    /// Keep every string the next renders draw onto the frame (tests: what did the screen print).
    pub fn record_text(&mut self, on: bool) {
        self.cv.texts = on.then(Vec::new);
        self.cv.boxes = on.then(Vec::new);
    }

    /// The strings drawn by the last `render`, while `record_text` is on.
    pub fn drawn_text(&self) -> &[String] {
        self.cv.texts.as_deref().unwrap_or(&[])
    }

    /// The strings drawn by the last `render` with where they went, while `record_text` is on.
    pub fn drawn_boxes(&self) -> &[TextBox] {
        self.cv.boxes.as_deref().unwrap_or(&[])
    }

    /// Draw one widget alone in `region`, on a canvas cleared to `field`, at `m.now` (the page
    /// it thinks it is on is `m.pin`, else NOW). No bars, no rotation: for previews of a
    /// single widget, and for tests that it stays inside its region.
    pub fn render_widget(
        &mut self,
        m: &Model,
        region: &Region,
        widget: &dyn Widget,
        opts: &widgets::Opts,
        field: Rgb,
    ) {
        self.use_scale(m);
        if let Some(t) = self.cv.texts.as_mut() {
            t.clear();
        }
        if let Some(b) = self.cv.boxes.as_mut() {
            b.clear();
        }
        let (pal, tz, spot) = frame_env(m);
        let minute_now = (m.now / 60.0).floor() * 60.0;
        let page = m.pin.unwrap_or(Page::Now);
        let dwell = dwell_of(m.layout, page);
        let sch = Schedule {
            page,
            prev: page,
            phase: dwell,
            dwell,
            slide: None,
            enter: 1.0,
            index: 0,
        };
        let mq = Model {
            now: minute_now,
            ..*m
        };
        self.cv.clear(field);
        let mut cx = Ctx {
            cv: &mut self.cv,
            fonts: &mut self.fonts,
            pal,
            m: &mq,
            tz,
            home: timez::local(minute_now, tz),
            spot,
            enter: 1.0,
            sch,
            prog_n: 0,
            field,
        };
        widget.draw(&mut cx, region, opts);
        self.key = None;
        self.pal = None;
    }

    /// Draw the frame for `m` and say what changed.
    pub fn render(&mut self, m: &Model) -> Damage {
        self.use_scale(m);
        if let Some(t) = self.cv.texts.as_mut() {
            t.clear();
        }
        if let Some(b) = self.cv.boxes.as_mut() {
            b.clear();
        }
        let sch = schedule(m);
        let (pal, tz, spot) = frame_env(m);
        let minute_now = (m.now / 60.0).floor() * 60.0;
        let animate_entrance = self.last_draw_ms < SLOW_DRAW_MS;
        // A message covers the pages: nothing under it slides or settles, and the page
        // pictures kept for the next slide are drawn again once it ends.
        let shown = m.card.is_none() && message::showing(m.widgets, m.now).is_some();
        let sch = if shown {
            self.slide_key = None;
            Schedule {
                slide: None,
                enter: 1.0,
                ..sch
            }
        } else if animate_entrance {
            sch
        } else {
            Schedule { enter: 1.0, ..sch }
        };
        let (slide_active, settling) = (sch.slide.is_some(), sch.enter < 1.0);
        self.anim_until = if m.pin.is_some() {
            0.0
        } else if slide_active || settling {
            m.now + 0.2
        } else {
            0.0
        };

        if let Some(p) = sch.slide {
            // Both pictures at rest-ish: the one leaving complete, the one arriving at enter = 0.
            let sk = (sch.index, (m.now / 60.0).floor() as i64, m.rev);
            if self.slide_key != Some(sk) {
                // Not prepared in advance (first slide after start, or the minute rolled over).
                let t0 = Stopwatch::start();
                // The page leaving was the slot before: its photo is that visit's.
                let from = Schedule {
                    page: sch.prev,
                    enter: 1.0,
                    index: sch.index - 1,
                    ..sch
                };
                let to = Schedule {
                    enter: if animate_entrance { 0.0 } else { 1.0 },
                    ..sch
                };
                Self::draw_page(
                    &mut self.from_pm,
                    &mut self.fonts,
                    m,
                    from,
                    pal,
                    tz,
                    spot,
                    minute_now,
                    false,
                );
                Self::draw_page(
                    &mut self.to_pm,
                    &mut self.fonts,
                    m,
                    to,
                    pal,
                    tz,
                    spot,
                    minute_now,
                    false,
                );
                self.last_draw_ms = t0.ms() / 2.0;
                self.slide_key = Some(sk);
            }
            self.slide_bg = page_bg(sch.page, m, &pal);
            self.compose_slide(ease_in_out(p), pal);
            self.draw_seconds(m, pal, tz, spot, sch);
            self.key = None;
            return Damage {
                full: true,
                rects: Vec::new(),
            };
        }
        if settling {
            let s = Schedule {
                enter: sch.enter,
                ..sch
            };
            let t0 = Stopwatch::start();
            self.placed = Self::draw_page(
                &mut self.cv,
                &mut self.fonts,
                m,
                s,
                pal,
                tz,
                spot,
                minute_now,
                true,
            );
            self.last_draw_ms = t0.ms();
            self.draw_seconds(m, pal, tz, spot, sch);
            self.key = None;
            return Damage {
                full: true,
                rects: Vec::new(),
            };
        }

        let key = (
            sch.page,
            (m.now / 60.0).floor() as i64,
            m.rev,
            matches!(m.link, Link::Offline { .. }) as u8,
            m.theme(),
            card_key(m),
            if m.card.is_none() {
                message::key(m.widgets, m.now)
            } else {
                0
            },
        );
        if self.key != Some(key) || self.pal.is_none() {
            let t0 = Stopwatch::start();
            self.placed = Self::draw_page(
                &mut self.cv,
                &mut self.fonts,
                m,
                sch,
                pal,
                tz,
                spot,
                minute_now,
                true,
            );
            self.last_draw_ms = t0.ms();
            self.base.pm = self.cv.pm.clone();
            self.pal = Some(pal);
            self.key = Some(key);
            self.draw_seconds(m, pal, tz, spot, sch);
            if !shown {
                self.prepare_next(m, pal, tz, spot, minute_now, sch, animate_entrance);
            }
            return Damage {
                full: true,
                rects: Vec::new(),
            };
        }
        let pal = self.pal.expect("palette set by the full draw");
        let mut boxes = vec![top_clock(self.cv.dw)];
        if !offline_empty(m) && m.card.is_none() && !shown {
            let home = timez::local(m.now, tz);
            let mut cx = Ctx {
                cv: &mut self.cv,
                fonts: &mut self.fonts,
                pal,
                m,
                tz,
                home,
                spot,
                enter: 1.0,
                sch,
                prog_n: 0,
                field: page_bg(sch.page, m, &pal),
            };
            for p in &self.placed {
                boxes.extend(p.widget.seconds_box(&mut cx, &p.region, &p.opts));
            }
        }
        let rects: Vec<_> = boxes.iter().map(|b| self.px_rect(*b)).collect();
        for r in &rects {
            self.restore(*r);
        }
        self.draw_seconds(m, pal, tz, spot, sch);
        if !shown {
            self.prepare_next(m, pal, tz, spot, minute_now, sch, animate_entrance);
        }
        Damage { full: false, rects }
    }

    /// While a page sits at rest, draw the next one (and keep a copy of this one) so the slide
    /// between them is only a composition. Done once per page, mid-dwell, where a slow frame is
    /// invisible. Skipped when pinned.
    #[allow(clippy::too_many_arguments)]
    fn prepare_next(
        &mut self,
        m: &Model,
        pal: Palette,
        tz: Tz,
        spot: Option<(f64, f64)>,
        minute_now: f64,
        sch: Schedule,
        animate: bool,
    ) {
        if m.pin.is_some() || sch.phase < 4.0 || sch.phase > sch.dwell - 2.0 {
            return;
        }
        let sk = (sch.index + 1, (m.now / 60.0).floor() as i64, m.rev);
        if self.slide_key == Some(sk) {
            return;
        }
        let list = turns(m);
        let slot = sch.index;
        let n = list.len() as i64;
        let next = list[((slot + 1).rem_euclid(n)) as usize];
        let t0 = Stopwatch::start();
        let to = Schedule {
            page: next,
            prev: sch.page,
            phase: 0.0,
            dwell: dwell_of(m.layout, next),
            slide: Some(0.0),
            enter: if animate { 0.0 } else { 1.0 },
            index: slot + 1,
        };
        Self::draw_page(
            &mut self.to_pm,
            &mut self.fonts,
            m,
            to,
            pal,
            tz,
            spot,
            minute_now,
            false,
        );
        self.from_pm.pm = self.base.pm.clone();
        self.last_draw_ms = self.last_draw_ms.max(t0.ms());
        self.slide_key = Some(sk);
    }

    /// One page plus the frame around it, into `cv`. The base layer is a function of the
    /// minute, so a partial per-second update equals a full redraw (tested).
    #[allow(clippy::too_many_arguments)]
    fn draw_page(
        cv: &mut Canvas,
        fonts: &mut Fonts,
        m: &Model,
        sch: Schedule,
        pal: Palette,
        tz: Tz,
        spot: Option<(f64, f64)>,
        minute_now: f64,
        _settled: bool,
    ) -> Vec<Placed> {
        let mq = Model {
            now: minute_now,
            ..*m
        };
        let home = timez::local(minute_now, tz);
        // The message up at this instant (not at the minute's start: one ends to the second).
        let shown = match m.card {
            Some(_) => None,
            None => message::showing(m.widgets, m.now),
        };
        let field = match shown {
            Some(_) => pal.message().0,
            None => page_bg(sch.page, m, &pal),
        };
        cv.clear(field);
        let mut cx = Ctx {
            cv,
            fonts,
            pal,
            m: &mq,
            tz,
            home,
            spot,
            enter: sch.enter,
            sch,
            prog_n: 0,
            field,
        };
        if let Some(card) = m.card {
            claim::draw(&mut cx, card);
            return Vec::new();
        }
        if let Some(shown) = shown {
            chrome::top(&mut cx);
            message::draw(&mut cx, &shown);
            return Vec::new();
        }
        let offline_empty = offline_empty(m);
        chrome::top(&mut cx);
        let placed = if offline_empty {
            chrome::offline(&mut cx);
            Vec::new()
        } else {
            let placed = placed_on(m, sch.page, cx.cv);
            draw_widgets(&mut cx, placed)
        };
        chrome::bottom(&mut cx);
        placed
    }

    fn draw_seconds(
        &mut self,
        m: &Model,
        pal: Palette,
        tz: Tz,
        spot: Option<(f64, f64)>,
        sch: Schedule,
    ) {
        let home = timez::local(m.now, tz);
        let mut cx = Ctx {
            cv: &mut self.cv,
            fonts: &mut self.fonts,
            pal,
            m,
            tz,
            home,
            spot,
            enter: 1.0,
            sch,
            prog_n: 0,
            field: page_bg(sch.page, m, &pal),
        };
        // The calibration card has no top bar, so no clock; a screen still looking for its hub knows
        // neither the zone nor, on a machine with no clock of its own, the time.
        if matches!(m.card, Some(Card::Calibrate { .. } | Card::Seeking { .. })) {
            return;
        }
        if !self.seconds {
            chrome::minutes(&mut cx);
            return;
        }
        chrome::seconds(&mut cx);
        // A widget's seconds belong to the page: not before it has arrived, nor under a message.
        if sch.slide.is_none()
            && !offline_empty(m)
            && m.card.is_none()
            && message::showing(m.widgets, m.now).is_none()
        {
            for p in &self.placed {
                let r = p.region;
                cx.cv.region = Some((r.x, r.y, r.w, r.h));
                p.widget.draw_seconds(&mut cx, &p.region, &p.opts);
                cx.cv.region = None;
            }
        }
    }

    /// The slide: the arriving page pushes in from the right over the leaving one, which drifts
    /// left more slowly (parallax). An accent edge leads it. The top bar and tabs stay put.
    fn compose_slide(&mut self, e: f64, pal: Palette) {
        let (w, h) = (self.cv.width(), self.cv.height());
        let u = self.cv.u;
        let y0 = (72.0 * u) as usize;
        let y1 = ((chrome::bar_y(self.cv.dh) * u) as usize).min(h);
        // Start from the arriving frame (gives the top bar and tabs), then redraw the band.
        self.cv.pm.data_mut().copy_from_slice(self.to_pm.pm.data());
        let ox = ((1.0 - e) * w as f64) as usize; // arriving page's left edge
        let drift = (e * 0.35 * w as f64) as usize; // leaving page slides left this far
        let gr = self.slide_bg;
        let g = [gr.0, gr.1, gr.2, 255];
        let stride = w * 4;
        let from = self.from_pm.pm.data();
        let to = self.to_pm.pm.data();
        let dst = self.cv.pm.data_mut();
        for y in y0..y1 {
            let row = &mut dst[y * stride..(y + 1) * stride];
            for px in row.chunks_exact_mut(4) {
                px.copy_from_slice(&g);
            }
            // Leaving page: columns [drift, w) land at [0, w - drift).
            let n = w - drift;
            row[..n * 4]
                .copy_from_slice(&from[y * stride + drift * 4..y * stride + (drift + n) * 4]);
            // Arriving page: its columns [0, w - ox) land at [ox, w).
            if ox < w {
                let n = w - ox;
                row[ox * 4..].copy_from_slice(&to[y * stride..y * stride + n * 4]);
            }
        }
        // The leading edge: a heavy accent bar.
        let edge = (16.0 * u) as usize;
        if ox < w && e < 0.995 {
            let a = [pal.ink.0, pal.ink.1, pal.ink.2, 255];
            for y in y0..y1 {
                let x0 = ox.saturating_sub(edge);
                for x in x0..ox.min(w) {
                    dst[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&a);
                }
            }
        }
    }

    fn px_rect(&self, b: (f32, f32, f32, f32)) -> (u32, u32, u32, u32) {
        let u = self.cv.u;
        let (w, h) = self.size();
        let x0 = (b.0 * u).floor().max(0.0) as u32;
        let y0 = (b.1 * u).floor().max(0.0) as u32;
        let x1 = (((b.0 + b.2) * u).ceil() as u32).min(w);
        let y1 = (((b.1 + b.3) * u).ceil() as u32).min(h);
        (x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
    }

    fn restore(&mut self, (x, y, w, h): (u32, u32, u32, u32)) {
        let stride = self.cv.width() * 4;
        let src = self.base.pm.data();
        let dst = self.cv.pm.data_mut();
        for row in y..y + h {
            let a = row as usize * stride + x as usize * 4;
            let b = a + w as usize * 4;
            dst[a..b].copy_from_slice(&src[a..b]);
        }
    }
}

/// The flat colour field of each page: a poster per page, unless the layout gives the page
/// another. The Homelab page is the status: green when everything is fine, amber when something
/// needs a look, red when something is down (a layout cannot recolour it).
pub(crate) fn page_bg(page: Page, m: &Model, p: &Palette) -> Rgb {
    if page == Page::Homelab {
        return match homelab::status(m).level {
            homelab::Level::Ok => p.green,
            homelab::Level::Warn => p.amber,
            homelab::Level::Bad => p.red,
            homelab::Level::Unknown => p.paper,
        };
    }
    match m.layout.slot(&page.id()).and_then(|s| s.colour) {
        Some(c) => p.poster(c),
        None => own_field(page, p),
    }
}

/// A page's own field colour (the Homelab's is its status; paper stands in here).
fn own_field(page: Page, p: &Palette) -> Rgb {
    match page {
        Page::Now | Page::Homelab | Page::Custom(_) => p.paper,
        Page::World => p.blue,
        Page::Sky => p.yellow,
        Page::Weather => p.sky,
        Page::Markets => p.land,
        Page::Money => p.accent,
        Page::Ahead => p.pink,
    }
}

/// Whether `poster` can be the field of a built-in `page` as the default layout fills it:
/// everything its widgets draw straight onto the field clears its floor on that colour at every
/// solar elevation (so at every hour and every theme). The Homelab page takes none: its field
/// is its status. `vesper_types::Poster::fits` carries the same answers as a table, and a test
/// keeps the two equal. For a layout's own widget choices, `widgets::page_fits`.
pub fn poster_fits(page: Page, poster: Poster) -> bool {
    widgets::page_fits(&Layout::default(), page, poster)
}

#[cfg(test)]
mod tests {
    use super::{stack, Row};
    use crate::font::Face;

    fn rows() -> Vec<Row> {
        vec![
            Row::new("NEXT PRAYER", Face::Black, 22.0, 22.0),
            Row::new("Dhuhr 12:40", Face::Black, 62.0, 36.0),
            Row::new("in 0 h 10 m", Face::Black, 38.0, 26.0).optional(),
        ]
    }

    #[test]
    fn a_stack_that_fits_keeps_every_size() {
        let out = stack(&rows(), 300.0, 20.0, 10.0);
        assert_eq!(
            out.iter().map(|o| o.unwrap().1).collect::<Vec<_>>(),
            [22.0, 62.0, 38.0]
        );
        let (b0, b1) = (out[0].unwrap().0, out[1].unwrap().0);
        assert!((b0 - (20.0 + 0.74 * 22.0)).abs() < 0.01);
        assert!(b1 - 0.74 * 62.0 > b0 + 0.24 * 22.0, "no overlap");
    }

    #[test]
    fn a_short_box_shrinks_the_big_rows_first_then_drops_the_optional_one() {
        let out = stack(&rows(), 140.0, 20.0, 10.0);
        assert!(
            out.iter().all(Option::is_some),
            "shrunk, all three kept: {out:?}"
        );
        assert_eq!(out[0].unwrap().1, 22.0, "a 22 stays 22");
        assert!(out[1].unwrap().1 < 62.0 && out[1].unwrap().1 >= 36.0);
        let last = out[2].unwrap();
        assert!(last.0 + 20.0 <= 140.01, "inside: {last:?}");
        // Shorter still: the countdown goes, and the reading grows back.
        let out = stack(&rows(), 100.0, 16.0, 8.0);
        assert!(out[2].is_none());
        assert!(out[1].unwrap().0 + 16.0 <= 100.01);
        // Too short for anything but the first row.
        let out = stack(&rows(), 50.0, 10.0, 8.0);
        assert!(out[0].is_some() && out[1].is_none() && out[2].is_none());
    }
}
