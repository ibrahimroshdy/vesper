//! One picture, from its file's bytes to the JPEG a screen draws (decisions D43 to D45): read its
//! size before anything else and refuse one over the pixel limit, decode it no larger than the
//! screen needs (a JPEG's own scaled decoding; a PNG row by row), cut it to the field's shape or
//! keep it whole (`vesper_core::photo::place`), shrink it with a box filter (or stretch a small
//! one bilinearly), turn it upright by its EXIF, and write it as a JPEG.
//!
//! Memory is bounded by the decode: a JPEG is decoded at most [`DECODE_PIXELS`] big and a plain
//! PNG a row at a time, so either needs little more than the picture at the screen's size; a
//! WebP, an interlaced PNG or a progressive JPEG is held whole while it decodes, so those are
//! refused over [`WHOLE_PIXELS`].

use super::exif::{self, Exif};
use super::jpeg;
use std::io::Cursor;
use vesper_core::photo::{self, MAX_PIXELS};

/// The most pixels a picture that must be held whole while it decodes may have (D44).
pub const WHOLE_PIXELS: u64 = 16_000_000;

/// The most memory a progressive JPEG's coefficients may take while it decodes (D44):
/// jpeg-decoder holds every one, two bytes a sample at full size whatever the scale, so 16
/// megapixels with the colour halved each way (4:2:0, 48 MB) is taken and 16 with full colour
/// (4:4:4, 96 MB) is not.
pub const COEFFICIENT_BYTES: u64 = 48 * 1024 * 1024;

/// The bytes jpeg-decoder holds a progressive JPEG's coefficients in: 64 two-byte numbers a
/// block, each component's blocks padded to whole MCUs (as its `update_component_sizes`). From
/// the frame header in `head`; `None` when it is not there.
fn coefficient_bytes(head: &[u8]) -> Option<u64> {
    let mut i = 2;
    while i + 4 <= head.len() {
        if head[i] != 0xFF {
            return None;
        }
        let m = head[i + 1];
        if m == 0xFF {
            i += 1;
            continue;
        }
        if m == 0x01 || (0xD0..=0xD8).contains(&m) {
            i += 2;
            continue;
        }
        let len = u16::from_be_bytes([head[i + 2], head[i + 3]]) as usize;
        if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            let f = head.get(i + 4..i + 2 + len)?;
            let h = u16::from_be_bytes([*f.get(1)?, *f.get(2)?]) as u64;
            let w = u16::from_be_bytes([*f.get(3)?, *f.get(4)?]) as u64;
            let n = *f.get(5)? as usize;
            let sampling: Vec<(u64, u64)> = (0..n)
                .map(|c| {
                    f.get(7 + c * 3)
                        .map(|hv| ((hv >> 4) as u64, (hv & 15) as u64))
                })
                .collect::<Option<_>>()?;
            let hmax = sampling.iter().map(|s| s.0).max()?.max(1);
            let vmax = sampling.iter().map(|s| s.1).max()?.max(1);
            let (mx, my) = (w.div_ceil(8 * hmax), h.div_ceil(8 * vmax));
            return Some(
                sampling
                    .iter()
                    .map(|(sh, sv)| mx * sh * my * sv * 128)
                    .sum(),
            );
        }
        i += 2 + len;
    }
    None
}

/// The most pixels a JPEG is decoded at (D44): a quarter more than a 4K screen's, which is the
/// most any field needs (a filled photo's crop is at most a quarter wider or taller than its
/// field, and a field is at most a 4K screen's). jpeg-decoder decodes at a whole, a half, a
/// quarter or an eighth; when the one it would pick is over this, the one below is taken and
/// stretched, at most twice (the one below still has over half the pixels wanted each way). A
/// progressive JPEG's coefficients count against it, six bytes a pixel (what a full-colour
/// decode takes), down to the decoding that is stretched twice.
pub const DECODE_PIXELS: u64 = super::FIELD_PIXELS_MAX * 5 / 4;

/// Ask the decoder for at least `want`, then take the next smaller decoding while the one it
/// picked is over `budget` pixels and the smaller one is at least half `want` each way. The
/// size it will decode at.
fn scale_within(
    d: &mut jpeg_decoder::Decoder<Cursor<&[u8]>>,
    want: (u16, u16),
    budget: u64,
) -> Result<(u16, u16), Refused> {
    let read = |e: jpeg_decoder::Error| Refused::Unreadable(format!("cannot read the JPEG: {e}"));
    let mut got = d.scale(want.0, want.1).map_err(read)?;
    while got.0 as u64 * got.1 as u64 > budget {
        let half = d
            .scale((got.0 / 2).max(1), (got.1 / 2).max(1))
            .map_err(read)?;
        let stretched_twice_at_most =
            2 * half.0 as u32 >= want.0 as u32 && 2 * half.1 as u32 >= want.1 as u32;
        if half == got || !stretched_twice_at_most {
            // Back to the one before.
            d.scale(got.0, got.1).map_err(read)?;
            break;
        }
        got = half;
    }
    Ok(got)
}

/// The pixels a JPEG in `bytes` may be decoded at: [`DECODE_PIXELS`], less a progressive one's
/// coefficients.
fn decode_budget(d: &jpeg_decoder::Decoder<Cursor<&[u8]>>, bytes: &[u8]) -> u64 {
    match d.info() {
        Some(i) if i.coding_process == jpeg_decoder::CodingProcess::DctProgressive => {
            let held = coefficient_bytes(bytes).unwrap_or(i.width as u64 * i.height as u64 * 6);
            DECODE_PIXELS.saturating_sub(held / 6)
        }
        _ => DECODE_PIXELS,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    WebP,
}

/// The format from the first bytes, whatever the file is called.
pub fn sniff(b: &[u8]) -> Option<Format> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(Format::WebP)
    } else {
        None
    }
}

/// What a picture is, read from its first bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub format: Format,
    /// As stored (before any turn).
    pub width: u32,
    pub height: u32,
    pub exif: Exif,
}

/// Why a picture is not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The bytes read so far end before the header does: read more.
    Short,
    /// Over the pixel limit for its kind.
    TooBig { width: u32, height: u32 },
    /// Not a JPEG, PNG or WebP, or broken.
    Unreadable(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Short => write!(f, "the file ends early"),
            Refused::TooBig { width, height } => {
                write!(f, "{width} by {height} is over the pixel limit")
            }
            Refused::Unreadable(why) => write!(f, "{why}"),
        }
    }
}

fn limit_for(format: Format, whole: bool) -> u64 {
    if whole || format == Format::WebP {
        WHOLE_PIXELS
    } else {
        MAX_PIXELS
    }
}

fn check(format: Format, w: u32, h: u32, whole: bool) -> Result<(), Refused> {
    if w == 0 || h == 0 {
        return Err(Refused::Unreadable("a picture with no pixels".into()));
    }
    if w as u64 * h as u64 > limit_for(format, whole) {
        return Err(Refused::TooBig {
            width: w,
            height: h,
        });
    }
    Ok(())
}

fn short_or(e: impl std::fmt::Display) -> Refused {
    let s = e.to_string();
    if s.contains("EOF")
        || s.contains("eof")
        || s.contains("end of")
        || s.contains("failed to fill")
    {
        Refused::Short
    } else {
        Refused::Unreadable(s)
    }
}

/// Read the size, and for a JPEG or PNG its EXIF, from the start of a file. `Refused::Short`
/// asks for more of it.
pub fn probe(head: &[u8]) -> Result<Probe, Refused> {
    let format =
        sniff(head).ok_or_else(|| Refused::Unreadable("not a JPEG, PNG or WebP".into()))?;
    let p = match format {
        Format::Jpeg => {
            let mut d = jpeg_decoder::Decoder::new(Cursor::new(head));
            d.read_info().map_err(short_or)?;
            let info = d.info().ok_or(Refused::Short)?;
            let whole = info.coding_process != jpeg_decoder::CodingProcess::DctSequential;
            let p = Probe {
                format,
                width: info.width as u32,
                height: info.height as u32,
                exif: d.exif_data().map(exif::read).unwrap_or_else(upright),
            };
            check(format, p.width, p.height, whole)?;
            // Not read: the worst, full colour.
            let held = || coefficient_bytes(head).unwrap_or(p.width as u64 * p.height as u64 * 6);
            if info.coding_process == jpeg_decoder::CodingProcess::DctProgressive
                && held() > COEFFICIENT_BYTES
            {
                return Err(Refused::TooBig {
                    width: p.width,
                    height: p.height,
                });
            }
            p
        }
        Format::Png => {
            let r = png::Decoder::new(Cursor::new(head))
                .read_info()
                .map_err(short_or)?;
            let i = r.info();
            let p = Probe {
                format,
                width: i.width,
                height: i.height,
                exif: i
                    .exif_metadata
                    .as_deref()
                    .map(exif::read)
                    .unwrap_or_else(upright),
            };
            check(format, p.width, p.height, i.interlaced)?;
            p
        }
        Format::WebP => {
            let d = image_webp::WebPDecoder::new(Cursor::new(head)).map_err(short_or)?;
            let (width, height) = d.dimensions();
            let p = Probe {
                format,
                width,
                height,
                exif: upright(),
            };
            check(format, width, height, true)?;
            p
        }
    };
    Ok(p)
}

fn upright() -> Exif {
    Exif {
        orientation: 1,
        taken: None,
    }
}

/// A prepared photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// `YYYY-MM-DD` from the picture's EXIF.
    pub taken: Option<String>,
}

type Rect = (f64, f64, f64, f64);

/// The dimensions after a turn: 5 to 8 swap them.
fn turned(o: u8, w: u32, h: u32) -> (u32, u32) {
    if o >= 5 {
        (h, w)
    } else {
        (w, h)
    }
}

/// A rect of the upright picture as a rect of the stored one (`w` by `h`, as stored).
fn unturn_rect(o: u8, r: Rect, w: f64, h: f64) -> Rect {
    let (x, y, cw, ch) = r;
    match o {
        2 => (w - x - cw, y, cw, ch),
        3 => (w - x - cw, h - y - ch, cw, ch),
        4 => (x, h - y - ch, cw, ch),
        5 => (y, x, ch, cw),
        6 => (y, h - x - cw, ch, cw),
        7 => (w - y - ch, h - x - cw, ch, cw),
        8 => (w - y - ch, x, ch, cw),
        _ => r,
    }
}

/// `rgb` (`w` by `h`, as stored) turned upright by EXIF orientation `o`.
pub fn turn(o: u8, rgb: Vec<u8>, w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    if !(2..=8).contains(&o) {
        return (rgb, w, h);
    }
    let (tw, th) = turned(o, w, h);
    let (wi, hi) = (w as usize, h as usize);
    let mut out = vec![0u8; rgb.len()];
    for yp in 0..th as usize {
        for xp in 0..tw as usize {
            let (x, y) = match o {
                2 => (wi - 1 - xp, yp),
                3 => (wi - 1 - xp, hi - 1 - yp),
                4 => (xp, hi - 1 - yp),
                5 => (yp, xp),
                6 => (yp, hi - 1 - xp),
                7 => (wi - 1 - yp, hi - 1 - xp),
                _ => (wi - 1 - yp, xp),
            };
            let (s, d) = ((y * wi + x) * 3, (yp * tw as usize + xp) * 3);
            out[d..d + 3].copy_from_slice(&rgb[s..s + 3]);
        }
    }
    (out, tw, th)
}

/// Which source rows (or columns) each output row takes: those whose centre falls inside its
/// share, or the nearest one when none does (a stretch).
fn spans(start: f64, len: f64, out: u32, limit: u32) -> Vec<(u32, u32)> {
    let step = len / out as f64;
    (0..out)
        .map(|j| {
            let a = start + j as f64 * step;
            let b = a + step;
            let mut lo = (a - 0.5).ceil().max(0.0) as i64;
            let mut hi = (b - 0.5).ceil() as i64;
            if hi <= lo {
                lo = ((a + b) / 2.0).floor() as i64;
                hi = lo + 1;
            }
            let lo = lo.clamp(0, limit as i64 - 1) as u32;
            let hi = (hi.clamp(lo as i64 + 1, limit as i64)) as u32;
            (lo, hi)
        })
        .collect()
}

/// A box filter fed one source row at a time (RGB), never holding more than the rows in flight.
struct Shrink {
    cols: Vec<(u32, u32)>,
    rows: Vec<(u32, u32)>,
    out_w: u32,
    out: Vec<u8>,
    /// Output rows being summed: (row, sums).
    open: std::collections::VecDeque<(u32, Vec<u32>)>,
    next: u32,
}

impl Shrink {
    fn new(crop: Rect, src: (u32, u32), out: (u32, u32)) -> Shrink {
        Shrink {
            cols: spans(crop.0, crop.2, out.0, src.0),
            rows: spans(crop.1, crop.3, out.1, src.1),
            out_w: out.0,
            out: vec![0; (out.0 * out.1 * 3) as usize],
            open: Default::default(),
            next: 0,
        }
    }

    fn row(&mut self, y: u32, rgb: &[u8]) {
        while (self.next as usize) < self.rows.len() && self.rows[self.next as usize].0 <= y {
            self.open
                .push_back((self.next, vec![0u32; self.out_w as usize * 3]));
            self.next += 1;
        }
        for (j, sums) in self.open.iter_mut() {
            let (lo, hi) = self.rows[*j as usize];
            if y < lo || y >= hi {
                continue;
            }
            for (i, (a, b)) in self.cols.iter().enumerate() {
                let s = &rgb[*a as usize * 3..*b as usize * 3];
                let (mut r, mut g, mut bl) = (0u32, 0u32, 0u32);
                for p in s.chunks_exact(3) {
                    r += p[0] as u32;
                    g += p[1] as u32;
                    bl += p[2] as u32;
                }
                sums[i * 3] += r;
                sums[i * 3 + 1] += g;
                sums[i * 3 + 2] += bl;
            }
        }
        while let Some((j, _)) = self.open.front() {
            let (lo, hi) = self.rows[*j as usize];
            if y + 1 < hi {
                break;
            }
            let (j, sums) = self.open.pop_front().unwrap();
            let n_rows = hi - lo;
            let base = (j * self.out_w * 3) as usize;
            for (i, (a, b)) in self.cols.iter().enumerate() {
                let n = (b - a) * n_rows;
                for c in 0..3 {
                    self.out[base + i * 3 + c] = ((sums[i * 3 + c] + n / 2) / n) as u8;
                }
            }
        }
    }
}

/// `crop` of a whole RGB picture (`w` by `h`) stretched or shrunk to `out` bilinearly.
fn bilinear(rgb: &[u8], w: u32, h: u32, crop: Rect, out: (u32, u32)) -> Vec<u8> {
    let (kx, ky) = (crop.2 / out.0 as f64, crop.3 / out.1 as f64);
    let at = |x: i64, y: i64, c: usize| {
        let x = x.clamp(0, w as i64 - 1) as usize;
        let y = y.clamp(0, h as i64 - 1) as usize;
        rgb[(y * w as usize + x) * 3 + c] as f64
    };
    let mut o = Vec::with_capacity((out.0 * out.1 * 3) as usize);
    for j in 0..out.1 {
        let sy = crop.1 + (j as f64 + 0.5) * ky - 0.5;
        let (y0, fy) = (sy.floor() as i64, sy - sy.floor());
        for i in 0..out.0 {
            let sx = crop.0 + (i as f64 + 0.5) * kx - 0.5;
            let (x0, fx) = (sx.floor() as i64, sx - sx.floor());
            for c in 0..3 {
                let top = at(x0, y0, c) * (1.0 - fx) + at(x0 + 1, y0, c) * fx;
                let bot = at(x0, y0 + 1, c) * (1.0 - fx) + at(x0 + 1, y0 + 1, c) * fx;
                o.push((top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    o
}

/// `pixels` pixels of `samples` bytes each (grey, grey and alpha, RGB, RGBA) made RGB in the
/// same buffer: packed forward when a pixel shrinks, spread backward when it grows.
fn rgb_in_place(buf: &mut Vec<u8>, samples: usize, pixels: usize) {
    match samples {
        3 => {}
        4 => {
            for i in 0..pixels {
                buf.copy_within(i * 4..i * 4 + 3, i * 3);
            }
        }
        1 | 2 => {
            buf.resize(pixels * 3, 0);
            for i in (0..pixels).rev() {
                let g = buf[i * samples];
                buf[i * 3..i * 3 + 3].fill(g);
            }
        }
        _ => {}
    }
    buf.truncate(pixels * 3);
}

/// The stored picture's pixels, as rows: a whole buffer, or a PNG read row by row.
fn to_rgb_row(samples: usize, row: &[u8], out: &mut Vec<u8>) {
    out.clear();
    match samples {
        1 => out.extend(row.iter().flat_map(|g| [*g, *g, *g])),
        2 => out.extend(row.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0]])),
        4 => out.extend(row.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]])),
        _ => out.extend_from_slice(row),
    }
}

/// What of the stored picture is shown (`crop`, as stored) and at what size (as stored, before
/// the turn `o`), for a field of `field` pixels.
fn plan(p: &Probe, o: u8, field: (u32, u32)) -> (Rect, (u32, u32)) {
    let (sw, sh) = (p.width, p.height);
    let upright = turned(o, sw, sh);
    let target = photo::prepared_size(upright, field);
    let (crop_up, _) = photo::place(upright, field);
    let crop = unturn_rect(o, crop_up, sw as f64, sh as f64);
    (crop, turned(o, target.0, target.1))
}

/// The least a JPEG's decoder may give: the crop at the target's size, scaled up to the whole
/// picture.
fn jpeg_want(p: &Probe, crop: Rect, raw_target: (u32, u32)) -> (u16, u16) {
    let want = |full: u32, crop: f64, out: u32| {
        ((full as f64 * out as f64 / crop.max(1.0)).ceil() as u32).clamp(1, 65_535) as u16
    };
    (
        want(p.width, crop.2, raw_target.0),
        want(p.height, crop.3, raw_target.1),
    )
}

/// Prepare `bytes` for a field of `field` pixels. `own_turn` turns it by its own EXIF (a folder's
/// files); Immich's previews come upright already (D45). Over the pixel limit, or unreadable, it
/// is refused before anything big is held.
pub fn prepare(bytes: Vec<u8>, field: (u32, u32), own_turn: bool) -> Result<Prepared, Refused> {
    let p = probe(&bytes).map_err(|e| match e {
        Refused::Short => Refused::Unreadable("the file ends early".into()),
        e => e,
    })?;
    let o = if own_turn { p.exif.orientation } else { 1 };
    let (sw, sh) = (p.width, p.height);
    let (crop, raw_target) = plan(&p, o, field);
    let shrinking = crop.2 >= raw_target.0 as f64 && crop.3 >= raw_target.1 as f64;
    let small: Vec<u8> = match p.format {
        Format::Jpeg => {
            let mut d = jpeg_decoder::Decoder::new(Cursor::new(&bytes[..]));
            d.read_info()
                .map_err(|e| Refused::Unreadable(format!("cannot read the JPEG: {e}")))?;
            let budget = decode_budget(&d, &bytes);
            let (dw, dh) = scale_within(&mut d, jpeg_want(&p, crop, raw_target), budget)?;
            let info = d
                .info()
                .ok_or_else(|| Refused::Unreadable("not a JPEG".into()))?;
            let px = d
                .decode()
                .map_err(|e| Refused::Unreadable(format!("cannot decode the JPEG: {e}")))?;
            // The file is not needed past here.
            drop(d);
            drop(bytes);
            let (dw, dh) = (dw as u32, dh as u32);
            let (kx, ky) = (dw as f64 / sw as f64, dh as f64 / sh as f64);
            let c = (crop.0 * kx, crop.1 * ky, crop.2 * kx, crop.3 * ky);
            if c.2 >= raw_target.0 as f64 && c.3 >= raw_target.1 as f64 {
                // A row at a time, grey or CMYK made RGB as it goes: no second copy.
                let f = info.pixel_format;
                let mut s = Shrink::new(c, (dw, dh), raw_target);
                for (y, row) in px.chunks_exact(dw as usize * f.pixel_bytes()).enumerate() {
                    if f == jpeg_decoder::PixelFormat::RGB24 {
                        s.row(y as u32, row);
                    } else {
                        let rgb = photo::to_rgb(f, row.to_vec()).map_err(Refused::Unreadable)?;
                        s.row(y as u32, &rgb);
                    }
                }
                s.out
            } else {
                let px = photo::to_rgb(info.pixel_format, px).map_err(Refused::Unreadable)?;
                bilinear(&px, dw, dh, c, raw_target)
            }
        }
        Format::Png => {
            let mut dec = png::Decoder::new(Cursor::new(&bytes[..]));
            dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
            let mut r = dec
                .read_info()
                .map_err(|e| Refused::Unreadable(format!("cannot read the PNG: {e}")))?;
            let samples = r.output_color_type().0.samples();
            let mut line = Vec::with_capacity(sw as usize * 3);
            if shrinking && !r.info().interlaced {
                let mut s = Shrink::new(crop, (sw, sh), raw_target);
                let mut y = 0u32;
                while let Some(row) = r
                    .next_row()
                    .map_err(|e| Refused::Unreadable(format!("cannot decode the PNG: {e}")))?
                {
                    to_rgb_row(samples, row.data(), &mut line);
                    s.row(y, &line);
                    y += 1;
                }
                s.out
            } else {
                let mut buf = vec![0u8; r.output_buffer_size()];
                let f = r
                    .next_frame(&mut buf)
                    .map_err(|e| Refused::Unreadable(format!("cannot decode the PNG: {e}")))?;
                drop(r);
                drop(bytes);
                // Rows are packed (8 bits a sample): made RGB where they are, no second copy.
                if f.line_size != sw as usize * samples {
                    return Err(Refused::Unreadable("a PNG with padded rows".into()));
                }
                rgb_in_place(&mut buf, samples, (sw * sh) as usize);
                resample_whole(&buf, (sw, sh), crop, raw_target)
            }
        }
        Format::WebP => {
            let mut d = image_webp::WebPDecoder::new(Cursor::new(&bytes[..]))
                .map_err(|e| Refused::Unreadable(format!("cannot read the WebP: {e}")))?;
            let size = d
                .output_buffer_size()
                .ok_or_else(|| Refused::Unreadable("a WebP too big to hold".into()))?;
            let mut buf = vec![0u8; size];
            d.read_image(&mut buf)
                .map_err(|e| Refused::Unreadable(format!("cannot decode the WebP: {e}")))?;
            let samples = if d.has_alpha() { 4 } else { 3 };
            drop(d);
            drop(bytes);
            rgb_in_place(&mut buf, samples, (sw * sh) as usize);
            resample_whole(&buf, (sw, sh), crop, raw_target)
        }
    };
    let (rgb, w, h) = turn(o, small, raw_target.0, raw_target.1);
    let jpeg = jpeg::encode(&rgb, w, h, jpeg::QUALITY).map_err(Refused::Unreadable)?;
    Ok(Prepared {
        jpeg,
        width: w,
        height: h,
        taken: p.exif.taken,
    })
}

fn resample_whole(rgb: &[u8], src: (u32, u32), crop: Rect, out: (u32, u32)) -> Vec<u8> {
    if crop.2 >= out.0 as f64 && crop.3 >= out.1 as f64 {
        let mut s = Shrink::new(crop, src, out);
        for (y, row) in rgb.chunks_exact(src.0 as usize * 3).enumerate() {
            s.row(y as u32, row);
        }
        s.out
    } else {
        bilinear(rgb, src.0, src.1, crop, out)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A JPEG of `w` by `h` whose left half is red and right half blue, with an EXIF block.
    pub(crate) fn halves(w: u32, h: u32, orientation: u16, taken: Option<&str>) -> Vec<u8> {
        let rgb: Vec<u8> = (0..h)
            .flat_map(|_| {
                (0..w).flat_map(move |x| {
                    if x < w / 2 {
                        [220, 20, 20]
                    } else {
                        [20, 20, 220]
                    }
                })
            })
            .collect();
        with_exif(
            &jpeg::encode(&rgb, w, h, 90).unwrap(),
            &exif::tests::block(orientation, taken),
        )
    }

    /// `jpeg` with an APP1 EXIF segment after its SOI.
    pub(crate) fn with_exif(jpeg: &[u8], block: &[u8]) -> Vec<u8> {
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((block.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(block);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    fn decode(p: &Prepared) -> (u32, u32, Vec<u8>) {
        photo::decode_jpeg(&p.jpeg).unwrap()
    }

    fn px(rgb: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * w + x) * 3) as usize;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    }

    fn reddish(c: [u8; 3]) -> bool {
        c[0] > 150 && c[2] < 90
    }
    fn bluish(c: [u8; 3]) -> bool {
        c[2] > 150 && c[0] < 90
    }

    /// Writes a 24-megapixel JPEG (6000 by 4000: a gradient with noise, made here) to
    /// `$VESPER_PHOTO_OUT`, the picture the hub's memory was measured preparing (D44).
    /// `VESPER_PHOTO_OUT=/tmp/big.jpg cargo test -p vesper-server -- --ignored a_24_megapixel`
    #[test]
    #[ignore]
    fn a_24_megapixel_jpeg_for_measuring() {
        let Some(out) = std::env::var_os("VESPER_PHOTO_OUT") else {
            return;
        };
        let (w, h) = (6000u32, 4000u32);
        let mut x = 0x9E37_79B9u32;
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for i in 0..w {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                let n = (x >> 27) as i32 - 16;
                let px = [i * 255 / w, y * 255 / h, (i + y) * 127 / (w + h) + 64];
                rgb.extend(px.map(|c| (c as i32 + n).clamp(0, 255) as u8));
            }
        }
        std::fs::write(out, jpeg::encode(&rgb, w, h, 90).unwrap()).unwrap();
    }

    #[test]
    fn grey_and_alpha_pixels_become_rgb_in_their_own_buffer() {
        let mut grey = vec![10, 20, 30];
        rgb_in_place(&mut grey, 1, 3);
        assert_eq!(grey, [10, 10, 10, 20, 20, 20, 30, 30, 30]);
        let mut grey_alpha = vec![10, 255, 20, 0];
        rgb_in_place(&mut grey_alpha, 2, 2);
        assert_eq!(grey_alpha, [10, 10, 10, 20, 20, 20]);
        let mut rgba = vec![1, 2, 3, 255, 4, 5, 6, 0];
        rgb_in_place(&mut rgba, 4, 2);
        assert_eq!(rgba, [1, 2, 3, 4, 5, 6]);
        let mut rgb = vec![1, 2, 3];
        rgb_in_place(&mut rgb, 3, 1);
        assert_eq!(rgb, [1, 2, 3]);
    }

    #[test]
    fn formats_are_known_by_their_bytes_not_their_names() {
        assert_eq!(sniff(&halves(16, 16, 1, None)), Some(Format::Jpeg));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some(Format::Png));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(Format::WebP));
        assert_eq!(sniff(b"GIF89a"), None);
    }

    #[test]
    fn a_turned_photo_comes_out_upright() {
        // Stored 64 wide and 32 tall, red left, blue right; EXIF 6 says the camera was turned a
        // quarter right, so the stored left edge is the top of the photo.
        let jpg = halves(64, 32, 6, Some("2024:05:12 13:45:00"));
        let p = prepare(jpg.clone(), (100, 200), true).unwrap();
        assert_eq!(p.taken.as_deref(), Some("2024-05-12"));
        let (w, h, rgb) = decode(&p);
        assert!(h > w, "upright it is portrait: {w}x{h}");
        assert!(reddish(px(&rgb, w, w / 2, h / 8)), "red on top");
        assert!(bluish(px(&rgb, w, w / 2, h * 7 / 8)), "blue below");
        // Every turn: the red half lands where EXIF says the left edge goes.
        for (o, red_at) in [
            (1, "left"),
            (2, "right"),
            (3, "right"),
            (4, "left"),
            (5, "top"),
            (6, "top"),
            (7, "bottom"),
            (8, "bottom"),
        ] {
            let p = prepare(halves(64, 32, o, None), (200, 200), true).unwrap();
            let (w, h, rgb) = decode(&p);
            let (a, b) = match red_at {
                "left" => (px(&rgb, w, w / 8, h / 2), px(&rgb, w, w * 7 / 8, h / 2)),
                "right" => (px(&rgb, w, w * 7 / 8, h / 2), px(&rgb, w, w / 8, h / 2)),
                "top" => (px(&rgb, w, w / 2, h / 8), px(&rgb, w, w / 2, h * 7 / 8)),
                _ => (px(&rgb, w, w / 2, h * 7 / 8), px(&rgb, w, w / 2, h / 8)),
            };
            assert!(reddish(a) && bluish(b), "orientation {o}: {a:?} {b:?}");
        }
        // Immich's previews are upright already: their EXIF is not applied again.
        let p = prepare(jpg, (100, 200), false).unwrap();
        let (w, h, _) = decode(&p);
        assert!(w > h);
    }

    #[test]
    fn close_shapes_fill_the_field_and_far_ones_keep_their_shape() {
        // 2:1 on a 1.9:1 field fills it exactly.
        let p = prepare(halves(400, 200, 1, None), (190, 100), true).unwrap();
        assert_eq!((p.width, p.height), (190, 100));
        // A square on that field keeps its shape at the field's height.
        let p = prepare(halves(300, 300, 1, None), (190, 100), true).unwrap();
        assert_eq!((p.width, p.height), (100, 100));
        // A small photo is stretched up to the field.
        let p = prepare(halves(40, 20, 1, None), (380, 200), true).unwrap();
        assert_eq!((p.width, p.height), (380, 200));
        let (w, h, rgb) = decode(&p);
        assert!(reddish(px(&rgb, w, 20, h / 2)) && bluish(px(&rgb, w, w - 20, h / 2)));
    }

    #[test]
    fn a_big_jpeg_is_decoded_small_and_shrunk_evenly() {
        let p = prepare(halves(1600, 800, 1, None), (200, 100), true).unwrap();
        assert_eq!((p.width, p.height), (200, 100));
        let (w, h, rgb) = decode(&p);
        assert!(reddish(px(&rgb, w, 50, h / 2)) && bluish(px(&rgb, w, 150, h / 2)));
    }

    /// A real JPEG whose header says `w` by `h` (only the header is read).
    fn said_to_be(w: u16, h: u16, progressive: bool) -> Vec<u8> {
        let mut j = halves(16, 16, 1, None);
        let sof = j.windows(2).position(|m| m == [0xFF, 0xC0]).unwrap();
        j[sof + 5..sof + 7].copy_from_slice(&h.to_be_bytes());
        j[sof + 7..sof + 9].copy_from_slice(&w.to_be_bytes());
        if progressive {
            j[sof + 1] = 0xC2;
        }
        j
    }

    #[test]
    fn a_big_jpeg_on_a_4k_screen_is_decoded_within_the_budget_and_stretched_at_most_twice() {
        // 4K screens' photo fields, either way up, and a quarter-wider one (a filled crop).
        for field in [(3840, 1814), (3840, 2160), (2160, 3840), (3072, 2160)] {
            for (w, h) in [
                (7000, 4000),
                (4000, 7000),
                (8000, 5000),
                (6000, 4000),
                (4618, 3464),
            ] {
                let j = said_to_be(w, h, false);
                let p = probe(&j).unwrap();
                let (crop, target) = plan(&p, 1, field);
                let want = jpeg_want(&p, crop, target);
                let mut d = jpeg_decoder::Decoder::new(Cursor::new(&j[..]));
                d.read_info().unwrap();
                let budget = decode_budget(&d, &j);
                let got = scale_within(&mut d, want, budget).unwrap();
                assert!(
                    got.0 as u64 * got.1 as u64 <= DECODE_PIXELS,
                    "{w}x{h} on {field:?}: {got:?}"
                );
                // What it was set to is what it decodes at.
                assert_eq!(d.scale(got.0, got.1).unwrap(), got);
                // Stretched at most twice each way.
                assert!(
                    2 * got.0 as u32 >= want.0 as u32 && 2 * got.1 as u32 >= want.1 as u32,
                    "{w}x{h} on {field:?}: {got:?} for {want:?}"
                );
            }
        }
    }

    #[test]
    fn a_progressive_jpeg_is_refused_when_its_coefficients_would_not_fit() {
        // The hub's encoder writes 4:2:0: 16 megapixels hold 48 MB of coefficients.
        let half = said_to_be(4618, 3464, true);
        assert_eq!(coefficient_bytes(&half), Some(48_163_584));
        assert!(probe(&half).is_ok());
        // Full colour (4:4:4): twice that, refused; about 8 megapixels of it fit.
        let full = |w: u16, h: u16| {
            let mut j = said_to_be(w, h, true);
            let sof = j.windows(2).position(|m| m == [0xFF, 0xC2]).unwrap();
            for c in 0..3 {
                j[sof + 11 + c * 3] = 0x11;
            }
            j
        };
        assert_eq!(coefficient_bytes(&full(4618, 3464)), Some(96_105_216));
        assert!(matches!(
            probe(&full(4618, 3464)),
            Err(Refused::TooBig { .. })
        ));
        assert!(probe(&full(3328, 2496)).is_ok());
        // Its coefficients count against its decoding: a half here, stretched under twice.
        let j = full(3328, 2496);
        let p = probe(&j).unwrap();
        let (crop, target) = plan(&p, 1, (3840, 2160));
        let want = jpeg_want(&p, crop, target);
        assert_eq!(want, (2880, 2160));
        let mut d = jpeg_decoder::Decoder::new(Cursor::new(&j[..]));
        d.read_info().unwrap();
        let budget = decode_budget(&d, &j);
        assert_eq!(budget, DECODE_PIXELS - 49_840_128 / 6);
        assert_eq!(scale_within(&mut d, want, budget).unwrap(), (1664, 1248));
        // A baseline JPEG is decoded a scale at a time: its coefficients are never all held.
        assert!(probe(&said_to_be(4618, 3464, false)).is_ok());
    }

    #[test]
    fn a_picture_over_the_pixel_limit_is_refused_before_it_is_decoded() {
        // A real JPEG whose header says 9000 by 6000 (54 megapixels).
        let mut j = halves(16, 16, 1, None);
        let sof = j.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        j[sof + 5..sof + 7].copy_from_slice(&6000u16.to_be_bytes());
        j[sof + 7..sof + 9].copy_from_slice(&9000u16.to_be_bytes());
        assert_eq!(
            prepare(j.clone(), (100, 100), true),
            Err(Refused::TooBig {
                width: 9000,
                height: 6000
            })
        );
        assert!(matches!(probe(&j), Err(Refused::TooBig { .. })));
        assert!(matches!(
            prepare(b"not a picture".to_vec(), (100, 100), true),
            Err(Refused::Unreadable(_))
        ));
        // The start of a file asks for more of it.
        let j = halves(16, 16, 1, Some("2024:05:12 10:00:00"));
        assert_eq!(probe(&j[..40]), Err(Refused::Short));
        let full = probe(&j).unwrap();
        assert_eq!(
            (full.width, full.height, full.exif.orientation),
            (16, 16, 1)
        );
    }

    #[test]
    fn png_and_webp_are_read_too() {
        let (w, h) = (60u32, 30u32);
        let rgb: Vec<u8> = (0..h)
            .flat_map(|_| {
                (0..w).flat_map(move |x| {
                    if x < w / 2 {
                        [220u8, 20, 20]
                    } else {
                        [20, 20, 220]
                    }
                })
            })
            .collect();
        let mut png_bytes = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png_bytes, w, h);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
        let mut webp = Vec::new();
        image_webp::WebPEncoder::new(&mut webp)
            .encode(&rgb, w, h, image_webp::ColorType::Rgb8)
            .unwrap();
        for bytes in [png_bytes, webp] {
            let p = prepare(bytes.clone(), (40, 20), true).unwrap();
            assert_eq!((p.width, p.height), (40, 20));
            let (dw, dh, out) = decode(&p);
            assert!(reddish(px(&out, dw, 5, dh / 2)) && bluish(px(&out, dw, 35, dh / 2)));
        }
    }
}
