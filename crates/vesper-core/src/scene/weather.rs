//! The weather widgets: now (NOW's card, or WEATHER's enormous temperature), four flat tiles,
//! and the next 24 hours as bars. On WEATHER's sky-blue field.

use super::icons::{self, weather_label};
use super::now::title;
use super::{stack, Ctx, Row, Screen};
use crate::font::{Anchor, Face};
use crate::format;
use crate::palette::Rgb;
use crate::widgets::{self, Opts, Region, Scope, Widget};
use vesper_types::{
    Choice, DataKey, Layout, OptionSpec, RainUnit, Size, Units, WeatherPayload, WidgetData,
    WindUnit,
};

/// The weather a widget draws, for the layout's place (one per wall), or what to say instead.
fn weather<'a>(cx: &Ctx<'a>) -> Result<&'a WidgetData<WeatherPayload>, String> {
    cx.weather_at(cx.m.layout.home.as_ref())
        .map_err(|e| match e {
            Some(elsewhere) => format!("No weather for {elsewhere}"),
            None => "No weather data".to_string(),
        })
}

/// The units a weather widget's fetch and figures use: its own, else the layout's.
fn units_of(o: &Opts, l: &Layout) -> Units {
    Units {
        wind: serde_json::from_value(o.get("wind").clone()).unwrap_or(l.units.wind),
        rain: serde_json::from_value(o.get("rain").clone()).unwrap_or(l.units.rain),
    }
}

/// A weather widget with no weather says so in its own block.
fn no_weather(cx: &mut Ctx, r: &Region, text: &str) {
    let p = cx.pal;
    cx.block(r.x, r.y, r.w, r.h, p.paper);
    let width = r.w - 40.0;
    let size = cx.fit_size(Face::Black, 36.0, 22.0, 0.0, width, text);
    if cx.cv.measure(cx.fonts, Face::Black, size, 0.0, text) <= width + 0.5 {
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Center,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0 + 12.0 * size / 36.0,
            p.mute,
            1.0,
            text,
        );
        return;
    }
    // Too narrow for one line even at 22 (a bigger text size): wrapped, in the middle.
    let lines = super::wrap(cx, Face::Black, 22.0, width, text);
    let rows: Vec<Row> = lines
        .iter()
        .map(|l| Row::new(l.clone(), Face::Black, 22.0, 22.0))
        .collect();
    let at = stack(&rows, r.h, 12.0, 4.0);
    for (row, a) in rows.iter().zip(at) {
        if let Some((b, s)) = a {
            cx.t(
                Face::Black,
                s,
                0.0,
                Anchor::Center,
                r.x + r.w / 2.0,
                r.y + b,
                p.mute,
                1.0,
                &row.text,
            );
        }
    }
}

/// The weather now: the temperature, the sky, high and low (M); enormous with feels-like (L).
pub struct WeatherNow;

impl Widget for WeatherNow {
    fn kind(&self) -> &'static str {
        "weather-now"
    }
    fn name(&self) -> &'static str {
        "Weather"
    }
    fn icon(&self) -> &'static str {
        "weather"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::L, Size::M]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::toggle("feels", "Feels like", true),
            OptionSpec::toggle("condition", "Condition", true),
        ]
    }
    fn needs(&self, _o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Weather {
            at: widgets::home_spot(l),
            units: l.units,
        }]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets.weather.is_some()
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (440.0, 200.0)
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        // The card where there is a card's height; the enormous temperature where there is room.
        if r.size == Size::M || r.h < 300.0 {
            card(cx, r, o);
        } else {
            big(cx, r, o);
        }
        r.h
    }
}

/// NOW's card.
fn card(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    let fmt = cx.m.formats();
    let (rx, ry, rw) = (r.x, r.y, r.w);
    if r.h < 201.5 || r.w < 440.0 {
        return card_compact(cx, r, o);
    }
    cx.block(rx, ry, rw, r.h, p.sky);
    cx.label(Anchor::Left, rx + 24.0, ry + 40.0, "WEATHER", p.mute);
    let w = match weather(cx) {
        Ok(w) => w,
        Err(text) => {
            cx.t(
                Face::Bold,
                30.0,
                0.0,
                Anchor::Left,
                rx + 24.0,
                ry + 120.0,
                p.mute,
                1.0,
                &text,
            );
            return;
        }
    };
    let wp = w.payload.clone();
    icons::weather(
        cx,
        wp.weather_code,
        wp.is_day,
        rx + 80.0,
        ry + 112.0,
        46.0,
        p.sky,
    );
    let t = format!("{}", cx.temp(wp.temperature_c).round() as i64);
    let tw = cx.t(
        Face::Black,
        112.0,
        -2.0,
        Anchor::Left,
        rx + 150.0,
        ry + 150.0,
        p.ink,
        1.0,
        &t,
    );
    cx.t(
        Face::Black,
        40.0,
        0.0,
        Anchor::Left,
        rx + 150.0 + tw + 4.0,
        ry + 98.0,
        p.ink,
        1.0,
        format::unit(fmt.temperature),
    );
    if let (Some(h), Some(lo)) = (wp.high_c.map(|c| cx.temp(c)), wp.low_c.map(|c| cx.temp(c))) {
        cx.t(
            Face::Black,
            26.0,
            0.0,
            Anchor::Right,
            rx + rw - 24.0,
            ry + 40.0,
            p.ink,
            1.0,
            &format!("H {:.0}°  L {:.0}°", h, lo),
        );
    }
    if o.flag("condition") {
        cx.t(
            Face::Black,
            32.0,
            0.0,
            Anchor::Left,
            rx + 24.0,
            ry + 186.0,
            p.ink,
            1.0,
            &title(weather_label(wp.weather_code)),
        );
    }
}

/// The card shorter or narrower than NOW's (a bigger text size): the label (with high and low
/// beside it where both fit), the sky's icon and the temperature as big as the height allows,
/// the condition under them while there is room.
fn card_compact(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    let fmt = cx.m.formats();
    cx.block(r.x, r.y, r.w, r.h, p.sky);
    let (x, inner) = (r.x + 22.0, r.w - 44.0);
    let w = match weather(cx) {
        Ok(w) => w,
        Err(text) => {
            let lines = super::wrap(cx, Face::Bold, 26.0, inner, &text);
            let mut rows = vec![Row::new("WEATHER", Face::Black, 22.0, 22.0).optional()];
            rows.extend(
                lines
                    .iter()
                    .map(|l| Row::new(l.clone(), Face::Bold, 26.0, 22.0)),
            );
            let at = stack(&rows, r.h, 14.0, 6.0);
            for (i, (row, a)) in rows.iter().zip(at).enumerate() {
                if let Some((b, s)) = a {
                    let t = if i == 0 { 1.5 } else { 0.0 };
                    cx.t(
                        row.face,
                        s,
                        t,
                        Anchor::Left,
                        x,
                        r.y + b,
                        p.mute,
                        1.0,
                        &row.text,
                    );
                }
            }
            return;
        }
    };
    let wp = w.payload.clone();
    let t = format!("{}", cx.temp(wp.temperature_c).round() as i64);
    let unit = format::unit(fmt.temperature);
    let hilo = match (wp.high_c.map(|c| cx.temp(c)), wp.low_c.map(|c| cx.temp(c))) {
        (Some(h), Some(lo)) => Some(format!("H {:.0}°  L {:.0}°", h, lo)),
        _ => None,
    };
    let cond = o
        .flag("condition")
        .then(|| title(weather_label(wp.weather_code)));
    // The temperature with its icon (as wide as tall) and unit beside it.
    let temp_fit = |cx: &mut Ctx, s: f32| {
        s * 0.9
            + 14.0
            + cx.cv.measure(cx.fonts, Face::Black, s, -2.0, &t)
            + 4.0
            + cx.cv.measure(cx.fonts, Face::Black, s * 0.36, 0.0, unit)
    };
    let mut big = 112.0f32;
    while big > 40.0 && temp_fit(cx, big) > inner {
        big -= 4.0;
    }
    let mut rows = vec![
        Row::new("WEATHER", Face::Black, 22.0, 22.0),
        Row::new(t.clone(), Face::Black, big, 40.0),
    ];
    if let Some(c) = &cond {
        let cs = cx.fit_size(Face::Black, 32.0, 22.0, 0.0, inner, c);
        rows.push(Row::new(c.clone(), Face::Black, cs, 22.0).optional());
    }
    let at = stack(&rows, r.h, 14.0, 6.0);
    if let Some((b, _)) = at[0] {
        cx.label(Anchor::Left, x, r.y + b, "WEATHER", p.mute);
        if let Some(hl) = &hilo {
            let lw = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, "WEATHER");
            let hs = cx.fit_size(Face::Black, 26.0, 22.0, 0.0, inner - lw - 16.0, hl);
            if cx.cv.measure(cx.fonts, Face::Black, hs, 0.0, hl) + lw + 16.0 <= inner {
                cx.t(
                    Face::Black,
                    hs,
                    0.0,
                    Anchor::Right,
                    r.x + r.w - 22.0,
                    r.y + b,
                    p.ink,
                    1.0,
                    hl,
                );
            }
        }
    }
    if let Some((b, s)) = at[1] {
        // The icon reaches about 1.1 of its size from its centre: kept within the line.
        let icon = s * 0.4;
        let (ix, iy) = (x + s * 0.44, r.y + b - s * 0.34);
        icons::weather(cx, wp.weather_code, wp.is_day, ix, iy, icon, p.sky);
        let tx = x + s * 0.9 + 14.0;
        let tw = cx.t(
            Face::Black,
            s,
            -2.0,
            Anchor::Left,
            tx,
            r.y + b,
            p.ink,
            1.0,
            &t,
        );
        cx.t(
            Face::Black,
            s * 0.36,
            0.0,
            Anchor::Left,
            tx + tw + 4.0,
            r.y + b - s * 0.46,
            p.ink,
            1.0,
            unit,
        );
    }
    if let (Some((b, s)), Some(c)) = (at.get(2).copied().flatten(), &cond) {
        cx.t(Face::Black, s, 0.0, Anchor::Left, x, r.y + b, p.ink, 1.0, c);
    }
}

/// WEATHER's temperature, enormous.
fn big(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    let f = cx.m.formats();
    let w = match weather(cx) {
        Ok(w) => w,
        Err(text) => return no_weather(cx, r, &text),
    };
    let wp = w.payload.clone();
    let ink = if w.stale { p.mute } else { p.ink };
    cx.block(r.x, r.y, r.w, r.h, p.paper);
    // Designed for 640 x 440 (WEATHER): a smaller region scales it, centred down the region.
    let k = (r.w / 640.0).min(r.h / 440.0).min(1.0);
    let (x, y) = (r.x, r.y + (r.h - 440.0 * k) / 2.0);
    icons::weather(
        cx,
        wp.weather_code,
        wp.is_day,
        x + 130.0 * k,
        y + 150.0 * k,
        100.0 * k,
        p.paper,
    );
    let t = format!("{}", cx.temp(wp.temperature_c).round() as i64);
    let tw = cx.t(
        Face::Black,
        206.0 * k,
        -5.0 * k,
        Anchor::Left,
        x + 244.0 * k,
        y + 250.0 * k,
        ink,
        1.0,
        &t,
    );
    cx.t(
        Face::Black,
        60.0 * k,
        0.0,
        Anchor::Left,
        x + 244.0 * k + tw + 6.0 * k,
        y + 126.0 * k,
        ink,
        1.0,
        format::unit(f.temperature),
    );
    let width = r.w - 72.0 * k;
    if o.flag("condition") {
        let cond = title(weather_label(wp.weather_code));
        let size = cx.fit_size(Face::Black, 60.0 * k, 26.0, -1.0, width, &cond);
        cx.t(
            Face::Black,
            size,
            -1.0,
            Anchor::Left,
            x + 36.0 * k,
            y + 356.0 * k,
            ink,
            1.0,
            &cond,
        );
    }
    let mut feels_end = x + 38.0 * k;
    if o.flag("feels") {
        feels_end += cx.t(
            Face::Bold,
            (36.0 * k).max(22.0),
            0.0,
            Anchor::Left,
            x + 38.0 * k,
            y + 410.0 * k,
            p.mute,
            1.0,
            &format!("Feels like {:.0}°", cx.temp(wp.apparent_c)),
        );
    }
    // Where the reading came from, as MARKETS says "Source: Yahoo Finance.": the reading's own
    // source, on the feels-like line where both fit, else in the block's top corner.
    let source = format!("Source: {}", w.source);
    let right = r.x + r.w - 36.0 * k;
    let sw = cx.cv.measure(cx.fonts, Face::Bold, 22.0, 0.0, &source);
    let line = if feels_end + 24.0 <= right - sw {
        y + 410.0 * k
    } else {
        y + 22.0 + 24.0 * k
    };
    cx.t(
        Face::Bold,
        22.0,
        0.0,
        Anchor::Right,
        right,
        line,
        p.mute,
        1.0,
        &source,
    );
}

/// Humidity, wind, rain, high and low, as flat tiles.
pub struct WeatherTiles;

impl Widget for WeatherTiles {
    fn kind(&self) -> &'static str {
        "weather-tiles"
    }
    fn name(&self) -> &'static str {
        "Tiles"
    }
    fn icon(&self) -> &'static str {
        "tiles"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Strip, Size::L]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::multi(
                "show",
                "Show",
                &TILES,
                vec![
                    Choice::new("humidity", "Humidity").icon("drop"),
                    Choice::new("wind", "Wind").icon("wind"),
                    Choice::new("rain", "Rain").icon("rain"),
                    Choice::new("hilo", "High low").icon("thermometer"),
                ],
                1,
                4,
            ),
            OptionSpec::choice(
                "wind",
                "Wind",
                "kmh",
                vec![
                    Choice::new("kmh", "km/h").example("12 km/h"),
                    Choice::new("mph", "mph").example("7 mph"),
                ],
            )
            .inherit("units.wind"),
            OptionSpec::choice(
                "rain",
                "Rain",
                "mm",
                vec![
                    Choice::new("mm", "mm").example("0.4 mm"),
                    Choice::new("in", "in").example("0.02 in"),
                ],
            )
            .inherit("units.rain"),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Weather {
            at: widgets::home_spot(l),
            units: units_of(o, l),
        }]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets.weather.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let w = match weather(cx) {
            Ok(w) => w,
            Err(text) => {
                no_weather(cx, r, &text);
                return r.h;
            }
        };
        let wp = w.payload.clone();
        let units = units_of(o, cx.m.layout);
        // The reading is in the units the hub fetched (the payload says which); convert only
        // to show another.
        let wind = match (fetched_wind(&wp.units.wind), units.wind) {
            (WindUnit::Kmh, WindUnit::Mph) => wp.wind_kmh / KM_PER_MILE,
            (WindUnit::Mph, WindUnit::Kmh) => wp.wind_kmh * KM_PER_MILE,
            _ => wp.wind_kmh,
        };
        let wind = match units.wind {
            WindUnit::Kmh => format!("{wind:.0} km/h"),
            WindUnit::Mph => format!("{wind:.0} mph"),
        };
        let rain = match (fetched_rain(&wp.units.precipitation), units.rain) {
            (RainUnit::Mm, RainUnit::In) => wp.precipitation_mm / MM_PER_INCH,
            (RainUnit::In, RainUnit::Mm) => wp.precipitation_mm * MM_PER_INCH,
            _ => wp.precipitation_mm,
        };
        let rain = match units.rain {
            RainUnit::Mm => format!("{rain:.1} mm"),
            RainUnit::In => format!("{rain:.2} in"),
        };
        let all: [(&str, &str, String, Rgb); 4] = [
            (
                "humidity",
                "HUMIDITY",
                format!("{:.0}%", wp.humidity_pct),
                p.yellow,
            ),
            ("wind", "WIND", wind, p.paper),
            ("rain", "RAIN", rain, p.blue),
            (
                "hilo",
                "HIGH / LOW",
                match (wp.high_c.map(|c| cx.temp(c)), wp.low_c.map(|c| cx.temp(c))) {
                    (Some(h), Some(l)) => format!("{h:.0}° / {l:.0}°"),
                    _ => "—".to_string(),
                },
                // Black, not ink: ink turns cream at night, and the text with it.
                p.black,
            ),
        ];
        // In the order the layout lists them.
        let order = o.strs("show").unwrap_or_default();
        let tiles: Vec<(&str, String, Rgb)> = order
            .iter()
            .filter_map(|id| all.iter().find(|t| t.0 == id))
            .map(|(_, lab, val, bg)| (*lab, val.clone(), *bg))
            .collect();
        // Two by two where the region is tall (WEATHER), else one row.
        let n = tiles.len().max(1);
        let (cols, rows) = if r.h >= 300.0 && n > 2 {
            (2, n.div_ceil(2))
        } else {
            (n, 1)
        };
        let tw = (r.w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
        let th = (r.h - 8.0 * (rows as f32 - 1.0)) / rows as f32;
        for (i, (lab, val, bg)) in tiles.iter().enumerate() {
            let (col, row) = (i % cols, i / cols);
            let (x, y) = (
                r.x + col as f32 * (tw + 10.0),
                r.y + row as f32 * (th + 8.0),
            );
            tile(cx, (x, y, tw, th), lab, val, *bg);
        }
        r.h
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 150.0)
    }
}

/// One tile: its name and its reading on its own colour. Designed at 288 x 216 (WEATHER's);
/// a smaller tile scales its insets and reading, never its name under 22.
fn tile(cx: &mut Ctx, (x, y, tw, th): (f32, f32, f32, f32), lab: &str, val: &str, bg: Rgb) {
    let fg = cx.on(bg);
    let k = (th / 216.0).min(tw / 288.0).min(1.0);
    let inset = (24.0 * k).max(12.0);
    cx.block(x, y, tw, th, bg);
    cx.label(Anchor::Left, x + inset, y + 30.0 + 24.0 * k, lab, fg);
    let size = cx.fit_size(Face::Black, 60.0 * k, 22.0, -1.0, tw - 2.0 * inset, val);
    cx.t(
        Face::Black,
        size,
        -1.0,
        Anchor::Left,
        x + inset,
        y + th - 68.0 * k,
        fg,
        1.0,
        val,
    );
}

const TILES: [&str; 4] = ["humidity", "wind", "rain", "hilo"];
const KM_PER_MILE: f64 = 1.609_344;

/// The wind unit a payload was fetched in, from Open-Meteo's own word for it ("km/h", "mp/h").
fn fetched_wind(unit: &str) -> WindUnit {
    match unit.trim() {
        "mp/h" | "mph" => WindUnit::Mph,
        _ => WindUnit::Kmh,
    }
}

/// The rain unit a payload was fetched in ("mm", "inch").
fn fetched_rain(unit: &str) -> RainUnit {
    match unit.trim() {
        "inch" | "in" => RainUnit::In,
        _ => RainUnit::Mm,
    }
}
const MM_PER_INCH: f64 = 25.4;

/// The next 24 hours, one bar each.
pub struct Weather24h;

impl Widget for Weather24h {
    fn kind(&self) -> &'static str {
        "weather-24h"
    }
    fn name(&self) -> &'static str {
        "24 hours"
    }
    fn icon(&self) -> &'static str {
        "chart"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Strip]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 180.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::count("hours", "Hours", 24, 12, 36)
                .step(12)
                .presets(&[12, 24, 36]),
            OptionSpec::count("labelEvery", "Labels", 3, 1, 6).presets(&[1, 2, 3, 4, 6]),
        ]
    }
    fn needs(&self, _o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Weather {
            at: widgets::home_spot(l),
            units: l.units,
        }]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets.weather.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let f = cx.m.formats();
        let w = match weather(cx) {
            Ok(w) => w,
            Err(text) => {
                no_weather(cx, r, &text);
                return r.h;
            }
        };
        let hours = o.int("hours").unwrap_or(24).max(1) as usize;
        let every = o.int("labelEvery").unwrap_or(3).max(1) as usize;
        let hourly = w
            .payload
            .hourly
            .clone()
            .map(|h| h.into_iter().take(hours).collect::<Vec<_>>());
        cx.block(r.x, r.y, r.w, r.h, p.paper);
        // Designed for 180 units of height; a taller strip centres it.
        let cy = r.y + ((r.h - 180.0) / 2.0).max(0.0);
        let Some(h) = hourly.as_ref().filter(|h| h.len() >= 3) else {
            cx.t(
                Face::Bold,
                32.0,
                0.0,
                Anchor::Center,
                r.x + r.w / 2.0,
                cy + 100.0,
                p.mute,
                1.0,
                "No hourly forecast",
            );
            return r.h;
        };
        let (lo, hi) = h.iter().fold((f64::MAX, f64::MIN), |a, q| {
            (a.0.min(q.temperature_c), a.1.max(q.temperature_c))
        });
        let span = (hi - lo).max(3.0);
        let n = h.len() as f32;
        // WEATHER's own strip keeps its bars (the hottest hour's figure reaches a unit into the
        // gap above); any other strip keeps the figure inside. A strip shorter than 180 (a
        // bigger text size) keeps the hour labels and the figures at their sizes and gives the
        // bars what height is left.
        let short = r.h < 179.5;
        let (label_y, base, tall, least) = if short {
            let label_y = r.y + r.h - 10.0;
            let base = label_y - 0.74 * 22.0 - 10.0;
            let top = r.y + 6.0 + 0.74 * 26.0 + 8.0;
            let least = 10.0f32.min((base - top) / 3.0);
            (label_y, base, (base - top - least).max(0.0), least)
        } else if (r.w, r.h) == (1240.0, 180.0) {
            (cy + 170.0, cy + 138.0, 90.0, 22.0)
        } else {
            (cy + 170.0, cy + 138.0, 88.0, 22.0)
        };
        let (x0, total) = (r.x + 24.0, r.w - 48.0);
        let step = total / n;
        for (i, q) in h.iter().enumerate() {
            let frac = ((q.temperature_c - lo) / span) as f32;
            let bh = least + frac * tall;
            let is_max = (q.temperature_c - hi).abs() < 1e-9;
            let c = if i == 0 {
                p.hot
            } else if is_max {
                p.ink
            } else {
                p.bar
            };
            cx.block(x0 + step * i as f32, base - bh, step - 6.0, bh, c);
            if i == 0 || is_max {
                cx.t(
                    Face::Black,
                    26.0,
                    0.0,
                    Anchor::Left,
                    x0 + step * i as f32,
                    base - bh - 8.0,
                    p.ink,
                    1.0,
                    &format!("{:.0}°", cx.temp(q.temperature_c)),
                );
            }
            if i % every == 0 {
                let hh = q.time.get(11..16).unwrap_or("");
                let label = if i == 0 {
                    "now".to_string()
                } else {
                    hour_label(f, hh)
                };
                cx.t(
                    Face::Black,
                    22.0,
                    0.0,
                    Anchor::Left,
                    x0 + step * i as f32,
                    label_y,
                    p.mute,
                    1.0,
                    &label,
                );
            }
        }
        r.h
    }
}

/// An hourly bar's `HH:MM` label: as it came on a 24-hour clock, "5 PM" on a 12-hour one.
fn hour_label(clock: vesper_types::Formats, hhmm: &str) -> String {
    match hhmm.split_once(':') {
        Some((h, "00")) if clock.clock == vesper_types::ClockFormat::H12 => {
            match h.parse::<u32>() {
                Ok(h) if h < 24 => format::hour(clock, h),
                _ => hhmm.to_string(),
            }
        }
        _ => format::hm_str(clock, hhmm),
    }
}
