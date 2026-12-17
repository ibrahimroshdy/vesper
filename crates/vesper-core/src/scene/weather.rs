//! The weather widgets: now (NOW's card, or WEATHER's enormous temperature), four flat tiles,
//! and the next 24 hours as bars. On WEATHER's sky-blue field.

use super::icons::{self, weather_label};
use super::now::{lines_of, notice, title};
use super::{stack, Ctx, Row, Screen};
use crate::font::{Anchor, Face};
use crate::format;
use crate::palette::Rgb;
use crate::timez;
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

/// A rounded temperature with its degree sign: -0.3 is 0, not "-0".
fn deg(v: f64) -> String {
    format!("{}°", v.round() as i64)
}

/// The reading's high and low in the layout's unit, unless they are another day's: a reading
/// nobody could renew since then is not today's.
fn high_low(cx: &Ctx, w: &WidgetData<WeatherPayload>) -> Option<(String, String)> {
    let day = |t: f64| timez::local(t, cx.tz).date();
    if super::old_at(cx.m, w, 0.0).is_some_and(|read| day(read) != day(cx.m.now)) {
        return None;
    }
    let shown = |c: f64| deg(cx.temp(c));
    Some((shown(w.payload.high_c?), shown(w.payload.low_c?)))
}

/// When an old reading is from ("From Mon 14:05"), said in place of a caption.
fn read_at(cx: &Ctx, w: &WidgetData<WeatherPayload>) -> Option<String> {
    cx.old_since(w, 3600.0).map(|when| format!("From {when}"))
}

/// The card's top line, its baseline at `y`: what it is, or when its reading is from, and the
/// high and low at the other end while both fit.
fn card_head(cx: &mut Ctx, w: &WidgetData<WeatherPayload>, x: f32, right: f32, y: f32) {
    let p = cx.pal;
    let (label, c) = match read_at(cx, w) {
        Some(from) => (from, p.ink),
        None => ("WEATHER".to_string(), p.mute),
    };
    cx.label(Anchor::Left, x, y, &label, c);
    let Some((h, l)) = high_low(cx, w) else {
        return;
    };
    let hilo = format!("H {h}  L {l}");
    let label_w = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, &label);
    let room = right - x - label_w - 16.0;
    let size = cx.fit_size(Face::Black, 26.0, 22.0, 0.0, room, &hilo);
    if cx.cv.measure(cx.fonts, Face::Black, size, 0.0, &hilo) <= room {
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Right,
            right,
            y,
            p.ink,
            1.0,
            &hilo,
        );
    }
}

/// A weather widget with no weather says so in its own block.
fn no_weather(cx: &mut Ctx, r: &Region, text: &str) {
    let p = cx.pal;
    cx.block(r.x, r.y, r.w, r.h, p.paper);
    centred(cx, r, Face::Black, 36.0, p.mute, text);
}

/// Words alone in the middle of a block, at `max` or as big as keeps them on one line; wrapped
/// where even 22 is too wide for one (a bigger text size, a long place name).
pub(super) fn centred(cx: &mut Ctx, r: &Region, face: Face, max: f32, c: Rgb, text: &str) {
    let width = r.w - 40.0;
    let mid = r.x + r.w / 2.0;
    let size = cx.fit_size(face, max, 22.0, 0.0, width, text);
    if cx.cv.measure(cx.fonts, face, size, 0.0, text) <= width + 0.5 {
        let y = r.y + r.h / 2.0 + size / 3.0;
        cx.t(face, size, 0.0, Anchor::Center, mid, y, c, 1.0, text);
        return;
    }
    let rows: Vec<Row> = lines_of(cx, face, 22.0, width, text)
        .into_iter()
        .map(|l| Row::new(l, face, 22.0, 22.0))
        .collect();
    // The lines are 22 high: the block they make goes in the middle too.
    let tall = (rows.len() as f32 * 26.0 + 24.0).min(r.h);
    let top = r.y + (r.h - tall) / 2.0;
    for (row, at) in rows.iter().zip(stack(&rows, tall, 12.0, 4.0)) {
        if let Some((b, s)) = at {
            cx.t(
                face,
                s,
                0.0,
                Anchor::Center,
                mid,
                top + b,
                c,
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
    let w = match weather(cx) {
        Ok(w) => w,
        Err(text) => return notice(cx, r, "WEATHER", p.mute, &text, p.mute),
    };
    card_head(cx, w, rx + 24.0, rx + rw - 24.0, ry + 40.0);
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
        Err(text) => return notice(cx, r, "WEATHER", p.mute, &text, p.mute),
    };
    let wp = w.payload.clone();
    let t = format!("{}", cx.temp(wp.temperature_c).round() as i64);
    let unit = format::unit(fmt.temperature);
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
        card_head(cx, w, x, x + inner, r.y + b);
    }
    if let Some((b, s)) = at[1] {
        // A sun's rays reach 1.4 of the icon's size from its centre: kept off the line above.
        let icon = s * 0.34;
        let (ix, iy) = (x + s * 0.44, r.y + b - s * 0.29);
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
    let from = read_at(cx, w);
    let ink = if w.stale || from.is_some() {
        p.mute
    } else {
        p.ink
    };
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
    // The figure and its unit shrink together, about the figure's middle, until a minus or a
    // third digit stays inside too.
    let t = format!("{}", cx.temp(wp.temperature_c).round() as i64);
    let unit = format::unit(f.temperature);
    let tx = x + 244.0 * k;
    let room = r.right() - 24.0 * k - tx;
    let wide = |cx: &mut Ctx, z: f32| {
        cx.cv
            .measure(cx.fonts, Face::Black, 206.0 * z, -5.0 * z, &t)
            + 6.0 * z
            + cx.cv.measure(cx.fonts, Face::Black, 60.0 * z, 0.0, unit)
    };
    let mut z = k;
    while z > 0.3 * k && wide(cx, z) > room {
        z -= 0.02 * k;
    }
    let mid = y + 175.0 * k;
    let tw = cx.t(
        Face::Black,
        206.0 * z,
        -5.0 * z,
        Anchor::Left,
        tx,
        mid + 75.0 * z,
        ink,
        1.0,
        &t,
    );
    cx.t(
        Face::Black,
        60.0 * z,
        0.0,
        Anchor::Left,
        tx + tw + 6.0 * z,
        mid - 49.0 * z,
        ink,
        1.0,
        unit,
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
            &format!("Feels like {}", deg(cx.temp(wp.apparent_c))),
        );
    }
    // Where the reading came from, as MARKETS says "Source: Yahoo Finance.", or when, once it is
    // old: on the feels-like line where both fit, else in the block's top corner.
    let (face, size, c, caption) = match from {
        Some(from) => (Face::Black, 26.0, p.ink, from),
        None => (Face::Bold, 22.0, p.mute, format!("Source: {}", w.source)),
    };
    let right = r.x + r.w - 36.0 * k;
    let cw = cx.cv.measure(cx.fonts, face, size, 0.0, &caption);
    let line = if feels_end + 24.0 <= right - cw {
        y + 410.0 * k
    } else {
        y + 22.0 + 24.0 * k
    };
    cx.t(
        face,
        size,
        0.0,
        Anchor::Right,
        right,
        line,
        c,
        1.0,
        &caption,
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
                match high_low(cx, w) {
                    Some((h, l)) => format!("{h} / {l}"),
                    None => "No reading".to_string(),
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
        // Two by two where the region is tall (WEATHER) or too narrow for the names in one row,
        // else one row.
        let n = tiles.len().max(1);
        let one = (r.w - 10.0 * (n as f32 - 1.0)) / n as f32;
        let narrow = tiles
            .iter()
            .any(|(lab, _, _)| cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, lab) + 24.0 > one);
        let (cols, rows) = if n > 2 && (r.h >= 300.0 || narrow) {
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
/// a smaller tile scales its insets and reading, never its name under 22, and one with no height
/// for the two has them side by side.
fn tile(cx: &mut Ctx, (x, y, tw, th): (f32, f32, f32, f32), lab: &str, val: &str, bg: Rgb) {
    let fg = cx.on(bg);
    let k = (th / 216.0).min(tw / 288.0).min(1.0);
    let inset = (24.0 * k).max(12.0);
    cx.block(x, y, tw, th, bg);
    let size = cx.fit_size(Face::Black, 60.0 * k, 22.0, -1.0, tw - 2.0 * inset, val);
    if th - 68.0 * k - 0.73 * size < 36.0 + 24.0 * k {
        let base = y + th / 2.0 + 8.0;
        cx.label(Anchor::Left, x + inset, base, lab, fg);
        let lab_w = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, lab);
        let room = tw - 2.0 * inset - lab_w - 14.0;
        let size = cx.fit_size(Face::Black, 36.0, 22.0, -1.0, room, val);
        let right = x + tw - inset;
        cx.t(
            Face::Black,
            size,
            -1.0,
            Anchor::Right,
            right,
            base,
            fg,
            1.0,
            val,
        );
        return;
    }
    cx.label(Anchor::Left, x + inset, y + 30.0 + 24.0 * k, lab, fg);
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
        let all = w.payload.hourly.as_deref().unwrap_or_default();
        // A forecast nobody could renew still has the hours ahead of now in it: the ones behind
        // go, and the strip ends where the forecast does.
        let this_hour = {
            let l = timez::local(cx.m.now, timez::zone(&w.payload.timezone));
            format!("{}T{:02}", l.date(), l.h)
        };
        let old = super::old_at(cx.m, w, 0.0).is_some();
        let gone = if old {
            all.iter().take_while(|q| q.time < this_hour).count()
        } else {
            0
        };
        let h = &all[gone..all.len().min(gone + hours)];
        let starts_now = !old || h.first().is_some_and(|q| q.time.starts_with(&this_hour));
        cx.block(r.x, r.y, r.w, r.h, p.paper);
        // Designed for 180 units of height; a taller strip centres it.
        let cy = r.y + ((r.h - 180.0) / 2.0).max(0.0);
        if h.len() < 3 {
            cx.t(
                Face::Bold,
                32.0,
                0.0,
                Anchor::Center,
                r.x + r.w / 2.0,
                r.y + r.h / 2.0 + 10.0,
                p.mute,
                1.0,
                "No hourly forecast",
            );
            return r.h;
        }
        let (lo, hi) = h.iter().fold((f64::MAX, f64::MIN), |a, q| {
            (a.0.min(q.temperature_c), a.1.max(q.temperature_c))
        });
        let span = (hi - lo).max(3.0);
        let n = all.len().min(hours) as f32;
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
        let height =
            |q: &vesper_types::HourlyPoint| least + ((q.temperature_c - lo) / span) as f32 * tall;
        let hottest = h.iter().position(|q| (q.temperature_c - hi).abs() < 1e-9);
        for (i, q) in h.iter().enumerate() {
            let c = if i == 0 && starts_now {
                p.hot
            } else if (q.temperature_c - hi).abs() < 1e-9 {
                p.ink
            } else {
                p.bar
            };
            let bh = height(q);
            cx.block(x0 + step * i as f32, base - bh, step - 6.0, bh, c);
        }
        // The figure of the hour it is now and of the first of the hottest, over every bar they
        // reach across, and never one against the other.
        let mut end = f32::MIN;
        for i in [
            Some(0).filter(|_| starts_now),
            hottest.filter(|i| *i > 0 || !starts_now),
        ]
        .into_iter()
        .flatten()
        {
            let text = deg(cx.temp(h[i].temperature_c));
            let w = cx.cv.measure(cx.fonts, Face::Black, 26.0, 0.0, &text);
            let x = (x0 + step * i as f32).min(r.right() - 12.0 - w);
            if x < end + 8.0 {
                continue;
            }
            end = x + w;
            let under = h.iter().enumerate().filter(|(j, _)| {
                let left = x0 + step * *j as f32;
                left < x + w && left + step - 6.0 > x
            });
            let top = under.map(|(_, q)| height(q)).fold(0.0, f32::max);
            cx.t(
                Face::Black,
                26.0,
                0.0,
                Anchor::Left,
                x,
                base - top - 8.0,
                p.ink,
                1.0,
                &text,
            );
        }
        // The hours as often as asked, or as often as they stand apart.
        let label = |i: usize| match i {
            0 if starts_now => "now".to_string(),
            _ => hour_label(f, h[i].time.get(11..16).unwrap_or("")),
        };
        let widest = (0..h.len())
            .map(|i| cx.cv.measure(cx.fonts, Face::Black, 22.0, 0.0, &label(i)))
            .fold(0.0, f32::max);
        let every = (every..24)
            .find(|e| (*e == every || 24 % e == 0) && step * *e as f32 >= widest + 14.0)
            .unwrap_or(24);
        for i in (0..h.len()).step_by(every) {
            let (x, text) = (x0 + step * i as f32, label(i));
            if x + cx.cv.measure(cx.fonts, Face::Black, 22.0, 0.0, &text) > r.right() - 8.0 {
                break;
            }
            cx.t(
                Face::Black,
                22.0,
                0.0,
                Anchor::Left,
                x,
                label_y,
                p.mute,
                1.0,
                &text,
            );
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
