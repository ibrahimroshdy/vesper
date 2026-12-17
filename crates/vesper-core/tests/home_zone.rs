//! A hub whose config names only a zone: the wall stands in that zone's city, wherever it is,
//! and in no city at all when the zone has none. Never in another zone's city.
use vesper_core::scene::{Model, Renderer, Screen, TextBox};
use vesper_core::widgets::{self, fresh_layout};
use vesper_core::{astro, calendar, format, geo, timez};
use vesper_types::{DataKey, Layout, Rhythm, WidgetSet};

fn t(iso: &str) -> f64 {
    timez::parse_iso(iso).unwrap()
}

fn render(l: &Layout, w: &WidgetSet, s: Screen, now: f64, scale: f32) -> Vec<TextBox> {
    let mut m = Model::new(now, l, w);
    m.rev = 1;
    m.pin = Some(s);
    let mut r = Renderer::with_scale(1280, 800, scale);
    r.record_text(true);
    r.render(&m);
    r.drawn_boxes().to_vec()
}

/// What is printed between the top bar and the tabs.
fn words(b: &[TextBox]) -> Vec<String> {
    b.iter()
        .filter(|t| t.region.is_some() || (88.0..738.0).contains(&t.y))
        .map(|t| t.text.clone())
        .collect()
}

#[test]
fn every_zone_of_the_tz_database_is_its_own_city() {
    let near = |zone: &str, label: &str, lat: f64, lon: f64| {
        let p = geo::place_for_zone(zone).unwrap_or_else(|| panic!("{zone} has no place"));
        assert_eq!(p.label, label);
        assert!(
            (p.lat - lat).abs() < 0.2 && (p.lon - lon).abs() < 0.2,
            "{p:?}"
        );
    };
    near("Europe/Madrid", "MADRID", 40.42, -3.70);
    near("Pacific/Auckland", "AUCKLAND", -36.85, 174.76);
    near(
        "America/Argentina/Buenos_Aires",
        "BUENOS AIRES",
        -34.60,
        -58.38,
    );
    near("Africa/Cairo", "CAIRO", 30.05, 31.23);
    for (zone, country) in calendar::zone_countries() {
        let p = geo::place_for_zone(zone).unwrap_or_else(|| panic!("{zone} has no place"));
        assert!(p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0, "{zone}: {p:?}");
        assert_eq!(p.label, geo::label_for_zone(zone));
        // Its clock and its place agree: noon by the sun is near noon by the clock.
        let l = timez::local(t("2026-01-15T12:00:00Z"), timez::zone(zone));
        let hours = (l.offset_min as f64 / 60.0 - p.lon / 15.0).rem_euclid(24.0);
        assert!(!(4.0..=20.0).contains(&hours), "{zone}: {hours:.1} h apart");
        assert_eq!(country.len(), 2, "{zone}");
    }
    for zone in ["UTC", "Etc/UTC", "Etc/GMT+3", "GMT", "Nowhere/City"] {
        assert_eq!(geo::place_for_zone(zone), None, "{zone}");
    }
}

#[test]
fn a_madrid_wall_tells_madrids_sun_and_spains_holidays() {
    let now = t("2026-12-17T11:00:00Z");
    let l = fresh_layout(None, "Europe/Madrid");
    let none = WidgetSet::default();
    let tz = timez::zone("Europe/Madrid");
    let sun = astro::sun_day(timez::day_start(now, tz), 40.4, -3.683);
    let hm = |at: Option<f64>| format::local_hm(l.formats, &timez::local(at.unwrap(), tz));
    let seen = words(&render(&l, &none, Screen::Now, now, 1.0));
    for at in [hm(sun.sunrise), hm(sun.sunset)] {
        assert!(seen.contains(&at), "{at} is not in {seen:?}");
    }
    assert_eq!(calendar::holiday_countries(&l), ["ES"]);
    assert!(
        widgets::needs(&l).iter().any(
            |k| matches!(k, DataKey::Weather { at, .. } if (at.lat() - 40.4).abs() < 0.1
                && (at.lon() + 3.683).abs() < 0.1)
        ),
        "{:?}",
        widgets::needs(&l)
    );
}

#[test]
fn a_zone_with_no_city_says_so_and_shows_no_other_citys_figures() {
    let now = t("2026-12-17T11:00:00Z");
    let none = WidgetSet::default();
    for zone in ["UTC", "Etc/GMT+3"] {
        for rhythm in [Rhythm::Sun, Rhythm::Prayer, Rhythm::Off] {
            let mut l = fresh_layout(None, zone);
            l.calendar.rhythm = rhythm;
            assert_eq!(calendar::place_country(&l), None);
            assert!(calendar::holiday_countries(&l).is_empty());
            let needs = widgets::needs(&l);
            assert!(
                !needs.iter().any(|k| matches!(
                    k,
                    DataKey::Weather { .. } | DataKey::Prayer { .. } | DataKey::Holidays { .. }
                )),
                "{needs:?}"
            );
            for scale in [1.0, 1.15, 1.3] {
                for s in [Screen::Now, Screen::Sky, Screen::Weather] {
                    let seen = words(&render(&l, &none, s, now, scale));
                    assert!(
                        seen.join(" ").contains("No place set"),
                        "{s:?} in {zone} ({rhythm:?}): {seen:?}"
                    );
                    for figure in ["SUNRISE", "Sunrise", "Sunset", "Golden hour", "Dusk"] {
                        assert!(
                            !seen.iter().any(|w| w == figure),
                            "{s:?} in {zone} ({rhythm:?}): {figure} in {seen:?}"
                        );
                    }
                }
                // WORLD and AHEAD draw with no home on the map and no country's days.
                for s in [Screen::World, Screen::Ahead] {
                    let seen = words(&render(&l, &none, s, now, scale));
                    assert!(!seen.join(" ").to_uppercase().contains("CAIRO"), "{seen:?}");
                }
            }
        }
    }
}

/// With no place to take the sun from, the colours still follow the clock: day at noon, night at
/// midnight, in that zone.
#[test]
fn without_a_place_the_colours_follow_the_clock() {
    let l = fresh_layout(None, "Etc/GMT-9");
    let none = WidgetSet::default();
    let field = |iso: &str| {
        let mut m = Model::new(t(iso), &l, &none);
        m.pin = Some(Screen::Sky);
        let mut r = Renderer::new(1280, 800);
        r.render(&m);
        let i = (120 * 1280 + 8) * 4;
        r.rgba()[i..i + 3].to_vec()
    };
    let (noon, midnight) = (field("2026-12-17T03:00:30Z"), field("2026-12-17T15:00:30Z"));
    assert_ne!(noon, midnight);
    assert_eq!(noon, field("2026-12-17T01:00:30Z"), "10:00 is day too");
    assert_eq!(midnight, field("2026-12-17T12:30:30Z"), "21:30 is night");
}

#[test]
fn now_names_a_zones_city_and_leaves_a_bare_offset_alone() {
    let now = t("2026-12-17T11:00:00Z");
    let line = |zone: &str| {
        let mut l = Layout::default();
        l.zones.home = zone.into();
        words(&render(&l, &WidgetSet::default(), Screen::Now, now, 1.0))
            .into_iter()
            .find(|w| w.contains("UTC"))
            .unwrap()
    };
    assert_eq!(
        line("America/Argentina/Buenos_Aires"),
        "Buenos Aires, UTC-3"
    );
    assert_eq!(line("America/New_York"), "New York, UTC-5");
    assert_eq!(line("UTC"), "UTC+0");
    assert_eq!(line("Etc/GMT+3"), "UTC-3");
}
