//! Where pixels go. The renderer produces RGBA; a `Display` writes it in the
//! device's native format, touching only the damaged rectangles.

use std::io;
use std::path::PathBuf;
use vesper_core::scene::Damage;
use vesper_types::{DisplayInfo, DisplayKind, DisplayMode};

pub trait Display {
    fn size(&self) -> (u32, u32);
    /// Present `rgba` (tightly packed, `size()` pixels). `damage` says what changed.
    fn present(&mut self, rgba: &[u8], damage: &Damage) -> io::Result<()>;
    /// What the screen knows about its display, for the hub.
    fn info(&self) -> DisplayInfo {
        let (w, h) = self.size();
        DisplayInfo {
            mode: Some(DisplayMode::new(w, h, 0)),
            ..DisplayInfo::default()
        }
    }
    /// Switch to `want` (`None`: the display's preferred mode). A display that cannot choose its
    /// mode keeps the one it has. When the mode asked for cannot be set, the display falls back
    /// to the preferred one and says so in `info().fallback`. Returns whether the size changed.
    fn set_mode(&mut self, _want: Option<DisplayMode>) -> io::Result<bool> {
        Ok(false)
    }
}

/// Pixel layouts the framebuffers use, as byte offsets within one pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// 32 bpp, little-endian XRGB8888 / ARGB8888: bytes are B, G, R, X.
    Xrgb8888,
    /// 32 bpp, bytes R, G, B, X.
    Xbgr8888,
    /// 16 bpp RGB565, little-endian.
    Rgb565,
}

impl Format {
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            Format::Rgb565 => 2,
            _ => 4,
        }
    }
}

/// Convert the rectangle `(x, y, w, h)` of an RGBA frame (`src_w` pixels wide)
/// into `dst`, whose rows are `dst_stride` bytes apart.
pub fn blit(
    rgba: &[u8],
    src_w: usize,
    rect: (u32, u32, u32, u32),
    fmt: Format,
    dst: &mut [u8],
    dst_stride: usize,
) {
    let (x, y, w, h) = (
        rect.0 as usize,
        rect.1 as usize,
        rect.2 as usize,
        rect.3 as usize,
    );
    let bpp = fmt.bytes_per_pixel();
    for row in y..y + h {
        let src = &rgba[(row * src_w + x) * 4..(row * src_w + x + w) * 4];
        let out = &mut dst[row * dst_stride + x * bpp..row * dst_stride + (x + w) * bpp];
        match fmt {
            Format::Xrgb8888 => {
                for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
                    d.copy_from_slice(&[s[2], s[1], s[0], 0xff]);
                }
            }
            Format::Xbgr8888 => {
                for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
                    d.copy_from_slice(&[s[0], s[1], s[2], 0xff]);
                }
            }
            Format::Rgb565 => {
                for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(2)) {
                    let v =
                        ((s[0] as u16 >> 3) << 11) | ((s[1] as u16 >> 2) << 5) | (s[2] as u16 >> 3);
                    d.copy_from_slice(&v.to_le_bytes());
                }
            }
        }
    }
}

/// The rectangles to push for a frame: the whole screen, or the damaged boxes.
pub fn rects_for(damage: &Damage, size: (u32, u32)) -> Vec<(u32, u32, u32, u32)> {
    if damage.full {
        vec![(0, 0, size.0, size.1)]
    } else {
        damage.rects.clone()
    }
}

/// Development / diagnosis: write `frame.png` into a directory on every full frame.
pub struct PngDir {
    dir: PathBuf,
    size: (u32, u32),
    frames: u64,
}

impl PngDir {
    pub fn new(dir: PathBuf, size: (u32, u32)) -> io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            size,
            frames: 0,
        })
    }
}

impl Display for PngDir {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn info(&self) -> DisplayInfo {
        DisplayInfo {
            kind: DisplayKind::Png,
            mode: Some(DisplayMode::new(self.size.0, self.size.1, 0)),
            ..DisplayInfo::default()
        }
    }

    fn present(&mut self, rgba: &[u8], damage: &Damage) -> io::Result<()> {
        self.frames += 1;
        if damage.full || self.frames == 1 {
            let pm = tiny_png(rgba, self.size)?;
            let tmp = self.dir.join("frame.png.tmp");
            std::fs::write(&tmp, pm)?;
            std::fs::rename(tmp, self.dir.join("frame.png"))?;
        }
        Ok(())
    }
}

fn tiny_png(rgba: &[u8], (w, h): (u32, u32)) -> io::Result<Vec<u8>> {
    let mut pm = vesper_core::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| io::Error::other("zero-size frame"))?;
    pm.data_mut().copy_from_slice(rgba);
    pm.encode_png().map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Vec<u8> {
        // 2x2: red, green / blue, white
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ]
    }

    #[test]
    fn xrgb_is_bgrx_in_memory() {
        let mut dst = vec![0u8; 2 * 2 * 4];
        blit(&frame(), 2, (0, 0, 2, 2), Format::Xrgb8888, &mut dst, 8);
        assert_eq!(&dst[0..4], &[0, 0, 255, 255], "red");
        assert_eq!(&dst[4..8], &[0, 255, 0, 255], "green");
        assert_eq!(&dst[8..12], &[255, 0, 0, 255], "blue");
    }

    #[test]
    fn rgb565_packs_and_respects_stride_and_rect() {
        let mut dst = vec![0u8; 8 * 2];
        // Only the bottom-right pixel (1,1), with a padded 8-byte stride.
        blit(&frame(), 2, (1, 1, 1, 1), Format::Rgb565, &mut dst, 8);
        assert_eq!(u16::from_le_bytes([dst[8 + 2], dst[8 + 3]]), 0xffff);
        assert!(
            dst[..8].iter().all(|&b| b == 0) && dst[8..10].iter().all(|&b| b == 0),
            "outside the rect untouched"
        );
    }

    #[test]
    fn a_png_directory_reports_its_size_and_no_modes() {
        let dir = std::env::temp_dir().join(format!("vesper-png-info-{}", std::process::id()));
        let mut d = PngDir::new(dir.clone(), (640, 400)).unwrap();
        let i = d.info();
        assert_eq!(i.kind, DisplayKind::Png);
        assert_eq!(i.mode, Some(DisplayMode::new(640, 400, 0)));
        assert!(i.modes.is_empty() && i.size_mm.is_none() && i.connector.is_none());
        assert!(!d.set_mode(Some(DisplayMode::new(1920, 1080, 60))).unwrap());
        assert_eq!(d.size(), (640, 400), "a PNG directory keeps its size");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn damage_maps_to_rects() {
        let full = Damage {
            full: true,
            rects: vec![],
        };
        assert_eq!(rects_for(&full, (10, 5)), vec![(0, 0, 10, 5)]);
        let part = Damage {
            full: false,
            rects: vec![(1, 2, 3, 4)],
        };
        assert_eq!(rects_for(&part, (10, 5)), vec![(1, 2, 3, 4)]);
    }
}
