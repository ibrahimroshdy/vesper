//! The choices the panel's editor offers, read from the same code the wall draws with (plan C4):
//! the templates and their regions, the built-in screens with the widget in each region, every
//! widget with its options and the posters it reads on per size (all from vesper-core's widget
//! registry), and the layout-wide choices: poster colours and calendar marker colours (day and
//! night, from the palette), date and clock formats with today's date as the example,
//! temperature units, themes, every IANA zone, display depths.

use chrono_tz::Tz;
use serde_json::{json, Value};
use vesper_core::format;
use vesper_core::palette::{Palette, Rgb, Theme};
use vesper_core::scene::Screen;
use vesper_core::timez;
use vesper_core::widgets as registry;
use vesper_types::{
    ClockFormat, DateFormat, MarkerColour, Poster, TempUnit, DEFAULT_DWELL_SECS, MAX_DWELL_SECS,
    MAX_TICKERS, MIN_DWELL_SECS, SCREENS,
};

fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

fn ser<T: serde::Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// The catalog at `now` (unix seconds), examples written for the clock in `home`.
pub fn catalog(now: f64, home: Tz) -> Value {
    let day = Palette::at(Theme::Day.elevation(0.0));
    let night = Palette::at(Theme::Night.elevation(0.0));
    let l = timez::local(now, home);
    // Which posters each screen can wear, by screen id.
    let screen_posters: serde_json::Map<String, Value> = SCREENS
        .iter()
        .map(|s| {
            let fits: Vec<&str> = Poster::ALL
                .iter()
                .filter(|p| p.fits(s))
                .map(|p| p.id())
                .collect();
            (s.to_string(), json!(fits))
        })
        .collect();
    let posters: Vec<Value> = Poster::ALL
        .iter()
        .map(
            |p| json!({ "id": p.id(), "day": hex(day.poster(*p)), "night": hex(night.poster(*p)) }),
        )
        .collect();
    // The calendar feeds' marker colours (W18), always drawn on black: the panel's swatches.
    let markers: Vec<Value> = MarkerColour::ALL
        .iter()
        .map(
            |m| json!({ "id": m.id(), "day": hex(day.marker(*m)), "night": hex(night.marker(*m)) }),
        )
        .collect();
    let dates: Vec<Value> = [
        DateFormat::WeekdayDayMonth,
        DateFormat::DayMonthYear,
        DateFormat::MonthDayYear,
        DateFormat::Iso,
        DateFormat::DayMonYear,
        DateFormat::MonthDaySlash,
        DateFormat::DayMonthDot,
    ]
    .into_iter()
    .map(|f| json!({ "id": ser(f), "example": format::long_date(f, &l), "short": format::short_date(f, &l) }))
    .collect();
    let clock_examples: serde_json::Map<String, Value> = [ClockFormat::H24, ClockFormat::H12]
        .into_iter()
        .map(|f| {
            (
                ser(f).as_str().unwrap_or_default().to_owned(),
                json!(format::local_hm(f, &l)),
            )
        })
        .collect();
    let zones: Vec<&str> = chrono_tz::TZ_VARIANTS.iter().map(|z| z.name()).collect();
    let mut c = registry_part();
    let extra = json!({
        "screenPosters": screen_posters,
        "posters": posters,
        "markerColours": markers,
        "dateFormats": dates,
        "clockFormats": [ser(ClockFormat::H24), ser(ClockFormat::H12)],
        "clockExamples": clock_examples,
        "temperatureUnits": [ser(TempUnit::C), ser(TempUnit::F)],
        "themes": ["auto", "day", "night", "deep"],
        "zones": zones,
        "depths": ["rgb", "rgb565", "gray", "bw", "three-colour"],
        "dwell": { "min": MIN_DWELL_SECS, "max": MAX_DWELL_SECS, "default": DEFAULT_DWELL_SECS },
        "maxTickers": MAX_TICKERS,
        "datePresets": date_presets(&l),
        "timePresets": time_presets(&l),
    });
    if let (Some(c), Value::Object(extra)) = (c.as_object_mut(), extra) {
        c.extend(extra);
    }
    c
}

/// The dates the owner picks by example (spec "Date and time and the top bar"): each a pattern,
/// a weekday and a year, written out for today by the wall's own `format::date_line`.
pub fn date_presets(l: &timez::Local) -> Vec<Value> {
    use vesper_types::WeekdayStyle::{Full, Off, Short};
    use DateFormat::*;
    [
        ("long-weekday", WeekdayDayMonth, Full, true),
        ("short-weekday", DayMonYear, Short, true),
        ("long", WeekdayDayMonth, Off, true),
        ("long-no-year", WeekdayDayMonth, Off, false),
        ("short-no-year", DayMonYear, Off, false),
        ("day-month-year", DayMonthYear, Off, true),
        ("month-day-year", MonthDaySlash, Off, true),
        ("iso", Iso, Off, true),
        ("dots", DayMonthDot, Off, true),
        ("us-weekday", MonthDayYear, Full, false),
    ]
    .into_iter()
    .map(|(id, date, weekday, year)| {
        let style = format::DateStyle { date, weekday, year };
        json!({ "id": id, "date": ser(date), "weekday": ser(weekday), "year": year, "example": format::date_line(style, l) })
    })
    .collect()
}

/// The times the owner picks by example: a clock, seconds or not, and the case of AM and PM.
pub fn time_presets(l: &timez::Local) -> Vec<Value> {
    use vesper_types::MeridiemCase::{Lower, Upper};
    [
        ("24h", ClockFormat::H24, false, Upper),
        ("24h-seconds", ClockFormat::H24, true, Upper),
        ("12h", ClockFormat::H12, false, Upper),
        ("12h-seconds", ClockFormat::H12, true, Upper),
        ("12h-lower", ClockFormat::H12, false, Lower),
    ]
    .into_iter()
    .map(|(id, clock, seconds, meridiem)| {
        let c = format::Clocking {
            clock,
            meridiem,
            leading_zero: None,
        };
        let example = if seconds {
            format::hms(c, l)
        } else {
            format::local_hm(c, l)
        };
        json!({ "id": id, "clock": ser(clock), "seconds": seconds, "meridiem": ser(meridiem), "example": example })
    })
    .collect()
}

/// What the panel's "Your calendar" section offers (spec 2026-11-12-vesper-your-calendar): the
/// prayer methods by Aladhan id with their full names, the method each country takes when the
/// layout does not pick one (`methodDefault` for the rest), the countries by code with their
/// names and the country of every zone (the tz database), the widgets that can stand in for the
/// prayer card on NOW and on SKY, and the years each exchange's closures are curated for.
pub fn calendar_part() -> Value {
    let methods: Vec<Value> = vesper_core::scene::prayer_methods()
        .into_iter()
        .map(|c| json!({ "id": c.id.parse::<u32>().unwrap_or(0), "label": c.label, "name": c.example }))
        .collect();
    let by_country: serde_json::Map<String, Value> = ["EG", "US", "CA", "SA", "TR"]
        .iter()
        .map(|c| {
            (
                c.to_string(),
                json!(vesper_types::method_for_country(Some(c))),
            )
        })
        .collect();
    let countries: Vec<Value> = vesper_core::calendar::countries()
        .iter()
        .map(|(code, name)| json!({ "code": code, "name": name }))
        .collect();
    let zones: serde_json::Map<String, Value> = vesper_core::calendar::zone_countries()
        .iter()
        .map(|(z, c)| (z.to_string(), json!(c)))
        .collect();
    json!({
        "methods": methods,
        "methodByCountry": by_country,
        "methodDefault": vesper_types::MWL,
        "highLatitude": vesper_types::HIGH_LATITUDE,
        "countries": countries,
        "zoneCountries": zones,
        "maxCountries": vesper_types::MAX_HOLIDAY_COUNTRIES,
        "instead": {
            "now": registry::instead_choices("now"),
            "sky": registry::instead_choices("sky"),
        },
        "closures": crate::widgets::holidays::closure_years(),
    })
}

/// The built-in screens: `{ id, name, template, custom: false, regions: { <region>: { kind,
/// options } } }`, options left to the widget's defaults.
fn screens() -> Vec<Value> {
    SCREENS
        .iter()
        .filter_map(|id| {
            let (template, regions) = registry::screen_defaults(id)?;
            let regions: serde_json::Map<String, Value> = regions
                .into_iter()
                .map(|(r, (kind, options))| {
                    (r.to_owned(), json!({ "kind": kind, "options": options }))
                })
                .collect();
            Some(json!({
                "id": id,
                "name": Screen::from_id(id).map(Screen::name).unwrap_or(id),
                "template": template,
                "custom": false,
                "regions": regions,
            }))
        })
        .collect()
}

/// Every widget: `{ kind, name, icon, sizes, options, fits }`, `fits` naming per size class it
/// draws in the posters it clears its contrast floors on.
fn widgets() -> Vec<Value> {
    registry::widgets()
        .iter()
        .map(|w| {
            let fits: serde_json::Map<String, Value> = w
                .sizes()
                .iter()
                .map(|size| {
                    let ok: Vec<&str> = Poster::ALL
                        .iter()
                        .filter(|p| w.fits(*size, **p))
                        .map(|p| p.id())
                        .collect();
                    (size.id().to_owned(), json!(ok))
                })
                .collect();
            json!({
                "kind": w.kind(),
                "name": w.name(),
                "icon": w.icon(),
                "sizes": w.sizes(),
                "options": w.options(),
                "fits": fits,
            })
        })
        .collect()
}

/// The part of the catalog the panel draws its editor from and that does not move with the
/// clock: templates, built-in screens, widgets and what "Your calendar" offers. Committed as `fixtures/hub/catalog.json` so
/// the panel's tests run against what the hub serves (`web/src/lib/hub-catalog.test.ts`).
pub fn registry_part() -> Value {
    json!({
        "templates": registry::templates(),
        "screens": screens(),
        "widgets": widgets(),
        "calendar": calendar_part(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `fixtures/hub/catalog.json` is the registry's catalog, byte for byte; a widget change
    /// re-blesses it: `VESPER_BLESS=1 cargo test -p vesper-server committed_catalog`.
    #[test]
    fn the_committed_catalog_is_the_registrys() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/hub/catalog.json");
        let now = format!(
            "{}\n",
            serde_json::to_string_pretty(&registry_part()).unwrap()
        );
        if std::env::var("VESPER_BLESS").is_ok() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &now).unwrap();
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            committed == now,
            "fixtures/hub/catalog.json differs from the registry; re-bless it with \
             VESPER_BLESS=1 cargo test -p vesper-server committed_catalog"
        );
    }

    #[test]
    fn the_catalog_reads_the_palette_and_writes_todays_date() {
        // 2026-11-11 12:05 UTC, 14:05 in Cairo.
        let c = catalog(1_794_398_700.0, chrono_tz::Africa::Cairo);
        assert_eq!(
            c["posters"][0],
            json!({ "id": "yellow", "day": "#FFD400", "night": "#7A4F00" })
        );
        assert_eq!(
            c["markerColours"][0],
            json!({ "id": "blue", "day": "#4C8DFF", "night": "#7393D2" })
        );
        assert_eq!(c["markerColours"].as_array().unwrap().len(), 8);
        assert_eq!(c["screens"][5]["id"], "markets");
        assert_eq!(c["screenPosters"]["homelab"], json!([]));
        assert_eq!(c["screenPosters"]["world"], json!(["blue"]));
        assert_eq!(
            c["dateFormats"][0],
            json!({ "id": "weekday-day-month", "example": "11 November 2026", "short": "11 Nov" })
        );
        assert_eq!(c["dateFormats"][3]["example"], "2026-11-11");
        assert_eq!(c["dateFormats"][6]["example"], "11.11.2026");
        // The owner's examples, written for today (a Wednesday).
        let presets: Vec<&str> = c["datePresets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["example"].as_str().unwrap())
            .collect();
        assert_eq!(
            presets,
            [
                "Wednesday 11 November 2026",
                "Wed 11 Nov 2026",
                "11 November 2026",
                "11 November",
                "11 Nov",
                "11/11/2026",
                "11/11/2026",
                "2026-11-11",
                "11.11.2026",
                "Wednesday, November 11"
            ]
        );
        let times: Vec<&str> = c["timePresets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["example"].as_str().unwrap())
            .collect();
        assert_eq!(times[1..], ["14:05:00", "2:05 PM", "2:05:00 PM", "2:05 pm"]);
        assert_eq!(c["clockFormats"], json!(["24h", "12h"]));
        assert_eq!(
            c["clockExamples"],
            json!({ "24h": "14:05", "12h": "2:05 PM" })
        );
        assert_eq!(c["temperatureUnits"], json!(["c", "f"]));
        let zones = c["zones"].as_array().unwrap();
        assert!(zones.len() > 300);
        assert!(zones.contains(&json!("Africa/Cairo")));
        assert_eq!(c["depths"][4], "three-colour");
        assert_eq!(c["dwell"], json!({ "min": 8, "max": 60, "default": 14 }));
        assert!(!c.to_string().contains('\u{b7}'));
    }

    #[test]
    fn templates_come_from_the_registry_with_their_regions_in_design_units() {
        let c = catalog(1_794_398_700.0, chrono_tz::Africa::Cairo);
        let t = c["templates"].as_array().unwrap();
        assert_eq!(t.len(), vesper_core::widgets::templates().len());
        let weather = t.iter().find(|t| t["id"] == "weather").unwrap();
        assert_eq!(
            weather["regions"][1],
            json!({ "id": "tiles", "x": 672.0, "y": 88.0, "w": 586.0, "h": 440.0, "size": "L" })
        );
        for id in ["hero", "hero-3", "grid-2x2", "board-4x2"] {
            assert!(t.iter().any(|t| t["id"] == id), "{id}");
        }
        assert!(weather.get("defaults").is_none() && weather["regions"][0].get("after").is_none());
    }

    #[test]
    fn screens_are_the_built_in_ones_with_their_template_and_default_widgets() {
        let c = catalog(1_794_398_700.0, chrono_tz::Africa::Cairo);
        let s = c["screens"].as_array().unwrap();
        let ids: Vec<&str> = s.iter().map(|s| s["id"].as_str().unwrap()).collect();
        assert_eq!(ids, SCREENS);
        let weather = &s[4];
        assert_eq!(
            (&weather["name"], &weather["template"], &weather["custom"]),
            (&json!("WEATHER"), &json!("weather"), &json!(false))
        );
        assert_eq!(
            weather["regions"]["tiles"],
            json!({ "kind": "weather-tiles", "options": {} })
        );
        assert_eq!(s[5]["regions"]["hero"]["kind"], "ticker-board");
    }

    #[test]
    fn widgets_carry_their_options_sizes_and_the_posters_that_fit_each_size() {
        let c = catalog(1_794_398_700.0, chrono_tz::Africa::Cairo);
        let w = c["widgets"].as_array().unwrap();
        assert_eq!(w.len(), vesper_core::widgets::widgets().len());
        for x in w {
            let kind = x["kind"].as_str().unwrap();
            let real = vesper_core::widgets::widget(kind).unwrap();
            assert_eq!(x["name"], real.name());
            assert_eq!(x["icon"], real.icon());
            assert_eq!(x["sizes"], json!(real.sizes()));
            assert_eq!(x["options"], json!(real.options()), "{kind}");
            for size in real.sizes() {
                let want: Vec<&str> = Poster::ALL
                    .iter()
                    .filter(|p| real.fits(*size, **p))
                    .map(|p| p.id())
                    .collect();
                assert_eq!(x["fits"][size.id()], json!(want), "{kind} {}", size.id());
            }
            assert_eq!(
                x["fits"].as_object().unwrap().len(),
                real.sizes().len(),
                "{kind}: a size it does not draw in has no posters"
            );
        }
        let tiles = w.iter().find(|x| x["kind"] == "weather-tiles").unwrap();
        assert!(tiles["options"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["type"].is_string()));
    }
}
