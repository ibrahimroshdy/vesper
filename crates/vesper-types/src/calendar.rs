//! Your calendar (spec 2026-11-12-vesper-your-calendar): the daily rhythm a layout follows, how
//! its prayer times are worked out, and which holidays it shows. Every field has a default, so a
//! layout written before this existed reads as it always drew.
//!
//! What this crate cannot check alone (that a country code is a real country, that the widget
//! shown instead of the prayer card fits there) is checked by `vesper_core::widgets::validate`.

use crate::layout::LayoutError;
use serde::{Deserialize, Serialize};

/// Aladhan's calculation methods, by id (`https://api.aladhan.com/v1/methods`, read 2026-11-12).
/// There is no 6, and 99 (custom angles) is left out: the panel never asks for angles.
pub const PRAYER_METHODS: [u32; 23] = [
    0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
];

/// Muslim World League: the method for every country without one of its own.
pub const MWL: u32 = 3;

/// The most countries a layout shows holidays for.
pub const MAX_HOLIDAY_COUNTRIES: usize = 6;

/// The latitude from which `HighLatitude::Auto` asks for a rule (north or south).
pub const HIGH_LATITUDE: f64 = 48.0;

/// The method a place's country uses when the layout does not pick one: Egypt's own authority,
/// ISNA in the USA and Canada, Umm al-Qura in Saudi Arabia, Diyanet in Turkey, the Muslim World
/// League everywhere else (most of Europe included).
pub fn method_for_country(country: Option<&str>) -> u32 {
    match country {
        Some("EG") => 5,
        Some("US" | "CA") => 2,
        Some("SA") => 4,
        Some("TR") => 13,
        _ => MWL,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Calendar {
    pub rhythm: Rhythm,
    /// What NOW's and SKY's prayer card shows when the rhythm is off.
    pub instead: Instead,
    pub prayer: PrayerSettings,
    /// The Hijri date under the date; `None` follows the rhythm (on with prayer times).
    pub hijri: Option<bool>,
    pub holidays: Holidays,
}

/// What the day is measured by on NOW and SKY.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rhythm {
    #[default]
    Prayer,
    /// Sunrise, golden hour, sunset and the daylight left, worked out on the screen.
    Sun,
    Off,
}

/// The widget kind in the prayer card's place when the rhythm is off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Instead {
    /// On NOW (and on pages made on the phone).
    pub now: String,
    /// On SKY.
    pub sky: String,
}

impl Default for Instead {
    fn default() -> Self {
        Self {
            now: "countdown".into(),
            sky: "countdown".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrayerSettings {
    /// An Aladhan method id; `None` picks the place's country's (`method_for_country`).
    pub method: Option<u32>,
    pub school: School,
    pub high_latitude: HighLatitude,
}

/// The Asr school.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum School {
    /// Shafi, Maliki and Hanbali: Aladhan's 0.
    #[default]
    Standard,
    Hanafi,
}

impl School {
    /// Aladhan's `school`.
    pub fn param(self) -> u8 {
        match self {
            School::Standard => 0,
            School::Hanafi => 1,
        }
    }
}

/// What to do where Fajr and Isha can be undefined (the twilight never ends in summer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HighLatitude {
    /// Angle based from 48 degrees north or south, nothing nearer the equator.
    #[default]
    Auto,
    /// Middle of the night.
    Middle,
    /// One seventh of the night.
    Seventh,
    /// Angle based.
    Angle,
}

impl HighLatitude {
    /// Aladhan's `latitudeAdjustmentMethod` at `lat`: 1, 2 or 3, or 0 to leave it out (Aladhan
    /// then applies angle based itself, which changes nothing where the night is long enough).
    pub fn param(self, lat: f64) -> u8 {
        match self {
            HighLatitude::Auto if lat.abs() >= HIGH_LATITUDE => 3,
            HighLatitude::Auto => 0,
            HighLatitude::Middle => 1,
            HighLatitude::Seventh => 2,
            HighLatitude::Angle => 3,
        }
    }
}

/// Which holidays a layout shows, and for which countries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Holidays {
    /// ISO 3166-1 alpha-2 codes; `None` is the layout's place's country.
    pub countries: Option<Vec<String>>,
    /// The countries' public holidays.
    pub public: bool,
    /// Ramadan, the two Eids, the Islamic new year and the Mawlid (expected dates).
    pub islamic: bool,
    /// Christmas, Coptic Christmas, Easter and Orthodox Easter.
    pub christian: bool,
    /// Closures of the exchanges on the layout's boards (NYSE, EGX).
    pub markets: bool,
}

impl Default for Holidays {
    fn default() -> Self {
        Self {
            countries: None,
            public: true,
            islamic: true,
            christian: true,
            markets: true,
        }
    }
}

impl Holidays {
    /// Whether any kind is on.
    pub fn any(&self) -> bool {
        self.public || self.islamic || self.christian || self.markets
    }
}

impl Calendar {
    /// The prayer-times method for a place in `country`.
    pub fn method(&self, country: Option<&str>) -> u32 {
        self.prayer
            .method
            .unwrap_or_else(|| method_for_country(country))
    }

    /// Whether the date shows the Hijri date.
    pub fn hijri_on(&self) -> bool {
        self.hijri.unwrap_or(self.rhythm == Rhythm::Prayer)
    }

    /// The first problem, by its dotted key.
    pub fn validate(&self) -> Result<(), LayoutError> {
        if let Some(m) = self.prayer.method {
            if !PRAYER_METHODS.contains(&m) {
                return Err(LayoutError::new(
                    "calendar.prayer.method",
                    format!("{m} is not a prayer-times method; 0 to 23, there is no 6"),
                ));
            }
        }
        for (field, kind) in [("now", &self.instead.now), ("sky", &self.instead.sky)] {
            if kind.trim().is_empty() {
                return Err(LayoutError::new(
                    format!("calendar.instead.{field}"),
                    "a widget to show instead of the prayer times",
                ));
            }
        }
        if let Some(list) = &self.holidays.countries {
            for (i, c) in list.iter().enumerate() {
                let at = format!("calendar.holidays.countries[{i}]");
                if i >= MAX_HOLIDAY_COUNTRIES {
                    return Err(LayoutError::new(
                        at,
                        format!("at most {MAX_HOLIDAY_COUNTRIES} countries"),
                    ));
                }
                if !is_country_code(c) {
                    return Err(LayoutError::new(
                        at,
                        format!("{c:?} is not a two-letter country code like EG"),
                    ));
                }
                if list[..i].contains(c) {
                    return Err(LayoutError::new(at, format!("{c} is already there")));
                }
            }
        }
        Ok(())
    }
}

/// Two capital letters (ISO 3166-1 alpha-2 in form; whether it names a country is vesper-core's
/// check).
pub fn is_country_code(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase())
}

// ── the holidays a screen is sent ────────────────────────────────────────────

/// What kind of day a holiday is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HolidayKind {
    Public,
    Islamic,
    Christian,
    Market,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

/// One holiday on the screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Holiday {
    /// The first day, `YYYY-MM-DD` (an exchange's closure: the exchange's own date).
    pub date: String,
    /// How many days in a row (Egypt's Eid al-Adha is five).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub days: u32,
    pub name: String,
    pub kind: HolidayKind,
    /// Where it is a public holiday.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub countries: Vec<String>,
    /// The exchange a market closure is for: `"NYSE"`, `"EGX"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<String>,
    /// From the Hijri calendar: the moon can move it by a day.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expected: bool,
}

impl Holiday {
    /// Whether it falls on `date` (`YYYY-MM-DD`), its later days included.
    pub fn covers(&self, date: &str) -> bool {
        let (Some(a), Some(d)) = (day_number(&self.date), day_number(date)) else {
            return false;
        };
        d >= a && d < a + self.days.max(1) as i64
    }

    /// Its last day, `YYYY-MM-DD`.
    pub fn last(&self) -> String {
        match day_number(&self.date) {
            Some(a) => date_of(a + self.days.max(1) as i64 - 1),
            None => self.date.clone(),
        }
    }
}

/// The holidays a screen shows, assembled by the hub from its layout.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HolidaysPayload {
    /// The hub's date when it assembled them, in the layout's zone.
    pub today: String,
    /// Soonest first, from yesterday to about a year ahead.
    pub items: Vec<Holiday>,
    /// Countries whose public holidays could not be read (not covered, or not read yet).
    pub missing: Vec<String>,
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date.
pub fn day_number(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (
        s[0..4].parse().ok()?,
        s[5..7].parse().ok()?,
        s[8..10].parse().ok()?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

/// The `YYYY-MM-DD` date of a day number (`day_number`'s inverse).
pub fn date_of(n: i64) -> String {
    let z = n + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_numbers_round_trip() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_number("2026-11-12"), Some(20769));
        for n in [-1000, 0, 59, 60, 20769, 21000, 40000] {
            assert_eq!(day_number(&date_of(n)), Some(n));
        }
        assert_eq!(day_number("2026-13-01"), None);
        assert_eq!(day_number("26-11-12"), None);
    }
}
