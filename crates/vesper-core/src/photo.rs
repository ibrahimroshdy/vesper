//! Photos on the wall (decisions W29 to W33): the picture a photo screen draws, how it sits in
//! the field, and the decoder for the JPEG the hub prepares.
//!
//! The hub picks the photo for each visit to a photo screen and prepares it at the wall's size
//! (`vesper-server`'s `photos`); the wall, or the hub drawing a frame wall's picture, hands the
//! decoded pixels to the renderer in `Model::photos`, one per visit (the rotation slot,
//! `Schedule::index`). Nothing here reads a file or the network.

use std::sync::Arc;

/// A photo for any visit: what a preview (one screen held, no rotation) draws.
pub const ANY: i64 = i64::MIN;

/// A photo is cropped to fill the field when its shape is within this ratio of the field's
/// (cropping then cuts at most a fifth of it); otherwise all of it shows on black (W30).
pub const CROP_WITHIN: f64 = 1.25;

/// The most pixels a photo may have to be decoded at all: 40 megapixels (D44).
pub const MAX_PIXELS: u64 = 40_000_000;

/// One prepared photo, decoded.
#[derive(Clone)]
pub struct Photo {
    /// The rotation slot it is for (`Schedule::index`), or [`ANY`].
    pub visit: i64,
    /// Which photo it is: the hub's short hash of it (no file name, no address).
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// Three bytes a pixel (red, green, blue), row by row.
    pub rgb: Arc<[u8]>,
    /// The day it was taken, `YYYY-MM-DD`, when the photo says.
    pub taken: Option<String>,
}

impl std::fmt::Debug for Photo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Photo")
            .field("visit", &self.visit)
            .field("id", &self.id)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("taken", &self.taken)
            .finish()
    }
}

impl PartialEq for Photo {
    fn eq(&self, o: &Self) -> bool {
        self.visit == o.visit
            && self.id == o.id
            && (self.width, self.height) == (o.width, o.height)
            && self.taken == o.taken
            && (Arc::ptr_eq(&self.rgb, &o.rgb) || self.rgb == o.rgb)
    }
}

impl Photo {
    /// One colour all over: tests and the hub's own pictures of nothing.
    pub fn solid(visit: i64, width: u32, height: u32, rgb: [u8; 3]) -> Photo {
        Photo {
            visit,
            id: format!("solid-{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]),
            width,
            height,
            rgb: rgb.repeat((width * height) as usize).into(),
            taken: None,
        }
    }

    /// The pixel at `(x, y)`.
    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.width + x) * 3) as usize;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

/// How a photo sits in the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Scaled to cover the field, the overflow cut off evenly at both sides.
    Fill,
    /// Scaled to fit inside the field, the rest of it black.
    Whole,
}

/// Fill when the photo's shape is close to the field's ([`CROP_WITHIN`]), else whole.
pub fn fit(photo: (u32, u32), field: (u32, u32)) -> Fit {
    if photo.0 == 0 || photo.1 == 0 || field.0 == 0 || field.1 == 0 {
        return Fit::Whole;
    }
    let a = photo.0 as f64 / photo.1 as f64;
    let b = field.0 as f64 / field.1 as f64;
    if (a / b).max(b / a) <= CROP_WITHIN + 1e-9 {
        Fit::Fill
    } else {
        Fit::Whole
    }
}

/// x, y, width, height.
pub type Rect = (f64, f64, f64, f64);

/// Where a photo goes in a field: the part of the photo shown (its pixels) and where it lands
/// (the field's pixels), by [`fit`].
pub fn place(photo: (u32, u32), field: (u32, u32)) -> (Rect, Rect) {
    let (pw, ph) = (photo.0 as f64, photo.1 as f64);
    let (fw, fh) = (field.0 as f64, field.1 as f64);
    if pw <= 0.0 || ph <= 0.0 {
        return ((0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0));
    }
    match fit(photo, field) {
        Fit::Fill => {
            // The largest part of the photo with the field's shape, centred.
            let s = (pw / fw).min(ph / fh);
            let (cw, ch) = (fw * s, fh * s);
            (
                ((pw - cw) / 2.0, (ph - ch) / 2.0, cw, ch),
                (0.0, 0.0, fw, fh),
            )
        }
        Fit::Whole => {
            let s = (fw / pw).min(fh / ph);
            let (dw, dh) = (pw * s, ph * s);
            (
                (0.0, 0.0, pw, ph),
                ((fw - dw) / 2.0, (fh - dh) / 2.0, dw, dh),
            )
        }
    }
}

/// The size a photo of `photo` pixels is prepared at for a field of `field` pixels: the field
/// itself when it fills, else the largest size of the photo's shape inside it.
pub fn prepared_size(photo: (u32, u32), field: (u32, u32)) -> (u32, u32) {
    let (_, dst) = place(photo, field);
    match fit(photo, field) {
        Fit::Fill => field,
        Fit::Whole => (
            (dst.2.round() as u32).clamp(1, field.0.max(1)),
            (dst.3.round() as u32).clamp(1, field.1.max(1)),
        ),
    }
}

/// The photo for `visit`: its own, else one for any visit.
/// The pixels of a photo screen's field (a `Size::Full` region, edges on whole pixels as
/// `Canvas::photo` draws it) on a `w` by `h` canvas at text `scale`, worked out without one.
pub fn field_px(w: u32, h: u32, scale: f32) -> (u32, u32) {
    let st = crate::gfx::Stage::of(w, h, scale);
    let r = crate::widgets::Region::new("photo", 0.0, 0.0, 0.0, 0.0, vesper_types::Size::Full)
        .on(st.w, st.h);
    let (pw, ph) = (w as f32, h as f32);
    let l = (r.x * st.u).round().clamp(0.0, pw);
    let t = (r.y * st.u).round().clamp(0.0, ph);
    let rr = ((r.x + r.w) * st.u).round().clamp(l, pw);
    let b = ((r.y + r.h) * st.u).round().clamp(t, ph);
    ((rr - l) as u32, (b - t) as u32)
}

/// The photo field of a panel `w` by `h` fitted by `fit` (its safe area, at its text size).
pub fn panel_field_px(w: u32, h: u32, fit: crate::panel::Fit) -> (u32, u32) {
    let (_, _, sw, sh) = fit.safe(w, h);
    field_px(sw, sh, fit.scale)
}

pub fn for_visit(photos: &[Photo], visit: i64) -> Option<&Photo> {
    photos
        .iter()
        .find(|p| p.visit == visit)
        .or_else(|| photos.iter().find(|p| p.visit == ANY))
}

/// Decode a JPEG to RGB: `(width, height, pixels)`. Refuses one over [`MAX_PIXELS`] before
/// decoding it. Grey and CMYK pictures come out as RGB.
pub fn decode_jpeg(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    d.read_info().map_err(|e| format!("not a JPEG: {e}"))?;
    let info = d.info().ok_or("not a JPEG")?;
    let (w, h) = (info.width as u32, info.height as u32);
    if w as u64 * h as u64 > MAX_PIXELS {
        return Err(format!("{w} by {h} is over the pixel limit"));
    }
    let px = d
        .decode()
        .map_err(|e| format!("cannot decode the JPEG: {e}"))?;
    Ok((w, h, to_rgb(info.pixel_format, px)?))
}

/// jpeg-decoder's pixels as RGB.
pub fn to_rgb(f: jpeg_decoder::PixelFormat, px: Vec<u8>) -> Result<Vec<u8>, String> {
    use jpeg_decoder::PixelFormat as F;
    Ok(match f {
        F::RGB24 => px,
        F::L8 => px.iter().flat_map(|g| [*g, *g, *g]).collect(),
        F::L16 => px
            .chunks_exact(2)
            .flat_map(|c| {
                let g = c[0];
                [g, g, g]
            })
            .collect(),
        // Ink: jpeg-decoder has already undone Adobe's inverted storage, so 0 is no ink and
        // 255 is full ink, and each colour is what the ink and the black leave of white.
        F::CMYK32 => px
            .chunks_exact(4)
            .flat_map(|c| {
                let k = 255 - c[3] as u32;
                let ch = |v: u8| (((255 - v as u32) * k) / 255) as u8;
                [ch(c[0]), ch(c[1]), ch(c[2])]
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_close_to_the_fields_fills_it_and_a_far_one_shows_whole() {
        // 16:9 on the 16:10 screen's field (1280 by 672, about 1.9:1): within a quarter.
        assert_eq!(fit((1920, 1080), (1280, 672)), Fit::Fill);
        // Exactly the field's shape.
        assert_eq!(fit((2560, 1344), (1280, 672)), Fit::Fill);
        // 4:3 and portrait photos are too far from it: whole, on black.
        assert_eq!(fit((4000, 3000), (1280, 672)), Fit::Whole);
        assert_eq!(fit((3000, 4000), (1280, 672)), Fit::Whole);
        // The edge: 1.25 times wider than the field still fills.
        assert_eq!(fit((1250, 400), (1000, 400)), Fit::Fill);
        assert_eq!(fit((1260, 400), (1000, 400)), Fit::Whole);
    }

    #[test]
    fn a_filled_photo_is_cut_evenly_and_a_whole_one_is_centred_on_black() {
        let (src, dst) = place((2000, 1000), (1000, 400));
        assert_eq!(dst, (0.0, 0.0, 1000.0, 400.0));
        // The field is 2.5:1, the photo 2:1: its middle 2000 by 800 shows.
        assert_eq!(src, (0.0, 100.0, 2000.0, 800.0));
        let (src, dst) = place((1000, 1000), (1000, 400));
        assert_eq!(src, (0.0, 0.0, 1000.0, 1000.0));
        assert_eq!(dst, (300.0, 0.0, 400.0, 400.0));
        assert_eq!(prepared_size((1000, 1000), (1000, 400)), (400, 400));
        assert_eq!(prepared_size((2000, 1000), (1000, 400)), (1000, 400));
    }

    #[test]
    fn a_visit_finds_its_own_photo_before_any_other() {
        let any = Photo::solid(ANY, 2, 2, [1, 2, 3]);
        let own = Photo::solid(7, 2, 2, [9, 9, 9]);
        let list = vec![any.clone(), own.clone()];
        assert_eq!(for_visit(&list, 7), Some(&own));
        assert_eq!(for_visit(&list, 8), Some(&any));
        assert_eq!(for_visit(&[own.clone()], 8), None);
    }

    #[test]
    fn a_cmyk_jpeg_keeps_white_white_and_cyan_cyan() {
        // An Adobe CMYK JPEG made for this test: the left half no ink, the right half full
        // cyan (fixtures/README.md says how).
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/photos/cmyk-16x8.jpg"),
        )
        .unwrap();
        let (w, h, rgb) = decode_jpeg(&bytes).unwrap();
        assert_eq!((w, h), (16, 8));
        let at = |x: usize, y: usize| {
            let i = (y * w as usize + x) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        let white = at(2, 4);
        assert!(
            white.iter().all(|c| *c >= 250),
            "no ink is white: {white:?}"
        );
        let cyan = at(13, 4);
        assert!(
            cyan[0] <= 8 && cyan[1] >= 245 && cyan[2] >= 245,
            "full cyan is cyan: {cyan:?}"
        );
    }
}
