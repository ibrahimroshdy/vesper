//! Sun and moon. Low-precision almanac formulae (Astronomical Almanac / Meeus):
//! the sun to ~0.01°, the moon's phase to well under an hour — far inside what
//! a wall almanac needs, and fully offline.

const RAD: f64 = std::f64::consts::PI / 180.0;

/// Days since J2000.0 (2000-01-01 12:00 TT, treated as UTC) for a unix time.
fn days_since_j2000(unix: f64) -> f64 {
    unix / 86400.0 + 2440587.5 - 2451545.0
}

fn norm360(x: f64) -> f64 {
    x.rem_euclid(360.0)
}

/// Where the sun is directly overhead: declination (= latitude) and longitude,
/// in degrees, east positive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Subsolar {
    pub lat: f64,
    pub lon: f64,
}

pub fn subsolar(unix: f64) -> Subsolar {
    let n = days_since_j2000(unix);
    let l = norm360(280.460 + 0.9856474 * n);
    let g = norm360(357.528 + 0.9856003 * n) * RAD;
    let lambda = (l + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()) * RAD;
    let eps = (23.439 - 0.0000004 * n) * RAD;
    let dec = (eps.sin() * lambda.sin()).asin();
    let ra = (eps.cos() * lambda.sin()).atan2(lambda.cos());
    let gmst = norm360(280.46061837 + 360.98564736629 * n);
    let lon = (ra / RAD - gmst + 540.0).rem_euclid(360.0) - 180.0;
    Subsolar {
        lat: dec / RAD,
        lon,
    }
}

/// Solar elevation above the horizon, degrees, at a place and instant.
pub fn solar_elevation(unix: f64, lat: f64, lon: f64) -> f64 {
    let s = subsolar(unix);
    let h = (lon - s.lon) * RAD;
    let sin_alt =
        (lat * RAD).sin() * (s.lat * RAD).sin() + (lat * RAD).cos() * (s.lat * RAD).cos() * h.cos();
    sin_alt.clamp(-1.0, 1.0).asin() / RAD
}

/// Standard sunrise/sunset altitude: the sun's upper limb plus refraction.
pub const HORIZON: f64 = -0.833;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunDay {
    /// Unix seconds of the first upward / downward horizon crossing in the window.
    pub sunrise: Option<f64>,
    pub sunset: Option<f64>,
    /// Instant of highest elevation in the window, and that elevation.
    pub noon: f64,
    pub noon_elevation: f64,
}

/// Scan a 24 h window starting at `start` (unix seconds) at one-minute steps,
/// linearly interpolating each crossing. The caller owns the day boundary
/// (a Cairo day starts at Cairo midnight, not UTC).
pub fn sun_day(start: f64, lat: f64, lon: f64) -> SunDay {
    let mut sunrise = None;
    let mut sunset = None;
    let mut best = (start, f64::MIN);
    let mut prev = solar_elevation(start, lat, lon) - HORIZON;
    for m in 1..=1440 {
        let t = start + m as f64 * 60.0;
        let e = solar_elevation(t, lat, lon);
        let r = e - HORIZON;
        if e > best.1 {
            best = (t, e);
        }
        if prev < 0.0 && r >= 0.0 && sunrise.is_none() {
            sunrise = Some(t - 60.0 * r / (r - prev));
        }
        if prev >= 0.0 && r < 0.0 && sunset.is_none() {
            sunset = Some(t - 60.0 * r / (r - prev));
        }
        prev = r;
    }
    SunDay {
        sunrise,
        sunset,
        noon: best.0,
        noon_elevation: best.1,
    }
}

/// When the sun climbs past `elev` degrees and when it sinks below it again, in the day from
/// `start` (a local midnight), to the minute and interpolated: the first of each. `None` where it
/// never crosses that day (polar day or night, or a twilight that never ends).
pub fn crossings(start: f64, lat: f64, lon: f64, elev: f64) -> (Option<f64>, Option<f64>) {
    let (mut up, mut down) = (None, None);
    let mut prev = solar_elevation(start, lat, lon) - elev;
    for m in 1..=1440 {
        let t = start + m as f64 * 60.0;
        let r = solar_elevation(t, lat, lon) - elev;
        if prev < 0.0 && r >= 0.0 && up.is_none() {
            up = Some(t - 60.0 * r / (r - prev));
        }
        if prev >= 0.0 && r < 0.0 && down.is_none() {
            down = Some(t - 60.0 * r / (r - prev));
        }
        prev = r;
    }
    (up, down)
}

/// Where it is darker than `elev` degrees, as a boundary over longitude: for each longitude
/// (-180..=180 step `step`) the latitude of the sun-elevation = `elev` line, plus whether the dark
/// side lies to the south of it. Handles whole meridians that are entirely lit or dark.
pub fn night_boundary(unix: f64, elev: f64, step: f64) -> (Vec<(f32, f32)>, bool) {
    let sun = subsolar(unix);
    let (d, se) = (sun.lat * RAD, (elev * RAD).sin());
    let dark_south = sun.lat >= 0.0;
    let mut out = Vec::new();
    let mut lon = -180.0;
    while lon <= 180.0 + 1e-9 {
        let dl = (lon - sun.lon) * RAD;
        let (a, b) = (d.sin(), d.cos() * dl.cos());
        let r = a.hypot(b);
        // The solution of sinφ sinδ + cosφ cosδ cosΔ = sin(elev) that lies on the globe, if any.
        let crossing = if r < 1e-9 || se.abs() > r {
            None
        } else {
            let base = (se / r).asin();
            let phi_a = base - b.atan2(a);
            let phi_b = std::f64::consts::PI - base - b.atan2(a);
            let norm = |p: f64| {
                ((p + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI)
                    / RAD
            };
            let ok = |p: f64| p.abs() <= 90.0 && (solar_elevation(unix, p, lon) - elev).abs() < 0.5;
            [norm(phi_a), norm(phi_b)].into_iter().find(|p| ok(*p))
        };
        let lat = match crossing {
            Some(l) => l,
            None => {
                // The line never crosses this meridian: all of it is lit, or all dark.
                let lit = solar_elevation(unix, 0.0, lon) > elev;
                match (lit, dark_south) {
                    (true, true) => -90.0,
                    (true, false) => 90.0,
                    (false, true) => 90.0,
                    (false, false) => -90.0,
                }
            }
        };
        out.push((lon as f32, lat as f32));
        lon += step;
    }
    (out, dark_south)
}

/// The moon as seen today.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moon {
    /// Elongation of the moon from the sun, 0..360°. 0 = new, 180 = full.
    pub elongation: f64,
    /// Lit fraction of the disc, 0..1.
    pub illumination: f64,
    /// True between new and full.
    pub waxing: bool,
    /// Age in days since the last new moon (approximate, from the elongation).
    pub age_days: f64,
}

pub fn moon(unix: f64) -> Moon {
    let n = days_since_j2000(unix);
    // Mean elements, degrees (Meeus ch. 47, truncated to the dominant terms).
    let lp = norm360(218.3164477 + 13.17639648 * n); // mean longitude
    let d = norm360(297.8501921 + 12.19074912 * n) * RAD; // mean elongation
    let m = norm360(357.5291092 + 0.98560028 * n) * RAD; // sun anomaly
    let mp = norm360(134.9633964 + 13.06499295 * n) * RAD; // moon anomaly
    let f = norm360(93.272095 + 13.22935 * n) * RAD; // argument of latitude
    let lon_moon = lp
        + 6.288774 * mp.sin()
        + 1.274027 * (2.0 * d - mp).sin()
        + 0.658314 * (2.0 * d).sin()
        + 0.213618 * (2.0 * mp).sin()
        - 0.185116 * m.sin()
        - 0.114332 * (2.0 * f).sin()
        + 0.058793 * (2.0 * d - 2.0 * mp).sin()
        + 0.057066 * (2.0 * d - m - mp).sin()
        + 0.053322 * (2.0 * d + mp).sin()
        + 0.045758 * (2.0 * d - m).sin();
    let lon_sun = {
        let l = norm360(280.460 + 0.9856474 * n);
        let g = norm360(357.528 + 0.9856003 * n) * RAD;
        l + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()
    };
    let elongation = norm360(lon_moon - lon_sun);
    Moon {
        elongation,
        illumination: (1.0 - (elongation * RAD).cos()) / 2.0,
        waxing: elongation < 180.0,
        age_days: elongation / 360.0 * 29.530588853,
    }
}

/// The next instant after `from` (unix seconds) at which the moon's elongation
/// crosses `target` degrees (0 = new, 90 = first quarter, 180 = full, 270 = last
/// quarter). Scans hourly for up to 32 days, then refines to the minute.
pub fn next_phase(from: f64, target: f64) -> Option<f64> {
    let diff = |t: f64| (moon(t).elongation - target + 540.0).rem_euclid(360.0) - 180.0;
    let mut t = from;
    let mut prev = diff(t);
    for _ in 0..(32 * 24) {
        let nt = t + 3600.0;
        let d = diff(nt);
        // A crossing is a sign change of the wrapped difference, not the +180 wrap itself.
        if prev < 0.0 && d >= 0.0 && (d - prev).abs() < 90.0 {
            let (mut lo, mut hi) = (t, nt);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if diff(mid) < 0.0 {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            return Some((lo + hi) / 2.0);
        }
        prev = d;
        t = nt;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAIRO: (f64, f64) = (30.05, 31.23);

    /// 2026-06-21 12:00 UTC-ish: solar noon at Cairo on the solstice is
    /// 90 - lat + 23.44 = 83.4°.
    #[test]
    fn solstice_noon_elevation_in_cairo() {
        let day = sun_day(utc(2026, 6, 20, 21, 0), CAIRO.0, CAIRO.1);
        assert!(
            (day.noon_elevation - 83.4).abs() < 0.3,
            "{}",
            day.noon_elevation
        );
    }

    #[test]
    fn equinox_noon_elevation_is_colatitude() {
        let day = sun_day(utc(2026, 3, 19, 21, 0), CAIRO.0, CAIRO.1);
        assert!(
            (day.noon_elevation - (90.0 - CAIRO.0)).abs() < 0.6,
            "{}",
            day.noon_elevation
        );
    }

    /// Aladhan (Egyptian method) published Maghrib 18:17 Cairo time (UTC+3 in
    /// DST) for 2026-10-22; Maghrib is sunset itself, so ours must be within 4 min.
    #[test]
    fn sunset_matches_published_maghrib() {
        let day = sun_day(utc(2026, 10, 21, 21, 0), CAIRO.0, CAIRO.1);
        let sunset = day.sunset.expect("sunset");
        let published = utc(2026, 10, 22, 15, 17);
        assert!(
            (sunset - published).abs() < 4.0 * 60.0,
            "off by {}s",
            sunset - published
        );
    }

    #[test]
    fn polar_night_has_no_sunrise() {
        let day = sun_day(utc(2026, 12, 21, 0, 0), 80.0, 0.0);
        assert!(day.sunrise.is_none() && day.sunset.is_none());
    }

    #[test]
    fn subsolar_point_at_noon_utc_on_the_march_equinox_is_near_the_equator_and_prime_meridian() {
        let s = subsolar(utc(2026, 3, 20, 12, 0));
        assert!(s.lat.abs() < 1.0 && s.lon.abs() < 4.0, "{s:?}");
    }

    /// Anchors: new moon 2000-01-06 18:14 UTC, total solar eclipses 2017-08-21
    /// 18:25 and 2024-04-08 18:17 UTC; full moon (total lunar eclipse peak)
    /// 2022-11-08 11:00 UTC.
    #[test]
    fn moon_is_new_at_known_new_moons() {
        for t in [
            utc(2000, 1, 6, 18, 14),
            utc(2017, 8, 21, 18, 25),
            utc(2024, 4, 8, 18, 17),
        ] {
            let m = moon(t);
            assert!(m.illumination < 0.005, "illumination {}", m.illumination);
        }
    }

    #[test]
    fn moon_is_full_at_a_known_full_moon() {
        let m = moon(utc(2022, 11, 8, 11, 0));
        assert!(m.illumination > 0.995, "illumination {}", m.illumination);
    }

    #[test]
    fn waxing_flag_flips_at_full() {
        assert!(moon(utc(2022, 11, 1, 0, 0)).waxing);
        assert!(!moon(utc(2022, 11, 15, 0, 0)).waxing);
    }

    #[test]
    fn next_full_moon_from_a_week_before_the_2022_eclipse() {
        let t = next_phase(utc(2022, 11, 1, 0, 0), 180.0).expect("a full moon");
        assert!(
            (t - utc(2022, 11, 8, 11, 0)).abs() < 3.0 * 3600.0,
            "off by {} h",
            (t - utc(2022, 11, 8, 11, 0)) / 3600.0
        );
    }

    #[test]
    fn next_new_moon_from_the_2024_eclipse_is_a_month_later() {
        let t = next_phase(utc(2024, 4, 9, 0, 0), 0.0).expect("a new moon");
        let days = (t - utc(2024, 4, 8, 18, 17)) / 86400.0;
        assert!((29.0..30.0).contains(&days), "{days}");
    }

    #[test]
    fn the_night_boundary_has_the_sun_side_lit_and_the_far_side_dark() {
        let t = utc(2026, 3, 20, 12, 0); // sun over (0, 0)
        let (pts, _) = night_boundary(t, 0.0, 10.0);
        // At the sub-solar meridian the sun is up even at the equator, so the dark edge is at a pole.
        let at0 = pts.iter().find(|p| p.0 == 0.0).unwrap().1.abs();
        assert!(at0 > 80.0, "{at0}");
        // 180 degrees away it is night at the equator: the edge must be a real latitude near a pole too
        // (equinox terminator is a meridian), and 90 degrees away the line crosses the equator.
        let (pts, _) = night_boundary(utc(2026, 6, 21, 12, 0), 0.0, 10.0);
        let at180 = pts.iter().find(|p| p.0 == 180.0).unwrap().1;
        assert!(
            solar_elevation(utc(2026, 6, 21, 12, 0), at180 as f64, 180.0).abs() < 1.0
                || at180.abs() >= 89.0,
            "{at180}"
        );
    }

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> f64 {
        use chrono::TimeZone;
        chrono::Utc
            .with_ymd_and_hms(y, mo, d, h, mi, 0)
            .unwrap()
            .timestamp() as f64
    }
}
