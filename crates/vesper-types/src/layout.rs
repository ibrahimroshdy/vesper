//! A screen's layout: which pages rotate and in what order, how long each stays, the colour it
//! wears, the theme, the formats, the zones and the tickers. It travels as JSON (camelCase) from
//! the hub to the screen, and `Layout::default()` is the screen as it was before layouts existed.
//!
//! Fields left out of a layout take their defaults, and unknown fields are ignored, so a screen
//! one release behind the hub still reads what it is sent.
//!
//! v2 (spec 2026-11-12, contract C1) adds the units, the layout's home place, the widget each
//! page region holds and pages made on the phone. A v0.1.25 layout has none of these and
//! reads as it always did. What `vesper-types` cannot check alone (that a widget exists, fits its
//! region and its options are right) is checked by `vesper_core::widgets::validate`, which also
//! runs `Layout::validate`.

use crate::calendar::Calendar;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Every page the screen can show, by its wire id, in the default rotation order.
pub const PAGES: [&str; 8] = [
    "now", "homelab", "world", "sky", "weather", "markets", "money", "ahead",
];

/// Seconds a page stays up unless its slot says otherwise.
pub const DEFAULT_DWELL_SECS: u32 = 14;
/// The shortest and longest dwell a layout may ask for.
pub const MIN_DWELL_SECS: u32 = 8;
pub const MAX_DWELL_SECS: u32 = 60;

pub const DEFAULT_HOME_ZONE: &str = "Africa/Cairo";
pub const DEFAULT_STRIP_ZONES: [&str; 4] = [
    "America/Edmonton",
    "America/Toronto",
    "America/Los_Angeles",
    "America/New_York",
];
/// MARKETS: the big US indices, volatility, the 10-year yield and the dollar (Yahoo symbols).
pub const DEFAULT_MARKETS: [&str; 7] =
    ["^GSPC", "^DJI", "^IXIC", "^RUT", "^VIX", "^TNX", "DX-Y.NYB"];
/// A MARKETS or MONEY board has eight tiles.
pub const MAX_TICKERS: usize = 8;
/// MONEY: Egypt, metals and oil (Yahoo symbols).
pub const DEFAULT_MONEY: [&str; 6] = ["^CASE30", "EGP=X", "GC=F", "SI=F", "BZ=F", "CL=F"];
/// MONEY on a new layout (`vesper_core::widgets::fresh_layout`): metals and oil, no one
/// country's index or currency. `DEFAULT_MONEY` stays what a stored layout without `money` means.
pub const NEUTRAL_MONEY: [&str; 4] = ["GC=F", "SI=F", "BZ=F", "CL=F"];
/// The pages a new layout starts with switched off: MARKETS and MONEY read quotes from an
/// unofficial Yahoo Finance endpoint (personal use, not licensed for redistribution), so the
/// owner turns them on.
pub const OPT_IN_PAGES: [&str; 2] = ["markets", "money"];
/// A page made on the phone is `custom-<n>`, n from 1, no leading zero.
pub const CUSTOM_PREFIX: &str = "custom-";
/// The longest name a custom page may have: it is its tab on the screen.
pub const MAX_PAGE_NAME: usize = 12;

/// Whether `id` is a custom page id (`custom-1`, `custom-27`), whether or not it exists.
pub fn is_custom_id(id: &str) -> bool {
    custom_number(id).is_some()
}

/// The `n` of `custom-<n>`.
pub fn custom_number(id: &str) -> Option<u16> {
    let n = id.strip_prefix(CUSTOM_PREFIX)?;
    if n.is_empty() || n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// The rotation, in order. A page left out never shows.
    pub rotation: Vec<Slot>,
    pub theme: ThemeChoice,
    pub formats: Formats,
    pub zones: LayoutZones,
    /// MARKETS tickers, in screen order.
    pub markets: Vec<String>,
    /// MONEY tickers, in screen order.
    pub money: Vec<String>,
    /// v2: wind and rain units (weather widgets may override them).
    pub units: Units,
    /// v2: the layout's place, for its clock, sun, weather and prayers. `None` is the place of
    /// `zones.home` (Cairo by default), as before v2.
    pub home: Option<Place>,
    /// v2: the widget in each region, per built-in or custom page id. A page or a region
    /// left out keeps its template's widget, with the widget's default options.
    /// Layouts saved before 0.7 say `screens`.
    #[serde(alias = "screens")]
    pub pages: BTreeMap<String, PageSpec>,
    /// v2: pages made on the phone, rotated like any other once a slot names them.
    pub custom: Vec<CustomPage>,
    /// The daily rhythm, prayer settings and holidays (spec 2026-11-12-vesper-your-calendar).
    pub calendar: Calendar,
    /// The top bar's options (the `top-bar` widget's), on every page; those left out take the
    /// widget's defaults: since decision W13 (2026-11-13) the date beside the clock with the short
    /// weekday and no year ("Fri 13 November"), so a layout with no bar, or `bar: null`, shows it
    /// and one that saved `date: false` keeps it off. Checked by vesper-core.
    #[serde(
        skip_serializing_if = "Map::is_empty",
        deserialize_with = "bar_options"
    )]
    pub bar: Map<String, Value>,
}

/// `null` reads as an empty map: no options set, every one its default. The left side's two names
/// are `screen-name` and `page-name`; layouts saved before 0.7 say `wall` and `screen`.
fn bar_options<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Map<String, Value>, D::Error> {
    let mut m = Option::<Map<String, Value>>::deserialize(d)?.unwrap_or_default();
    if let Some(left) = m.get_mut("left") {
        match left.as_str() {
            Some("wall") => *left = "screen-name".into(),
            Some("screen") => *left = "page-name".into(),
            _ => {}
        }
    }
    Ok(m)
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase", default)]
pub struct Units {
    pub wind: WindUnit,
    pub rain: RainUnit,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum WindUnit {
    #[default]
    Kmh,
    Mph,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum RainUnit {
    #[default]
    Mm,
    In,
}

/// A city the owner picked by name: never typed coordinates or a zone id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    pub country: String,
    /// State, province or region, when the geocoder gives one.
    #[serde(default)]
    pub admin: Option<String>,
    pub lat: f64,
    pub lon: f64,
    /// IANA zone id of the place.
    pub zone: String,
    /// ISO 3166-1 alpha-2 code, when the geocoder gave one (places picked before it was kept have
    /// none; their zone's country stands in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
}

/// `validate` refuses a place whose coordinates are not finite, and JSON cannot carry a NaN, so
/// equality is total for every place a layout can hold (serde_json's `Number` does the same).
impl Eq for Place {}

impl Place {
    /// The first problem, as (field, message).
    pub fn check(&self) -> Result<(), (&'static str, String)> {
        if self.name.trim().is_empty() {
            return Err(("name", "a place needs its name".into()));
        }
        if !self.lat.is_finite() || !(-90.0..=90.0).contains(&self.lat) {
            return Err(("lat", format!("{} is not a latitude", self.lat)));
        }
        if !self.lon.is_finite() || !(-180.0..=180.0).contains(&self.lon) {
            return Err(("lon", format!("{} is not a longitude", self.lon)));
        }
        if !is_zone(&self.zone) {
            return Err(("zone", format!("{:?} is not an IANA time zone", self.zone)));
        }
        if let Some(c) = &self.country_code {
            if !crate::calendar::is_country_code(c) {
                return Err((
                    "countryCode",
                    format!("{c:?} is not a two-letter country code"),
                ));
            }
        }
        Ok(())
    }
}

/// The widget in each region of one page, by region id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageSpec {
    pub regions: BTreeMap<String, WidgetSpec>,
}

/// A widget kind (`"weather-tiles"`) and the options the owner changed; the rest take the
/// widget's defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSpec {
    pub kind: String,
    #[serde(default)]
    pub options: Map<String, Value>,
}

/// A page made on the phone: a template whose regions take widgets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPage {
    /// `custom-<n>`.
    pub id: String,
    /// Its tab on the screen, at most `MAX_PAGE_NAME` characters.
    pub name: String,
    /// A template id (`"hero-3"`).
    pub template: String,
}

/// One page's place in the rotation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    /// A `PAGES` id. Layouts saved before 0.7 say `screen`.
    #[serde(alias = "screen")]
    pub page: String,
    pub enabled: bool,
    /// Seconds it stays up, `MIN_DWELL_SECS..=MAX_DWELL_SECS`.
    pub dwell: u32,
    /// The colour the page's field wears instead of its own; `null` keeps its own.
    #[serde(default)]
    pub colour: Option<Poster>,
}

/// A page's field colour, from the screen's own palette. Each has a day and a night colour, so
/// the screen keeps following the sun whatever is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Poster {
    Yellow,
    Amber,
    Red,
    Blue,
    Sky,
    Pink,
    Green,
    Paper,
}

impl Poster {
    pub const ALL: [Poster; 8] = [
        Poster::Yellow,
        Poster::Amber,
        Poster::Red,
        Poster::Blue,
        Poster::Sky,
        Poster::Pink,
        Poster::Green,
        Poster::Paper,
    ];

    /// The wire id: `"yellow"`.
    pub fn id(self) -> &'static str {
        match self {
            Poster::Yellow => "yellow",
            Poster::Amber => "amber",
            Poster::Red => "red",
            Poster::Blue => "blue",
            Poster::Sky => "sky",
            Poster::Pink => "pink",
            Poster::Green => "green",
            Poster::Paper => "paper",
        }
    }

    /// Whether this colour can be the field of `page` and still clear every contrast floor
    /// at every hour, against what that page draws straight onto its field. The table is
    /// computed by the palette, and `vesper-core`'s tests fail if the two ever disagree.
    pub fn fits(self, page: &str) -> bool {
        FITS.iter()
            .find(|(s, _)| *s == page)
            .is_some_and(|(_, ok)| ok.contains(&self))
    }
}

use Poster::*;
/// Which posters each page can wear (see `Poster::fits`). The homelab wears its status. WORLD
/// keeps its blue: on every other colour the land of the map disappears at some hour. SKY draws
/// its arc, hour labels and prayer ticks straight onto the field, which only yellow, sky and pink
/// carry at every hour.
const FITS: [(&str, &[Poster]); 8] = [
    ("now", &[Yellow, Amber, Red, Blue, Sky, Pink, Green, Paper]),
    ("homelab", &[]),
    ("world", &[Blue]),
    ("sky", &[Yellow, Sky, Pink]),
    (
        "weather",
        &[Yellow, Amber, Red, Blue, Sky, Pink, Green, Paper],
    ),
    (
        "markets",
        &[Yellow, Amber, Red, Blue, Sky, Pink, Green, Paper],
    ),
    (
        "money",
        &[Yellow, Amber, Red, Blue, Sky, Pink, Green, Paper],
    ),
    (
        "ahead",
        &[Yellow, Amber, Red, Blue, Sky, Pink, Green, Paper],
    ),
];

/// Follow the sun, or pin one look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Auto,
    Day,
    Night,
    Deep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Formats {
    pub date: DateFormat,
    pub clock: ClockFormat,
    pub temperature: TempUnit,
    /// The weekday before a date written on one line (the top bar's, a holiday's): off, "Thu" or
    /// "Thursday". The fields from here on are off the wire at their defaults, so a v1 or v2
    /// layout's formats write back exactly as they came.
    #[serde(skip_serializing_if = "WeekdayStyle::is_off")]
    pub weekday: WeekdayStyle,
    /// The year, where the date's pattern has one.
    #[serde(skip_serializing_if = "is_true")]
    pub year: bool,
    /// Clocks that follow the layout show their seconds.
    #[serde(skip_serializing_if = "is_false")]
    pub seconds: bool,
    /// A 12-hour clock's "PM" or "pm".
    #[serde(skip_serializing_if = "MeridiemCase::is_upper")]
    pub meridiem: MeridiemCase,
    /// A leading zero on the hours ("09:05", "09:05 PM"); `None` is the clock's own (a 24-hour
    /// clock has one, a 12-hour one has none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leading_zero: Option<bool>,
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Default for Formats {
    fn default() -> Self {
        Self {
            date: DateFormat::default(),
            clock: ClockFormat::default(),
            temperature: TempUnit::default(),
            weekday: WeekdayStyle::Off,
            year: true,
            seconds: false,
            meridiem: MeridiemCase::Upper,
            leading_zero: None,
        }
    }
}

/// The weekday written before a one-line date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeekdayStyle {
    #[default]
    Off,
    /// "Thu".
    Short,
    /// "Thursday".
    Full,
}

impl WeekdayStyle {
    fn is_off(&self) -> bool {
        *self == WeekdayStyle::Off
    }
}

/// "PM" or "pm".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeridiemCase {
    #[default]
    Upper,
    Lower,
}

impl MeridiemCase {
    fn is_upper(&self) -> bool {
        *self == MeridiemCase::Upper
    }
}

/// How a date is written. The weekday stays the headline of NOW whichever is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DateFormat {
    /// "22 October 2026", "22 Oct".
    #[default]
    WeekdayDayMonth,
    /// "22/10/2026", "22/10".
    DayMonthYear,
    /// "October 22, 2026", "Oct 22".
    MonthDayYear,
    /// "2026-10-22", "10-22".
    Iso,
    /// "22 Oct 2026", "22 Oct".
    DayMonYear,
    /// "10/22/2026", "10/22".
    MonthDaySlash,
    /// "22.10.2026", "22.10.".
    DayMonthDot,
}

impl DateFormat {
    pub const ALL: [DateFormat; 7] = [
        DateFormat::WeekdayDayMonth,
        DateFormat::DayMonYear,
        DateFormat::DayMonthYear,
        DateFormat::MonthDaySlash,
        DateFormat::Iso,
        DateFormat::DayMonthDot,
        DateFormat::MonthDayYear,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ClockFormat {
    #[default]
    #[serde(rename = "24h")]
    H24,
    #[serde(rename = "12h")]
    H12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TempUnit {
    #[default]
    C,
    F,
}

/// IANA zone ids: the home zone, and the strip of other cities on WORLD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LayoutZones {
    pub home: String,
    pub strip: Vec<String>,
}

impl Default for LayoutZones {
    fn default() -> Self {
        Self {
            home: DEFAULT_HOME_ZONE.into(),
            strip: DEFAULT_STRIP_ZONES.map(String::from).to_vec(),
        }
    }
}

/// What a screen's display can show: the hub renders frames for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub width: u32,
    pub height: u32,
    pub depth: Depth,
    /// How often the display can take a new frame.
    pub refresh_secs: u32,
    /// Slides and the seconds; off for e-paper.
    pub animated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Depth {
    Rgb,
    Rgb565,
    Gray,
    Bw,
    ThreeColour,
}

/// A layout that cannot be used, and where: `key` is a dotted path (`rotation[3].dwell`), the
/// same style as the server's config errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError {
    pub key: String,
    pub message: String,
}

impl LayoutError {
    pub fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.key, self.message)
    }
}

impl std::error::Error for LayoutError {}

impl Default for Layout {
    fn default() -> Self {
        Self {
            rotation: PAGES
                .iter()
                .map(|s| Slot {
                    page: (*s).into(),
                    enabled: true,
                    dwell: DEFAULT_DWELL_SECS,
                    colour: None,
                })
                .collect(),
            theme: ThemeChoice::Auto,
            formats: Formats::default(),
            zones: LayoutZones::default(),
            markets: DEFAULT_MARKETS.map(String::from).to_vec(),
            money: DEFAULT_MONEY.map(String::from).to_vec(),
            units: Units::default(),
            home: None,
            pages: BTreeMap::new(),
            custom: Vec::new(),
            calendar: Calendar::default(),
            bar: Map::new(),
        }
    }
}

impl Layout {
    /// The slot for a page id, enabled or not.
    pub fn slot(&self, page: &str) -> Option<&Slot> {
        self.rotation.iter().find(|s| s.page == page)
    }

    /// The zone the screen's clock keeps: the home place's, else `zones.home`.
    pub fn home_zone(&self) -> &str {
        self.home
            .as_ref()
            .map(|p| p.zone.as_str())
            .unwrap_or(&self.zones.home)
    }

    /// A custom page by its id.
    pub fn custom_page(&self, id: &str) -> Option<&CustomPage> {
        self.custom.iter().find(|c| c.id == id)
    }

    /// Whether `id` names a page this layout can show: built in, or one of its custom pages.
    pub fn is_page(&self, id: &str) -> bool {
        PAGES.contains(&id) || self.custom_page(id).is_some()
    }

    /// Whether the layout chose widgets for this page itself (then its poster is a question
    /// for those widgets, answered by vesper-core).
    pub fn has_widget_choices(&self, page: &str) -> bool {
        self.pages.get(page).is_some_and(|s| !s.regions.is_empty())
    }

    /// The same layout with every page staying `secs` (the kiosk's `--dwell`).
    pub fn with_dwell(mut self, secs: u32) -> Self {
        for s in &mut self.rotation {
            s.dwell = secs;
        }
        self
    }

    /// The first problem, by its dotted key, or `Ok`.
    pub fn validate(&self) -> Result<(), LayoutError> {
        // Custom pages first: the rotation names them.
        for (i, c) in self.custom.iter().enumerate() {
            let at = |field: &str| format!("custom[{i}].{field}");
            if !is_custom_id(&c.id) {
                return Err(LayoutError::new(
                    at("id"),
                    format!("{:?} is not a custom page id like custom-1", c.id),
                ));
            }
            if self.custom[..i].iter().any(|p| p.id == c.id) {
                return Err(LayoutError::new(
                    at("id"),
                    format!("{} is already a page", c.id),
                ));
            }
            let name = c.name.trim();
            if name.is_empty() {
                return Err(LayoutError::new(at("name"), "a page needs a name"));
            }
            if c.name.chars().count() > MAX_PAGE_NAME {
                return Err(LayoutError::new(
                    at("name"),
                    format!("at most {MAX_PAGE_NAME} characters: it is the page's tab"),
                ));
            }
            if c.template.is_empty() {
                return Err(LayoutError::new(at("template"), "a page needs a template"));
            }
        }
        for (i, s) in self.rotation.iter().enumerate() {
            let at = |field: &str| format!("rotation[{i}].{field}");
            if !self.is_page(&s.page) {
                return Err(LayoutError::new(
                    at("page"),
                    format!(
                        "unknown page {:?}; expected one of {} or a custom page",
                        s.page,
                        PAGES.join(", ")
                    ),
                ));
            }
            if self.rotation[..i].iter().any(|p| p.page == s.page) {
                return Err(LayoutError::new(
                    at("page"),
                    format!("{} is already in the rotation", s.page),
                ));
            }
            if !(MIN_DWELL_SECS..=MAX_DWELL_SECS).contains(&s.dwell) {
                return Err(LayoutError::new(
                    at("dwell"),
                    format!("must be between {MIN_DWELL_SECS} and {MAX_DWELL_SECS} seconds"),
                ));
            }
            if let Some(c) = s.colour {
                if s.page == "homelab" {
                    return Err(LayoutError::new(
                        at("colour"),
                        "the homelab page wears its status colour",
                    ));
                }
                // A custom page, or a built-in one with its own widget choices, is checked
                // against its widgets by vesper-core.
                let widgets_decide = is_custom_id(&s.page) || self.has_widget_choices(&s.page);
                if !widgets_decide && !c.fits(&s.page) {
                    return Err(LayoutError::new(
                        at("colour"),
                        format!(
                            "{} leaves too little contrast for what the {} page draws on it",
                            c.id(),
                            s.page
                        ),
                    ));
                }
            }
        }
        if !self.rotation.iter().any(|s| s.enabled) {
            return Err(LayoutError::new("rotation", "switch on at least one page"));
        }
        if !is_zone(&self.zones.home) {
            return Err(LayoutError::new(
                "zones.home",
                format!("{:?} is not an IANA time zone", self.zones.home),
            ));
        }
        for (i, z) in self.zones.strip.iter().enumerate() {
            if !is_zone(z) {
                return Err(LayoutError::new(
                    format!("zones.strip[{i}]"),
                    format!("{z:?} is not an IANA time zone"),
                ));
            }
        }
        if let Some(p) = &self.home {
            p.check()
                .map_err(|(field, m)| LayoutError::new(format!("home.{field}"), m))?;
        }
        self.calendar.validate()?;
        for (id, spec) in &self.pages {
            if !self.is_page(id) {
                return Err(LayoutError::new(
                    format!("pages.{id}"),
                    format!("there is no page {id:?}"),
                ));
            }
            for (region, w) in &spec.regions {
                if region.is_empty() {
                    return Err(LayoutError::new(
                        format!("pages.{id}.regions"),
                        "a region id is never empty",
                    ));
                }
                if w.kind.is_empty() {
                    return Err(LayoutError::new(
                        format!("pages.{id}.regions.{region}.kind"),
                        "a region needs a widget",
                    ));
                }
            }
        }
        for (name, list) in [("markets", &self.markets), ("money", &self.money)] {
            if list.len() > MAX_TICKERS {
                return Err(LayoutError::new(
                    format!("{name}[{MAX_TICKERS}]"),
                    format!("the board has {MAX_TICKERS} tiles; remove a ticker"),
                ));
            }
            for (i, t) in list.iter().enumerate() {
                if t.is_empty() || t.chars().any(char::is_whitespace) {
                    return Err(LayoutError::new(
                        format!("{name}[{i}]"),
                        "a ticker is one symbol with no spaces",
                    ));
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn is_zone(s: &str) -> bool {
    s.parse::<chrono_tz::Tz>().is_ok()
}
