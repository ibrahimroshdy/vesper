//! WORLD's widgets: the planet on the blue field with the real night laid over it, and a block
//! for every city: yellow where the sun is up, black where it is not.

use super::{names, stack, Ctx, Row, Screen};
use crate::astro;
use crate::font::{Anchor, Face};
use crate::geo;
use crate::palette::{Palette, Rgb};
use crate::timez;
use crate::widgets::{OnField, Opts, Region, Scope, Widget};
use vesper_types::{DataKey, Layout, OptionSpec, Size};

const LAT_TOP: f32 = 74.0;
const LAT_BOTTOM: f32 = -52.0;
/// How far a wide region may crop the map toward the equator before it stops widening (and
/// sits in the middle of the region instead): to the Arctic circle and to New Zealand's south.
const LAT_TOP_MIN: f32 = 66.0;
const LAT_BOTTOM_MAX: f32 = -46.0;

/// The equirectangular map in a region: degrees to units, the left edge of longitude -180, and
/// the latitudes shown. Designed edge to edge in WORLD's 1240 by 434 (126 degrees tall, 360
/// wide); a wider region crops the poles a little to fill its width (never past
/// `LAT_TOP_MIN`..`LAT_BOTTOM_MAX`, then the map sits in the middle), a taller one centres it.
/// Never stretched: one degree is as wide as it is tall.
#[derive(Clone, Copy)]
struct Proj {
    px: f32,
    x0: f32,
    y0: f32,
    top: f32,
    bottom: f32,
}

impl Proj {
    fn fit(r: &Region) -> Proj {
        let full = LAT_TOP - LAT_BOTTOM;
        let by_w = r.w / 360.0;
        if by_w * full <= r.h + 0.5 {
            // As designed (and a taller region: the map in its middle).
            let spare = r.h - by_w * full;
            let dy = if spare > 0.5 { spare / 2.0 } else { 0.0 };
            return Proj {
                px: by_w,
                x0: r.x,
                y0: r.y + dy,
                top: LAT_TOP,
                bottom: LAT_BOTTOM,
            };
        }
        let least = LAT_TOP_MIN - LAT_BOTTOM_MAX;
        let span = (r.h / by_w).max(least);
        let px = r.h / span;
        // The cut comes off both ends in the share each has to give.
        let cut = full - span;
        let (give_top, give_bottom) = (LAT_TOP - LAT_TOP_MIN, LAT_BOTTOM_MAX - LAT_BOTTOM);
        let top = LAT_TOP - cut * give_top / (give_top + give_bottom);
        Proj {
            px,
            x0: r.x + (r.w - 360.0 * px) / 2.0,
            y0: r.y,
            top,
            bottom: top - span,
        }
    }

    fn at(&self, lon: f32, lat: f32) -> (f32, f32) {
        let lat = lat.clamp(self.bottom, self.top);
        (
            self.x0 + (180.0 + lon) * self.px,
            self.y0 + (self.top - lat) * self.px,
        )
    }
}
/// The most cities a map labels or a strip holds.
const MAX_CITIES: usize = 5;

/// A city on the wall: (map label, block label, latitude and longitude when known, zone).
struct City {
    map_label: String,
    block_label: String,
    at: Option<(f64, f64)>,
    zone: String,
}

/// The cities a widget shows: its own `cities` option, else the layout's strip of zones.
fn cities(cx: &Ctx, o: &Opts) -> Vec<City> {
    match o.places("cities") {
        Some(places) => places
            .into_iter()
            .map(|p| City {
                map_label: p.name.clone(),
                block_label: p.name.clone(),
                at: Some((p.lat, p.lon)),
                zone: p.zone,
            })
            .collect(),
        None => {
            cx.m.layout
                .zones
                .strip
                .iter()
                .map(|z| {
                    let pl = geo::place_for_zone(z);
                    City {
                        map_label: pl.as_ref().map(|p| city(p.label)).unwrap_or_default(),
                        block_label: city(&geo::label_for_zone(z)),
                        at: pl.map(|p| (p.lat, p.lon)),
                        zone: z.clone(),
                    }
                })
                .collect()
        }
    }
}

/// The map, edge to edge, with the night and the cities' times on it.
pub struct WorldMap;

impl Widget for WorldMap {
    fn kind(&self) -> &'static str {
        "world-map"
    }
    fn name(&self) -> &'static str {
        "Map"
    }
    fn icon(&self) -> &'static str {
        "globe"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Hero]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::place("home", "Home").inherit("home"),
            OptionSpec::places("cities", "Cities", 0, MAX_CITIES as i64).inherit("zones.strip"),
            OptionSpec::toggle("night", "Night", true),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        Vec::new()
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    /// The land, and the ink squares marking the cities.
    fn on_field(&self, p: &Palette) -> Vec<(Rgb, OnField)> {
        vec![(p.land, OnField::Mark), (p.ink, OnField::Mark)]
    }
    fn own_field(&self, p: &Palette) -> Rgb {
        p.blue
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let now = cx.m.now;

        // Equirectangular, edge to edge.
        let pj = Proj::fit(r);
        let native = pj.x0 == r.x && pj.y0 == r.y && pj.top == LAT_TOP;
        let px = pj.px;
        let (ox, oy) = (pj.x0 + 180.0 * px, pj.y0 + pj.top * px);
        // WORLD's own region keeps its exact arithmetic (the golden frames); any other clamps
        // to the latitudes it shows.
        let proj = move |lon: f32, lat: f32| {
            if native {
                (ox + lon * px, oy - lat * px)
            } else {
                pj.at(lon, lat)
            }
        };
        let (lat_top, lat_bottom) = (pj.top, pj.bottom);
        let rings: Vec<Vec<(f32, f32)>> = geo::coast()
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|&(lo, la)| proj(lo, la.clamp(lat_bottom, lat_top)))
                    .collect()
            })
            .collect();
        cx.cv.polygons_evenodd(&rings, p.land, 1.0);

        // Night: a flat black veil over the land and the sea, one step of twilight.
        let veils: &[(f64, f32)] = if o.flag("night") {
            &[(0.0, 0.34), (-12.0, 0.22)]
        } else {
            &[]
        };
        for &(elev, a) in veils {
            let (edge, dark_south) = astro::night_boundary(now, elev, 3.0);
            let mut poly: Vec<(f32, f32)> = edge
                .iter()
                .map(|&(lo, la)| proj(lo, la.clamp(lat_bottom, lat_top)))
                .collect();
            let (last, first) = (edge[edge.len() - 1].0, edge[0].0);
            let far = if dark_south { lat_bottom } else { lat_top };
            poly.push(proj(last, far));
            poly.push(proj(first, far));
            cx.cv.polygon(&poly, p.black, a);
        }

        // Home: the map's own, else the layout's place, else the home zone's city, else nowhere.
        let home = match o.place("home") {
            Some(h) => Some((
                h.name.clone(),
                (h.lat, h.lon),
                timez::local(now, timez::zone(&h.zone)),
            )),
            None => cx.spot.map(|at| (cx.home_name(), at, cx.home.clone())),
        };
        let mut pins: Vec<Pin> = home
            .iter()
            .map(|(name, (lat, lon), time)| Pin {
                at: proj(*lon as f32, *lat as f32),
                name: name.clone(),
                time: cx.hm(time),
            })
            .collect();
        // The first pins are home's: one, or none.
        let homes = pins.len();
        for c in cities(cx, o).into_iter().take(MAX_CITIES) {
            let Some((lat, lon)) = c.at else {
                continue;
            };
            // Home again needs no second label on the same square.
            if home.as_ref().is_some_and(|(name, (hlat, hlon), _)| {
                c.map_label == *name && (lat - hlat).abs() + (lon - hlon).abs() < 0.2
            }) {
                continue;
            }
            let l = timez::local(now, timez::zone(&c.zone));
            pins.push(Pin {
                at: proj(lon as f32, lat as f32),
                name: c.map_label,
                time: cx.hm(&l),
            });
        }

        // The sun, where it is overhead, under every square and label.
        let sun = astro::subsolar(now);
        let sun = proj(sun.lon as f32, sun.lat as f32);
        cx.cv.circle(sun.0, sun.1, 22.0, p.black, 1.0);
        cx.cv.circle(sun.0, sun.1, 17.0, p.accent, 1.0);

        // Every square, home's on top, then every label: no square over a label.
        for q in &pins[homes..] {
            let (x, y) = q.at;
            cx.cv.rect(x - 8.0, y - 8.0, 16.0, 16.0, p.ink, 1.0);
        }
        for q in &pins[..homes] {
            let (hx, hy) = q.at;
            cx.cv.rect(hx - 9.0, hy - 9.0, 18.0, 18.0, p.accent, 1.0);
            cx.cv.rect(hx - 9.0, hy - 9.0, 18.0, 4.0, p.black, 1.0);
        }
        let bounds = (r.x + 6.0, r.y + 6.0, r.x + r.w - 6.0, r.y + r.h - 6.0);
        let (cv, fonts) = (&*cx.cv, &mut *cx.fonts);
        let tags = tags(&pins, sun, bounds, &mut |s| {
            cv.measure(fonts, Face::Black, 26.0, 0.0, s) + 28.0
        });
        for (i, t) in tags.iter().enumerate() {
            if let Some(t) = t {
                label(cx, t.at.0, t.at.1, &t.text, t.at.2, i < homes);
            }
        }
        r.h
    }
}

/// A block per city: its name, its time, how far ahead or behind home.
pub struct CityClocks;

impl Widget for CityClocks {
    fn kind(&self) -> &'static str {
        "city-clocks"
    }
    fn name(&self) -> &'static str {
        "Cities"
    }
    fn icon(&self) -> &'static str {
        "clocks"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Strip]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 180.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::places("cities", "Cities", 1, MAX_CITIES as i64).inherit("zones.strip"),
            OptionSpec::toggle("relative", "Time diff", true),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        Vec::new()
    }
    fn has_data(&self, _o: &Opts, _s: Scope) -> bool {
        true
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let now = cx.m.now;
        let list = cities(cx, o);
        let n = list.len().clamp(1, MAX_CITIES);
        let gap = 12.0;
        let cw = (r.w - gap * (n as f32 - 1.0)) / n as f32;
        let tall = r.h >= 183.5;
        // AM and PM stand beside the names, or on every card beside the time when one of the
        // names needs its line to itself.
        let mer_width = |cx: &mut Ctx, size: f32| {
            [0, 12]
                .iter()
                .filter_map(|&h| crate::format::meridiem(cx.m.formats(), h))
                .map(|m| cx.cv.measure(cx.fonts, Face::Black, size, 0.0, m) + 12.0)
                .fold(0.0, f32::max)
        };
        let mut ms = if tall { 30.0 } else { 26.0 };
        let mut mer_w = mer_width(cx, ms);
        let by_time = mer_w > 0.0
            && list.iter().take(MAX_CITIES).any(|c| {
                cx.cv
                    .measure(cx.fonts, Face::Black, 22.0, 0.0, &c.block_label)
                    > cw - 36.0 - mer_w
            });
        if by_time && cw < 200.0 {
            ms = 22.0;
            mer_w = mer_width(cx, ms);
        }
        for (i, c) in list.iter().take(MAX_CITIES).enumerate() {
            let x = r.x + i as f32 * (cw + gap);
            let tz = timez::zone(&c.zone);
            let l = timez::local(now, tz);
            let e =
                c.at.map(|(lat, lon)| astro::solar_elevation(now, lat, lon))
                    .unwrap_or(if (6..18).contains(&l.h) { 10.0 } else { -10.0 });
            let day = e > astro::HORIZON;
            let (bg, fg) = if day {
                (p.yellow, p.ink)
            } else {
                (p.black, p.white)
            };
            cx.block(x, r.y, cw, r.h, bg);
            // As big as the block lets them be (five cities in 780 units are narrow).
            let mer = crate::format::meridiem(cx.m.formats(), l.h);
            let (by_name, beside) = if by_time { (0.0, mer_w) } else { (mer_w, 0.0) };
            let (ns, name) = names::fit(
                cx,
                Face::Black,
                (30.0, 22.0),
                cw - 36.0 - by_name,
                2,
                &c.block_label,
                &[],
            );
            let hm = crate::format::hm_bare(cx.m.formats(), l.h, l.m);
            let rel = o
                .flag("relative")
                .then(|| difference(cx, l.offset_min - cx.home.offset_min, cw - 36.0))
                .flatten();
            // Each line's baseline from the block's top, its size, face and left edge.
            let mut lines: Vec<(f32, f32, Face, f32, &str)> = Vec::new();
            let time;
            if tall {
                let first = if name.len() > 1 { 34.0 } else { 46.0 };
                for (k, n) in name.iter().enumerate() {
                    lines.push((first + 25.0 * k as f32, ns, Face::Black, 20.0, n));
                }
                let size = cx.fit_size(Face::Black, 72.0, 26.0, -1.0, cw - 32.0 - beside, &hm);
                time = Some((118.0, size));
                if let Some((s, rel)) = &rel {
                    lines.push((158.0, *s, Face::Bold, 20.0, rel));
                }
            } else {
                // A strip shorter than WORLD's (a bigger text size): the time as big as the
                // height allows, and how far ahead or behind while there is room.
                let big = cx.fit_size(Face::Black, 72.0, 30.0, -1.0, cw - 36.0 - beside, &hm);
                let mut rows: Vec<Row> = name
                    .iter()
                    .map(|n| Row::new(n.clone(), Face::Black, ns, 22.0))
                    .collect();
                rows.push(Row::new(hm.clone(), Face::Black, big, 30.0));
                if let Some((s, rel)) = &rel {
                    rows.push(Row::new(rel.clone(), Face::Bold, *s, 22.0).optional());
                }
                let at = stack(&rows, r.h, 14.0, 6.0);
                time = at[name.len()];
                let words = name.iter().chain(rel.iter().map(|(_, rel)| rel));
                let at = at.iter().enumerate().filter(|(k, _)| *k != name.len());
                for (n, (k, at)) in words.zip(at) {
                    let face = if k < name.len() {
                        Face::Black
                    } else {
                        Face::Bold
                    };
                    if let Some((b, s)) = *at {
                        lines.push((b, s, face, 18.0, n));
                    }
                }
            }
            for (b, s, face, dx, text) in &lines {
                cx.t(*face, *s, 0.0, Anchor::Left, x + dx, r.y + b, fg, 1.0, text);
            }
            if let Some((b, s)) = time {
                cx.t(
                    Face::Black,
                    s,
                    -1.0,
                    Anchor::Left,
                    x + 16.0,
                    r.y + b,
                    fg,
                    1.0,
                    &hm,
                );
            }
            if let Some(m) = mer {
                let at = if by_time {
                    time.map(|(b, s)| (b, ms.min(s)))
                } else {
                    lines.first().map(|l| (l.0, ms.min(l.1.max(26.0))))
                };
                if let Some((b, s)) = at {
                    cx.t(
                        Face::Black,
                        s,
                        0.0,
                        Anchor::Right,
                        x + cw - 16.0,
                        r.y + b,
                        fg,
                        1.0,
                        m,
                    );
                }
            }
        }
        r.h
    }
}

/// How far a city's clock is from home's, as many words as fit: "2 h 15 m behind", "2h 15m
/// behind", "-2h 15m". `None` in a block too narrow for any of them.
fn difference(cx: &mut Ctx, minutes: i32, width: f32) -> Option<(f32, String)> {
    let (h, m) = (minutes.abs() / 60, minutes.abs() % 60);
    let (way, sign) = if minutes < 0 {
        ("behind", "-")
    } else {
        ("ahead", "+")
    };
    let words = if minutes == 0 {
        ["same time", "same", "="].map(String::from)
    } else {
        let span = |gap: &str| match (h, m) {
            (h, 0) => format!("{h}{gap}h"),
            (0, m) => format!("{m}{gap}m"),
            (h, m) => format!("{h}{gap}h {m}{gap}m"),
        };
        [
            format!("{} {way}", span(" ")),
            format!("{} {way}", span("")),
            format!("{sign}{}", span("")),
        ]
    };
    words.into_iter().find_map(|w| {
        let s = cx.fit_size(Face::Bold, 24.0, 22.0, 0.0, width, &w);
        (cx.cv.measure(cx.fonts, Face::Bold, s, 0.0, &w) <= width).then_some((s, w))
    })
}

/// "TORONTO" → "Toronto"; a label of three letters or fewer, or with a figure in it ("UTC",
/// "GMT+3"), stays as it is.
pub(crate) fn city(label: &str) -> String {
    if label.chars().count() <= 3 || label.contains(|c: char| c.is_ascii_digit()) {
        label.to_string()
    } else {
        super::now::title(label)
    }
}

/// Left, top, width and height.
type Rect = (f32, f32, f32, f32);

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// How far a point is from a block.
fn distance(r: Rect, (x, y): (f32, f32)) -> f32 {
    let dx = (r.0 - x).max(x - r.0 - r.2).max(0.0);
    let dy = (r.1 - y).max(y - r.1 - r.3).max(0.0);
    dx.hypot(dy)
}

/// A city on the map: its square's middle, and what its label says.
struct Pin {
    at: (f32, f32),
    name: String,
    time: String,
}

/// A city's label where it goes.
#[derive(Clone)]
struct Tag {
    at: Rect,
    text: String,
    /// The name and the time, not the name alone.
    full: bool,
}

/// A label's height, and the room it leaves around a city's square (8 or 9 units a side).
const TAG_H: f32 = 42.0;
const SQUARE: f32 = 12.0;

/// The spots for a `w` wide label around a point, the best first: beside the square, above and
/// below it, then the same slid along to stay on the map, then the rows further out.
fn spots((x, y): (f32, f32), w: f32, bounds: Rect) -> Vec<(f32, f32)> {
    let h = TAG_H;
    let mut out = vec![
        (x + 16.0, y - h / 2.0),
        (x - 16.0 - w, y - h / 2.0),
        (x + 14.0, y - h - 8.0),
        (x - w - 14.0, y - h - 8.0),
        (x + 14.0, y + 8.0),
        (x - w - 14.0, y + 8.0),
        (x - w / 2.0, y - h - 16.0),
        (x - w / 2.0, y + 16.0),
        (x + 16.0, y - h - 30.0),
        (x + 16.0, y + 30.0),
    ];
    let slid = (x - w / 2.0).min(bounds.2 - w).max(bounds.0);
    let top = (y - h / 2.0).min(bounds.3 - h).max(bounds.1);
    for left in [x + 16.0, x - 16.0 - w] {
        out.extend([top, y - h + 9.0, y - 9.0].map(|t| (left, t)));
    }
    for k in 0..3 {
        let off = 16.0 + k as f32 * (h / 2.0 + 2.0);
        for top in [y - h - off, y + off] {
            for left in [
                slid,
                x - w / 2.0,
                x - 14.0,
                x + 14.0 - w,
                x + 16.0,
                x - 16.0 - w,
            ] {
                out.push((left, top));
            }
        }
    }
    out
}

/// Where each city's label goes, home's (the first) before any other: on the map, over no other
/// label and no city's square, and no nearer another city's square than its own (home's is the
/// only yellow one, so it cannot be mistaken). A city with no such spot for its name and time
/// has its name alone (the cards below say the time), and with none for that either only its
/// square. Home always has both.
fn tags(
    pins: &[Pin],
    sun: (f32, f32),
    bounds: Rect,
    width: &mut dyn FnMut(&str) -> f32,
) -> Vec<Option<Tag>> {
    let words: Vec<[(String, f32); 2]> = pins
        .iter()
        .map(|q| {
            [format!("{} {}", q.name, q.time), q.name.clone()].map(|s| {
                let w = width(&s);
                (s, w)
            })
        })
        .collect();
    let spot = |i: usize, w: f32, placed: &[Option<Tag>], clear: bool| {
        let own = pins[i].at;
        let ok = |r: &Rect| {
            r.0 >= bounds.0
                && r.1 >= bounds.1
                && r.0 + r.2 <= bounds.2
                && r.1 + r.3 <= bounds.3
                && !placed.iter().flatten().any(|t| overlaps(*r, t.at))
                && (!clear || distance(*r, sun) > 24.0)
                && pins.iter().enumerate().all(|(j, q)| {
                    (i * j == 0 || distance(*r, q.at) >= distance(*r, own) - 0.5)
                        && !overlaps(
                            *r,
                            (q.at.0 - SQUARE, q.at.1 - SQUARE, 2.0 * SQUARE, 2.0 * SQUARE),
                        )
                })
        };
        spots(own, w, bounds)
            .into_iter()
            .map(|(x, y)| (x, y, w, TAG_H))
            .find(ok)
    };
    let attempt = |order: &[usize], clear: bool| {
        let mut out: Vec<Option<Tag>> = vec![None; pins.len()];
        for &i in order {
            out[i] = words[i].iter().enumerate().find_map(|(k, (text, w))| {
                let at = spot(i, *w, &out, clear)?;
                Some(Tag {
                    at,
                    text: text.clone(),
                    full: k == 0,
                })
            });
            if i == 0 && !out[0].as_ref().is_some_and(|t| t.full) {
                if clear {
                    return vec![None; pins.len()];
                }
                // No free spot for home: beside its square, pushed back onto the map.
                let (text, w) = words[0][0].clone();
                let (x, y) = pins[0].at;
                let left = if x + 16.0 + w <= bounds.2 {
                    x + 16.0
                } else {
                    x - 16.0 - w
                };
                let left = left.min(bounds.2 - w).max(bounds.0);
                let top = (y - TAG_H / 2.0).min(bounds.3 - TAG_H).max(bounds.1);
                out[0] = Some(Tag {
                    at: (left, top, w, TAG_H),
                    text,
                    full: true,
                });
            }
        }
        out
    };
    let full = |t: &Option<Tag>| t.as_ref().is_some_and(|t| t.full);
    let worth = |tags: &[Option<Tag>]| -> usize {
        tags.iter()
            .map(|t| t.is_some() as usize + full(t) as usize)
            .sum()
    };
    let mut best: Vec<Option<Tag>> = Vec::new();
    // Clear of the sun too, unless that costs a label.
    for clear in [true, false] {
        let mut order: Vec<usize> = (0..pins.len()).collect();
        for _ in 0..=2 * pins.len() {
            let got = attempt(&order, clear);
            if best.is_empty() || worth(&got) > worth(&best) {
                best = got.clone();
            }
            // A city that went short is placed first (after home), and the rest fit around it.
            let Some(k) = (2..order.len()).find(|&k| !full(&got[order[k]])) else {
                break;
            };
            let i = order.remove(k);
            order.insert(1, i);
        }
        if best.iter().all(full) {
            break;
        }
    }
    best
}

/// A flat label block: black with white text; the home city is yellow with black text.
fn label(cx: &mut Ctx, x: f32, y: f32, text: &str, w: f32, hero: bool) {
    let p = cx.pal;
    let (bg, fg) = if hero {
        (p.yellow, p.ink)
    } else {
        (p.black, p.white)
    };
    cx.block(x, y, w, TAG_H, bg);
    cx.t(
        Face::Black,
        26.0,
        0.0,
        Anchor::Left,
        x + 14.0,
        y + 31.0,
        fg,
        1.0,
        text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::Fonts;
    use crate::gfx::Stage;
    use vesper_types::Formats;

    /// Cities all over, with the crowds that make a map hard: Europe, south Asia, both coasts.
    const CITIES: [(&str, f32, f32); 40] = [
        ("Los Angeles", 34.05, -118.24),
        ("San Francisco", 37.77, -122.42),
        ("San Diego", 32.72, -117.16),
        ("New York", 40.71, -74.01),
        ("Boston", 42.36, -71.06),
        ("Washington", 38.9, -77.04),
        ("Mexico City", 19.43, -99.13),
        ("Honolulu", 21.31, -157.86),
        ("Anchorage", 61.22, -149.9),
        ("Reykjavik", 64.15, -21.94),
        ("London", 51.51, -0.13),
        ("Paris", 48.85, 2.35),
        ("Amsterdam", 52.37, 4.89),
        ("Brussels", 50.85, 4.35),
        ("Frankfurt am Main", 50.11, 8.68),
        ("Berlin", 52.52, 13.41),
        ("Rome", 41.89, 12.48),
        ("Madrid", 40.42, -3.7),
        ("Tromsø", 69.65, 18.96),
        ("Istanbul", 41.01, 28.95),
        ("Cairo", 30.04, 31.24),
        ("Cape Town", -33.93, 18.42),
        ("Nairobi", -1.28, 36.82),
        ("Dubai", 25.07, 55.17),
        ("Abu Dhabi", 24.45, 54.4),
        ("Kolkata", 22.57, 88.36),
        ("Kathmandu", 27.72, 85.32),
        ("Dhaka", 23.71, 90.41),
        ("Ho Chi Minh City", 10.82, 106.63),
        ("Kuala Lumpur", 3.15, 101.69),
        ("Singapore", 1.29, 103.85),
        ("Tokyo", 35.69, 139.69),
        ("Sydney", -33.87, 151.21),
        ("Melbourne", -37.81, 144.96),
        ("Auckland", -36.85, 174.76),
        ("Suva", -18.14, 178.44),
        ("Rio de Janeiro", -22.91, -43.18),
        ("Sao Paulo", -23.55, -46.64),
        ("Buenos Aires", -34.61, -58.38),
        ("Ushuaia", -54.8, -68.3),
    ];

    #[test]
    fn no_label_is_over_another_or_a_square_or_off_the_map() {
        let mut seed = 7u64;
        let mut pick = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut fonts = Fonts::new();
        let (mut cities, mut named, mut timed) = (0usize, 0usize, 0usize);
        for set in 0..1500 {
            let mut list: Vec<(&str, f32, f32)> = Vec::new();
            for _ in 0..1 + pick(6) {
                let c = CITIES[pick(CITIES.len())];
                if !list.contains(&c) {
                    list.push(c);
                }
            }
            let (h, m) = (pick(24), pick(60));
            let sun = (pick(360) as f32 - 180.0, pick(47) as f32 - 23.0);
            for clock in [
                vesper_types::ClockFormat::H24,
                vesper_types::ClockFormat::H12,
            ] {
                let time = crate::format::hm(
                    Formats {
                        clock,
                        ..Formats::default()
                    },
                    h as u32,
                    m as u32,
                );
                for (w, h) in [(1280, 800), (1920, 1080), (1024, 600), (1080, 1920)] {
                    for scale in [1.0, 1.15, 1.3] {
                        let st = Stage::of(w, h, scale);
                        // WORLD's map: over the cards, as `widgets::templates` has it.
                        let r = Region::new("map", 20.0, 88.0, 1240.0, 434.0, Size::Hero)
                            .on(st.w, st.h);
                        let pj = Proj::fit(&r);
                        let pins: Vec<Pin> = list
                            .iter()
                            .map(|c| Pin {
                                at: pj.at(c.2, c.1),
                                name: c.0.into(),
                                time: time.clone(),
                            })
                            .collect();
                        let bounds = (r.x + 6.0, r.y + 6.0, r.x + r.w - 6.0, r.y + r.h - 6.0);
                        let tags = tags(&pins, pj.at(sun.0, sun.1), bounds, &mut |s| {
                            fonts.measure(Face::Black, 26.0 * st.u, 0.0, s) / st.u + 28.0
                        });
                        let what = format!("set {set}, {w}x{h} at {scale}, {time}: {list:?}");
                        let home = tags[0].as_ref().expect(&what);
                        assert!(home.full, "home went short: {what}");
                        for (i, t) in tags.iter().enumerate() {
                            cities += 1;
                            let Some(t) = t else { continue };
                            named += 1;
                            timed += t.full as usize;
                            let a = t.at;
                            assert!(
                                a.0 >= r.x && a.1 >= r.y,
                                "{:?} leaves the map: {what}",
                                t.text
                            );
                            assert!(
                                a.0 + a.2 <= r.x + r.w && a.1 + a.3 <= r.y + r.h,
                                "{:?} leaves the map: {what}",
                                t.text
                            );
                            for z in tags[i + 1..].iter().flatten() {
                                assert!(!overlaps(a, z.at), "{:?}, {:?}: {what}", t.text, z.text);
                            }
                            for q in &pins {
                                let sq = (q.at.0 - 9.0, q.at.1 - 9.0, 18.0, 18.0);
                                assert!(!overlaps(a, sq), "{:?} on {}: {what}", t.text, q.name);
                            }
                        }
                    }
                }
            }
        }
        // Keeping clear is no use if it is done by leaving names out.
        let share = |n: usize| n as f32 / cities as f32;
        assert!(
            share(named) > 0.98,
            "{} of the cities are named",
            share(named)
        );
        assert!(share(timed) > 0.9, "{} have their time", share(timed));
    }
}
