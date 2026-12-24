//! Put the controlling virtual terminal into graphics mode so the kernel console
//! stops drawing its cursor and text over the screen (and never blanks it).
//! Best effort: not a tty (ssh, a container) means nothing to do.

use std::os::fd::RawFd;

// linux/kd.h
const KDSETMODE: u64 = 0x4B3A;
const KD_TEXT: libc::c_int = 0x00;
const KD_GRAPHICS: libc::c_int = 0x01;

pub struct GraphicsVt {
    fd: RawFd,
}

impl GraphicsVt {
    /// Switch stdin's VT to graphics mode, if stdin is a Linux virtual console.
    pub fn enter() -> Option<Self> {
        let fd: RawFd = 0;
        // SAFETY: isatty and a KDSETMODE ioctl with an integer argument on fd 0.
        unsafe {
            if libc::isatty(fd) != 1 || libc::ioctl(fd, KDSETMODE as _, KD_GRAPHICS) != 0 {
                return None;
            }
        }
        Some(Self { fd })
    }
}

impl Drop for GraphicsVt {
    fn drop(&mut self) {
        // SAFETY: restores the mode set in `enter`.
        unsafe { libc::ioctl(self.fd, KDSETMODE as _, KD_TEXT) };
    }
}
