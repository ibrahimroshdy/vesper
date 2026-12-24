//! The widget contract (spec 2026-11-12, C3 and C5): the size classes regions come in, the typed
//! options a widget declares (the panel draws its editor from them, never from code of its own),
//! and the data keys a hub fetches once each.
//!
//! The registry that uses these (templates, regions, widgets that draw) is `vesper_core::widgets`.
//! Everything here is plain data with a wire form, so the hub serves it as it is.

use crate::layout::{DateFormat, Place, Poster, Units};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// A region's size class: which widgets may go there, and how a widget lays itself out in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Size {
    /// The whole content area, or most of it.
    #[serde(rename = "hero")]
    Hero,
    L,
    M,
    S,
    /// Wide and short.
    #[serde(rename = "strip")]
    Strip,
    /// Edge to edge: the whole field between the top bar and the tab bar, no margins (a photo).
    #[serde(rename = "full")]
    Full,
}

impl Size {
    pub const ALL: [Size; 6] = [
        Size::Hero,
        Size::L,
        Size::M,
        Size::S,
        Size::Strip,
        Size::Full,
    ];

    /// The wire id: `"hero"`, `"L"`, `"M"`, `"S"`, `"strip"`, `"full"`.
    pub fn id(self) -> &'static str {
        match self {
            Size::Hero => "hero",
            Size::L => "L",
            Size::M => "M",
            Size::S => "S",
            Size::Strip => "strip",
            Size::Full => "full",
        }
    }
}

/// The only inputs the panel ever shows (C3). Each maps to one control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OptionType {
    /// A switch. Value: a bool.
    Toggle,
    /// One of `choices`. Value: its id.
    Choice,
    /// Several of `choices`, `min..=max` of them. Value: ids, in order.
    Multi,
    /// A whole number in `min..=max`, on `step`. Value: an integer.
    Count,
    /// A poster colour that reads in this region. Value: a `Poster` id.
    Poster,
    /// A city. Value: a `Place`.
    Place,
    /// Cities, at most `max`. Value: `Place`s, in order.
    Places,
    /// A market symbol. Value: a string without spaces.
    Symbol,
    /// Market symbols, at most `max`. Value: strings, in order.
    Symbols,
    /// Gatus checks or groups. Value: check keys or group names.
    Checks,
    /// Machines, at most `max`. Value: machine names.
    Machines,
    /// Calendar feeds, by the names the hub's config or its panel gives them. Value: names;
    /// `null` is every feed.
    Feeds,
    /// Some of the five prayers. Value: ids from `PRAYERS`, at least one.
    Prayers,
    /// A date format. Value: a `DateFormat` id.
    DateFormat,
    /// A name, at most `maxLen` characters (the only typed text besides search).
    Text,
}

/// The five prayers by option id, in the day's order.
pub const PRAYERS: [&str; 5] = ["fajr", "dhuhr", "asr", "maghrib", "isha"];

/// Which part of the picture an option changes: its own region (`"self"`) or others too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Affects {
    This,
    Regions(Vec<String>),
}

impl Serialize for Affects {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Affects::This => s.serialize_str("self"),
            Affects::Regions(r) => r.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for Affects {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match Value::deserialize(d)? {
            Value::String(s) if s == "self" => Ok(Affects::This),
            Value::Array(a) => a
                .into_iter()
                .map(|v| match v {
                    Value::String(s) => Ok(s),
                    _ => Err(serde::de::Error::custom("a region id is a string")),
                })
                .collect::<Result<_, _>>()
                .map(Affects::Regions),
            _ => Err(serde::de::Error::custom(
                r#"affects is "self" or a list of region ids"#,
            )),
        }
    }
}

/// One of a `choice` or `multi` option's values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    /// One or two words.
    pub label: String,
    /// An icon id the panel maps to its own SVG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// What it looks like, written out ("14:05", "2:05 PM").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

impl Choice {
    pub fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            example: None,
        }
    }

    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn example(mut self, example: &str) -> Self {
        self.example = Some(example.into());
        self
    }
}

/// One option a widget declares (C3). The panel draws one control per option from this alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionSpec {
    /// The key in `WidgetSpec::options`.
    pub key: String,
    #[serde(rename = "type")]
    pub kind: OptionType,
    /// One or two words.
    pub label: String,
    /// The value when the layout does not set it. `null` for an option that inherits.
    pub default: Value,
    pub affects: Affects,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<i64>,
    /// Quick picks for a `count` (stepper chips).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_len: Option<u32>,
    /// Unset (`null`), the value comes from this layout key: `"home"`, `"markets"`,
    /// `"zones.strip"`, `"units.wind"`, `"formats.date"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherit: Option<String>,
}

/// An option value that does not fit its spec; `index` is the list item at fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionError {
    pub index: Option<usize>,
    pub message: String,
}

fn err<T>(index: Option<usize>, message: impl Into<String>) -> Result<T, OptionError> {
    Err(OptionError {
        index,
        message: message.into(),
    })
}

impl OptionSpec {
    fn new(key: &str, kind: OptionType, label: &str, default: Value) -> Self {
        Self {
            key: key.into(),
            kind,
            label: label.into(),
            default,
            affects: Affects::This,
            choices: Vec::new(),
            min: None,
            max: None,
            step: None,
            presets: Vec::new(),
            max_len: None,
            inherit: None,
        }
    }

    pub fn toggle(key: &str, label: &str, default: bool) -> Self {
        Self::new(key, OptionType::Toggle, label, Value::Bool(default))
    }

    pub fn choice(key: &str, label: &str, default: &str, choices: Vec<Choice>) -> Self {
        Self {
            choices,
            ..Self::new(key, OptionType::Choice, label, Value::from(default))
        }
    }

    pub fn multi(
        key: &str,
        label: &str,
        default: &[&str],
        choices: Vec<Choice>,
        min: i64,
        max: i64,
    ) -> Self {
        Self {
            choices,
            min: Some(min),
            max: Some(max),
            ..Self::new(key, OptionType::Multi, label, Value::from(default.to_vec()))
        }
    }

    pub fn count(key: &str, label: &str, default: i64, min: i64, max: i64) -> Self {
        Self {
            min: Some(min),
            max: Some(max),
            ..Self::new(key, OptionType::Count, label, Value::from(default))
        }
    }

    pub fn poster(key: &str, label: &str) -> Self {
        Self::new(key, OptionType::Poster, label, Value::Null)
    }

    pub fn place(key: &str, label: &str) -> Self {
        Self::new(key, OptionType::Place, label, Value::Null)
    }

    pub fn places(key: &str, label: &str, min: i64, max: i64) -> Self {
        Self {
            min: Some(min),
            max: Some(max),
            ..Self::new(key, OptionType::Places, label, Value::Null)
        }
    }

    pub fn symbol(key: &str, label: &str, default: &str) -> Self {
        Self::new(key, OptionType::Symbol, label, Value::from(default))
    }

    pub fn symbols(key: &str, label: &str, max: i64) -> Self {
        Self {
            max: Some(max),
            ..Self::new(key, OptionType::Symbols, label, Value::Null)
        }
    }

    /// Every check when unset (`null`).
    pub fn checks(key: &str, label: &str) -> Self {
        Self::new(key, OptionType::Checks, label, Value::Null)
    }

    /// The first `max` machines when unset (`null`).
    pub fn machines(key: &str, label: &str, max: i64) -> Self {
        Self {
            max: Some(max),
            ..Self::new(key, OptionType::Machines, label, Value::Null)
        }
    }

    /// Every feed when unset (`null`).
    pub fn feeds(key: &str, label: &str) -> Self {
        Self::new(key, OptionType::Feeds, label, Value::Null)
    }

    /// All five by default.
    pub fn prayers(key: &str, label: &str) -> Self {
        Self {
            min: Some(1),
            ..Self::new(
                key,
                OptionType::Prayers,
                label,
                Value::from(PRAYERS.to_vec()),
            )
        }
    }

    pub fn date_format(key: &str, label: &str) -> Self {
        Self::new(key, OptionType::DateFormat, label, Value::Null)
    }

    pub fn text(key: &str, label: &str, max_len: u32) -> Self {
        Self {
            max_len: Some(max_len),
            ..Self::new(key, OptionType::Text, label, Value::from(""))
        }
    }

    /// Unset, the value comes from this layout key (and the default becomes `null`).
    pub fn inherit(mut self, layout_key: &str) -> Self {
        self.inherit = Some(layout_key.into());
        self.default = Value::Null;
        self
    }

    /// The option changes these regions too, not only its own.
    pub fn affects(mut self, regions: &[&str]) -> Self {
        self.affects = Affects::Regions(regions.iter().map(|r| r.to_string()).collect());
        self
    }

    pub fn step(mut self, step: i64) -> Self {
        self.step = Some(step);
        self
    }

    pub fn presets(mut self, presets: &[i64]) -> Self {
        self.presets = presets.to_vec();
        self
    }

    /// Whether `v` is a value this option can hold. `null` is allowed only where the default is
    /// `null` (the option inherits, or "all" for checks and machines).
    pub fn check(&self, v: &Value) -> Result<(), OptionError> {
        if v.is_null() {
            return if self.default.is_null() {
                Ok(())
            } else {
                err(None, "this option needs a value")
            };
        }
        let ids = || self.choices.iter().map(|c| c.id.as_str());
        match self.kind {
            OptionType::Toggle => match v {
                Value::Bool(_) => Ok(()),
                _ => err(None, "on or off: true or false"),
            },
            OptionType::Choice => match v.as_str() {
                Some(s) if ids().any(|c| c == s) => Ok(()),
                _ => err(
                    None,
                    format!("one of {}", ids().collect::<Vec<_>>().join(", ")),
                ),
            },
            OptionType::Multi => {
                let list = self.list(v)?;
                for (i, x) in list.iter().enumerate() {
                    match x.as_str() {
                        Some(s) if ids().any(|c| c == s) => {}
                        _ => return err(Some(i), format!("{x} is not a choice here")),
                    }
                    if list[..i].contains(x) {
                        return err(Some(i), format!("{x} is already chosen"));
                    }
                }
                Ok(())
            }
            OptionType::Count => {
                let Some(n) = v.as_i64() else {
                    return err(None, "a whole number");
                };
                let (lo, hi) = (self.min.unwrap_or(i64::MIN), self.max.unwrap_or(i64::MAX));
                if !(lo..=hi).contains(&n) {
                    return err(None, format!("between {lo} and {hi}"));
                }
                match self.step {
                    Some(s) if s > 0 && (n - lo) % s != 0 => {
                        err(None, format!("in steps of {s} from {lo}"))
                    }
                    _ => Ok(()),
                }
            }
            OptionType::Poster => match v.as_str() {
                Some(s) if Poster::ALL.iter().any(|p| p.id() == s) => Ok(()),
                _ => err(None, "a poster colour"),
            },
            OptionType::Place => place(v).map_err(|m| OptionError {
                index: None,
                message: m,
            }),
            OptionType::Places => {
                for (i, x) in self.list(v)?.iter().enumerate() {
                    place(x).map_err(|m| OptionError {
                        index: Some(i),
                        message: m,
                    })?;
                }
                Ok(())
            }
            OptionType::Symbol => symbol(v).map_err(|m| OptionError {
                index: None,
                message: m,
            }),
            OptionType::Symbols => {
                for (i, x) in self.list(v)?.iter().enumerate() {
                    symbol(x).map_err(|m| OptionError {
                        index: Some(i),
                        message: m,
                    })?;
                }
                Ok(())
            }
            OptionType::Checks | OptionType::Machines => {
                for (i, x) in self.list(v)?.iter().enumerate() {
                    if x.as_str().is_none_or(|s| s.trim().is_empty()) {
                        return err(Some(i), "a name");
                    }
                }
                Ok(())
            }
            OptionType::Feeds => {
                let list = self.list(v)?;
                for (i, x) in list.iter().enumerate() {
                    if x.as_str().is_none_or(|s| s.trim().is_empty()) {
                        return err(Some(i), "a feed's name");
                    }
                    if list[..i].contains(x) {
                        return err(Some(i), format!("{x} is already chosen"));
                    }
                }
                Ok(())
            }
            OptionType::Prayers => {
                let list = self.list(v)?;
                for (i, x) in list.iter().enumerate() {
                    if !x.as_str().is_some_and(|s| PRAYERS.contains(&s)) {
                        return err(Some(i), format!("one of {}", PRAYERS.join(", ")));
                    }
                    if list[..i].contains(x) {
                        return err(Some(i), format!("{x} is already chosen"));
                    }
                }
                Ok(())
            }
            OptionType::DateFormat => serde_json::from_value::<DateFormat>(v.clone())
                .map(|_| ())
                .or_else(|_| err(None, "a date format")),
            OptionType::Text => match v.as_str() {
                Some(s) if s.chars().count() <= self.max_len.unwrap_or(u32::MAX) as usize => Ok(()),
                Some(_) => err(
                    None,
                    format!("at most {} characters", self.max_len.unwrap_or(0)),
                ),
                None => err(None, "text"),
            },
        }
    }

    /// `v` as a list within `min..=max` items; an item past `max` is the one at fault.
    fn list<'v>(&self, v: &'v Value) -> Result<&'v Vec<Value>, OptionError> {
        let Some(list) = v.as_array() else {
            return err(None, "a list");
        };
        if let Some(max) = self.max.filter(|m| list.len() as i64 > *m) {
            return err(Some(max as usize), format!("at most {max}"));
        }
        if let Some(min) = self.min.filter(|m| (list.len() as i64) < *m) {
            return err(None, format!("at least {min}"));
        }
        Ok(list)
    }
}

fn place(v: &Value) -> Result<(), String> {
    let p: Place = serde_json::from_value(v.clone()).map_err(|_| "a place".to_string())?;
    p.check().map_err(|(field, m)| format!("{field}: {m}"))
}

fn symbol(v: &Value) -> Result<(), String> {
    match v.as_str() {
        Some(s) if !s.is_empty() && !s.chars().any(char::is_whitespace) => Ok(()),
        _ => Err("a ticker is one symbol with no spaces".into()),
    }
}

/// A point on the map, to 1e-4 degrees (about 11 m), so one city read twice is one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "SpotWire", into = "SpotWire")]
pub struct Spot {
    lat_e4: i32,
    lon_e4: i32,
}

#[derive(Serialize, Deserialize)]
struct SpotWire {
    lat: f64,
    lon: f64,
}

impl From<SpotWire> for Spot {
    fn from(w: SpotWire) -> Self {
        Spot::new(w.lat, w.lon)
    }
}

impl From<Spot> for SpotWire {
    fn from(s: Spot) -> Self {
        SpotWire {
            lat: s.lat(),
            lon: s.lon(),
        }
    }
}

impl Spot {
    pub fn new(lat: f64, lon: f64) -> Self {
        Self {
            lat_e4: (lat * 1e4).round() as i32,
            lon_e4: (lon * 1e4).round() as i32,
        }
    }

    pub fn of(p: &Place) -> Self {
        Self::new(p.lat, p.lon)
    }

    pub fn lat(self) -> f64 {
        self.lat_e4 as f64 / 1e4
    }

    pub fn lon(self) -> f64 {
        self.lon_e4 as f64 / 1e4
    }
}

/// One upstream fetch, named by everything that changes its answer (C5). A widget says which it
/// needs; the hub fetches the union of every screen's keys, each once.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "camelCase")]
pub enum DataKey {
    Weather {
        at: Spot,
        units: Units,
    },
    /// `method` is the prayer-times calculation method's upstream id; `school` Aladhan's (0
    /// standard, 1 Hanafi) and `latitude` its `latitudeAdjustmentMethod` (0: left out). Keys
    /// written before the two existed read as 0 and 0, what the hub always asked for.
    Prayer {
        at: Spot,
        method: u32,
        #[serde(default, skip_serializing_if = "is_zero")]
        school: u8,
        #[serde(default, skip_serializing_if = "is_zero")]
        latitude: u8,
    },
    Quote {
        symbol: String,
    },
    /// The hub's calendars (its config's and its panel's), all of them in one read (a widget
    /// picks feeds by name on the screen). Their URLs may carry a token, so they never travel in a
    /// layout or a key.
    Calendar,
    /// The curated events list.
    Events,
    /// Gatus checks.
    Checks,
    /// Nodes, pods and alerts from Prometheus.
    Cluster,
    /// The screen's own board (its Pi).
    Host,
    /// One country's public holidays (ISO 3166-1 alpha-2), this year and next.
    Holidays {
        country: String,
    },
    /// The Islamic days of this Hijri year and the next, from the Hijri calendar.
    IslamicHolidays,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}
