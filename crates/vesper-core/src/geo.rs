//! Places and the world's coastlines. The coastlines are Natural Earth 110m land (public
//! domain), baked by `tools/bake_coast.py` into rings the renderer fills as smooth continents.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub label: &'static str,
    pub lat: f64,
    pub lon: f64,
}

/// The tz database's `zone.tab` (zone, country, latitude, longitude), baked by
/// `tools/make_countries.py`.
pub(crate) const ZONES: &str = include_str!("../assets/zone-countries.tsv");

/// The city a zone is named for, where the tz database puts it; `None` for a zone that is no
/// city's (UTC, `Etc/GMT+3`) or an old alias. A zone is shared by many cities, so the screen never
/// guesses which one a person means: the 2026-10-18 amendment's CALGARY, SF and ATLANTA were one
/// owner's cities and wrong for everyone else in those zones (superseded 2026-12-06). A layout
/// that wants its own city sets its place.
pub fn place_for_zone(zone: &str) -> Option<Place> {
    let p = |label, lat, lon| Some(Place { label, lat, lon });
    match zone {
        // The first sixteen keep the coordinates every screen has drawn them at.
        "Africa/Cairo" => p("CAIRO", 30.05, 31.23),
        "America/Edmonton" => p("EDMONTON", 53.55, -113.47),
        "America/Toronto" => p("TORONTO", 43.65, -79.38),
        "America/Los_Angeles" => p("LOS ANGELES", 34.05, -118.24),
        "America/New_York" => p("NEW YORK", 40.71, -74.01),
        "America/Chicago" => p("CHICAGO", 41.88, -87.63),
        "America/Denver" => p("DENVER", 39.74, -104.99),
        "Europe/London" => p("LONDON", 51.51, -0.13),
        "Europe/Paris" => p("PARIS", 48.86, 2.35),
        "Europe/Berlin" => p("BERLIN", 52.52, 13.40),
        "Asia/Dubai" => p("DUBAI", 25.20, 55.27),
        "Asia/Riyadh" => p("RIYADH", 24.71, 46.68),
        "Asia/Kolkata" => p("KOLKATA", 22.53, 88.37),
        "Asia/Singapore" => p("SINGAPORE", 1.35, 103.82),
        "Asia/Tokyo" => p("TOKYO", 35.68, 139.69),
        "Australia/Sydney" => p("SYDNEY", -33.87, 151.21),
        _ => zone_cities()
            .binary_search_by_key(&zone, |(z, _)| z)
            .ok()
            .map(|i| zone_cities()[i].1),
    }
}

/// Every zone of `zone.tab` with its city, sorted by zone as the file is.
fn zone_cities() -> &'static [(&'static str, Place)] {
    static T: OnceLock<Vec<(&'static str, Place)>> = OnceLock::new();
    T.get_or_init(|| {
        ZONES
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                let (zone, _country) = (f.next()?, f.next()?);
                let place = Place {
                    // Made once for the life of the program, like the rest of the table.
                    label: city_of(zone).leak(),
                    lat: f.next()?.parse().ok()?,
                    lon: f.next()?.parse().ok()?,
                };
                Some((zone, place))
            })
            .collect()
    })
}

/// "Europe/Madrid" as "MADRID": the zone's last part.
fn city_of(zone: &str) -> String {
    zone.rsplit('/')
        .next()
        .unwrap_or(zone)
        .replace('_', " ")
        .to_uppercase()
}

/// Display label for a zone: the known city, else the last path segment.
pub fn label_for_zone(zone: &str) -> String {
    place_for_zone(zone)
        .map(|p| p.label.to_string())
        .unwrap_or_else(|| city_of(zone))
}

/// Land as closed rings of (lon, lat) degrees; holes are rings too (fill them even-odd).
pub fn coast() -> &'static [Vec<(f32, f32)>] {
    static RINGS: OnceLock<Vec<Vec<(f32, f32)>>> = OnceLock::new();
    RINGS.get_or_init(|| {
        let d: &[u8] = include_bytes!("../assets/coast.bin");
        assert_eq!(&d[0..4], b"VCP1", "coast magic");
        let n = u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize;
        let mut at = 8;
        let mut rings = Vec::with_capacity(n);
        for _ in 0..n {
            let len = u16::from_le_bytes([d[at], d[at + 1]]) as usize;
            at += 2;
            let mut r = Vec::with_capacity(len);
            for _ in 0..len {
                let lon = i16::from_le_bytes([d[at], d[at + 1]]) as f32 / 100.0;
                let lat = i16::from_le_bytes([d[at + 2], d[at + 3]]) as f32 / 100.0;
                r.push((lon, lat));
                at += 4;
            }
            rings.push(r);
        }
        rings
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Even-odd point-in-ring test over every ring: is (lat, lon) on land?
    fn is_land(lat: f64, lon: f64) -> bool {
        let (x, y) = (lon as f32, lat as f32);
        let mut inside = false;
        for r in coast() {
            let mut j = r.len() - 1;
            for i in 0..r.len() {
                let (xi, yi) = r[i];
                let (xj, yj) = r[j];
                if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
        }
        inside
    }

    #[test]
    fn continents_and_oceans() {
        assert!(is_land(30.05, 31.23), "Cairo");
        assert!(is_land(38.0, -98.0), "Kansas");
        assert!(is_land(-25.0, 134.0), "Australia");
        assert!(is_land(-5.0, -60.0), "Amazon");
        assert!(!is_land(0.0, -150.0), "Pacific");
        assert!(!is_land(30.0, -40.0), "Atlantic");
        assert!(!is_land(-20.0, 80.0), "Indian Ocean");
    }

    #[test]
    fn the_atlas_is_plausibly_sized() {
        let rings = coast();
        assert!((60..400).contains(&rings.len()), "{} rings", rings.len());
        let pts: usize = rings.iter().map(Vec::len).sum();
        assert!((3000..40000).contains(&pts), "{pts} points");
    }

    #[test]
    fn a_zone_is_labelled_with_the_city_it_is_named_for() {
        for (zone, city) in [
            ("America/Edmonton", "EDMONTON"),
            ("America/Los_Angeles", "LOS ANGELES"),
            ("America/New_York", "NEW YORK"),
            ("Asia/Kolkata", "KOLKATA"),
            ("Pacific/Auckland", "AUCKLAND"),
        ] {
            assert_eq!(label_for_zone(zone), city, "{zone}");
            // The label is the zone's own city: its last path segment, spaced and upper case.
            let own = zone
                .rsplit('/')
                .next()
                .unwrap()
                .replace('_', " ")
                .to_uppercase();
            assert_eq!(city, own, "{zone}");
        }
    }
}
