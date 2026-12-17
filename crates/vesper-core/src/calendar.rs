//! Your calendar on the wall (spec 2026-11-12-vesper-your-calendar): the country a layout's place
//! is in, the prayer times it asks for, the holidays it needs read, and the sun's day for the
//! `sun` rhythm. Pure: the hub and the wall agree because both call this.

use crate::{astro, timez, widgets};
use chrono_tz::Tz;
use std::sync::OnceLock;
use vesper_types::{DataKey, Layout};

/// The sun this far below the horizon ends dawn and starts dusk (civil twilight).
pub const TWILIGHT: f64 = -6.0;
/// The evening's golden hour starts when the sun sinks under this.
pub const GOLDEN: f64 = 6.0;

fn countries_table() -> &'static Vec<(&'static str, &'static str)> {
    static T: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    T.get_or_init(|| tsv(include_str!("../assets/countries.tsv")))
}

fn zones_table() -> &'static Vec<(&'static str, &'static str)> {
    static T: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    T.get_or_init(|| tsv(include_str!("../assets/zone-countries.tsv")))
}

fn tsv(s: &'static str) -> Vec<(&'static str, &'static str)> {
    s.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .collect()
}

/// Every country by ISO code with its English name (the tz database's `iso3166.tab`, baked by
/// `tools/make_countries.py`), sorted by code.
pub fn countries() -> &'static [(&'static str, &'static str)] {
    countries_table()
}

/// A country's English name.
pub fn country_name(code: &str) -> Option<&'static str> {
    countries_table()
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, n)| *n)
}

/// The country an IANA zone is in (the tz database's `zone.tab`); `None` for zones that are not
/// a country's (`Etc/UTC`) or an old alias.
pub fn zone_country(zone: &str) -> Option<&'static str> {
    zones_table()
        .iter()
        .find(|(z, _)| *z == zone)
        .map(|(_, c)| *c)
}

/// Every zone with its country, for the panel.
pub fn zone_countries() -> &'static [(&'static str, &'static str)] {
    zones_table()
}

/// The country of the layout's place: its geocoded code, else its zone's country, else the home
/// zone's.
pub fn place_country(l: &Layout) -> Option<String> {
    match &l.home {
        Some(p) => p
            .country_code
            .clone()
            .or_else(|| zone_country(&p.zone).map(String::from)),
        // The home zone's city when the wall knows it; else the place is the default one
        // (Cairo, as `widgets::home_spot` has it).
        None if crate::geo::place_for_zone(&l.zones.home).is_some() => {
            zone_country(&l.zones.home).map(String::from)
        }
        None => zone_country(vesper_types::DEFAULT_HOME_ZONE).map(String::from),
    }
}

/// The prayer times a layout asks for: at its place, by its method (the place's country's unless
/// it picked one, or a widget's own from before layouts had one), Asr school and high-latitude
/// rule.
pub fn prayer_key(l: &Layout, widget_method: Option<u32>) -> DataKey {
    let at = widgets::home_spot(l);
    let c = &l.calendar;
    DataKey::Prayer {
        at,
        method: widget_method.unwrap_or_else(|| c.method(place_country(l).as_deref())),
        school: c.prayer.school.param(),
        latitude: c.prayer.high_latitude.param(at.lat()),
    }
}

/// The countries a layout shows holidays for: its own list, else its place's country.
pub fn holiday_countries(l: &Layout) -> Vec<String> {
    match &l.calendar.holidays.countries {
        Some(list) => list.clone(),
        None => place_country(l).into_iter().collect(),
    }
}

/// What the layout's holidays need read: each country's public holidays, the Islamic days.
/// Christian days are worked out and market closures are curated, so they need nothing.
pub fn holiday_keys(l: &Layout) -> Vec<DataKey> {
    let h = &l.calendar.holidays;
    let mut out = Vec::new();
    if h.public {
        out.extend(
            holiday_countries(l)
                .into_iter()
                .map(|country| DataKey::Holidays { country }),
        );
    }
    if h.islamic {
        out.push(DataKey::IslamicHolidays);
    }
    out
}

/// One moment of the sun's day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunEvent {
    pub name: &'static str,
    /// Unix seconds.
    pub at: f64,
}

/// The sun's day from `start` (a local midnight): dawn, sunrise, the evening's golden hour,
/// sunset and dusk, those that happen, in order. The last of them can fall after the next
/// midnight (a northern June).
pub fn sun_events(start: f64, lat: f64, lon: f64) -> Vec<SunEvent> {
    let sd = astro::sun_day(start, lat, lon);
    let (dawn, dusk) = astro::crossings(sd.noon, lat, lon, TWILIGHT);
    let (_, golden) = astro::crossings(sd.noon, lat, lon, GOLDEN);
    [
        ("Dawn", dawn),
        ("Sunrise", sd.sunrise),
        ("Golden hour", golden),
        ("Sunset", sd.sunset),
        ("Dusk", dusk),
    ]
    .into_iter()
    .filter_map(|(name, at)| at.map(|at| SunEvent { name, at }))
    .collect()
}

/// The local midnights that start yesterday, today and tomorrow.
fn days_around(now: f64, tz: Tz) -> [f64; 3] {
    let today = timez::day_start(now, tz);
    [
        timez::day_start(today - 12.0 * 3600.0, tz),
        today,
        timez::day_start(today + 36.0 * 3600.0, tz),
    ]
}

/// The local midnight that starts the sun's day the wall tells at `now`: today's, or yesterday's
/// for the minutes its sunset or dusk is still to come after midnight.
pub fn sun_start(now: f64, tz: Tz, lat: f64, lon: f64) -> f64 {
    let [yesterday, today, _] = days_around(now, tz);
    match sun_events(yesterday, lat, lon).last() {
        Some(e) if e.at > now => yesterday,
        _ => today,
    }
}

/// The sun's moments between `from` and `to`, whichever day they belong to, in order.
pub fn sun_events_between(from: f64, to: f64, tz: Tz, lat: f64, lon: f64) -> Vec<SunEvent> {
    days_around(from, tz)
        .into_iter()
        .flat_map(|start| sun_events(start, lat, lon))
        .filter(|e| e.at >= from && e.at < to)
        .collect()
}

/// The next of sunrise, golden hour and sunset after `now`, up to tomorrow's; `None` in a polar
/// day or night with none of them coming.
pub fn next_sun(now: f64, tz: Tz, lat: f64, lon: f64) -> Option<SunEvent> {
    days_around(now, tz).into_iter().find_map(|start| {
        sun_events(start, lat, lon)
            .into_iter()
            .find(|e| matches!(e.name, "Sunrise" | "Golden hour" | "Sunset") && e.at > now)
    })
}

/// Seconds of daylight left, while the sun is up and will set.
pub fn daylight_left(now: f64, tz: Tz, lat: f64, lon: f64) -> Option<f64> {
    if astro::solar_elevation(now, lat, lon) < astro::HORIZON {
        return None;
    }
    days_around(now, tz).into_iter().find_map(|start| {
        let sd = astro::sun_day(start, lat, lon);
        let risen = sd.sunrise.is_none_or(|rise| rise <= now);
        let left = sd.sunset? - now;
        (risen && left > 0.0 && left <= 86400.0).then_some(left)
    })
}
