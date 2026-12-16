//! WORLD's widgets: the planet on the blue field with the real night laid over it, and a block
//! for every city: yellow where the sun is up, black where it is not.

use super::{stack, Ctx, Row, Screen};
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

        // Labels placed so they never overlap each other, home first.
        let list = cities(cx, o);
        let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
        let bounds = (r.x + 6.0, r.y + 6.0, r.x + r.w - 6.0, r.y + r.h - 6.0);
        // Home: the map's own, else the layout's place, else the home zone's city.
        let (home_name, (hlat, hlon), home_time) = match o.place("home") {
            Some(h) => (
                h.name.clone(),
                (h.lat, h.lon),
                timez::local(now, timez::zone(&h.zone)),
            ),
            None => (
                cx.home_place_name()
                    .unwrap_or_else(|| city(&geo::label_for_zone(&cx.m.layout.zones.home))),
                (cx.lat, cx.lon),
                cx.home.clone(),
            ),
        };
        let (hx, hy) = proj(hlon as f32, hlat as f32);
        let home_text = format!("{} {}", home_name, cx.hm(&home_time));
        let hw = cx.cv.measure(cx.fonts, Face::Black, 26.0, 0.0, &home_text) + 28.0;
        let (lx, ly) = place(&mut placed, bounds, hx, hy, hw, 42.0);
        cx.cv.rect(hx - 9.0, hy - 9.0, 18.0, 18.0, p.accent, 1.0);
        cx.cv.rect(hx - 9.0, hy - 9.0, 18.0, 4.0, p.black, 1.0);
        label(cx, lx, ly, &home_text, hw, true);
        for c in list.iter().take(MAX_CITIES) {
            let Some((lat, lon)) = c.at else {
                continue;
            };
            let (x, y) = proj(lon as f32, lat as f32);
            let l = timez::local(now, timez::zone(&c.zone));
            let text = format!("{} {}", c.map_label, cx.hm(&l));
            let w = cx.cv.measure(cx.fonts, Face::Black, 26.0, 0.0, &text) + 28.0;
            let (lx, ly) = place(&mut placed, bounds, x, y, w, 42.0);
            cx.cv.rect(x - 8.0, y - 8.0, 16.0, 16.0, p.ink, 1.0);
            label(cx, lx, ly, &text, w, false);
        }

        // The sun, where it is overhead.
        let sun = astro::subsolar(now);
        let (sx, sy) = proj(sun.lon as f32, sun.lat as f32);
        cx.cv.circle(sx, sy, 22.0, p.black, 1.0);
        cx.cv.circle(sx, sy, 17.0, p.accent, 1.0);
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
        let cy0 = r.y;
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
            cx.block(x, cy0, cw, r.h, bg);
            if r.h < 183.5 {
                city_compact(cx, (x, cy0, cw, r.h), c, &l, fg, o.flag("relative"));
                continue;
            }
            // As big as the block lets them be (five cities in 780 units are narrow).
            let mer = crate::format::meridiem(cx.m.formats(), l.h);
            let mer_w = match mer {
                Some(m) => cx.cv.measure(cx.fonts, Face::Black, 30.0, 0.0, m) + 12.0,
                None => 0.0,
            };
            let name = cx.fit_size(
                Face::Black,
                30.0,
                22.0,
                0.0,
                cw - 36.0 - mer_w,
                &c.block_label,
            );
            cx.t(
                Face::Black,
                name,
                0.0,
                Anchor::Left,
                x + 20.0,
                cy0 + 46.0,
                fg,
                1.0,
                &c.block_label,
            );
            let hm = crate::format::hm_bare(cx.m.formats(), l.h, l.m);
            let size = cx.fit_size(Face::Black, 72.0, 36.0, -1.0, cw - 32.0, &hm);
            cx.t(
                Face::Black,
                size,
                -1.0,
                Anchor::Left,
                x + 16.0,
                cy0 + 118.0,
                fg,
                1.0,
                &hm,
            );
            if let Some(mer) = mer {
                cx.t(
                    Face::Black,
                    30.0,
                    0.0,
                    Anchor::Right,
                    x + cw - 16.0,
                    cy0 + 46.0,
                    fg,
                    1.0,
                    mer,
                );
            }
            if !o.flag("relative") {
                continue;
            }
            let diff = (l.offset_min - cx.home.offset_min) as f32 / 60.0;
            let rel = if diff.abs() < 0.01 {
                "same time".to_string()
            } else if diff < 0.0 {
                format!("{} h behind", fmt_h(diff.abs()))
            } else {
                format!("{} h ahead", fmt_h(diff))
            };
            let size = cx.fit_size(Face::Bold, 24.0, 22.0, 0.0, cw - 36.0, &rel);
            cx.t(
                Face::Bold,
                size,
                0.0,
                Anchor::Left,
                x + 20.0,
                cy0 + 158.0,
                fg,
                1.0,
                &rel,
            );
        }
        r.h
    }
}

/// A city's block in a strip shorter than WORLD's (a bigger text size): the name, the time as
/// big as the height allows, and how far ahead or behind while there is room.
fn city_compact(
    cx: &mut Ctx,
    (x, y, w, h): (f32, f32, f32, f32),
    c: &City,
    l: &crate::timez::Local,
    fg: crate::palette::Rgb,
    relative: bool,
) {
    let inner = w - 36.0;
    let mer = crate::format::meridiem(cx.m.formats(), l.h);
    let mer_w = match mer {
        Some(m) => cx.cv.measure(cx.fonts, Face::Black, 26.0, 0.0, m) + 10.0,
        None => 0.0,
    };
    let name = cx.fit_size(Face::Black, 30.0, 22.0, 0.0, inner - mer_w, &c.block_label);
    let hm = crate::format::hm_bare(cx.m.formats(), l.h, l.m);
    let big = cx.fit_size(Face::Black, 72.0, 30.0, -1.0, inner, &hm);
    let diff = (l.offset_min - cx.home.offset_min) as f32 / 60.0;
    let rel = if diff.abs() < 0.01 {
        "same time".to_string()
    } else if diff < 0.0 {
        format!("{} h behind", fmt_h(diff.abs()))
    } else {
        format!("{} h ahead", fmt_h(diff))
    };
    let rs = cx.fit_size(Face::Bold, 24.0, 22.0, 0.0, inner, &rel);
    let mut rows = vec![
        Row::new(c.block_label.clone(), Face::Black, name, 22.0),
        Row::new(hm.clone(), Face::Black, big, 30.0),
    ];
    if relative && cx.cv.measure(cx.fonts, Face::Bold, rs, 0.0, &rel) <= inner {
        rows.push(Row::new(rel.clone(), Face::Bold, rs, 22.0).optional());
    }
    let at = stack(&rows, h, 14.0, 6.0);
    if let Some((b, s)) = at[0] {
        cx.t(
            Face::Black,
            s,
            0.0,
            Anchor::Left,
            x + 18.0,
            y + b,
            fg,
            1.0,
            &c.block_label,
        );
        if let Some(m) = mer {
            cx.t(
                Face::Black,
                s.min(26.0),
                0.0,
                Anchor::Right,
                x + w - 16.0,
                y + b,
                fg,
                1.0,
                m,
            );
        }
    }
    if let Some((b, s)) = at[1] {
        cx.t(
            Face::Black,
            s,
            -1.0,
            Anchor::Left,
            x + 16.0,
            y + b,
            fg,
            1.0,
            &hm,
        );
    }
    if let Some((b, s)) = at.get(2).copied().flatten() {
        cx.t(
            Face::Bold,
            s,
            0.0,
            Anchor::Left,
            x + 18.0,
            y + b,
            fg,
            1.0,
            &rel,
        );
    }
}

fn fmt_h(h: f32) -> String {
    if (h - h.round()).abs() < 0.01 {
        format!("{}", h.round() as i32)
    } else {
        format!("{h:.1}")
    }
}

/// "TORONTO" → "Toronto"; a label of three letters or fewer stays as it is.
fn city(label: &str) -> String {
    if label.chars().count() <= 3 {
        label.to_string()
    } else {
        super::now::title(label)
    }
}

fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// The first spot around a point where a `w`×`h` label fits inside `bounds` and clears the labels
/// already placed. Returns its top-left.
fn place(
    placed: &mut Vec<(f32, f32, f32, f32)>,
    bounds: (f32, f32, f32, f32),
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> (f32, f32) {
    let c = [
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
    for (px, py) in c {
        let r = (px, py, w, h);
        let inside = px >= bounds.0 && py >= bounds.1 && px + w <= bounds.2 && py + h <= bounds.3;
        if inside && !placed.iter().any(|q| overlaps(r, *q)) {
            placed.push(r);
            return (px, py);
        }
    }
    let r = (c[0].0, c[0].1, w, h);
    placed.push(r);
    (r.0, r.1)
}

/// A flat label block: black with white text; the home city is yellow with black text.
fn label(cx: &mut Ctx, x: f32, y: f32, text: &str, w: f32, hero: bool) {
    let p = cx.pal;
    let (bg, fg) = if hero {
        (p.yellow, p.ink)
    } else {
        (p.black, p.white)
    };
    cx.block(x, y, w, 42.0, bg);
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
