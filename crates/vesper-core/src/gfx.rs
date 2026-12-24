//! A canvas over tiny-skia with the vocabulary the screen needs: flat rectangles, circles, smooth
//! lines, polygons and text. All coordinates are design units; `u` scales them to the real pixel
//! size.
//!
//! The design canvas is 1280 by 800 units on a 16:10 panel and follows any other panel's shape
//! edge to edge, never letterboxed (`Stage`): a wide panel keeps 800 units of height and gets
//! more width (16:9 is 1422 wide, 21:9 1867), a narrower one keeps 1280 of width and gets more
//! height (4:3 is 960 tall). Text sizes are units of that canvas, so the 22-unit floor holds at
//! any shape. A text scale above 1 makes every unit bigger: the canvas shrinks by that much and
//! everything on it draws bigger.

use crate::font::{Anchor, Face, Fonts};
use crate::palette::Rgb;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

pub const DESIGN_W: f32 = 1280.0;
pub const DESIGN_H: f32 = 800.0;

/// The design canvas of a `pw` by `ph` pixel panel at a text scale (1.0 is 100%): one unit is
/// `u` pixels and the canvas is `w` by `h` units, edge to edge.
///
/// `u = scale x min(pw / 1280, ph / 800)`, `w = pw / u`, `h = ph / u`: at 100% a 16:10 panel is
/// exactly 1280 by 800, a wider one 800 tall and `800 x aspect` wide, a narrower one 1280 wide
/// and `1280 / aspect` tall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    pub u: f32,
    pub w: f32,
    pub h: f32,
}

impl Stage {
    pub fn of(pw: u32, ph: u32, scale: f32) -> Stage {
        let u = (pw as f32 / DESIGN_W).min(ph as f32 / DESIGN_H) * scale;
        // A 16:10 panel at 100% is exactly the 1280 by 800 it was designed on, whatever its
        // pixels (1024 by 640 divides to 1279.99998).
        let snap = |v: f32, to: f32| if (v - to).abs() < 0.01 { to } else { v };
        Stage {
            u,
            w: snap(pw as f32 / u, DESIGN_W),
            h: snap(ph as f32 / u, DESIGN_H),
        }
    }
}

/// One string as drawn, in design units: where it starts, its baseline, its size and width.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub size: f32,
    pub x: f32,
    /// The baseline.
    pub y: f32,
    pub w: f32,
    /// The text's colour, and the colour under the middle of it before it was drawn.
    pub fg: Rgb,
    pub bg: Rgb,
    /// The region (x, y, w, h, design units) of the widget that drew it; `None` for the frame.
    pub region: Option<(f32, f32, f32, f32)>,
}

pub struct Canvas {
    pub pm: Pixmap,
    /// Pixels per design unit.
    pub u: f32,
    /// The design canvas, in units (`Stage`).
    pub dw: f32,
    pub dh: f32,
    /// The text scale `u` includes (1.0 is 100%).
    scale: f32,
    /// Smallest text drawn, design units (the accessibility test reads this).
    pub min_text: f32,
    /// Every string drawn, while `Some` (tests read what the screen printed).
    pub texts: Option<Vec<String>>,
    /// Every string drawn with where it went, while `Some` (tests read layouts).
    pub boxes: Option<Vec<TextBox>>,
    /// The region of the widget drawing now (recorded with its text boxes).
    pub region: Option<(f32, f32, f32, f32)>,
}

fn color(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn solid(c: Rgb, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c, a));
    p.anti_alias = true;
    p
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Self {
        Self::with_scale(w, h, 1.0)
    }

    /// A canvas whose units are `scale` times bigger than 100% (`Stage`).
    pub fn with_scale(w: u32, h: u32, scale: f32) -> Self {
        let st = Stage::of(w, h, scale);
        Self {
            pm: Pixmap::new(w, h).expect("non-zero canvas"),
            u: st.u,
            dw: st.w,
            dh: st.h,
            scale,
            min_text: f32::MAX,
            texts: None,
            boxes: None,
            region: None,
        }
    }

    pub fn width(&self) -> usize {
        self.pm.width() as usize
    }
    pub fn height(&self) -> usize {
        self.pm.height() as usize
    }

    /// The text scale the units are at.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Draw at another text scale from now on (the pixels stay; the units change).
    pub fn set_scale(&mut self, scale: f32) {
        if scale != self.scale {
            let st = Stage::of(self.pm.width(), self.pm.height(), scale);
            (self.u, self.dw, self.dh, self.scale) = (st.u, st.w, st.h, scale);
        }
    }

    fn px(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.u, y * self.u)
    }

    pub fn clear(&mut self, c: Rgb) {
        self.pm.fill(Color::from_rgba8(c.0, c.1, c.2, 255));
    }

    fn fill(&mut self, path: &Path, paint: &Paint) {
        self.pm
            .fill_path(path, paint, FillRule::Winding, Transform::identity(), None);
    }

    // ── flat shapes ─────────────────────────────────────────────────────────

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
        let (px, py) = self.px(x, y);
        let (pw, ph) = (w * self.u, h * self.u);
        // Off one unit per pixel, a flat block's edges go to the nearest whole pixel, so two
        // blocks that meet on the design meet on the panel too (tiny-skia floors the corner and
        // the size apart, which left a pixel of the field between NOW's slab parts on a 1080p
        // TV). At one unit per pixel the design's own rounding stays (the golden frames).
        let r = if self.u == 1.0 {
            Rect::from_xywh(px, py, pw, ph)
        } else if pw > 0.0 && ph > 0.0 {
            let (l, t) = (px.round(), py.round());
            let (r, b) = (
                (px + pw).round().max(l + 1.0),
                (py + ph).round().max(t + 1.0),
            );
            Rect::from_ltrb(l, t, r, b)
        } else {
            None
        };
        if let Some(r) = r {
            let mut p = solid(c, a);
            p.anti_alias = false;
            self.pm.fill_rect(r, &p, Transform::identity(), None);
        }
    }

    /// A photo in the box `x, y, w, h` (design units, edges on whole pixels), placed by
    /// `photo::place` (filling the box or whole inside it; the rest of the box is left as it
    /// is), every channel at `level` percent. A photo prepared at the box's own size is copied
    /// pixel for pixel; any other is sampled bilinearly.
    #[allow(clippy::too_many_arguments)]
    pub fn photo(&mut self, x: f32, y: f32, w: f32, h: f32, p: &crate::photo::Photo, level: u8) {
        let (px, py) = self.px(x, y);
        let (cw, ch) = (self.pm.width() as i64, self.pm.height() as i64);
        let l = (px.round() as i64).clamp(0, cw);
        let t = (py.round() as i64).clamp(0, ch);
        let r = ((px + w * self.u).round() as i64).clamp(l, cw);
        let b = ((py + h * self.u).round() as i64).clamp(t, ch);
        let field = ((r - l) as u32, (b - t) as u32);
        if field.0 == 0 || field.1 == 0 || p.width == 0 || p.height == 0 {
            return;
        }
        if p.rgb.len() < (p.width * p.height * 3) as usize {
            return;
        }
        let (src, dst) = crate::photo::place((p.width, p.height), field);
        let level = level.min(100) as u32;
        let stride = self.pm.width() as usize * 4;
        let (x0, y0) = (dst.0.round() as i64, dst.1.round() as i64);
        let (x1, y1) = (
            ((dst.0 + dst.2).round() as i64).min(field.0 as i64),
            ((dst.1 + dst.3).round() as i64).min(field.1 as i64),
        );
        let same = (x1 - x0) as u32 == p.width
            && (y1 - y0) as u32 == p.height
            && src == (0.0, 0.0, p.width as f64, p.height as f64);
        let (kx, ky) = (src.2 / (dst.2.max(1e-9)), src.3 / (dst.3.max(1e-9)));
        let data = self.pm.data_mut();
        let pw = p.width as i64;
        let ph = p.height as i64;
        let sample = |sx: f64, sy: f64| -> [u32; 3] {
            let fx = sx.clamp(0.0, (pw - 1) as f64);
            let fy = sy.clamp(0.0, (ph - 1) as f64);
            let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
            let (ax, ay) = (fx - ix as f64, fy - iy as f64);
            let (jx, jy) = ((ix + 1).min(pw - 1), (iy + 1).min(ph - 1));
            let at = |x: i64, y: i64, c: usize| p.rgb[((y * pw + x) * 3) as usize + c] as f64;
            let mut out = [0u32; 3];
            for (c, o) in out.iter_mut().enumerate() {
                let top = at(ix, iy, c) * (1.0 - ax) + at(jx, iy, c) * ax;
                let bot = at(ix, jy, c) * (1.0 - ax) + at(jx, jy, c) * ax;
                *o = (top * (1.0 - ay) + bot * ay).round() as u32;
            }
            out
        };
        for yy in y0.max(0)..y1 {
            let row = ((t + yy) as usize) * stride;
            for xx in x0.max(0)..x1 {
                let rgb = if same {
                    let (sx, sy) = (xx - x0, yy - y0);
                    let i = ((sy * pw + sx) * 3) as usize;
                    [p.rgb[i] as u32, p.rgb[i + 1] as u32, p.rgb[i + 2] as u32]
                } else {
                    let sx = src.0 + (xx as f64 + 0.5 - dst.0) * kx - 0.5;
                    let sy = src.1 + (yy as f64 + 0.5 - dst.1) * ky - 0.5;
                    sample(sx, sy)
                };
                let i = row + ((l + xx) as usize) * 4;
                for c in 0..3 {
                    data[i + c] = (rgb[c] * level / 100) as u8;
                }
                data[i + 3] = 255;
            }
        }
    }

    /// A flat rectangle in device pixels, edges on whole pixels (no anti-aliasing): for marks that must stay crisp to be read by a machine, like a QR code.
    pub fn rect_px(&mut self, x: u32, y: u32, w: u32, h: u32, c: Rgb) {
        if let Some(r) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
            let mut p = solid(c, 1.0);
            p.anti_alias = false;
            self.pm.fill_rect(r, &p, Transform::identity(), None);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        let (px, py) = self.px(cx, cy);
        let mut pb = PathBuilder::new();
        pb.push_circle(px, py, r * self.u);
        if let Some(path) = pb.finish() {
            let p = solid(c, a);
            self.fill(&path, &p);
        }
    }

    // ── lines and curves ────────────────────────────────────────────────────

    fn path_of(&self, pts: &[(f32, f32)], smooth: bool, close: bool) -> Option<Path> {
        if pts.len() < 2 {
            return None;
        }
        let dev: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.px(x, y)).collect();
        let mut pb = PathBuilder::new();
        pb.move_to(dev[0].0, dev[0].1);
        if smooth && dev.len() > 2 {
            // Catmull-Rom → cubic Bézier, so charts read as one continuous curve.
            for i in 0..dev.len() - 1 {
                let p0 = dev[i.saturating_sub(1)];
                let (p1, p2) = (dev[i], dev[i + 1]);
                let p3 = dev[(i + 2).min(dev.len() - 1)];
                pb.cubic_to(
                    p1.0 + (p2.0 - p0.0) / 6.0,
                    p1.1 + (p2.1 - p0.1) / 6.0,
                    p2.0 - (p3.0 - p1.0) / 6.0,
                    p2.1 - (p3.1 - p1.1) / 6.0,
                    p2.0,
                    p2.1,
                );
            }
        } else {
            for &(x, y) in &dev[1..] {
                pb.line_to(x, y);
            }
        }
        if close {
            pb.close();
        }
        pb.finish()
    }

    /// Open line; `smooth` curves it. Round caps and joins.
    pub fn line(&mut self, pts: &[(f32, f32)], width: f32, c: Rgb, a: f32, smooth: bool) {
        if let Some(path) = self.path_of(pts, smooth, false) {
            let stroke = Stroke {
                width: (width * self.u).max(1.0),
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pm
                .stroke_path(&path, &solid(c, a), &stroke, Transform::identity(), None);
        }
    }

    pub fn polygon(&mut self, pts: &[(f32, f32)], c: Rgb, a: f32) {
        if pts.len() < 3 {
            return;
        }
        if let Some(path) = self.path_of(pts, false, true) {
            let p = solid(c, a);
            self.fill(&path, &p);
        }
    }

    /// Several rings in one even-odd fill (continents with their lakes), in design units.
    pub fn polygons_evenodd(&mut self, rings: &[Vec<(f32, f32)>], c: Rgb, a: f32) {
        let mut pb = PathBuilder::new();
        for r in rings {
            if r.len() < 3 {
                continue;
            }
            let (x0, y0) = self.px(r[0].0, r[0].1);
            pb.move_to(x0, y0);
            for &(x, y) in &r[1..] {
                let (px, py) = self.px(x, y);
                pb.line_to(px, py);
            }
            pb.close();
        }
        if let Some(path) = pb.finish() {
            let p = solid(c, a);
            self.pm
                .fill_path(&path, &p, FillRule::EvenOdd, Transform::identity(), None);
        }
    }

    // ── text ────────────────────────────────────────────────────────────────

    /// Text at a design-unit position; `size` and `tracking` are design units. Returns the drawn
    /// width in design units.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        fonts: &mut Fonts,
        face: Face,
        size: f32,
        tracking: f32,
        anchor: Anchor,
        x: f32,
        baseline: f32,
        c: Rgb,
        a: f32,
        s: &str,
    ) -> f32 {
        let s = &*fonts.shown(s);
        if !s.trim().is_empty() {
            self.min_text = self.min_text.min(size);
        }
        if let Some(t) = self.texts.as_mut() {
            t.push(s.to_string());
        }
        let under = self.boxes.is_some().then(|| {
            let wd = fonts.measure(face, size * self.u, tracking * self.u, s) / self.u;
            let left = match anchor {
                Anchor::Left => x,
                Anchor::Center => x - wd / 2.0,
                Anchor::Right => x - wd,
            };
            self.pixel(left + wd / 2.0, baseline - size * 0.35)
        });
        let (px, py) = self.px(x, baseline);
        let (w, h) = (self.width(), self.height());
        let al = a;
        let u = self.u;
        let drawn = fonts.draw(
            self.pm.data_mut(),
            w,
            h,
            face,
            size * u,
            tracking * u,
            anchor,
            px,
            py,
            (c.0, c.1, c.2),
            al,
            s,
        ) / u;
        if let Some(b) = self.boxes.as_mut() {
            let left = match anchor {
                Anchor::Left => x,
                Anchor::Center => x - drawn / 2.0,
                Anchor::Right => x - drawn,
            };
            b.push(TextBox {
                text: s.to_string(),
                size,
                x: left,
                y: baseline,
                w: drawn,
                fg: c,
                bg: under.unwrap_or(c),
                region: self.region,
            });
        }
        drawn
    }

    /// The colour at a design-unit point (black off the canvas).
    pub fn pixel(&self, x: f32, y: f32) -> Rgb {
        let (px, py) = self.px(x, y);
        let (w, h) = (self.width() as f32, self.height() as f32);
        if px < 0.0 || py < 0.0 || px >= w || py >= h {
            return Rgb(0, 0, 0);
        }
        let i = (py as usize * self.width() + px as usize) * 4;
        let d = self.pm.data();
        Rgb(d[i], d[i + 1], d[i + 2])
    }

    pub fn measure(&self, fonts: &mut Fonts, face: Face, size: f32, tracking: f32, s: &str) -> f32 {
        fonts.measure(face, size * self.u, tracking * self.u, s) / self.u
    }
}

/// A circle approximated as a polyline, optionally an arc (radians).
pub fn arc_points(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    a0: f32,
    a1: f32,
    n: usize,
) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_matches_the_panel() {
        let c = Canvas::new(1680, 1050);
        assert!((c.u - 1.3125).abs() < 1e-6);
        assert_eq!((c.dw, c.dh), (1280.0, 800.0));
    }

    #[test]
    fn a_wide_panel_keeps_800_units_of_height_and_gets_more_width() {
        let c = Canvas::new(1920, 1080);
        assert!((c.u - 1.35).abs() < 1e-6, "height-fit wins: {}", c.u);
        assert_eq!(c.dh, 800.0);
        assert!((c.dw - 1422.22).abs() < 0.01, "16:9 is 1422 wide: {}", c.dw);
        let c = Canvas::new(2560, 1080);
        assert!((c.dw - 1896.3).abs() < 0.1, "{}", c.dw);
        let c = Canvas::new(2520, 1080);
        assert!((c.dw - 1866.67).abs() < 0.01, "21:9 is 1867 wide: {}", c.dw);
        // Nothing is centred: the units start at the panel's corner.
        let mut c = Canvas::new(1920, 1080);
        c.clear(Rgb(0, 0, 0));
        c.rect(0.0, 0.0, 10.0, 10.0, Rgb(255, 0, 0), 1.0);
        assert_eq!(c.pm.data()[0], 255);
    }

    #[test]
    fn a_narrow_panel_keeps_1280_units_of_width_and_gets_more_height() {
        let c = Canvas::new(1024, 768);
        assert!((c.u - 0.8).abs() < 1e-6);
        assert_eq!(c.dw, 1280.0);
        assert!((c.dh - 960.0).abs() < 0.01, "4:3 is 960 tall: {}", c.dh);
        let c = Canvas::new(1280, 1024);
        assert!((c.dh - 1024.0).abs() < 0.01, "5:4 is 1024 tall: {}", c.dh);
        // 16:10 at any pixel size is exactly the design canvas.
        for (w, h) in [
            (1280, 800),
            (640, 400),
            (1024, 640),
            (1680, 1050),
            (2560, 1600),
        ] {
            let c = Canvas::new(w, h);
            assert_eq!((c.dw, c.dh), (1280.0, 800.0), "{w}x{h}");
        }
    }

    #[test]
    fn a_text_scale_shrinks_the_canvas_so_everything_draws_bigger() {
        let c = Canvas::with_scale(1280, 800, 1.3);
        assert!((c.u - 1.3).abs() < 1e-6);
        assert!((c.dw - 984.6).abs() < 0.1 && (c.dh - 615.4).abs() < 0.1);
        let mut c = Canvas::with_scale(1920, 1080, 1.15);
        assert!((c.dh - 695.65).abs() < 0.01, "{}", c.dh);
        c.set_scale(1.0);
        assert_eq!(c.dh, 800.0);
        assert!((c.u - 1.35).abs() < 1e-6);
        assert_eq!(c.scale(), 1.0);
    }

    #[test]
    fn rect_fills_pixels() {
        let mut c = Canvas::new(640, 400);
        c.clear(Rgb(0, 0, 0));
        c.rect(10.0, 10.0, 20.0, 20.0, Rgb(255, 0, 0), 1.0);
        let d = c.pm.data();
        let at = |x: f32, y: f32| ((y * c.u) as usize * c.width() + (x * c.u) as usize) * 4;
        assert_eq!(&d[at(20.0, 20.0)..at(20.0, 20.0) + 3], &[255, 0, 0]);
    }

    #[test]
    fn blocks_that_meet_on_the_design_meet_on_the_panel() {
        // NOW's date and clock parts of the slab at 1.35 pixels a unit (a 1080p TV).
        let mut c = Canvas::new(1920, 1080);
        c.clear(Rgb(0, 0, 0));
        c.rect(20.0, 88.0, 780.0, 202.0, Rgb(255, 0, 0), 1.0);
        c.rect(20.0, 290.0, 780.0, 180.0, Rgb(255, 0, 0), 1.0);
        let d = c.pm.data();
        let rows: Vec<usize> = (100..700)
            .filter(|y| d[(y * 1920 + 300) * 4] == 255)
            .collect();
        assert_eq!(rows.len(), rows[rows.len() - 1] - rows[0] + 1, "no seam");
        // A sliver still shows.
        let mut c = Canvas::new(640, 400);
        c.clear(Rgb(0, 0, 0));
        c.rect(10.0, 10.0, 0.6, 20.0, Rgb(255, 0, 0), 1.0);
        assert!(c.pm.data().chunks(4).any(|p| p[0] == 255));
    }
}
