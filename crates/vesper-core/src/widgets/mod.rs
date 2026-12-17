//! The widget registry (spec 2026-11-12, contract C2): templates of regions, the widgets that
//! draw into them, and what each built-in screen holds by default.
//!
//! A screen is a template; each of its regions holds one widget; each widget declares its
//! options as typed fields (`vesper_types::OptionSpec`) and the data it needs. The eight screens
//! the wall always had are templates filled with their old drawing, so the default layout draws
//! the same pixels as before (the golden frames prove it).
//!
//! Pure and serialisable: the hub's catalog serves `templates()`, `widgets()` and
//! `screen_defaults()` as they are, and `validate` is the one check a layout must pass.

mod templates;

use crate::palette::{Palette, Rgb};
use crate::scene::{Ctx, Screen};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use vesper_types::{
    Choice, ClockFormat, DataKey, DateFormat, Layout, LayoutError, OptionSpec, Place, Poster,
    Rhythm, Size, Spot, WidgetSet,
};

pub use templates::{builtin, templates, BuiltinScreen, BUILTIN};

/// A rectangle of a template, in design units (the 1280x800 grid), and its size class.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Region {
    pub id: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub size: Size,
    /// Flow: this region starts `gap` below what the region named here actually drew, and
    /// keeps its bottom edge (HOMELAB's services follow the "needs a look" band, whose height
    /// depends on what needs a look). The rect above is where it sits at most.
    #[serde(skip)]
    pub after: Option<(&'static str, f32)>,
}

impl Region {
    pub const fn new(id: &'static str, x: f32, y: f32, w: f32, h: f32, size: Size) -> Self {
        Self {
            id,
            x,
            y,
            w,
            h,
            size,
            after: None,
        }
    }

    pub const fn after(mut self, region: &'static str, gap: f32) -> Self {
        self.after = Some((region, gap));
        self
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// The same region moved to start at `y`, its bottom kept.
    pub fn from_y(&self, y: f32) -> Region {
        Region {
            y,
            h: (self.bottom() - y).max(0.0),
            ..*self
        }
    }

    /// This region on a design canvas of `dw` by `dh` units (`gfx::Stage`). Templates are
    /// drawn for 1280 by 800, with the content from x 20 to 1260 and y 88 to 738; on any other
    /// canvas the content area keeps its margins (20 at the sides, the top bar's 88 above, the
    /// tab bar's 62 below) and every region widens and grows in proportion to it, gaps too. On
    /// the 1280 by 800 canvas it is the region itself, exactly.
    pub fn on(&self, dw: f32, dh: f32) -> Region {
        if self.size == Size::Full {
            // Edge to edge: under the top bar, over the tab bar, whatever the canvas.
            return Region {
                x: 0.0,
                y: FULL_TOP,
                w: dw,
                h: (dh - FULL_TOP - FULL_BELOW).max(0.0),
                after: None,
                ..*self
            };
        }
        let kx = (dw - 2.0 * CONTENT_X) / CONTENT_W;
        let ky = (dh - CONTENT_Y - CONTENT_BELOW) / CONTENT_H;
        Region {
            x: CONTENT_X + (self.x - CONTENT_X) * kx,
            y: CONTENT_Y + (self.y - CONTENT_Y) * ky,
            w: self.w * kx,
            h: self.h * ky,
            after: self.after.map(|(id, gap)| (id, gap * ky)),
            ..*self
        }
    }
}

/// The content area of the 1280 by 800 canvas the templates are drawn on: from x 20, 1240
/// wide; from y 88 (under the top bar), 650 tall, ending 62 above the bottom (the tab bar is the
/// last 56 units).
pub const CONTENT_X: f32 = 20.0;
pub const CONTENT_Y: f32 = 88.0;
pub const CONTENT_W: f32 = 1240.0;
pub const CONTENT_H: f32 = 650.0;
pub const CONTENT_BELOW: f32 = 62.0;
/// A full region (`Size::Full`) starts under the top bar (72 units) and ends on the tab bar (the
/// last 56 units).
pub const FULL_TOP: f32 = 72.0;
pub const FULL_BELOW: f32 = 56.0;

/// A fixed arrangement of regions, designed once and golden-tested.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Template {
    pub id: &'static str,
    /// One or two words.
    pub name: &'static str,
    pub regions: &'static [Region],
    /// The widget each region holds on a new custom screen, by region id.
    #[serde(skip)]
    pub defaults: &'static [(&'static str, &'static str)],
}

impl Template {
    pub fn region(&self, id: &str) -> Option<&'static Region> {
        self.regions.iter().find(|r| r.id == id)
    }

    /// The widget kinds that can go in a region: those declaring its size class whose least
    /// size it can give.
    pub fn accepts(&self, region: &str) -> Vec<&'static str> {
        let Some(r) = self.region(region) else {
            return Vec::new();
        };
        widgets()
            .iter()
            .filter(|w| fits_region(**w, r))
            .map(|w| w.kind())
            .collect()
    }
}

/// Whether a widget can draw in this region: it declares the region's size class and the region
/// is at least the widget's least size for that class.
pub fn fits_region(w: &dyn Widget, r: &Region) -> bool {
    let (mw, mh) = w.min_size(r.size);
    w.sizes().contains(&r.size) && r.w >= mw && r.h >= mh
}

/// Something a widget draws straight onto the screen's field rather than onto a block of its
/// own: that is what a poster colour has to carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnField {
    /// Text: 4.5:1 by day and by night, 2:1 in the short dusk crossfade (the palette's floors).
    Text,
    /// A mark (map land, the sun's path, a prayer tick): 2.2:1, 1:1 in the dusk, or at least as
    /// much as the widget's own field gives it at that hour.
    Mark,
    /// Text in ink or white, whichever reads on the field (`Ctx::on`); its colour is ignored.
    PickedText,
}

/// Which widget data a screen reads, to say whether a widget has anything to show and what it
/// needs fetched.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub layout: &'a Layout,
    pub widgets: &'a WidgetSet,
    /// The screen the widget is on (MONEY's board reads `layout.money`, every other board
    /// `layout.markets`).
    pub screen: Screen,
}

/// A widget: a kind that renders into some size classes, with typed options and data needs.
pub trait Widget: Sync {
    /// `"weather-tiles"`.
    fn kind(&self) -> &'static str;
    /// One or two words: `"Tiles"`.
    fn name(&self) -> &'static str;
    /// An icon id the panel maps to an SVG.
    fn icon(&self) -> &'static str;
    fn sizes(&self) -> &'static [Size];
    /// The options the panel shows, in order.
    fn options(&self) -> Vec<OptionSpec>;
    /// The fetches it needs, with these options, in this layout, on this screen.
    fn needs(&self, opts: &Opts, layout: &Layout, screen: Screen) -> Vec<DataKey>;
    /// Whether it has anything to show. A screen with nothing to show leaves the rotation.
    fn has_data(&self, opts: &Opts, scope: Scope) -> bool;
    /// Whether it draws from the layout's holidays (the hub then assembles them for the wall).
    fn shows_holidays(&self, _opts: &Opts, _layout: &Layout, _screen: Screen) -> bool {
        false
    }
    /// Draws inside `region` only; returns the height it used (flow regions follow it).
    fn draw(&self, cx: &mut Ctx, region: &Region, opts: &Opts) -> f32;
    /// The least region it can draw in, per size class.
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (0.0, 0.0)
    }
    /// What it draws straight onto the screen's field (the rest sits on its own blocks).
    fn on_field(&self, _p: &Palette) -> Vec<(Rgb, OnField)> {
        Vec::new()
    }
    /// The field colour it was designed on, for marks: a mark needs no more contrast on a
    /// poster than it has on its own field.
    fn own_field(&self, p: &Palette) -> Rgb {
        p.paper
    }
    /// Whether `poster` can be the field around it at every hour.
    fn fits(&self, _size: Size, poster: Poster) -> bool {
        field_fits(self, poster)
    }
    /// The box its per-second layer redraws (design units), if it has one.
    fn seconds_box(&self, _cx: &mut Ctx, _region: &Region, _opts: &Opts) -> Option<Rect> {
        None
    }
    /// The per-second layer (NOW's seconds).
    fn draw_seconds(&self, _cx: &mut Ctx, _region: &Region, _opts: &Opts) {}
    /// What a custom screen of it says when it has nothing to show, in its own words; `None`
    /// says "Nothing to show yet".
    fn empty(&self) -> Option<&'static str> {
        None
    }
}

/// x, y, w, h in design units.
pub type Rect = (f32, f32, f32, f32);

/// Everything `w` draws straight onto a field clears its floor on `poster` at every solar
/// elevation (so at every hour and in every theme).
pub fn field_fits<W: Widget + ?Sized>(w: &W, poster: Poster) -> bool {
    (-90..=90).all(|el| {
        let p = Palette::at(el as f64);
        let d = Palette::day_factor(el as f64);
        let dusk = (0.02..=0.98).contains(&d);
        let (field, own) = (p.poster(poster), w.own_field(&p));
        w.on_field(&p).into_iter().all(|(fg, kind)| {
            let fg = if kind == OnField::PickedText {
                on(field, &p)
            } else {
                fg
            };
            let floor = match (kind, dusk) {
                (OnField::Text | OnField::PickedText, false) => 4.5,
                (OnField::Text | OnField::PickedText, true) => 2.0,
                (OnField::Mark, false) => 2.2f64.min(own.contrast(fg)),
                (OnField::Mark, true) => 1.0f64.min(own.contrast(fg)),
            };
            field.contrast(fg) >= floor
        })
    })
}

/// Ink or white, whichever reads on `bg` (the same pick `Ctx::on` makes).
pub fn on(bg: Rgb, p: &Palette) -> Rgb {
    if bg.contrast(p.ink) >= bg.contrast(p.white) {
        p.ink
    } else {
        p.white
    }
}

/// Every widget, by kind.
pub fn widgets() -> &'static [&'static dyn Widget] {
    crate::scene::WIDGETS
}

pub fn widget(kind: &str) -> Option<&'static dyn Widget> {
    widgets().iter().copied().find(|w| w.kind() == kind)
}

pub fn template(id: &str) -> Option<&'static Template> {
    templates().iter().find(|t| t.id == id)
}

/// A widget's options as the layout set them over its defaults. Unknown keys are dropped.
#[derive(Debug, Clone, PartialEq)]
pub struct Opts(Map<String, Value>);

impl Opts {
    pub fn new(w: &dyn Widget, given: &Map<String, Value>) -> Self {
        let mut m = Map::new();
        for o in w.options() {
            let v = given.get(&o.key).cloned().unwrap_or(o.default);
            m.insert(o.key, v);
        }
        Opts(m)
    }

    /// The defaults alone.
    pub fn defaults(w: &dyn Widget) -> Self {
        Self::new(w, &Map::new())
    }

    pub fn map(&self) -> &Map<String, Value> {
        &self.0
    }

    pub fn get(&self, key: &str) -> &Value {
        self.0.get(key).unwrap_or(&Value::Null)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.get(key).as_bool().unwrap_or(false)
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).as_str()
    }

    pub fn int(&self, key: &str) -> Option<i64> {
        self.get(key).as_i64()
    }

    /// A list of strings; `None` when unset (inherit or "all").
    pub fn strs(&self, key: &str) -> Option<Vec<String>> {
        self.get(key).as_array().map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
    }

    /// Whether `id` is in the list `key` (an unset list holds everything).
    pub fn has(&self, key: &str, id: &str) -> bool {
        match self.get(key).as_array() {
            Some(a) => a.iter().any(|v| v.as_str() == Some(id)),
            None => true,
        }
    }

    pub fn place(&self, key: &str) -> Option<Place> {
        serde_json::from_value(self.get(key).clone()).ok()
    }

    pub fn places(&self, key: &str) -> Option<Vec<Place>> {
        serde_json::from_value(self.get(key).clone()).ok()
    }
}

/// Where the layout is: its home place, else the city of its home zone. `None` when neither says
/// where (a home zone of UTC): nothing is read or worked out for a place then, and never for some
/// other city. A wall has one weather and one set of prayer times, for this place: no weather or
/// prayer widget has a place of its own.
pub fn home_spot(layout: &Layout) -> Option<Spot> {
    match &layout.home {
        Some(p) => Some(Spot::of(p)),
        None => crate::geo::place_for_zone(&layout.zones.home).map(|p| Spot::new(p.lat, p.lon)),
    }
}

/// The two clock formats as choices, written out at 14:05.
pub fn clock_choices() -> Vec<Choice> {
    vec![
        Choice::new("24h", "24-hour").example("14:05"),
        Choice::new("12h", "12-hour").example("2:05 PM"),
    ]
}

/// A clock format option's value, else the layout's.
pub fn clock_of(opts: &Opts, key: &str, layout: &Layout) -> ClockFormat {
    serde_json::from_value(opts.get(key).clone()).unwrap_or(layout.formats.clock)
}

/// A date format option's value, else the layout's.
pub fn date_of(opts: &Opts, key: &str, layout: &Layout) -> DateFormat {
    serde_json::from_value(opts.get(key).clone()).unwrap_or(layout.formats.date)
}

/// One region of a screen with the widget it holds and that widget's options.
#[derive(Clone)]
pub struct Placed {
    pub region: Region,
    pub widget: &'static dyn Widget,
    pub opts: Opts,
}

impl std::fmt::Debug for Placed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Placed")
            .field("region", &self.region.id)
            .field("widget", &self.widget.kind())
            .field("opts", &self.opts)
            .finish()
    }
}

/// The template a screen uses in this layout.
pub fn screen_template(layout: &Layout, screen: Screen) -> Option<&'static Template> {
    match screen {
        Screen::Custom(_) => template(&layout.custom_screen(&screen.id())?.template),
        s => template(builtin(s.id().as_ref())?.template),
    }
}

/// What a region holds when the layout does not choose: the built-in screen's widget, or the
/// template's default on a custom screen.
fn default_kind(screen: Screen, t: &Template, region: &str) -> Option<&'static str> {
    let list = match screen {
        Screen::Custom(_) => t.defaults,
        s => builtin(s.id().as_ref()).map(|b| b.widgets).unwrap_or(&[]),
    };
    list.iter().find(|(r, _)| *r == region).map(|(_, k)| *k)
}

/// A screen's widgets on a design canvas of `dw` by `dh` units: `placements` with every region
/// fitted to it (`Region::on`). This is what the wall draws.
pub fn placements_on(layout: &Layout, screen: Screen, dw: f32, dh: f32) -> Vec<Placed> {
    let mut out = placements(layout, screen);
    for p in &mut out {
        p.region = p.region.on(dw, dh);
    }
    out
}

/// A screen's regions, each with its widget and options, in drawing order. A kind this wall
/// does not know (a newer hub) draws the region's default widget instead. Regions are on the
/// 1280 by 800 canvas the templates are drawn for (`placements_on` fits them to another).
pub fn placements(layout: &Layout, screen: Screen) -> Vec<Placed> {
    let Some(t) = screen_template(layout, screen) else {
        return Vec::new();
    };
    let chosen = layout.screens.get(screen.id().as_ref());
    let empty = Map::new();
    t.regions
        .iter()
        .filter_map(|r| {
            let spec = chosen.and_then(|s| s.regions.get(r.id));
            let (w, given) = match spec.and_then(|s| widget(&s.kind).map(|w| (w, &s.options))) {
                Some(found) => found,
                None => (widget(default_kind(screen, t, r.id)?)?, &empty),
            };
            let (w, given) = match instead_of_prayer(layout, screen, w, r) {
                Some(other) => (other, &empty),
                None => (w, given),
            };
            Some(Placed {
                region: *r,
                widget: w,
                opts: Opts::new(w, given),
            })
        })
        .collect()
}

/// With the daily rhythm off, what a prayer widget's region shows instead: the layout's pick for
/// the next prayer's card (`calendar.instead.sky` on SKY, `.now` elsewhere), what is ahead in the
/// prayers' list, each only where it fits (else the moon, else nothing changes).
fn instead_of_prayer(
    layout: &Layout,
    screen: Screen,
    w: &dyn Widget,
    r: &Region,
) -> Option<&'static dyn Widget> {
    if layout.calendar.rhythm != Rhythm::Off {
        return None;
    }
    let pick = match screen {
        Screen::Sky => layout.calendar.instead.sky.as_str(),
        _ => layout.calendar.instead.now.as_str(),
    };
    let order: &[&str] = match w.kind() {
        "next-prayer" => &[pick, "moon"],
        "prayer-list" => &["events", pick, "moon"],
        _ => return None,
    };
    order
        .iter()
        .filter_map(|k| widget(k))
        .find(|x| fits_region(*x, r))
}

/// A screen's widget per region: (kind, options) by region id.
pub type RegionDefaults = BTreeMap<&'static str, (&'static str, Map<String, Value>)>;

/// What a built-in screen holds by default: its template and the widget in each region (with
/// the options left to the widget's defaults).
pub fn screen_defaults(screen: &str) -> Option<(&'static str, RegionDefaults)> {
    let b = builtin(screen)?;
    Some((
        b.template,
        b.widgets
            .iter()
            .map(|(r, k)| (*r, (*k, Map::new())))
            .collect(),
    ))
}

/// Whether `poster` reads on this screen in this layout: every widget on it fits. The homelab
/// wears its status and takes none.
pub fn screen_fits(layout: &Layout, screen: Screen, poster: Poster) -> bool {
    if screen == Screen::Homelab {
        return false;
    }
    placements(layout, screen)
        .iter()
        .all(|p| p.widget.fits(p.region.size, poster))
}

/// Every fetch the layout's screens need, each once: the hub fetches the union over its walls.
/// Screens switched off need nothing.
pub fn needs(layout: &Layout) -> BTreeSet<DataKey> {
    let mut out = BTreeSet::new();
    for slot in layout.rotation.iter().filter(|s| s.enabled) {
        let Some(screen) = Screen::from_id(&slot.screen) else {
            continue;
        };
        for p in placements(layout, screen) {
            out.extend(p.widget.needs(&p.opts, layout, screen));
        }
    }
    out
}

/// A new layout, as a newly seeded hub makes its first one and its built-in template: nobody's
/// own defaults. At `home` (the hub's configured place) in `zone`, no strip of other cities,
/// the sun's rhythm, AHEAD from the calendar and the holidays without the curated US economic
/// releases, MARKETS and MONEY switched off (`OPT_IN_SCREENS`), MONEY's board without one
/// country's index or currency (`NEUTRAL_MONEY`). Every field is written out, so the layout
/// means the same whatever later releases make of a missing field. `Layout::default()`, what
/// a stored layout's missing fields mean, stays as it was.
pub fn fresh_layout(home: Option<Place>, zone: &str) -> Layout {
    let mut l = Layout::default();
    for s in &mut l.rotation {
        s.enabled = !vesper_types::OPT_IN_SCREENS.contains(&s.screen.as_str());
    }
    l.zones = vesper_types::LayoutZones {
        home: home.as_ref().map_or(zone, |p| p.zone.as_str()).to_owned(),
        strip: Vec::new(),
    };
    l.home = home;
    l.money = vesper_types::NEUTRAL_MONEY.map(String::from).to_vec();
    l.calendar.rhythm = Rhythm::Sun;
    // AHEAD's list: the calendar and the holidays, the curated releases left for the owner.
    let mut options = Map::new();
    options.insert(
        "sources".into(),
        serde_json::json!(["calendar", "holidays"]),
    );
    let mut regions = BTreeMap::new();
    regions.insert(
        "hero".to_string(),
        vesper_types::WidgetSpec {
            kind: "events".into(),
            options,
        },
    );
    l.screens
        .insert("ahead".into(), vesper_types::ScreenSpec { regions });
    l
}

/// Whether any enabled screen draws the layout's holidays: the hub assembles a `holidays` widget
/// for the wall only then.
pub fn shows_holidays(layout: &Layout) -> bool {
    layout.calendar.holidays.any()
        && layout.rotation.iter().filter(|s| s.enabled).any(|slot| {
            Screen::from_id(&slot.screen).is_some_and(|screen| {
                placements(layout, screen)
                    .iter()
                    .any(|p| p.widget.shows_holidays(&p.opts, layout, screen))
            })
        })
}

/// The full check a layout must pass: `Layout::validate`, then every screen's widgets (they
/// exist, fit their regions, their options hold) and every poster against the widgets it would
/// sit behind. Errors name the dotted key: `screens.weather.regions.tiles.options.show[2]`.
pub fn validate(layout: &Layout) -> Result<(), LayoutError> {
    layout.validate()?;
    for (i, c) in layout.custom.iter().enumerate() {
        if template(&c.template).is_none() {
            return Err(LayoutError::new(
                format!("custom[{i}].template"),
                format!(
                    "unknown template {:?}; expected one of {}",
                    c.template,
                    templates()
                        .iter()
                        .map(|t| t.id)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }
    for (id, spec) in &layout.screens {
        let Some(screen) = Screen::from_id(id) else {
            continue; // Layout::validate named it already
        };
        let Some(t) = screen_template(layout, screen) else {
            continue;
        };
        for (rid, w) in &spec.regions {
            let at = format!("screens.{id}.regions.{rid}");
            let Some(r) = t.region(rid) else {
                return Err(LayoutError::new(
                    at,
                    format!("the {} template has no region {rid:?}", t.id),
                ));
            };
            let Some(widget) = widget(&w.kind) else {
                return Err(LayoutError::new(
                    format!("{at}.kind"),
                    format!("unknown widget {:?}", w.kind),
                ));
            };
            if !fits_region(widget, r) {
                return Err(LayoutError::new(
                    format!("{at}.kind"),
                    format!("{} does not fit the {} region {rid}", w.kind, r.size.id()),
                ));
            }
            let specs = widget.options();
            for (k, v) in &w.options {
                let Some(o) = specs.iter().find(|o| &o.key == k) else {
                    return Err(LayoutError::new(
                        format!("{at}.options.{k}"),
                        format!("{} has no option {k:?}", w.kind),
                    ));
                };
                if let Err(e) = o.check(v) {
                    let key = match e.index {
                        Some(n) => format!("{at}.options.{k}[{n}]"),
                        None => format!("{at}.options.{k}"),
                    };
                    return Err(LayoutError::new(key, e.message));
                }
            }
        }
    }
    validate_calendar(layout)?;
    let bar = crate::scene::TopBar;
    let specs = bar.options();
    for (k, v) in &layout.bar {
        let Some(o) = specs.iter().find(|o| &o.key == k) else {
            return Err(LayoutError::new(
                format!("bar.{k}"),
                format!("the top bar has no option {k:?}"),
            ));
        };
        o.check(v)
            .map_err(|e| LayoutError::new(format!("bar.{k}"), e.message))?;
    }
    for (i, s) in layout.rotation.iter().enumerate() {
        let (Some(c), Some(screen)) = (s.colour, Screen::from_id(&s.screen)) else {
            continue;
        };
        if screen != Screen::Homelab && !screen_fits(layout, screen, c) {
            return Err(LayoutError::new(
                format!("rotation[{i}].colour"),
                format!(
                    "{} leaves too little contrast for what the {} screen draws on it",
                    c.id(),
                    s.screen
                ),
            ));
        }
    }
    Ok(())
}

/// The widgets that can stand in for the prayer card when the rhythm is off, on NOW (`"now"`,
/// NOW's card) or on SKY (`"sky"`, SKY's next-prayer card): those that fit that region, other than
/// the prayer widgets themselves.
pub fn instead_choices(on: &str) -> Vec<&'static str> {
    let (t, region) = match on {
        "sky" => ("sky", "next"),
        _ => ("now", "card2"),
    };
    template(t)
        .map(|t| t.accepts(region))
        .unwrap_or_default()
        .into_iter()
        .filter(|k| !matches!(*k, "next-prayer" | "prayer-list"))
        .collect()
}

/// The calendar's checks that need the registry: a country code names a country; what stands
/// in for the prayer card fits there.
fn validate_calendar(layout: &Layout) -> Result<(), LayoutError> {
    let c = &layout.calendar;
    if let Some(list) = &c.holidays.countries {
        for (i, code) in list.iter().enumerate() {
            if crate::calendar::country_name(code).is_none() {
                return Err(LayoutError::new(
                    format!("calendar.holidays.countries[{i}]"),
                    format!("{code} is not a country"),
                ));
            }
        }
    }
    for (on, kind) in [("now", &c.instead.now), ("sky", &c.instead.sky)] {
        if !instead_choices(on).contains(&kind.as_str()) {
            return Err(LayoutError::new(
                format!("calendar.instead.{on}"),
                format!(
                    "{kind:?} cannot stand in for the prayer card there; one of {}",
                    instead_choices(on).join(", ")
                ),
            ));
        }
    }
    Ok(())
}
