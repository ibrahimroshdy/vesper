//! Pictures of a screen drawn on the hub with the screen's own renderer (vesper-core is pure, so the
//! same layout, data and instant give the same pixels the screen shows): the panel's mirror, the
//! draft preview, a version's picture, and finished frames for picture frames (e-paper, a browser).
//!
//! A picture frame gets its display's colour depth: grey, black and white by luminance, black,
//! white and red, or RGB565 levels. A still display (`animated: false`) gets the settled page
//! and no seconds, so its picture changes once a minute at most.

use crate::cache::Registry;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use vesper_core::panel::{Fit, Panel};
use vesper_core::scene::{schedule, Card, Link, Model, Page};
use vesper_types::{Depth, Layout, WidgetData, WidgetSet};

/// The panel's pictures fit in this (the screen's design canvas).
pub const MIRROR_MAX: (u32, u32) = (1280, 800);
/// Frames for picture frames fit in this; a bigger display scales the frame up itself. A renderer
/// holds four canvases, so this bounds the hub's memory (about 37 MB at the cap).
pub const FRAME_MAX: (u32, u32) = (1920, 1200);

/// `(w, h)` scaled down, keeping its shape, to fit in `max`; never scaled up.
pub fn fit(size: (u32, u32), max: (u32, u32)) -> (u32, u32) {
    let (w, h) = (size.0.max(1), size.1.max(1));
    if w <= max.0 && h <= max.1 {
        return (w, h);
    }
    let k = (max.0 as f64 / w as f64).min(max.1 as f64 / h as f64);
    (
        ((w as f64 * k).round() as u32).max(1),
        ((h as f64 * k).round() as u32).max(1),
    )
}

/// The most a frame of this shape may be: `FRAME_MAX`, turned for an upright screen (the same
/// pixels, so the same memory).
pub fn frame_cap(size: (u32, u32)) -> (u32, u32) {
    if size.1 > size.0 {
        (FRAME_MAX.1, FRAME_MAX.0)
    } else {
        FRAME_MAX
    }
}

/// A picture frame's picture: the pixels it reported (`page`) at the owner's picture size, within
/// the cap for its shape. Always the screen's shape, so the picture fills it exactly.
pub fn frame_size(page: (u32, u32), size: vesper_types::RenderSize) -> (u32, u32) {
    let want = size.apply(page);
    fit(want, frame_cap(want))
}

/// The default set every screen without data of its own draws from: the registry's last reads.
pub fn widget_set(reg: &Registry) -> WidgetSet {
    widget_set_of(&reg.snapshot())
}

/// A `/api/v1/widgets` list as the typed set the renderer reads.
pub fn widget_set_of(list: &[WidgetData<Value>]) -> WidgetSet {
    let mut set = WidgetSet::default();
    for w in list {
        if let Ok(v) = serde_json::to_value(w) {
            set.merge_json(&v);
        }
    }
    set
}

/// The design canvas the changed areas are measured on.
pub const DESIGN: (u32, u32) = (1280, 800);
/// At most this many rectangles name a change; more are merged.
pub const MAX_RECTS: usize = 8;
/// Pixels are compared in square cells this many pixels wide.
const CELL: usize = 8;
/// Changed boxes closer than this (pixels, either way) are one change.
const NEAR: usize = 24;

/// A changed area of a picture, in design units (1280 by 800).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// A box in pixels, `x0..x1` by `y0..y1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bx {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl Bx {
    fn union(self, o: Bx) -> Bx {
        Bx {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    fn area(self) -> usize {
        (self.x1 - self.x0) * (self.y1 - self.y0)
    }
    /// The gap between two boxes along the axis where it is widest; 0 when they touch.
    fn gap(self, o: Bx) -> usize {
        let gx =
            o.x0.saturating_sub(self.x1)
                .max(self.x0.saturating_sub(o.x1));
        let gy =
            o.y0.saturating_sub(self.y1)
                .max(self.y0.saturating_sub(o.y1));
        gx.max(gy)
    }
}

/// Where two renders of the same size (RGBA) differ, as at most [`MAX_RECTS`] rectangles in
/// design units, top to bottom. Nearby changes are one rectangle; when there are still too many,
/// the two whose union adds least are merged until they fit. Every changed pixel is inside one.
pub fn changed_rects(a: &[u8], b: &[u8], size: (u32, u32)) -> Vec<Rect> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    if w == 0 || h == 0 || a.len() != w * h * 4 || b.len() != a.len() {
        return Vec::new();
    }
    let (cols, rows) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let mut cell = vec![false; cols * rows];
    for y in 0..h {
        let row = y * w * 4;
        for c in 0..cols {
            let (s, e) = (row + c * CELL * 4, row + ((c + 1) * CELL).min(w) * 4);
            if a[s..e] != b[s..e] {
                cell[(y / CELL) * cols + c] = true;
            }
        }
    }
    // Connected cells (corners touching count) are one box.
    let mut boxes: Vec<Bx> = Vec::new();
    let mut seen = vec![false; cell.len()];
    for start in 0..cell.len() {
        if !cell[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let (mut c0, mut r0, mut c1, mut r1) = (cols, rows, 0, 0);
        while let Some(i) = stack.pop() {
            let (r, c) = (i / cols, i % cols);
            (c0, r0, c1, r1) = (c0.min(c), r0.min(r), c1.max(c), r1.max(r));
            for dr in [-1i64, 0, 1] {
                for dc in [-1i64, 0, 1] {
                    let (nr, nc) = (r as i64 + dr, c as i64 + dc);
                    if nr < 0 || nc < 0 || nr >= rows as i64 || nc >= cols as i64 {
                        continue;
                    }
                    let j = nr as usize * cols + nc as usize;
                    if cell[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        boxes.push(Bx {
            x0: c0 * CELL,
            y0: r0 * CELL,
            x1: ((c1 + 1) * CELL).min(w),
            y1: ((r1 + 1) * CELL).min(h),
        });
    }
    // Near boxes are one change.
    'near: loop {
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                if boxes[i].gap(boxes[j]) <= NEAR {
                    let o = boxes.swap_remove(j);
                    boxes[i] = boxes[i].union(o);
                    continue 'near;
                }
            }
        }
        break;
    }
    // Still too many: merge the pair whose union adds the least area.
    while boxes.len() > MAX_RECTS {
        let mut best = (usize::MAX, 0, 1);
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let u = boxes[i].union(boxes[j]);
                let cost = u.area().saturating_sub(boxes[i].area() + boxes[j].area());
                if cost < best.0 {
                    best = (cost, i, j);
                }
            }
        }
        let o = boxes.swap_remove(best.2);
        boxes[best.1] = boxes[best.1].union(o);
    }
    let (sx, sy) = (DESIGN.0 as f64 / w as f64, DESIGN.1 as f64 / h as f64);
    let mut out: Vec<Rect> = boxes
        .into_iter()
        .map(|b| {
            let x0 = (b.x0 as f64 * sx).floor() as u32;
            let y0 = (b.y0 as f64 * sy).floor() as u32;
            let x1 = ((b.x1 as f64 * sx).ceil() as u32).min(DESIGN.0);
            let y1 = ((b.y1 as f64 * sy).ceil() as u32).min(DESIGN.1);
            Rect {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            }
        })
        .collect();
    out.sort_by_key(|r| (r.y, r.x));
    out
}

/// The `X-Vesper-Changed` value: `x,y,w,h;x,y,w,h`, empty when nothing changed.
pub fn changed_header(rects: &[Rect]) -> String {
    rects
        .iter()
        .map(|r| format!("{},{},{},{}", r.x, r.y, r.w, r.h))
        .collect::<Vec<_>>()
        .join(";")
}

/// One picture to draw.
pub struct Shot<'a> {
    pub layout: &'a Layout,
    pub widgets: &'a WidgetSet,
    pub size: (u32, u32),
    /// Unix seconds.
    pub now: f64,
    /// Hold this page; `None` follows the rotation.
    pub pin: Option<Page>,
    /// Slides and seconds; off for still displays.
    pub animated: bool,
    pub depth: Depth,
    pub version: &'a str,
    /// Draw this card instead of the pages: a waiting screen's claim code, or its name while the
    /// panel's Identify lasts.
    pub card: Option<Card<'a>>,
    /// The screen's edges, text size and turn (`Fit::default()` for a layout's own picture).
    pub fit: Fit,
    /// The screen's name, for a top bar that shows it; `None` for a layout's own picture.
    pub screen: Option<&'a str>,
    /// The photos its photo pages draw (`Model::photos`); empty for none.
    pub photos: &'a [vesper_core::photo::Photo],
}

/// A card to draw, owned, so it can cross to a blocking thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardText {
    /// The claim code, and the panel's address when the hub knows it.
    Claim {
        code: String,
        panel: Option<String>,
    },
    Identify(String),
    /// The calibration card: the mode's words, the text size, 10 cm in the picture's pixels.
    Calibrate {
        mode: String,
        text_scale: u16,
        ruler_px: Option<u32>,
    },
}

impl CardText {
    pub fn card(&self) -> Card<'_> {
        match self {
            CardText::Claim { code, panel } => Card::Claim {
                code,
                panel: panel.as_deref(),
            },
            CardText::Identify(name) => Card::Identify { name },
            CardText::Calibrate {
                mode,
                text_scale,
                ruler_px,
            } => Card::Calibrate {
                mode,
                text_scale: *text_scale,
                ruler_px: *ruler_px,
            },
        }
    }
}

/// The most pixels the kept renderers may add up to: a picture frame's at the cap and the panel's
/// mirror (about 53 MB at four canvases of 4 bytes a pixel). Measured on 2026-11-11 the hub was
/// 37 to 47 MiB with one of each kept, under its 192 MiB limit.
pub const KEEP_PIXELS: u64 =
    FRAME_MAX.0 as u64 * FRAME_MAX.1 as u64 + MIRROR_MAX.0 as u64 * MIRROR_MAX.1 as u64;

/// Renderers, kept between requests: building one parses the fonts and allocates its canvases.
/// Pictures are drawn one at a time under one lock, so a burst of requests (a mirror, thumbnails,
/// previews) waits its turn instead of each allocating a renderer of tens of MB, which
/// OOM-killed the hub at its 192Mi limit on 2026-11-13. One renderer is kept per size, the most
/// recently used, within `KEEP_PIXELS`: the mirror and a browser screen's frames, two sizes, no
/// longer throw each other's renderer away on every request.
#[derive(Default)]
pub struct Frames {
    /// Kept renderers, least recently used first.
    idle: Mutex<Vec<Panel>>,
    /// Each picture gets a fresh revision, so a kept renderer never reuses a cached page
    /// drawn for another layout.
    rev: AtomicU64,
    /// Renderers at work now, and the most there have ever been at once (a test reads it).
    drawing: std::sync::atomic::AtomicUsize,
    peak: std::sync::atomic::AtomicUsize,
    /// Renderers built and pictures drawn since start, and the time spent drawing (`/metrics`).
    built: std::sync::atomic::AtomicUsize,
    drawn: std::sync::atomic::AtomicUsize,
    draw_micros: AtomicU64,
}

/// The model a shot is drawn from (the same for its tag and its picture).
fn model_of<'a>(shot: &Shot<'a>) -> Model<'a> {
    let mut m = Model::new(shot.now, shot.layout, shot.widgets);
    m.version = Some(shot.version);
    m.screen = shot.screen;
    m.link = Link::Live;
    m.pin = shot.pin;
    m.card = shot.card;
    m.photos = shot.photos;
    if !shot.animated && m.pin.is_none() {
        // The settled page: whatever the rotation is on, at rest.
        m.pin = Some(schedule(&m).page);
    }
    m
}

/// A still picture's ETag from what it is drawn from, before drawing it, so an unchanged picture
/// is answered with a 304 and costs no render: the layout, the data (without the clock widget,
/// which is read every second and never drawn from), the minute, the page the rotation is on,
/// the size, depth, card, edges, screen name and version. `None` for an animated picture: its
/// seconds and slides move with every frame.
pub fn still_etag(shot: &Shot) -> Option<String> {
    use sha2::Digest;
    if shot.animated {
        return None;
    }
    let m = model_of(shot);
    let data = shot.widgets.without_clock();
    let minute = (shot.now / 60.0).floor() as i64;
    let what = format!(
        "{:?}",
        (
            shot.layout,
            &data,
            minute,
            m.pin,
            shot.size,
            shot.depth,
            shot.card,
            shot.fit,
            shot.screen,
            shot.version,
            shot.photos,
        )
    );
    let h = sha2::Sha256::digest(what.as_bytes());
    Some(format!("\"{}\"", &crate::keys::hex(&h)[..16]))
}

impl Frames {
    /// The most renderers that have been at work at the same moment.
    pub fn peak_drawing(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }

    /// Renderers built since start.
    pub fn built(&self) -> usize {
        self.built.load(Ordering::SeqCst)
    }

    /// Pictures drawn since start.
    pub fn drawn(&self) -> usize {
        self.drawn.load(Ordering::SeqCst)
    }

    /// Seconds spent drawing since start.
    pub fn draw_seconds(&self) -> f64 {
        self.draw_micros.load(Ordering::SeqCst) as f64 / 1e6
    }

    /// The pixels of the renderers kept now.
    pub fn kept_pixels(&self) -> u64 {
        let idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        idle.iter()
            .map(|p| p.size().0 as u64 * p.size().1 as u64)
            .sum()
    }

    pub fn png(&self, shot: &Shot) -> Result<Vec<u8>, String> {
        let rgba = self.rgba(shot);
        encode(&rgba, shot.size.0, shot.size.1, shot.depth)
    }

    /// The picture as opaque RGBA at `shot.size`, before any depth is applied: the screen's
    /// pages in its safe area at its text size, the margin black, turned when `shot.fit` says.
    pub fn rgba(&self, shot: &Shot) -> Vec<u8> {
        let (w, h) = shot.size;
        let started = std::time::Instant::now();
        // Held until the picture is copied out: one renderer at work, ever.
        let mut idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        let mut r = match idle.iter().position(|p| p.size() == (w, h)) {
            Some(i) => {
                let mut p = idle.remove(i);
                p.set(w, h, shot.fit);
                p
            }
            None => {
                // Free the least recently used until the new one fits the budget.
                let want = w as u64 * h as u64;
                let kept = |v: &Vec<Panel>| -> u64 {
                    v.iter()
                        .map(|p| p.size().0 as u64 * p.size().1 as u64)
                        .sum()
                };
                while !idle.is_empty() && kept(&idle) + want > KEEP_PIXELS {
                    drop(idle.remove(0));
                }
                self.built.fetch_add(1, Ordering::SeqCst);
                Panel::new(w, h, shot.fit)
            }
        };
        let mut m = model_of(shot);
        m.rev = self.rev.fetch_add(1, Ordering::Relaxed) + 1;
        r.renderer().set_seconds(shot.animated);
        let now_drawing = self.drawing.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now_drawing, Ordering::SeqCst);
        r.render(&m);
        self.drawing.fetch_sub(1, Ordering::SeqCst);
        let out = r.rgba().to_vec();
        idle.push(r);
        self.drawn.fetch_add(1, Ordering::SeqCst);
        self.draw_micros
            .fetch_add(started.elapsed().as_micros() as u64, Ordering::SeqCst);
        out
    }
}

fn luma(px: &[u8]) -> u8 {
    (0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64).round() as u8
}

/// RGBA (opaque) to a PNG in the display's depth.
pub fn encode(rgba: &[u8], w: u32, h: u32, depth: Depth) -> Result<Vec<u8>, String> {
    use png::{BitDepth, ColorType};
    let px = rgba.chunks_exact(4);
    let (color, bits, data, palette): (ColorType, BitDepth, Vec<u8>, Option<Vec<u8>>) = match depth
    {
        Depth::Rgb => (
            ColorType::Rgb,
            BitDepth::Eight,
            px.flat_map(|p| [p[0], p[1], p[2]]).collect(),
            None,
        ),
        Depth::Rgb565 => (
            ColorType::Rgb,
            BitDepth::Eight,
            // Five, six and five bits, widened back so the PNG shows what the panel will.
            px.flat_map(|p| {
                let (r, g, b) = (p[0] >> 3, p[1] >> 2, p[2] >> 3);
                [
                    (r << 3) | (r >> 2),
                    (g << 2) | (g >> 4),
                    (b << 3) | (b >> 2),
                ]
            })
            .collect(),
            None,
        ),
        Depth::Gray => (
            ColorType::Grayscale,
            BitDepth::Eight,
            px.map(luma).collect(),
            None,
        ),
        Depth::Bw => (
            ColorType::Grayscale,
            BitDepth::One,
            pack(rgba, w, 1, |p| u8::from(luma(p) >= 128)),
            None,
        ),
        Depth::ThreeColour => (
            ColorType::Indexed,
            BitDepth::Two,
            // 0 black, 1 white, 2 red: a strongly red pixel is red, the rest by luminance.
            pack(rgba, w, 2, |p| {
                let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
                if r > 120 && r - g > 80 && r - b > 80 {
                    2
                } else {
                    u8::from(luma(p) >= 128)
                }
            }),
            Some(vec![0, 0, 0, 255, 255, 255, 200, 0, 0]),
        ),
    };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(bits);
        if let Some(p) = palette {
            enc.set_palette(p);
        }
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(&data).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Pack one value of `bits` bits per pixel, rows padded to whole bytes, most significant first.
fn pack(rgba: &[u8], w: u32, bits: u8, f: impl Fn(&[u8]) -> u8) -> Vec<u8> {
    let per = (8 / bits) as usize;
    let row_bytes = (w as usize).div_ceil(per);
    let mut out = Vec::new();
    for row in rgba.chunks_exact(w as usize * 4) {
        let mut line = vec![0u8; row_bytes];
        for (x, p) in row.chunks_exact(4).enumerate() {
            let v = f(p) & ((1 << bits) - 1);
            let shift = 8 - bits as usize * (x % per + 1);
            line[x / per] |= v << shift;
        }
        out.extend(line);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn info(png_bytes: &[u8]) -> (u32, u32, png::ColorType, png::BitDepth) {
        let d = png::Decoder::new(std::io::Cursor::new(png_bytes));
        let r = d.read_info().unwrap();
        let i = r.info();
        (i.width, i.height, i.color_type, i.bit_depth)
    }

    /// A canvas of `w` by `h` opaque black pixels.
    fn canvas(w: usize, h: usize) -> Vec<u8> {
        [0u8, 0, 0, 255].repeat(w * h)
    }

    fn paint(px: &mut [u8], w: usize, x: usize, y: usize, rw: usize, rh: usize) {
        for yy in y..y + rh {
            for xx in x..x + rw {
                px[(yy * w + xx) * 4] = 255;
            }
        }
    }

    fn covers(r: &Rect, x: u32, y: u32) -> bool {
        (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y)
    }

    #[test]
    fn the_same_picture_has_nothing_changed() {
        let a = canvas(1280, 800);
        assert_eq!(changed_rects(&a, &a, (1280, 800)), vec![]);
        assert_eq!(changed_header(&[]), "");
    }

    #[test]
    fn one_changed_pixel_is_one_small_box_around_it() {
        let a = canvas(1280, 800);
        let mut b = a.clone();
        paint(&mut b, 1280, 100, 50, 1, 1);
        let r = changed_rects(&a, &b, (1280, 800));
        assert_eq!(r.len(), 1);
        assert!(covers(&r[0], 100, 50), "{r:?}");
        assert!(r[0].w <= 16 && r[0].h <= 16, "{r:?}");
    }

    #[test]
    fn far_edits_are_apart_and_near_ones_merge() {
        let a = canvas(1280, 800);
        let mut b = a.clone();
        // Two edits far apart: a card in the top left, a tile bottom right.
        paint(&mut b, 1280, 40, 120, 200, 100);
        paint(&mut b, 1280, 900, 600, 120, 80);
        let r = changed_rects(&a, &b, (1280, 800));
        assert_eq!(r.len(), 2, "{r:?}");
        assert!(covers(&r[0], 40, 120) && covers(&r[0], 239, 219), "{r:?}");
        assert!(covers(&r[1], 900, 600) && covers(&r[1], 1019, 679), "{r:?}");
        assert!(!covers(&r[0], 900, 600));
        // Two strokes of one word, 10 units apart, are one change.
        let mut c = a.clone();
        paint(&mut c, 1280, 400, 300, 30, 40);
        paint(&mut c, 1280, 440, 300, 30, 40);
        let r = changed_rects(&a, &c, (1280, 800));
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(covers(&r[0], 400, 300) && covers(&r[0], 469, 339));
        assert_eq!(
            changed_header(&r),
            format!("{},{},{},{}", r[0].x, r[0].y, r[0].w, r[0].h)
        );
    }

    #[test]
    fn many_edits_are_merged_into_at_most_eight_boxes_covering_them_all() {
        let a = canvas(1280, 800);
        let mut b = a.clone();
        let mut spots = Vec::new();
        for i in 0..5 {
            for j in 0..4 {
                let (x, y) = (60 + i * 240, 60 + j * 190);
                paint(&mut b, 1280, x, y, 4, 4);
                spots.push((x as u32, y as u32));
            }
        }
        let r = changed_rects(&a, &b, (1280, 800));
        assert!(r.len() <= MAX_RECTS && r.len() > 1, "{r:?}");
        for (x, y) in spots {
            assert!(r.iter().any(|r| covers(r, x, y)), "({x}, {y}) lost: {r:?}");
        }
        assert!(r.iter().all(|r| r.x + r.w <= 1280 && r.y + r.h <= 800));
    }

    #[test]
    fn a_smaller_picture_answers_in_design_units() {
        let a = canvas(640, 400);
        let mut b = a.clone();
        paint(&mut b, 640, 320, 200, 2, 2);
        let r = changed_rects(&a, &b, (640, 400));
        assert_eq!(r.len(), 1);
        assert!(covers(&r[0], 640, 400) && covers(&r[0], 643, 403), "{r:?}");
    }

    /// The live payloads the screen was built on.
    fn live() -> WidgetSet {
        let mut set = WidgetSet::default();
        for json in [
            include_str!("../../../fixtures/live/clock.json"),
            include_str!("../../../fixtures/live/weather.json"),
            include_str!("../../../fixtures/live/prayer.json"),
            include_str!("../../../fixtures/live/events.json"),
            include_str!("../../../fixtures/live/markets.json"),
            include_str!("../../../fixtures/live/homelab.json"),
            include_str!("../../../fixtures/live/host.json"),
        ] {
            set.merge_json(&serde_json::from_str(json).unwrap());
        }
        set
    }

    fn still_shot<'a>(layout: &'a Layout, widgets: &'a WidgetSet, now: f64) -> Shot<'a> {
        Shot {
            layout,
            widgets,
            size: (320, 200),
            now,
            pin: None,
            animated: false,
            depth: Depth::Rgb,
            version: "v0.0.0",
            card: None,
            fit: Fit::default(),
            screen: Some("Hall"),
            photos: &[],
        }
    }

    /// A still frame's tag is worked out from what it is drawn from, before drawing: the same
    /// tag is always the same picture (a cached answer is never wrong), and across a rotation
    /// many instants share one (an unchanged picture costs no drawing). The clock widget, read
    /// every second, is not part of it: the screen never draws from it.
    #[test]
    fn a_still_frames_tag_is_the_same_only_for_the_same_picture() {
        let layout = Layout::default();
        let mut w = live();
        let frames = Frames::default();
        let start = 1_792_660_200.0; // 2026-10-22 09:30:00 UTC
        let mut seen: std::collections::HashMap<String, Vec<u8>> = Default::default();
        let mut tags = std::collections::HashSet::new();
        for k in 0..60 {
            let now = start + k as f64 * 3.0;
            // The clock widget moves every second; nothing drawn depends on it.
            if let Some(c) = w.clock.as_mut() {
                c.updated_at = format!("2026-10-22T09:{:02}:{:02}Z", 30 + k * 3 / 60, k * 3 % 60);
                c.payload.home.seconds = (k * 3 % 60) as u32;
            }
            let shot = still_shot(&layout, &w, now);
            let tag = still_etag(&shot).expect("a still frame has a tag");
            let png = frames.png(&shot).unwrap();
            if let Some(before) = seen.get(&tag) {
                assert!(
                    before == &png,
                    "tag {tag} names two pictures (at +{}s)",
                    k * 3
                );
            }
            seen.insert(tag.clone(), png);
            tags.insert(tag);
        }
        assert!(
            tags.len() > 1 && tags.len() < 30,
            "{} tags in 60 frames",
            tags.len()
        );
        // The data, the layout or the size changing changes the tag.
        let shot = still_shot(&layout, &w, start);
        let base = still_etag(&shot).unwrap();
        let mut other = w.clone();
        other.weather.as_mut().unwrap().updated_at = "2026-10-22T09:31:00Z".into();
        assert_ne!(
            still_etag(&still_shot(&layout, &other, start)).unwrap(),
            base
        );
        let night = Layout {
            theme: vesper_types::ThemeChoice::Night,
            ..Layout::default()
        };
        assert_ne!(still_etag(&still_shot(&night, &w, start)).unwrap(), base);
        let bigger = Shot {
            size: (640, 400),
            ..still_shot(&layout, &w, start)
        };
        assert_ne!(still_etag(&bigger).unwrap(), base);
        // An animated frame moves every second: no tag before drawing.
        let moving = Shot {
            animated: true,
            ..still_shot(&layout, &w, start)
        };
        assert_eq!(still_etag(&moving), None);
    }

    /// The mirror and a browser screen's frames are of different sizes: both renderers are kept,
    /// within the pixel budget, instead of one being thrown away for the other on every request.
    #[test]
    fn renderers_of_two_sizes_are_kept_within_the_budget() {
        let (layout, w) = (Layout::default(), WidgetSet::default());
        let frames = Frames::default();
        let at = |size| Shot {
            size,
            ..still_shot(&layout, &w, 1_792_660_200.0)
        };
        for _ in 0..3 {
            frames.png(&at((1280, 800))).unwrap();
            frames.png(&at((1680, 1050))).unwrap();
        }
        assert_eq!(frames.built(), 2, "one renderer per size, kept");
        assert_eq!(frames.drawn(), 6);
        // A third size over the budget: the least recently used goes first.
        frames.png(&at((1920, 1200))).unwrap();
        assert_eq!(frames.built(), 3);
        assert!(
            frames.kept_pixels() <= KEEP_PIXELS,
            "{}",
            frames.kept_pixels()
        );
        frames.png(&at((1680, 1050))).unwrap();
        assert!(frames.kept_pixels() <= KEEP_PIXELS);
    }

    #[test]
    fn sizes_shrink_to_fit_keeping_their_shape() {
        assert_eq!(fit((1680, 1050), MIRROR_MAX), (1280, 800));
        assert_eq!(fit((1920, 1080), MIRROR_MAX), (1280, 720));
        assert_eq!(fit((800, 480), MIRROR_MAX), (800, 480));
        assert_eq!(fit((3840, 2160), FRAME_MAX), (1920, 1080));
    }

    #[test]
    fn a_frame_keeps_its_pages_shape_upright_or_not() {
        use vesper_types::RenderSize as R;
        assert_eq!(frame_size((3840, 2160), R::Match), (1920, 1080));
        assert_eq!(frame_size((2160, 3840), R::Match), (1080, 1920));
        assert_eq!(frame_size((1536, 2048), R::Match), (1200, 1600));
        assert_eq!(frame_size((800, 480), R::Match), (800, 480));
        assert_eq!(frame_size((3840, 2160), R::Half), (1920, 1080));
        assert_eq!(frame_size((1920, 1080), R::Half), (960, 540));
        assert_eq!(frame_size((2048, 1536), R::FullHd), (1440, 1080));
        assert_eq!(frame_cap((1080, 1920)), (1200, 1920));
        assert_eq!(frame_cap((1920, 1080)), FRAME_MAX);
    }

    #[test]
    fn each_depth_encodes_as_its_own_png() {
        // Two pixels: red, then light grey.
        let rgba = [220u8, 20, 20, 255, 200, 200, 200, 255];
        let cases = [
            (Depth::Rgb, png::ColorType::Rgb, png::BitDepth::Eight),
            (Depth::Rgb565, png::ColorType::Rgb, png::BitDepth::Eight),
            (Depth::Gray, png::ColorType::Grayscale, png::BitDepth::Eight),
            (Depth::Bw, png::ColorType::Grayscale, png::BitDepth::One),
            (
                Depth::ThreeColour,
                png::ColorType::Indexed,
                png::BitDepth::Two,
            ),
        ];
        for (d, c, b) in cases {
            let out = encode(&rgba, 2, 1, d).unwrap();
            assert_eq!(info(&out), (2, 1, c, b), "{d:?}");
        }
        // Black and white by luminance; red stays red on a three-colour panel.
        assert_eq!(
            pack(&rgba, 2, 1, |p| u8::from(luma(p) >= 128)),
            vec![0b0100_0000]
        );
        let three = encode(&rgba, 2, 1, Depth::ThreeColour).unwrap();
        let mut dec = png::Decoder::new(std::io::Cursor::new(three));
        dec.set_transformations(png::Transformations::IDENTITY);
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size()];
        r.next_frame(&mut buf).unwrap();
        assert_eq!(buf[0], 0b1001_0000, "red (2) then white (1)");
    }

    #[test]
    fn a_still_frame_has_no_seconds_so_it_holds_for_the_minute() {
        let f = Frames::default();
        let (l, w) = (Layout::default(), WidgetSet::default());
        let shot = |now: f64| Shot {
            layout: &l,
            widgets: &w,
            size: (400, 250),
            now,
            pin: Some(Page::Now),
            animated: false,
            depth: Depth::Gray,
            version: "test",
            card: None,
            fit: Fit::default(),
            screen: None,
            photos: &[],
        };
        let t0 = 1_794_398_700.0; // on the minute
        let a = f.png(&shot(t0 + 5.0)).unwrap();
        let b = f.png(&shot(t0 + 40.0)).unwrap();
        assert_eq!(a, b);
        assert_eq!(info(&a).0, 400);
    }

    /// The panel asks for many pictures at once (a mirror, thumbnails, previews). Each renderer
    /// is tens of MB at TV sizes, so a burst drawn side by side OOM-killed the hub at its 192Mi
    /// limit (2026-11-13). Pictures are drawn one at a time, whatever the burst.
    #[test]
    fn a_burst_of_pictures_is_drawn_one_at_a_time() {
        let f = std::sync::Arc::new(Frames::default());
        let (l, w) = (
            std::sync::Arc::new(Layout::default()),
            std::sync::Arc::new(WidgetSet::default()),
        );
        let start = std::sync::Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8u32)
            .map(|i| {
                let (f, l, w, start) = (f.clone(), l.clone(), w.clone(), start.clone());
                std::thread::spawn(move || {
                    let shot = Shot {
                        layout: &l,
                        widgets: &w,
                        size: (1600 + 40 * i, 1000 + 25 * i),
                        now: 1_794_398_700.0,
                        pin: Some(Page::Now),
                        animated: false,
                        depth: Depth::Rgb,
                        version: "test",
                        card: None,
                        fit: Fit::default(),
                        screen: None,
                        photos: &[],
                    };
                    start.wait();
                    f.png(&shot).unwrap()
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(f.peak_drawing(), 1, "never more than one renderer at work");
    }
}
