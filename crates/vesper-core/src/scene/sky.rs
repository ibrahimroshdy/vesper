//! SKY's widgets: the sun's path over the home place drawn straight onto the yellow field, and
//! the day's five prayers. (The sun's times, the moon and the next prayer are NOW's widgets.)

use super::{Ctx, Screen};
use crate::astro;
use crate::calendar;
use crate::font::{Anchor, Face};
use crate::palette::{Palette, Rgb};
use crate::timez;
use crate::widgets::{OnField, Opts, Region, Scope, Widget};
use vesper_types::{DataKey, Layout, OptionSpec, PrayerPayload, Rhythm, Size, PRAYERS};

/// The five prayers: (option id, name, HH:MM).
fn five(p: &PrayerPayload) -> [(&'static str, &'static str, &String); 5] {
    [
        (PRAYERS[0], "Fajr", &p.prayers.fajr),
        (PRAYERS[1], "Dhuhr", &p.prayers.dhuhr),
        (PRAYERS[2], "Asr", &p.prayers.asr),
        (PRAYERS[3], "Maghrib", &p.prayers.maghrib),
        (PRAYERS[4], "Isha", &p.prayers.isha),
    ]
}

/// The next prayer after `now`: (name, HH:MM, seconds away). After Isha it is tomorrow's Fajr.
pub(crate) fn next_prayer_in(p: &PrayerPayload, now: f64) -> Option<(String, String, f64)> {
    let tz = timez::zone(&p.timezone);
    for (_, n, s) in five(p) {
        if let Some(t) = timez::at_hhmm(now, tz, s) {
            if t > now {
                return Some((n.to_string(), s.clone(), t - now));
            }
        }
    }
    let t = timez::at_hhmm_tomorrow(now, tz, &p.prayers.fajr)?;
    Some(("Fajr".to_string(), p.prayers.fajr.clone(), t - now))
}

/// The prayer times a widget draws: the layout's place's (one set per wall).
fn prayer_payload(cx: &Ctx) -> Result<PrayerPayload, Option<String>> {
    cx.prayer_at(cx.m.layout.home.as_ref())
        .map(|w| w.payload.clone())
}

/// The sun's path through the day, the hours, the prayers as ticks and the sun where it is now.
pub struct SunArc;

impl Widget for SunArc {
    fn kind(&self) -> &'static str {
        "sun-arc"
    }
    fn name(&self) -> &'static str {
        "Sun path"
    }
    fn icon(&self) -> &'static str {
        "arc"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::L]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 300.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::toggle("prayerTicks", "Prayer ticks", true),
            OptionSpec::toggle("hourTicks", "Hour ticks", true),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        if o.flag("prayerTicks") && l.calendar.rhythm == Rhythm::Prayer {
            vec![calendar::prayer_key(l, None)]
        } else {
            Vec::new()
        }
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    /// The hour labels under the arc, the arc's land fill, the next prayer's hot tick.
    fn on_field(&self, p: &Palette) -> Vec<(Rgb, OnField)> {
        vec![
            (p.ink, OnField::Text),
            (p.land, OnField::Mark),
            (p.hot, OnField::Mark),
        ]
    }
    fn own_field(&self, p: &Palette) -> Rgb {
        p.yellow
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let clock = cx.m.formats();
        let now = cx.m.now;
        let start = timez::day_start(now, cx.tz);
        let sd = astro::sun_day(start, cx.lat, cx.lon);

        // The arc, drawn straight onto the field. SKY's region keeps its old geometry (its sun
        // dips under the blocks below at night); any other fits the arc and the hours inside.
        let native = (r.w, r.h) == (720.0, 452.0);
        let (gx0, gw) = (r.x + 20.0, r.w - 20.0);
        let horizon = if native {
            r.y + 372.0
        } else {
            r.y + r.h - 56.0
        };
        let rise = if native { 300.0 } else { horizon - r.y - 34.0 };
        let x_of = |t: f64| gx0 + ((t - start) / 86400.0) as f32 * gw;
        let peak = sd.noon_elevation.max(10.0);
        let k = if native {
            (300.0 / peak) as f32
        } else {
            rise / peak as f32
        };
        let y_of = |e: f64| {
            horizon
                - if e >= 0.0 {
                    e as f32 * k
                } else {
                    e as f32 * k * 0.25
                }
        };
        let pts: Vec<(f32, f32, f64)> = (0..=96)
            .map(|i| {
                let t = start + i as f64 * 900.0;
                let e = astro::solar_elevation(t, cx.lat, cx.lon);
                (x_of(t), y_of(e), e)
            })
            .collect();
        let day: Vec<(f32, f32)> = pts
            .iter()
            .filter(|q| q.2 >= astro::HORIZON)
            .map(|q| (q.0, q.1))
            .collect();
        if day.len() > 3 {
            // Flat paper under the day's curve.
            let mut poly = day.clone();
            poly.push((day[day.len() - 1].0, horizon));
            poly.push((day[0].0, horizon));
            cx.cv.polygon(&poly, p.land, 1.0);
            cx.cv.line(&day, 10.0, p.ink, 1.0, true);
        }
        cx.block(gx0, horizon, gw, 6.0, p.ink);
        let hours: &[u32] = if o.flag("hourTicks") {
            &[0, 6, 12, 18]
        } else {
            &[]
        };
        for &h in hours {
            let x = gx0 + h as f32 / 24.0 * gw;
            cx.block(x, horizon + 6.0, 4.0, 12.0, p.ink);
            cx.t(
                Face::Black,
                22.0,
                0.0,
                Anchor::Left,
                x + 8.0,
                horizon + 34.0,
                p.ink,
                1.0,
                &crate::format::hour(clock, h),
            );
        }
        let rhythm = cx.m.layout.calendar.rhythm;
        if rhythm == Rhythm::Sun && o.flag("prayerTicks") {
            // The sun's own moments as the ticks, the next one hot.
            let events = calendar::sun_events(start, cx.lat, cx.lon);
            let next = events.iter().find(|e| e.at > now).map(|e| e.name);
            for e in &events {
                let c = if next == Some(e.name) { p.hot } else { p.ink };
                cx.block(x_of(e.at) - 6.0, horizon - 34.0, 12.0, 34.0, c);
            }
        }
        let prayers = prayer_payload(cx)
            .ok()
            .filter(|_| o.flag("prayerTicks") && rhythm == Rhythm::Prayer);
        if let Some(pr) = &prayers {
            let next = next_prayer_in(pr, now).map(|n| n.0);
            let ptz = timez::zone(&pr.timezone);
            for (_, n, s) in five(pr) {
                if let Some(t) = timez::at_hhmm(now, ptz, s) {
                    let c = if next.as_deref() == Some(n) {
                        p.hot
                    } else {
                        p.ink
                    };
                    cx.block(x_of(t) - 6.0, horizon - 34.0, 12.0, 34.0, c);
                }
            }
        }
        let e_now = astro::solar_elevation(now, cx.lat, cx.lon);
        let (mut nx, mut ny) = (x_of(now), y_of(e_now));
        if !native {
            // The sun stays whole inside the region, late at night too.
            nx = nx.clamp(r.x + 26.0, r.x + r.w - 26.0);
            ny = ny.clamp(r.y + 26.0, r.y + r.h - 26.0);
        }
        cx.cv.circle(nx, ny, 26.0, p.black, 1.0);
        cx.cv.circle(
            nx,
            ny,
            19.0,
            if e_now >= astro::HORIZON {
                p.hot
            } else {
                p.paper
            },
            1.0,
        );
        r.h
    }
}

/// The day's five prayers, the next one lit, the past ones quieter.
pub struct PrayerList;

impl Widget for PrayerList {
    fn kind(&self) -> &'static str {
        "prayer-list"
    }
    fn name(&self) -> &'static str {
        "Prayers"
    }
    fn icon(&self) -> &'static str {
        "list"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::L]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (440.0, 300.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::prayers("prayers", "Prayers"),
            OptionSpec::toggle("dimPast", "Dim past", true),
        ]
    }
    fn needs(&self, _o: &Opts, l: &Layout, _s: Screen) -> Vec<DataKey> {
        if l.calendar.rhythm == Rhythm::Prayer {
            vec![calendar::prayer_key(l, None)]
        } else {
            Vec::new()
        }
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.layout.calendar.rhythm != Rhythm::Prayer || s.widgets.prayer.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let clock = cx.m.formats();
        let now = cx.m.now;
        let (rx, ly, rw, lh) = (r.x, r.y, r.w, r.h);
        cx.block(rx, ly, rw, lh, p.paper);
        if cx.m.layout.calendar.rhythm == Rhythm::Sun {
            sun_list(cx, r, o);
            return r.h;
        }
        let found = prayer_payload(cx);
        if let Ok(pr) = found {
            let next = next_prayer_in(&pr, now).map(|n| n.0);
            let ptz = timez::zone(&pr.timezone);
            let rows: Vec<(&str, &String)> = five(&pr)
                .into_iter()
                .filter(|(id, _, _)| o.has("prayers", id))
                .map(|(_, n, s)| (n, s))
                .collect();
            let rh = lh / rows.len().max(1) as f32;
            // Rows are 84 units in SKY; shorter ones scale the names and times down.
            let k = (rh / 84.0).min(1.0);
            for (i, (n, s)) in rows.iter().enumerate() {
                let y = ly + i as f32 * rh;
                let t = timez::at_hhmm(now, ptz, s).unwrap_or(now);
                let is_next = next.as_deref() == Some(*n);
                let past = t <= now && !is_next && o.flag("dimPast");
                let (bg, fg) = if is_next {
                    (p.blue, p.white)
                } else if past {
                    (p.paper, p.mute)
                } else {
                    (p.paper, p.ink)
                };
                cx.block(rx, y, rw, rh - 4.0, bg);
                cx.t(
                    Face::Black,
                    42.0 * k,
                    0.0,
                    Anchor::Left,
                    rx + 26.0,
                    y + rh / 2.0 + 14.0 * k,
                    fg,
                    1.0,
                    n,
                );
                cx.t(
                    Face::Black,
                    48.0 * k,
                    0.0,
                    Anchor::Right,
                    rx + rw - 26.0,
                    y + rh / 2.0 + 16.0 * k,
                    fg,
                    1.0,
                    &crate::format::hm_str(clock, s),
                );
            }
        } else {
            let text = match found {
                Err(Some(elsewhere)) => format!("No prayer times for {elsewhere}"),
                _ => "No prayer data".to_string(),
            };
            cx.t(
                Face::Bold,
                32.0,
                0.0,
                Anchor::Center,
                rx + rw / 2.0,
                ly + lh / 2.0,
                p.mute,
                1.0,
                &text,
            );
        }
        r.h
    }
}

/// The sun's day as the prayers' list (the `sun` rhythm): dawn, sunrise, golden hour, sunset and
/// dusk, the next one lit, the past ones quieter.
fn sun_list(cx: &mut Ctx, r: &Region, o: &Opts) {
    let p = cx.pal;
    let now = cx.m.now;
    let start = timez::day_start(now, cx.tz);
    let events = calendar::sun_events(start, cx.lat, cx.lon);
    let (rx, ly, rw, lh) = (r.x, r.y, r.w, r.h);
    if events.is_empty() {
        cx.t(
            Face::Bold,
            32.0,
            0.0,
            Anchor::Center,
            rx + rw / 2.0,
            ly + lh / 2.0,
            p.mute,
            1.0,
            "No sunrise or sunset today",
        );
        return;
    }
    let next = events.iter().find(|e| e.at > now).map(|e| e.name);
    let rh = lh / events.len() as f32;
    let k = (rh / 84.0).min(1.0);
    for (i, e) in events.iter().enumerate() {
        let y = ly + i as f32 * rh;
        let is_next = next == Some(e.name);
        let past = e.at <= now && !is_next && o.flag("dimPast");
        let (bg, fg) = if is_next {
            (p.blue, p.white)
        } else if past {
            (p.paper, p.mute)
        } else {
            (p.paper, p.ink)
        };
        let at = cx.hm(&timez::local(e.at, cx.tz));
        cx.block(rx, y, rw, rh - 4.0, bg);
        cx.t(
            Face::Black,
            (42.0 * k).max(22.0),
            0.0,
            Anchor::Left,
            rx + 26.0,
            y + rh / 2.0 + 14.0 * k,
            fg,
            1.0,
            e.name,
        );
        cx.t(
            Face::Black,
            (48.0 * k).max(22.0),
            0.0,
            Anchor::Right,
            rx + rw - 26.0,
            y + rh / 2.0 + 16.0 * k,
            fg,
            1.0,
            &at,
        );
    }
}
