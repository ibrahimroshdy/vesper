//! The whole panel as a screen drives it (spec "display fit"): the pages drawn into the safe area
//! (the panel less the edges a TV's overscan crops), at the screen's text size, the margin the
//! black of the bars, and the picture turned over for a screen hung upside down.
//!
//! `Panel` wraps a `Renderer` sized to the safe area. With no edges and no turn it is the renderer
//! itself (no copy). Otherwise it keeps the panel's frame and copies only what changed into it,
//! so a partial per-second update stays a partial update on the panel too.

use crate::scene::{Damage, Model, Renderer};
use vesper_types::DisplaySettings;

/// What the panel needs from a screen's display settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Top, right, bottom, left, percent of the panel.
    pub edges: [f32; 4],
    pub upside_down: bool,
    /// Text scale (1.0 is 100%).
    pub scale: f32,
}

impl Default for Fit {
    fn default() -> Self {
        Fit {
            edges: [0.0; 4],
            upside_down: false,
            scale: 1.0,
        }
    }
}

impl From<&DisplaySettings> for Fit {
    fn from(s: &DisplaySettings) -> Fit {
        Fit {
            edges: [s.edges.top, s.edges.right, s.edges.bottom, s.edges.left],
            upside_down: s.upside_down(),
            scale: s.scale(),
        }
    }
}

impl Fit {
    /// The safe area of a `w` by `h` panel, pixels: (x, y, width, height). Each edge is rounded
    /// to whole pixels; the area is never under 16 pixels either way.
    pub fn safe(&self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        let px = |pct: f32, of: u32| ((pct.clamp(0.0, 45.0) / 100.0) * of as f32).round() as u32;
        let (top, right, bottom, left) = (
            px(self.edges[0], h),
            px(self.edges[1], w),
            px(self.edges[2], h),
            px(self.edges[3], w),
        );
        let sw = w.saturating_sub(left + right).max(16.min(w));
        let sh = h.saturating_sub(top + bottom).max(16.min(h));
        (left.min(w - sw), top.min(h - sh), sw, sh)
    }

    /// No edges and no turn: the renderer's frame is the panel's.
    pub fn is_plain(&self) -> bool {
        self.edges.iter().all(|e| *e == 0.0) && !self.upside_down
    }
}

pub struct Panel {
    size: (u32, u32),
    fit: Fit,
    safe: (u32, u32, u32, u32),
    renderer: Renderer,
    /// The panel's frame when it is not the renderer's own (edges or a turn).
    frame: Vec<u8>,
}

impl Panel {
    pub fn new(w: u32, h: u32, fit: Fit) -> Panel {
        let safe = fit.safe(w, h);
        let mut p = Panel {
            size: (w, h),
            fit,
            safe,
            renderer: Renderer::with_scale(safe.2, safe.3, fit.scale),
            frame: Vec::new(),
        };
        p.blank();
        p
    }

    /// The black frame the safe area is copied into (none when the panel is plain).
    fn blank(&mut self) {
        self.frame = if self.fit.is_plain() {
            Vec::new()
        } else {
            [0u8, 0, 0, 255].repeat((self.size.0 * self.size.1) as usize)
        };
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn fit(&self) -> Fit {
        self.fit
    }

    /// The safe area, panel pixels: (x, y, width, height), before any turn.
    pub fn safe(&self) -> (u32, u32, u32, u32) {
        self.safe
    }

    /// Change the panel's size (a new mode) or how it is fitted. A new safe size makes a new
    /// renderer; a new text scale alone keeps it. The next `render` is a full frame.
    pub fn set(&mut self, w: u32, h: u32, fit: Fit) {
        if (w, h) == self.size && fit == self.fit {
            return;
        }
        let safe = fit.safe(w, h);
        if (safe.2, safe.3) != (self.safe.2, self.safe.3) {
            let seconds = self.renderer.seconds();
            self.renderer = Renderer::with_scale(safe.2, safe.3, fit.scale);
            self.renderer.set_seconds(seconds);
        } else {
            self.renderer.set_scale(fit.scale);
            self.renderer.invalidate();
        }
        self.size = (w, h);
        self.fit = fit;
        self.safe = safe;
        self.blank();
    }

    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    pub fn animating(&self, now: f64) -> bool {
        self.renderer.animating(now)
    }

    /// Draw the frame for `m`; what changed, in panel pixels.
    pub fn render(&mut self, m: &Model) -> Damage {
        let d = self.renderer.render(m);
        if self.fit.is_plain() {
            return d;
        }
        let (sx, sy, sw, sh) = self.safe;
        let rects: Vec<(u32, u32, u32, u32)> = if d.full {
            vec![(0, 0, sw, sh)]
        } else {
            d.rects.clone()
        };
        for r in &rects {
            self.copy(*r);
        }
        if d.full {
            return Damage {
                full: true,
                rects: Vec::new(),
            };
        }
        Damage {
            full: false,
            rects: rects
                .into_iter()
                .map(|(x, y, w, h)| self.to_panel((sx + x, sy + y, w, h)))
                .collect(),
        }
    }

    /// A rectangle of the panel before the turn, where it lands after it.
    fn to_panel(&self, (x, y, w, h): (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
        if self.fit.upside_down {
            (self.size.0 - x - w, self.size.1 - y - h, w, h)
        } else {
            (x, y, w, h)
        }
    }

    /// Copy a rectangle of the safe area's frame into the panel's, turning it over when the
    /// panel hangs upside down.
    fn copy(&mut self, (x, y, w, h): (u32, u32, u32, u32)) {
        let (sx, sy, sw, _) = self.safe;
        let pw = self.size.0 as usize;
        let src = self.renderer.rgba();
        let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
        for row in y..y + h {
            let s0 = (row * sw as usize + x) * 4;
            let line = &src[s0..s0 + w * 4];
            let py = sy as usize + row;
            if self.fit.upside_down {
                let ty = self.size.1 as usize - 1 - py;
                for (i, px) in line.chunks_exact(4).enumerate() {
                    let tx = pw - 1 - (sx as usize + x + i);
                    let d = (ty * pw + tx) * 4;
                    self.frame[d..d + 4].copy_from_slice(px);
                }
            } else {
                let d = (py * pw + sx as usize + x) * 4;
                self.frame[d..d + w * 4].copy_from_slice(line);
            }
        }
    }

    /// The panel's frame, RGBA, `size()` pixels.
    pub fn rgba(&self) -> &[u8] {
        if self.fit.is_plain() {
            self.renderer.rgba()
        } else {
            &self.frame
        }
    }

    pub fn png(&self) -> Result<Vec<u8>, String> {
        let (w, h) = self.size;
        let mut pm = tiny_skia::Pixmap::new(w, h).ok_or("empty panel")?;
        pm.data_mut().copy_from_slice(self.rgba());
        pm.encode_png().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_types::{Edges, Layout, WidgetSet};

    fn fit(edges: [f32; 4], upside_down: bool) -> Fit {
        Fit {
            edges,
            upside_down,
            scale: 1.0,
        }
    }

    #[test]
    fn the_safe_area_is_the_panel_less_its_edges_in_whole_pixels() {
        assert_eq!(Fit::default().safe(1920, 1080), (0, 0, 1920, 1080));
        assert_eq!(
            fit([2.5, 1.0, 2.5, 1.5], false).safe(1920, 1080),
            (29, 27, 1920 - 29 - 19, 1080 - 27 - 27)
        );
        let s = DisplaySettings {
            edges: Edges {
                top: 10.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            },
            rotate: 180,
            text_scale: 130,
            ..DisplaySettings::default()
        };
        let f = Fit::from(&s);
        assert!(f.upside_down && f.scale == 1.3 && !f.is_plain());
        assert_eq!(f.safe(1280, 800), (128, 80, 1024, 640));
    }

    fn model<'a>(l: &'a Layout, w: &'a WidgetSet) -> Model<'a> {
        let mut m = Model::new(1_793_000_000.0, l, w);
        m.pin = Some(crate::scene::Page::Now);
        m
    }

    #[test]
    fn a_plain_panel_is_the_renderer_and_edges_frame_it_in_black() {
        let (l, w) = (Layout::default(), WidgetSet::default());
        let mut plain = Panel::new(640, 400, Fit::default());
        plain.render(&model(&l, &w));
        let mut r = Renderer::new(640, 400);
        r.render(&model(&l, &w));
        assert!(plain.rgba() == r.rgba());

        let f = fit([5.0, 5.0, 5.0, 5.0], false);
        let mut p = Panel::new(640, 400, f);
        let d = p.render(&model(&l, &w));
        assert!(d.full);
        let (sx, sy, sw, sh) = p.safe();
        assert_eq!((sx, sy, sw, sh), (32, 20, 576, 360));
        let px = |p: &Panel, x: u32, y: u32| {
            let i = ((y * 640 + x) * 4) as usize;
            p.rgba()[i..i + 3].to_vec()
        };
        assert_eq!(px(&p, 5, 5), [0, 0, 0], "the margin is black");
        assert_eq!(px(&p, 635, 395), [0, 0, 0]);
        // The safe area holds the screen drawn at its own size.
        let mut inner = Renderer::new(576, 360);
        inner.render(&model(&l, &w));
        let i = ((10 * 576 + 10) * 4) as usize;
        assert_eq!(px(&p, 42, 30), inner.rgba()[i..i + 3].to_vec());
    }

    #[test]
    fn upside_down_turns_the_picture_and_its_damage_over() {
        let (l, w) = (Layout::default(), WidgetSet::default());
        let mut up = Panel::new(640, 400, Fit::default());
        let mut down = Panel::new(640, 400, fit([0.0; 4], true));
        let mut m = model(&l, &w);
        up.render(&m);
        down.render(&m);
        let at = |p: &Panel, x: u32, y: u32| {
            let i = ((y * 640 + x) * 4) as usize;
            p.rgba()[i..i + 4].to_vec()
        };
        for (x, y) in [(0, 0), (100, 30), (639, 399), (320, 200)] {
            assert_eq!(at(&up, x, y), at(&down, 639 - x, 399 - y), "{x},{y}");
        }
        // The next second: a partial update, its rectangles turned over too, and the frame still
        // the turned picture.
        m.now += 1.0;
        let du = up.render(&m);
        let dd = down.render(&m);
        assert!(!du.full && !dd.full);
        for (a, b) in du.rects.iter().zip(&dd.rects) {
            assert_eq!((b.0, b.1), (640 - a.0 - a.2, 400 - a.1 - a.3));
        }
        for (x, y) in [(600, 30), (620, 40), (10, 390)] {
            assert_eq!(at(&up, x, y), at(&down, 639 - x, 399 - y), "{x},{y}");
        }
    }

    #[test]
    fn a_new_fit_redraws_and_a_new_size_follows_a_mode_change() {
        let (l, w) = (Layout::default(), WidgetSet::default());
        let mut p = Panel::new(640, 400, Fit::default());
        p.render(&model(&l, &w));
        p.set(640, 400, fit([0.0, 0.0, 0.0, 10.0], false));
        assert!(p.render(&model(&l, &w)).full);
        assert_eq!(p.safe(), (64, 0, 576, 400));
        p.set(
            960,
            540,
            Fit {
                scale: 1.15,
                ..Fit::default()
            },
        );
        assert!(p.render(&model(&l, &w)).full);
        assert_eq!((p.size(), p.rgba().len()), ((960, 540), 960 * 540 * 4));
        assert_eq!(p.renderer().scale(), 1.15);
    }
}
