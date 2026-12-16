//! `vesper probe`: say what the display stack looks like, so a bad GPU/driver
//! setup is diagnosable without guessing.

use std::fmt::Write;

pub fn report() -> String {
    let mut out = String::new();
    #[cfg(target_os = "linux")]
    linux(&mut out);
    #[cfg(not(target_os = "linux"))]
    let _ = writeln!(
        out,
        "probe: DRM and framebuffer exist only on Linux (this is {})",
        std::env::consts::OS
    );
    out
}

#[cfg(target_os = "linux")]
fn linux(out: &mut String) {
    use drm::control::Device as ControlDevice;
    use std::os::fd::{AsFd, BorrowedFd};

    struct Card(std::fs::File);
    impl AsFd for Card {
        fn as_fd(&self) -> BorrowedFd<'_> {
            self.0.as_fd()
        }
    }
    impl drm::Device for Card {}
    impl ControlDevice for Card {}

    let mut cards: Vec<_> = std::fs::read_dir("/dev/dri")
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    cards.sort();
    if cards.is_empty() {
        let _ = writeln!(out, "/dev/dri: not present (no DRM driver bound)");
    }
    for p in cards.iter().filter(|p| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("card"))
    }) {
        let _ = writeln!(out, "{}", p.display());
        let f = match std::fs::OpenOptions::new().read(true).write(true).open(p) {
            Ok(f) => Card(f),
            Err(e) => {
                let _ = writeln!(
                    out,
                    "  cannot open read-write: {e}  (are you in the `video` group?)"
                );
                continue;
            }
        };
        if let Ok(d) = drm::Device::get_driver(&f) {
            let _ = writeln!(
                out,
                "  driver {} {}",
                d.name().to_string_lossy(),
                d.description().to_string_lossy()
            );
        }
        match f.resource_handles() {
            Ok(res) => {
                for c in res.connectors() {
                    if let Ok(i) = f.get_connector(*c, true) {
                        let _ = writeln!(
                            out,
                            "  connector {:?}-{} {:?}",
                            i.interface(),
                            i.interface_id(),
                            i.state()
                        );
                        for m in i.modes().iter().take(6) {
                            let (w, h) = m.size();
                            let _ = writeln!(
                                out,
                                "    {}x{} @{}Hz {:?}",
                                w,
                                h,
                                m.vrefresh(),
                                m.mode_type()
                            );
                        }
                    }
                }
            }
            Err(e) => {
                let _ = writeln!(out, "  resources: {e}");
            }
        }
    }
    for n in 0..4 {
        let p = format!("/dev/fb{n}");
        if std::path::Path::new(&p).exists() {
            match crate::fbdev::FbDisplay::open(std::path::Path::new(&p)) {
                Ok(d) => {
                    let (w, h) = crate::display::Display::size(&d);
                    let _ = writeln!(out, "{p}: {w}x{h} ok");
                }
                Err(e) => {
                    let _ = writeln!(out, "{p}: {e}");
                }
            }
        }
    }
}
