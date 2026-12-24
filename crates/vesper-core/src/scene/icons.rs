//! Weather glyphs and the moon, as flat bold shapes (no outlines, no gradients, no glow). `bg`
//! is the colour behind the glyph, so cut-outs (the crescent's bite) match it.

use super::Ctx;
use crate::palette::Rgb;
use std::f32::consts::PI;

/// WMO weather-interpretation code → short label for the screen.
pub fn weather_label(code: u32) -> &'static str {
    match code {
        0 => "CLEAR",
        1 => "MOSTLY CLEAR",
        2 => "PARTLY CLOUDY",
        3 => "OVERCAST",
        45 | 48 => "FOG",
        51 | 53 | 55 => "DRIZZLE",
        56 | 57 => "FREEZING DRIZZLE",
        61 | 63 | 65 => "RAIN",
        66 | 67 => "FREEZING RAIN",
        71 | 73 | 75 | 77 => "SNOW",
        80..=82 => "SHOWERS",
        85 | 86 => "SNOW SHOWERS",
        95 => "THUNDERSTORM",
        96 | 99 => "THUNDER, HAIL",
        _ => "—",
    }
}

fn sun(cx: &mut Ctx, x: f32, y: f32, r: f32) {
    let (ink, yellow) = (cx.pal.ink, cx.pal.accent);
    for i in 0..8 {
        let a = i as f32 * PI / 4.0;
        cx.cv.line(
            &[
                (x + a.cos() * (r + 8.0), y + a.sin() * (r + 8.0)),
                (x + a.cos() * (r + 18.0), y + a.sin() * (r + 18.0)),
            ],
            6.0,
            ink,
            1.0,
            false,
        );
    }
    cx.cv.circle(x, y, r + 4.0, ink, 1.0);
    cx.cv.circle(x, y, r, yellow, 1.0);
}

fn crescent(cx: &mut Ctx, x: f32, y: f32, r: f32, bg: Rgb) {
    let ink = cx.pal.ink;
    cx.cv.circle(x, y, r, ink, 1.0);
    cx.cv.circle(x + r * 0.55, y - r * 0.3, r * 0.85, bg, 1.0);
}

fn cloud(cx: &mut Ctx, x: f32, y: f32, s: f32, c: Rgb) {
    cx.cv.circle(x - s * 0.45, y + s * 0.1, s * 0.38, c, 1.0);
    cx.cv.circle(x + s * 0.05, y - s * 0.15, s * 0.5, c, 1.0);
    cx.cv.circle(x + s * 0.5, y + s * 0.12, s * 0.36, c, 1.0);
    cx.cv
        .rect(x - s * 0.45, y + s * 0.1, s * 0.95, s * 0.38, c, 1.0);
}

fn drops(cx: &mut Ctx, x: f32, y: f32, s: f32, n: usize) {
    let c = cx.pal.accent;
    for i in 0..n {
        let dx = (i as f32 - (n as f32 - 1.0) / 2.0) * s * 0.42;
        cx.cv.line(
            &[(x + dx + 3.0, y), (x + dx - 3.0, y + s * 0.4)],
            6.0,
            c,
            1.0,
            false,
        );
    }
}

/// One glyph for a WMO code, `s` ≈ half width.
pub fn weather(cx: &mut Ctx, code: u32, is_day: bool, x: f32, y: f32, s: f32, bg: Rgb) {
    let ink = cx.pal.ink;
    match code {
        0 | 1 => {
            if is_day {
                sun(cx, x, y, s * 0.42)
            } else {
                crescent(cx, x, y, s * 0.6, bg)
            }
        }
        2 => {
            if is_day {
                sun(cx, x - s * 0.3, y - s * 0.3, s * 0.3)
            } else {
                crescent(cx, x - s * 0.3, y - s * 0.3, s * 0.4, bg)
            }
            cloud(cx, x + s * 0.1, y + s * 0.2, s * 0.9, ink);
        }
        3 => cloud(cx, x, y, s * 1.1, ink),
        45 | 48 => {
            for i in 0..4 {
                let yy = y - s * 0.35 + i as f32 * s * 0.27;
                let w = if i % 2 == 0 { s * 0.9 } else { s * 0.65 };
                cx.cv.rect(x - w, yy, w * 2.0, 6.0, ink, 1.0);
            }
        }
        51..=57 | 61..=67 | 80..=82 => {
            cloud(cx, x, y - s * 0.2, s, ink);
            drops(cx, x, y + s * 0.3, s, 3);
        }
        71..=77 | 85 | 86 => {
            cloud(cx, x, y - s * 0.2, s, ink);
            for i in 0..3 {
                cx.cv.circle(
                    x + (i as f32 - 1.0) * s * 0.42,
                    y + s * 0.5,
                    5.0,
                    cx.pal.blue,
                    1.0,
                );
            }
        }
        95..=99 => {
            cloud(cx, x, y - s * 0.25, s, ink);
            let yel = cx.pal.accent;
            cx.cv.polygon(
                &[
                    (x + 4.0, y + s * 0.05),
                    (x - s * 0.28, y + s * 0.42),
                    (x - 1.0, y + s * 0.42),
                    (x - s * 0.2, y + s * 0.82),
                    (x + s * 0.3, y + s * 0.3),
                    (x + 1.0, y + s * 0.3),
                ],
                yel,
                1.0,
            );
        }
        _ => cloud(cx, x, y, s, ink),
    }
}

/// The moon as a disc: a pale lit face on an ink limb, ringed in white.
pub fn moon_disc(cx: &mut Ctx, x: f32, y: f32, r: f32, elongation: f32, waxing: bool) {
    let lit = Rgb(255, 244, 205);
    let (ink, white) = (cx.pal.black, cx.pal.white);
    cx.cv.circle(x, y, r + 4.0, white, 1.0);
    cx.cv.circle(x, y, r, ink, 1.0);
    let s = if waxing { 1.0 } else { -1.0 };
    let t = (elongation * PI / 180.0).cos();
    let n = 48;
    let mut pts = Vec::with_capacity(2 * n + 2);
    for i in 0..=n {
        let th = -PI / 2.0 + PI * i as f32 / n as f32;
        pts.push((x + s * r * th.cos(), y + r * th.sin()));
    }
    for i in 0..=n {
        let th = PI / 2.0 - PI * i as f32 / n as f32;
        pts.push((x + s * r * th.cos() * t, y + r * th.sin()));
    }
    cx.cv.polygon(&pts, lit, 1.0);
}
