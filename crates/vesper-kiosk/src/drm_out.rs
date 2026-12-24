//! DRM/KMS output through a dumb buffer (legacy modeset, as in the `drm` crate's
//! own `legacy_modeset` example). Needs DRM master, so run it from a VT (the
//! systemd unit on tty1), not under X.
//!
//! It reports what it reads about the screen (the connector's name, the mode on now, every mode
//! the connector lists, the physical size from the EDID) and switches mode when the hub asks:
//! a new dumb buffer at the new size, then `set_crtc`; the old buffers go once the new mode is
//! up. When the mode asked for will not set, it goes back to the preferred one and says so in
//! its report. Mode switching is not verified on a real screen.

use crate::display::{blit, rects_for, Display, Format};
use crate::modes::{self, Listed};
use drm::buffer::{Buffer, DrmFourcc};
use drm::control::{
    connector, crtc, dumbbuffer::DumbBuffer, framebuffer, Device as ControlDevice, Mode, ModeFlags,
    ModeTypeFlags,
};
use drm::Device;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;
use vesper_core::scene::Damage;
use vesper_types::{DisplayInfo, DisplayKind, DisplayMode};

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl Device for Card {}
impl ControlDevice for Card {}

pub struct DrmDisplay {
    card: Card,
    conn: connector::Handle,
    crtc: crtc::Handle,
    /// The connector's modes, as the kernel lists them.
    modes: Vec<Mode>,
    /// `HDMI-A-1`.
    name: String,
    size_mm: Option<(u32, u32)>,
    /// The mode on now.
    mode: Mode,
    db: DumbBuffer,
    fb: framebuffer::Handle,
    size: (u32, u32),
    pitch: usize,
    fallback: Option<String>,
}

fn other<E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> io::Error + '_ {
    move |e| io::Error::other(format!("{what}: {e}"))
}

fn as_mode(m: &Mode) -> DisplayMode {
    let (w, h) = m.size();
    DisplayMode::new(w as u32, h as u32, m.vrefresh())
}

fn listed(modes: &[Mode]) -> Vec<Listed> {
    modes
        .iter()
        .map(|m| Listed {
            mode: as_mode(m),
            preferred: m.mode_type().contains(ModeTypeFlags::PREFERRED),
            odd: m
                .flags()
                .intersects(ModeFlags::INTERLACE | ModeFlags::DBLSCAN),
        })
        .collect()
}

/// A dumb buffer and a framebuffer on it at `mode`'s size, cleared to black.
fn buffers(card: &Card, mode: &Mode) -> io::Result<(DumbBuffer, framebuffer::Handle)> {
    let (w, h) = mode.size();
    let mut db = card
        .create_dumb_buffer((w as u32, h as u32), DrmFourcc::Xrgb8888, 32)
        .map_err(other("create_dumb_buffer"))?;
    let fb = match card.add_framebuffer(&db, 24, 32) {
        Ok(fb) => fb,
        Err(e) => {
            let _ = card.destroy_dumb_buffer(db);
            return Err(other("add_framebuffer")(e));
        }
    };
    {
        let mut map = card
            .map_dumb_buffer(&mut db)
            .map_err(other("map_dumb_buffer"))?;
        map.as_mut().fill(0);
    }
    Ok((db, fb))
}

impl DrmDisplay {
    /// Open the card, find the connected connector and put up `want` (the preferred mode when
    /// `None`, or when `want` will not set).
    pub fn open(path: &Path, want: Option<DisplayMode>) -> io::Result<Self> {
        let card = Card(
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .map_err(other(&format!("open {}", path.display())))?,
        );
        let res = card.resource_handles().map_err(other("resource_handles"))?;
        let conn = res
            .connectors()
            .iter()
            .filter_map(|c| card.get_connector(*c, true).ok())
            .find(|i| i.state() == connector::State::Connected && !i.modes().is_empty())
            .ok_or_else(|| io::Error::other("no connected connector with modes"))?;
        let modes = conn.modes().to_vec();
        let first = modes::preferred(&listed(&modes))
            .map(|i| modes[i])
            .ok_or_else(|| io::Error::other("connector has no modes"))?;

        // The CRTC the connector already drives, else any CRTC its first encoder can use.
        let enc = conn
            .current_encoder()
            .or_else(|| conn.encoders().first().copied())
            .ok_or_else(|| io::Error::other("connector has no encoder"))?;
        let enc = card.get_encoder(enc).map_err(other("get_encoder"))?;
        let crtc = enc
            .crtc()
            .or_else(|| res.filter_crtcs(enc.possible_crtcs()).first().copied())
            .ok_or_else(|| io::Error::other("no usable CRTC"))?;

        let (db, fb) = buffers(&card, &first)?;
        card.set_crtc(crtc, Some(fb), (0, 0), &[conn.handle()], Some(first))
            .map_err(|e| match e.kind() {
                // The kernel's answer when another program is DRM master on this card.
                io::ErrorKind::PermissionDenied => io::Error::new(
                    io::ErrorKind::ResourceBusy,
                    "set_crtc: another program holds this display (a desktop, or another DRM master)",
                ),
                _ => other("set_crtc")(e),
            })?;
        let pitch = db.pitch() as usize;
        let (w, h) = first.size();
        let mut d = Self {
            card,
            conn: conn.handle(),
            crtc,
            modes,
            name: conn.to_string(),
            size_mm: conn.size(),
            mode: first,
            db,
            fb,
            size: (w as u32, h as u32),
            pitch,
            fallback: None,
        };
        if want.is_some() {
            d.set_mode(want)?;
        }
        Ok(d)
    }

    /// Put `mode` on the screen with fresh buffers; the old ones go only once it is up.
    fn modeset(&mut self, mode: Mode) -> io::Result<()> {
        let (db, fb) = buffers(&self.card, &mode)?;
        if let Err(e) = self
            .card
            .set_crtc(self.crtc, Some(fb), (0, 0), &[self.conn], Some(mode))
        {
            let _ = self.card.destroy_framebuffer(fb);
            let _ = self.card.destroy_dumb_buffer(db);
            return Err(other("set_crtc")(e));
        }
        let old_fb = std::mem::replace(&mut self.fb, fb);
        let old_db = std::mem::replace(&mut self.db, db);
        let _ = self.card.destroy_framebuffer(old_fb);
        let _ = self.card.destroy_dumb_buffer(old_db);
        let (w, h) = mode.size();
        self.size = (w as u32, h as u32);
        self.pitch = self.db.pitch() as usize;
        self.mode = mode;
        Ok(())
    }
}

impl Display for DrmDisplay {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn present(&mut self, rgba: &[u8], damage: &Damage) -> io::Result<()> {
        let mut map = self
            .card
            .map_dumb_buffer(&mut self.db)
            .map_err(other("map_dumb_buffer"))?;
        let w = self.size.0 as usize;
        for r in rects_for(damage, self.size) {
            blit(rgba, w, r, Format::Xrgb8888, map.as_mut(), self.pitch);
        }
        Ok(())
    }

    fn info(&self) -> DisplayInfo {
        let list = listed(&self.modes);
        DisplayInfo {
            kind: DisplayKind::Drm,
            connector: Some(self.name.clone()),
            mode: Some(as_mode(&self.mode)),
            preferred: modes::preferred(&list).map(|i| list[i].mode),
            modes: modes::offered(&list),
            size_mm: DisplayInfo::size_from(self.size_mm),
            pixel_ratio: None,
            fallback: self.fallback.clone(),
            browser: None,
        }
    }

    fn set_mode(&mut self, want: Option<DisplayMode>) -> io::Result<bool> {
        let list = listed(&self.modes);
        let before = self.size;
        let Some(i) = modes::pick(&list, want) else {
            return Ok(false);
        };
        // A mode the connector does not list (the hub's choice for another screen): say so and
        // show the preferred one.
        self.fallback = want.filter(|w| *w != list[i].mode).map(|w| {
            format!(
                "{} is not offered by this screen; showing its best mode",
                w.label()
            )
        });
        let target = self.modes[i];
        if target != self.mode {
            if let Err(e) = self.modeset(target) {
                eprintln!(
                    "vesper-kiosk: mode {} would not set ({e}); back to the preferred mode",
                    list[i].mode.label()
                );
                self.fallback = Some(format!(
                    "{} could not be set; showing the display's best mode",
                    list[i].mode.label()
                ));
                if let Some(best) = modes::preferred(&list).map(|j| self.modes[j]) {
                    if best != self.mode {
                        self.modeset(best)?;
                    }
                }
            }
        }
        Ok(self.size != before)
    }
}

impl Drop for DrmDisplay {
    fn drop(&mut self) {
        let _ = self.card.destroy_framebuffer(self.fb);
    }
}
