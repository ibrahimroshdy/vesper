//! One line, in plain words, saying what a change did to a layout: "MONEY moved before MARKETS",
//! "Dwell on SKY 14 → 20 s", "Theme pinned to night". History shows it beside each version.

use vesper_types::{
    ClockFormat, DateFormat, HighLatitude, Layout, MeridiemCase, Poster, RainUnit, Rhythm, School,
    TempUnit, ThemeChoice, WeekdayStyle, WindUnit,
};

fn screen(id: &str) -> String {
    id.to_ascii_uppercase()
}

fn date_words(f: DateFormat) -> &'static str {
    match f {
        DateFormat::WeekdayDayMonth => "day month year",
        DateFormat::DayMonthYear => "day/month/year",
        DateFormat::MonthDayYear => "month day, year",
        DateFormat::Iso => "year-month-day",
        DateFormat::DayMonYear => "day short month year",
        DateFormat::MonthDaySlash => "month/day/year",
        DateFormat::DayMonthDot => "day.month.year",
    }
}

/// How the order of the items both lists share changed: `None` when it did not, `Some(Some(_))`
/// when one item moved ("X moved before Y", "X moved to the end"), `Some(None)` for a reshuffle.
#[allow(clippy::option_option)]
fn moved(old: &[String], new: &[String], show: impl Fn(&str) -> String) -> Option<Option<String>> {
    let a: Vec<&String> = old.iter().filter(|x| new.contains(x)).collect();
    let b: Vec<&String> = new.iter().filter(|x| old.contains(x)).collect();
    if a == b {
        return None;
    }
    for m in &b {
        let a2: Vec<_> = a.iter().filter(|x| *x != m).collect();
        let b2: Vec<_> = b.iter().filter(|x| *x != m).collect();
        if a2 == b2 {
            let at = b.iter().position(|x| x == m).unwrap();
            return Some(Some(match b.get(at + 1) {
                Some(next) => format!("{} moved before {}", show(m), show(next)),
                None => format!("{} moved to the end", show(m)),
            }));
        }
    }
    Some(None)
}

fn list_changes(
    out: &mut Vec<String>,
    old: &[String],
    new: &[String],
    what: &str,
    show: impl Fn(&str) -> String + Copy,
) {
    for x in new.iter().filter(|x| !old.contains(x)) {
        out.push(format!("{} added to {what}", show(x)));
    }
    for x in old.iter().filter(|x| !new.contains(x)) {
        out.push(format!("{} removed from {what}", show(x)));
    }
    match moved(old, new, show) {
        None => {}
        Some(Some(m)) => out.push(format!("{m} in {what}")),
        Some(None) => out.push(format!("{} reordered", cap_first(what))),
    }
}

fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Every change from `old` to `new`, in the order a reader cares about.
pub fn changes(old: &Layout, new: &Layout) -> Vec<String> {
    let mut out = Vec::new();
    // The rotation: screens added or removed, the order, then each screen's settings.
    let ids = |l: &Layout| {
        l.rotation
            .iter()
            .map(|s| s.screen.clone())
            .collect::<Vec<_>>()
    };
    let (oi, ni) = (ids(old), ids(new));
    for s in ni.iter().filter(|s| !oi.contains(s)) {
        out.push(format!("{} added to the rotation", screen(s)));
    }
    for s in oi.iter().filter(|s| !ni.contains(s)) {
        out.push(format!("{} removed from the rotation", screen(s)));
    }
    match moved(&oi, &ni, screen) {
        None => {}
        Some(Some(m)) => out.push(m),
        Some(None) => out.push("Rotation reordered".into()),
    }
    for n in &new.rotation {
        let Some(o) = old.slot(&n.screen) else {
            continue;
        };
        let name = screen(&n.screen);
        if o.enabled != n.enabled {
            out.push(format!(
                "{name} switched {}",
                if n.enabled { "on" } else { "off" }
            ));
        }
        if o.dwell != n.dwell {
            out.push(format!("Dwell on {name} {} → {} s", o.dwell, n.dwell));
        }
        if o.colour != n.colour {
            out.push(match n.colour {
                Some(c) => format!("{name} colour set to {}", Poster::id(c)),
                None => format!("{name} back to its own colour"),
            });
        }
    }
    if old.theme != new.theme {
        out.push(match new.theme {
            ThemeChoice::Auto => "Theme follows the sun".into(),
            ThemeChoice::Day => "Theme pinned to day".into(),
            ThemeChoice::Night => "Theme pinned to night".into(),
            ThemeChoice::Deep => "Theme pinned to deep".into(),
        });
    }
    let (of, nf) = (old.formats, new.formats);
    if of.date != nf.date {
        out.push(format!("Dates written {}", date_words(nf.date)));
    }
    if of.clock != nf.clock {
        out.push(
            match nf.clock {
                ClockFormat::H24 => "Clock set to 24-hour",
                ClockFormat::H12 => "Clock set to 12-hour",
            }
            .into(),
        );
    }
    if of.weekday != nf.weekday {
        out.push(
            match nf.weekday {
                WeekdayStyle::Off => "Dates without the weekday",
                WeekdayStyle::Short => "Dates with the short weekday",
                WeekdayStyle::Full => "Dates with the weekday",
            }
            .into(),
        );
    }
    if of.year != nf.year {
        out.push(format!(
            "Dates {} the year",
            if nf.year { "with" } else { "without" }
        ));
    }
    if of.seconds != nf.seconds {
        out.push(format!(
            "Clocks {} seconds",
            if nf.seconds { "with" } else { "without" }
        ));
    }
    if of.meridiem != nf.meridiem {
        out.push(
            match nf.meridiem {
                MeridiemCase::Upper => "AM and PM in capitals",
                MeridiemCase::Lower => "am and pm in small letters",
            }
            .into(),
        );
    }
    if of.leading_zero != nf.leading_zero {
        out.push(
            match nf.leading_zero {
                Some(true) => "Hours with a leading zero",
                Some(false) => "Hours without a leading zero",
                None => "Hours as the clock writes them",
            }
            .into(),
        );
    }
    if old.bar != new.bar {
        out.push(bar_words(old, new));
    }
    if of.temperature != nf.temperature {
        out.push(
            match nf.temperature {
                TempUnit::C => "Temperatures in Celsius",
                TempUnit::F => "Temperatures in Fahrenheit",
            }
            .into(),
        );
    }
    if old.home != new.home {
        // The zone comes with the place (the panel writes both), so it is not said again.
        out.push(match &new.home {
            Some(p) => format!("Place set to {}", p.name),
            None => "Place back to the home zone's city".into(),
        });
    } else if old.zones.home != new.zones.home {
        out.push(format!("Home zone set to {}", new.zones.home));
    }
    if old.units.wind != new.units.wind {
        out.push(
            match new.units.wind {
                WindUnit::Kmh => "Wind in km/h",
                WindUnit::Mph => "Wind in mph",
            }
            .into(),
        );
    }
    if old.units.rain != new.units.rain {
        out.push(
            match new.units.rain {
                RainUnit::Mm => "Rain in millimetres",
                RainUnit::In => "Rain in inches",
            }
            .into(),
        );
    }
    // Screens made on the phone, by name.
    for c in &new.custom {
        match old.custom.iter().find(|o| o.id == c.id) {
            None => out.push(format!("Screen {} added", c.name)),
            Some(o) if o.name != c.name => out.push(format!("{} renamed {}", o.name, c.name)),
            Some(o) if o.template != c.template => {
                out.push(format!("{} on another template", c.name))
            }
            Some(_) => {}
        }
    }
    for o in old
        .custom
        .iter()
        .filter(|o| !new.custom.iter().any(|c| c.id == o.id))
    {
        out.push(format!("Screen {} removed", o.name));
    }
    // A screen's widgets or their options (the panel says which; this says where).
    let name_of = |id: &str| {
        new.custom
            .iter()
            .chain(old.custom.iter())
            .find(|c| c.id == id)
            .map(|c| c.name.to_uppercase())
            .unwrap_or_else(|| screen(id))
    };
    let mut ids: Vec<&String> = old.screens.keys().chain(new.screens.keys()).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let gone =
            !new.custom.iter().any(|c| &c.id == id) && old.custom.iter().any(|c| &c.id == id);
        if old.screens.get(id) != new.screens.get(id) && !gone {
            out.push(format!("{} widgets changed", name_of(id)));
        }
    }
    calendar_changes(&mut out, old, new);
    list_changes(
        &mut out,
        &old.zones.strip,
        &new.zones.strip,
        "the world strip",
        |s| s.to_owned(),
    );
    list_changes(&mut out, &old.markets, &new.markets, "MARKETS", |s| {
        s.to_owned()
    });
    list_changes(&mut out, &old.money, &new.money, "MONEY", |s| s.to_owned());
    out
}

/// The top bar's change in one line: the options that changed, by their labels.
fn bar_words(old: &Layout, new: &Layout) -> String {
    use vesper_core::widgets::Widget;
    let opts = vesper_core::scene::TopBar.options();
    let changed: Vec<String> = opts
        .iter()
        .filter(|o| old.bar.get(&o.key) != new.bar.get(&o.key))
        .map(|o| o.label.to_lowercase())
        .collect();
    if changed.is_empty() {
        "Top bar changed".into()
    } else {
        format!("Top bar: {}", changed.join(", "))
    }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

/// Your calendar's changes (spec 2026-11-12-vesper-your-calendar), in the panel's words.
fn calendar_changes(out: &mut Vec<String>, old: &Layout, new: &Layout) {
    let (o, n) = (&old.calendar, &new.calendar);
    if o.rhythm != n.rhythm {
        out.push(
            match n.rhythm {
                Rhythm::Prayer => "Daily rhythm: prayer times",
                Rhythm::Sun => "Daily rhythm: sun times",
                Rhythm::Off => "Daily rhythm off",
            }
            .into(),
        );
    }
    for (on, a, b) in [
        ("NOW", &o.instead.now, &n.instead.now),
        ("SKY", &o.instead.sky, &n.instead.sky),
    ] {
        if a != b {
            let name = vesper_core::widgets::widget(b)
                .map(|w| w.name())
                .unwrap_or(b.as_str());
            out.push(format!("On {on}, {name} instead"));
        }
    }
    if o.prayer.method != n.prayer.method {
        out.push(match n.prayer.method {
            Some(m) => format!("Prayer method {m}"),
            None => "Prayer method from the place's country".into(),
        });
    }
    if o.prayer.school != n.prayer.school {
        out.push(
            match n.prayer.school {
                School::Standard => "Asr standard",
                School::Hanafi => "Asr Hanafi",
            }
            .into(),
        );
    }
    if o.prayer.high_latitude != n.prayer.high_latitude {
        out.push(
            match n.prayer.high_latitude {
                HighLatitude::Auto => "High latitude rule auto",
                HighLatitude::Middle => "High latitude rule: middle of the night",
                HighLatitude::Seventh => "High latitude rule: one seventh",
                HighLatitude::Angle => "High latitude rule: angle based",
            }
            .into(),
        );
    }
    if o.hijri != n.hijri {
        out.push(match n.hijri {
            Some(b) => format!("Hijri date {}", on_off(b)),
            None => "Hijri date follows the rhythm".into(),
        });
    }
    let (oh, nh) = (&o.holidays, &n.holidays);
    if oh.countries != nh.countries {
        match (&oh.countries, &nh.countries) {
            (Some(a), Some(b)) => list_changes(out, a, b, "holiday countries", |s| s.to_owned()),
            (_, Some(b)) => out.push(format!("Holidays for {}", b.join(", "))),
            (_, None) => out.push("Holidays for the place's country".into()),
        }
    }
    for (what, a, b) in [
        ("Public holidays", oh.public, nh.public),
        ("Islamic holidays", oh.islamic, nh.islamic),
        ("Christian holidays", oh.christian, nh.christian),
        ("Market closures", oh.markets, nh.markets),
    ] {
        if a != b {
            out.push(format!("{what} {}", on_off(b)));
        }
    }
}

/// The one-line summary: the first two changes, then how many more.
pub fn summarize(old: &Layout, new: &Layout) -> String {
    let c = changes(old, new);
    match c.len() {
        0 => "No change".into(),
        1 => c[0].clone(),
        2 => format!("{} and {}", c[0], lower_first(&c[1])),
        n => format!(
            "{}, {} and {} more {}",
            c[0],
            lower_first(&c[1]),
            n - 2,
            if n == 3 { "change" } else { "changes" }
        ),
    }
}

/// "Dwell on SKY" stays as it is; "Theme pinned" becomes "theme pinned" mid-sentence. Screen
/// names and tickers (all capitals) are left alone.
fn lower_first(s: &str) -> String {
    let first_word = s.split(' ').next().unwrap_or("");
    if first_word.chars().all(|c| !c.is_lowercase()) {
        return s.to_owned();
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: impl FnOnce(&mut Layout)) -> String {
        let old = Layout::default();
        let mut new = old.clone();
        f(&mut new);
        summarize(&old, &new)
    }

    fn pos(l: &Layout, id: &str) -> usize {
        l.rotation.iter().position(|s| s.screen == id).unwrap()
    }

    #[test]
    fn a_reorder_names_the_screen_that_moved_and_where() {
        assert_eq!(
            with(|l| {
                let money = l.rotation.remove(pos(l, "money"));
                let at = pos(l, "markets");
                l.rotation.insert(at, money);
            }),
            "MONEY moved before MARKETS"
        );
        assert_eq!(
            with(|l| {
                let now = l.rotation.remove(0);
                l.rotation.push(now);
            }),
            "NOW moved to the end"
        );
        assert_eq!(with(|l| l.rotation.reverse()), "Rotation reordered");
    }

    #[test]
    fn toggles_dwell_and_colour_say_what_they_became() {
        assert_eq!(with(|l| l.rotation[3].enabled = false), "SKY switched off");
        assert_eq!(with(|l| l.rotation[3].dwell = 20), "Dwell on SKY 14 → 20 s");
        assert_eq!(
            with(|l| l.rotation[4].colour = Some(Poster::Pink)),
            "WEATHER colour set to pink"
        );
        let mut old = Layout::default();
        old.rotation[4].colour = Some(Poster::Pink);
        assert_eq!(
            summarize(&old, &Layout::default()),
            "WEATHER back to its own colour"
        );
        assert_eq!(
            with(|l| {
                l.rotation.remove(pos(l, "ahead"));
            }),
            "AHEAD removed from the rotation"
        );
    }

    #[test]
    fn theme_formats_and_zones() {
        assert_eq!(
            with(|l| l.theme = ThemeChoice::Night),
            "Theme pinned to night"
        );
        assert_eq!(
            with(|l| l.formats.date = DateFormat::DayMonthYear),
            "Dates written day/month/year"
        );
        assert_eq!(
            with(|l| l.formats.clock = ClockFormat::H12),
            "Clock set to 12-hour"
        );
        assert_eq!(
            with(|l| l.formats.temperature = TempUnit::F),
            "Temperatures in Fahrenheit"
        );
        assert_eq!(
            with(|l| l.zones.home = "Europe/London".into()),
            "Home zone set to Europe/London"
        );
        assert_eq!(
            with(|l| l.zones.strip.push("Asia/Tokyo".into())),
            "Asia/Tokyo added to the world strip"
        );
        assert_eq!(
            with(|l| l.zones.strip.swap(0, 1)),
            "America/Toronto moved before America/Edmonton in the world strip"
        );
    }

    #[test]
    fn tickers_added_removed_and_reordered() {
        assert_eq!(
            with(|l| l.markets.push("AAPL".into())),
            "AAPL added to MARKETS"
        );
        assert_eq!(
            with(|l| l.money.retain(|t| t != "GC=F")),
            "GC=F removed from MONEY"
        );
        assert_eq!(with(|l| l.markets.reverse()), "MARKETS reordered");
    }

    #[test]
    fn v2_changes_are_never_no_change() {
        let london = vesper_types::Place {
            name: "London".into(),
            country: "United Kingdom".into(),
            admin: Some("England".into()),
            lat: 51.5,
            lon: -0.13,
            zone: "Europe/London".into(),
            country_code: None,
        };
        // The panel writes the place and its zone together: one line, the city, never a zone id.
        assert_eq!(
            with(|l| {
                l.home = Some(london.clone());
                l.zones.home = london.zone.clone();
            }),
            "Place set to London"
        );
        let old = Layout {
            home: Some(london),
            ..Layout::default()
        };
        assert_eq!(
            summarize(&old, &Layout::default()),
            "Place back to the home zone's city"
        );
        assert_eq!(
            with(|l| l.units.wind = vesper_types::WindUnit::Mph),
            "Wind in mph"
        );
        assert_eq!(
            with(|l| l.units.rain = vesper_types::RainUnit::In),
            "Rain in inches"
        );
        let spec: vesper_types::ScreenSpec = serde_json::from_value(serde_json::json!({
            "regions": {"tiles": {"kind": "weather-tiles", "options": {"show": ["wind"]}}}
        }))
        .unwrap();
        assert_eq!(
            with(|l| {
                l.screens.insert("weather".into(), spec.clone());
            }),
            "WEATHER widgets changed"
        );
        assert_eq!(
            with(|l| {
                l.custom.push(vesper_types::CustomScreen {
                    id: "custom-1".into(),
                    name: "Kitchen".into(),
                    template: "hero".into(),
                });
            }),
            "Screen Kitchen added"
        );
    }

    #[test]
    fn several_changes_make_one_line_without_middle_dots() {
        let s = with(|l| {
            l.rotation[3].enabled = false;
            l.theme = ThemeChoice::Night;
            l.formats.clock = ClockFormat::H12;
            l.markets.push("AAPL".into());
        });
        assert_eq!(
            s,
            "SKY switched off, theme pinned to night and 2 more changes"
        );
        assert_eq!(
            with(|l| {
                l.rotation[3].enabled = false;
                l.theme = ThemeChoice::Night;
            }),
            "SKY switched off and theme pinned to night"
        );
        assert!(!s.contains('\u{b7}') && !s.contains('\n'));
        assert_eq!(with(|_| {}), "No change");
    }

    #[test]
    fn calendar_changes_are_said_in_the_panels_words() {
        let old = Layout::default();
        let mut new = Layout::default();
        new.calendar.rhythm = Rhythm::Sun;
        assert_eq!(summarize(&old, &new), "Daily rhythm: sun times");
        let mut new = Layout::default();
        new.calendar.prayer.school = School::Hanafi;
        new.calendar.holidays.countries = Some(vec!["EG".into(), "GB".into()]);
        assert_eq!(summarize(&old, &new), "Asr Hanafi and holidays for EG, GB");
        let mut new = Layout::default();
        new.calendar.holidays.markets = false;
        assert_eq!(summarize(&old, &new), "Market closures off");
    }

    #[test]
    fn date_time_and_top_bar_changes_are_said() {
        let old = Layout::default();
        let mut new = Layout::default();
        new.formats.weekday = WeekdayStyle::Short;
        new.formats.year = false;
        assert_eq!(
            summarize(&old, &new),
            "Dates with the short weekday and dates without the year"
        );
        let mut new = Layout::default();
        new.formats.meridiem = MeridiemCase::Lower;
        assert_eq!(summarize(&old, &new), "am and pm in small letters");
        let mut new = Layout::default();
        new.bar.insert("date".into(), serde_json::json!(false));
        new.bar.insert("left".into(), serde_json::json!("screen"));
        assert_eq!(summarize(&old, &new), "Top bar: date, left side");
    }
}
