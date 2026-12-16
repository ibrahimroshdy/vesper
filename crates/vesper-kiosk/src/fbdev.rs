//! Linux framebuffer (`/dev/fb0`) output: the fallback when DRM master is not
//! available. Struct layouts and ioctl numbers are the kernel's `linux/fb.h` ABI
//! (checked against the real header in CI container, see `docs/`).

use crate::display::{blit, rects_for, Display, Format};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::Path;
use vesper_core::scene::Damage;

pub const FBIOGET_VSCREENINFO: u64 = 0x4600;
pub const FBIOGET_FSCREENINFO: u64 = 0x4602;

#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct FbBitfield {
    pub offset: u32,
    pub length: u32,
    pub msb_right: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct FbVarScreeninfo {
    pub xres: u32,
    pub yres: u32,
    pub xres_virtual: u32,
    pub yres_virtual: u32,
    pub xoffset: u32,
    pub yoffset: u32,
    pub bits_per_pixel: u32,
    pub grayscale: u32,
    pub red: FbBitfield,
    pub green: FbBitfield,
    pub blue: FbBitfield,
    pub transp: FbBitfield,
    pub nonstd: u32,
    pub activate: u32,
    pub height: u32,
    pub width: u32,
    pub accel_flags: u32,
    pub pixclock: u32,
    pub left_margin: u32,
    pub right_margin: u32,
    pub upper_margin: u32,
    pub lower_margin: u32,
    pub hsync_len: u32,
    pub vsync_len: u32,
    pub sync: u32,
    pub vmode: u32,
    pub rotate: u32,
    pub colorspace: u32,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FbFixScreeninfo {
    pub id: [u8; 16],
    pub smem_start: libc::c_ulong,
    pub smem_len: u32,
    pub type_: u32,
    pub type_aux: u32,
    pub visual: u32,
    pub xpanstep: u16,
    pub ypanstep: u16,
    pub ywrapstep: u16,
    pub line_length: u32,
    pub mmio_start: libc::c_ulong,
    pub mmio_len: u32,
    pub accel: u32,
    pub capabilities: u16,
    pub reserved: [u16; 2],
}

/// Pick the byte layout from the bitfields the driver reports.
pub fn format_of(v: &FbVarScreeninfo) -> Option<Format> {
    match (
        v.bits_per_pixel,
        v.red.offset,
        v.green.offset,
        v.blue.offset,
    ) {
        (32, 16, 8, 0) => Some(Format::Xrgb8888),
        (32, 0, 8, 16) => Some(Format::Xbgr8888),
        (16, 11, 5, 0) => Some(Format::Rgb565),
        _ => None,
    }
}

pub struct FbDisplay {
    _file: File,
    map: *mut u8,
    len: usize,
    size: (u32, u32),
    stride: usize,
    fmt: Format,
    xoff: usize,
    yoff: usize,
}

// The mapping is owned by this value and only touched through &mut self.
unsafe impl Send for FbDisplay {}

impl FbDisplay {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        let fd = file.as_raw_fd();
        let mut var = FbVarScreeninfo::default();
        // SAFETY: `var` is a correctly-sized, writable fb_var_screeninfo.
        if unsafe { libc::ioctl(fd, FBIOGET_VSCREENINFO as _, &mut var) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: zeroed is a valid bit pattern for this plain-data struct.
        let mut fix: FbFixScreeninfo = unsafe { std::mem::zeroed() };
        // SAFETY: `fix` is a correctly-sized, writable fb_fix_screeninfo.
        if unsafe { libc::ioctl(fd, FBIOGET_FSCREENINFO as _, &mut fix) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let fmt = format_of(&var).ok_or_else(|| {
            io::Error::other(format!(
                "unsupported framebuffer format: {} bpp, red@{} green@{} blue@{}",
                var.bits_per_pixel, var.red.offset, var.green.offset, var.blue.offset
            ))
        })?;
        let len = fix.smem_len as usize;
        // SAFETY: mapping the device's own framebuffer memory, length from the driver.
        let map = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        if map == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            _file: file,
            map: map as *mut u8,
            len,
            size: (var.xres, var.yres),
            stride: fix.line_length as usize,
            fmt,
            xoff: var.xoffset as usize,
            yoff: var.yoffset as usize,
        })
    }
}

impl Display for FbDisplay {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The firmware's mode: nothing to choose, no refresh or physical size read.
    fn info(&self) -> vesper_types::DisplayInfo {
        vesper_types::DisplayInfo {
            kind: vesper_types::DisplayKind::Fbdev,
            mode: Some(vesper_types::DisplayMode::new(self.size.0, self.size.1, 0)),
            ..vesper_types::DisplayInfo::default()
        }
    }

    fn present(&mut self, rgba: &[u8], damage: &Damage) -> io::Result<()> {
        // SAFETY: `map`/`len` came from a successful mmap that lives as long as `self`.
        let mem = unsafe { std::slice::from_raw_parts_mut(self.map, self.len) };
        let base = self.yoff * self.stride + self.xoff * self.fmt.bytes_per_pixel();
        let w = self.size.0 as usize;
        for r in rects_for(damage, self.size) {
            blit(rgba, w, r, self.fmt, &mut mem[base..], self.stride);
        }
        Ok(())
    }
}

impl Drop for FbDisplay {
    fn drop(&mut self) {
        // SAFETY: unmapping exactly what `open` mapped.
        unsafe { libc::munmap(self.map as *mut _, self.len) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_sizes_match_linux_fb_h() {
        // From a C program compiled against the real header (see docs/runbook): on a 64-bit
        // kernel fb_var_screeninfo is 160 bytes and fb_fix_screeninfo is 80.
        assert_eq!(std::mem::size_of::<FbVarScreeninfo>(), 160);
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::size_of::<FbFixScreeninfo>(), 80);
        }
    }

    #[test]
    fn formats() {
        let mut v = FbVarScreeninfo {
            bits_per_pixel: 32,
            ..Default::default()
        };
        v.red.offset = 16;
        v.green.offset = 8;
        assert_eq!(format_of(&v), Some(Format::Xrgb8888));
        v.red.offset = 0;
        v.blue.offset = 16;
        assert_eq!(format_of(&v), Some(Format::Xbgr8888));
        let v565 = FbVarScreeninfo {
            bits_per_pixel: 16,
            red: FbBitfield {
                offset: 11,
                length: 5,
                msb_right: 0,
            },
            green: FbBitfield {
                offset: 5,
                length: 6,
                msb_right: 0,
            },
            ..Default::default()
        };
        assert_eq!(format_of(&v565), Some(Format::Rgb565));
        assert_eq!(
            format_of(&FbVarScreeninfo {
                bits_per_pixel: 8,
                ..Default::default()
            }),
            None
        );
    }
}
