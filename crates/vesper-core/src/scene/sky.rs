//! SKY's widgets: the sun's path over the home place drawn straight onto the yellow field, and
//! the day's five prayers. (The sun's times, the moon and the next prayer are NOW's widgets.)

use super::now::short_name;
use super::weather::centred;
use super::{Ctx, Screen, NO_PLACE};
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

/// The next prayer after `now`: (name, HH:MM, seconds away). After Isha it is tomorrow's Fajr, a
/// day after today's: the sun's time, so it is an hour more or less when the clocks change that
/// night.
pub(crate) fn next_prayer_in(p: &PrayerPayload, now: f64) -> Option<(String, String, f64)> {
    let tz = timez::zone(&p.timezone);
    for (_, n, s) in five(p) {
        if let Some(t) = timez::at_hhmm(now, tz, s) {
            if t > now {
                return Some((n.to_string(), s.clone(), t - now));
            }
        }
    }
    let t = timez::at_hhmm(now, tz, &p.prayers.fajr)? + 86_400.0;
    Some(("Fajr".to_string(), timez::local(t, tz).hhmm(), t - now))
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
            calendar::prayer_key(l, None).into_iter().collect()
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
        let Some((lat, lon)) = cx.spot else {
            centred(cx, r, Face::Black, 48.0, p.ink, NO_PLACE);
            return r.h;
        };
        let sd = astro::sun_day(start, lat, lon);

        // The arc, drawn straight onto the field. SKY's region keeps its old geometry; any other
        // fits the arc and the hours inside.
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
                let e = astro::solar_elevation(t, lat, lon);
                (x_of(t), y_of(e), e)
            })
            .collect();
        // Where the sun sets after midnight the day is two pieces, each its own curve.
        let days = pts.split(|q| q.2 < astro::HORIZON);
        for day in days.filter(|d| d.len() > 3) {
            // Flat paper under the day's curve.
            // A sun still up at midnight runs to the edge: the line's width stays inside it.
            let edge = r.right() - 6.0;
            let day: Vec<(f32, f32)> = day.iter().map(|q| (q.0.min(edge), q.1)).collect();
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
            let end = start + 86400.0;
            let events = calendar::sun_events_between(start, end, cx.tz, lat, lon);
            let next = events.iter().position(|e| e.at > now);
            for (i, e) in events.iter().enumerate() {
                let c = if next == Some(i) { p.hot } else { p.ink };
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
        let e_now = astro::solar_elevation(now, lat, lon);
        // The sun stays whole inside its part: in from the sides at midnight, and not drawn when
        // it is further below the horizon than the part goes.
        let nx = x_of(now).clamp(r.x + 26.0, r.right() - 26.0);
        let ny = y_of(e_now).max(r.y + 26.0);
        if ny + 26.0 <= r.bottom() {
            let face = if e_now >= astro::HORIZON {
                p.hot
            } else {
                p.paper
            };
            cx.cv.circle(nx, ny, 26.0, p.black, 1.0);
            cx.cv.circle(nx, ny, 19.0, face, 1.0);
        }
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
            calendar::prayer_key(l, None).into_iter().collect()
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
        cx.block(r.x, r.y, r.w, r.h, p.paper);
        if cx.m.layout.calendar.rhythm == Rhythm::Sun {
            sun_list(cx, r, o);
            return r.h;
        }
        let pr = match prayer_payload(cx) {
            Ok(pr) => pr,
            Err(Some(elsewhere)) => {
                let text = format!("No prayer times for {elsewhere}");
                centred(cx, r, Face::Bold, 32.0, p.mute, &text);
                return r.h;
            }
            Err(None) => {
                let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                let text = match cx.spot {
                    Some(_) => "No prayer data",
                    None => NO_PLACE,
                };
                cx.t(
                    Face::Bold,
                    32.0,
                    0.0,
                    Anchor::Center,
                    x,
                    y,
                    p.mute,
                    1.0,
                    text,
                );
                return r.h;
            }
        };
        let next = next_prayer_in(&pr, now).map(|n| n.0);
        let ptz = timez::zone(&pr.timezone);
        let rows: Vec<Moment> = five(&pr)
            .into_iter()
            .filter(|(id, _, _)| o.has("prayers", id))
            .map(|(_, n, s)| Moment {
                name: n,
                at: Some(crate::format::hm_str(clock, s)),
                next: next.as_deref() == Some(n),
                past: timez::at_hhmm(now, ptz, s).is_none_or(|t| t <= now) && o.flag("dimPast"),
            })
            .collect();
        table(cx, r, &rows);
        r.h
    }
}

/// One row of the day's list.
struct Moment {
    name: &'static str,
    /// Its time, as written; `None` for words about the whole day ("Sun up all day").
    at: Option<String>,
    next: bool,
    past: bool,
}

/// The day's moments as rows of one height: the next one lit, the past ones quieter. The names
/// share one size and the times another, as big as the longest name leaves room for beside its
/// time, so the table stays even; names that would be too small to read give way to short ones.
fn table(cx: &mut Ctx, r: &Region, rows: &[Moment]) {
    let p = cx.pal;
    let rh = r.h / rows.len().max(1) as f32;
    // Rows are 84 units in SKY; shorter ones scale the names and times down.
    let k = (rh / 84.0).min(1.0);
    let inner = r.w - 52.0;
    let fit = |cx: &mut Ctx, least: f32, short: bool| {
        let sizes = |f: f32| ((42.0 * k * f).max(22.0), (48.0 * k * f).max(22.0));
        let mut f = 1.0f32;
        loop {
            let (ns, ts) = sizes(f);
            let fits = rows.iter().all(|m| {
                let name = if short { short_name(m.name) } else { m.name };
                let at = m.at.as_deref().map_or(0.0, |at| {
                    24.0 + cx.cv.measure(cx.fonts, Face::Black, ts, 0.0, at)
                });
                cx.cv.measure(cx.fonts, Face::Black, ns, 0.0, name) + at <= inner
            });
            if fits {
                return Some((ns, ts));
            }
            if ns <= least {
                return None;
            }
            f -= 0.02;
        }
    };
    let (short, (name_size, time_size)) = match fit(cx, 26.0, false) {
        Some(sizes) => (false, sizes),
        None => (true, fit(cx, 22.0, true).unwrap_or((22.0, 22.0))),
    };
    for (i, m) in rows.iter().enumerate() {
        let y = r.y + i as f32 * rh;
        let (bg, fg) = if m.next {
            (p.blue, p.white)
        } else if m.past {
            (p.paper, p.mute)
        } else {
            (p.paper, p.ink)
        };
        cx.block(r.x, y, r.w, rh - 4.0, bg);
        cx.t(
            Face::Black,
            name_size,
            0.0,
            Anchor::Left,
            r.x + 26.0,
            y + rh / 2.0 + name_size / 3.0,
            fg,
            1.0,
            if short { short_name(m.name) } else { m.name },
        );
        if let Some(at) = &m.at {
            cx.t(
                Face::Black,
                time_size,
                0.0,
                Anchor::Right,
                r.right() - 26.0,
                y + rh / 2.0 + time_size / 3.0,
                fg,
                1.0,
                at,
            );
        }
    }
}

/// The sun's day as the prayers' list (the `sun` rhythm): dawn, sunrise, golden hour, sunset and
/// dusk, those that happen. A day the sun never rises or never sets in says so in its middle.
fn sun_list(cx: &mut Ctx, r: &Region, o: &Opts) {
    let now = cx.m.now;
    let Some((lat, lon)) = cx.spot else {
        return centred(cx, r, Face::Black, 42.0, cx.pal.ink, "No sun times");
    };
    let start = calendar::sun_start(now, cx.tz, lat, lon);
    let events = calendar::sun_events(start, lat, lon);
    let day = astro::sun_day(start, lat, lon);
    if events.is_empty() {
        let words = day.polar().unwrap_or("No sunrise or sunset today");
        return centred(cx, r, Face::Black, 42.0, cx.pal.ink, words);
    }
    let next = events.iter().position(|e| e.at > now);
    let mut rows: Vec<Moment> = events
        .iter()
        .enumerate()
        .map(|(i, e)| Moment {
            name: e.name,
            at: Some(cx.hm(&timez::local(e.at, cx.tz))),
            next: next == Some(i),
            past: e.at <= now && o.flag("dimPast"),
        })
        .collect();
    if let Some(words) = day.polar() {
        let noon = events.iter().filter(|e| e.at < day.noon).count();
        rows.insert(
            noon,
            Moment {
                name: words,
                at: None,
                next: false,
                past: false,
            },
        );
    }
    table(cx, r, &rows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_types::{Hijri, PrayerMethod, Prayers};

    fn cairo(fajr: &str) -> PrayerPayload {
        PrayerPayload {
            date: "23-04-2026".into(),
            weekday: "Thursday".into(),
            hijri: Hijri {
                date: "06-11-1447".into(),
                month: "Dhu al-Qadah".into(),
                year: "1447".into(),
            },
            prayers: Prayers {
                fajr: fajr.into(),
                dhuhr: "11:53".into(),
                asr: "15:29".into(),
                maghrib: "18:25".into(),
                isha: "19:45".into(),
            },
            method: PrayerMethod {
                id: 5,
                name: "Egyptian General Authority of Survey".into(),
            },
            timezone: "Africa/Cairo".into(),
        }
    }

    /// The times follow the sun, not the clock: the Fajr after a change of the clocks is a day
    /// after today's, at an hour more or less on the clock.
    #[test]
    fn tomorrows_fajr_is_a_day_after_todays_when_the_clocks_change_in_between() {
        let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp() as f64;
        // Cairo goes forward at the end of Thursday 23 April 2026, and back on 29 October.
        for (now, today, next, when) in [
            (
                "2026-04-23T20:00:00Z",
                "03:52",
                "04:52",
                "2026-04-24T01:52:00Z",
            ),
            (
                "2026-10-29T20:00:00Z",
                "05:40",
                "04:40",
                "2026-10-30T02:40:00Z",
            ),
            (
                "2026-12-17T20:00:00Z",
                "05:14",
                "05:14",
                "2026-12-18T03:14:00Z",
            ),
        ] {
            let (name, clock, secs) = next_prayer_in(&cairo(today), at(now)).unwrap();
            assert_eq!((name.as_str(), clock.as_str()), ("Fajr", next), "{now}");
            assert_eq!(secs, at(when) - at(now), "{now}");
        }
    }
}
