//! The screen's runtime: poll the server (or, with `--hub`, enrol with the hub and sync with it),
//! render with `vesper-core`, push pixels to the display. No browser, no X, no async runtime — two threads and a
//! framebuffer.

pub mod cards;
pub mod display;
pub mod http;
pub mod hub;
pub mod modes;
pub mod poll;
pub mod probe;
pub mod run;

#[cfg(target_os = "linux")]
mod drm_out;
#[cfg(target_os = "linux")]
mod fbdev;
#[cfg(target_os = "linux")]
mod vt;

pub use run::{run, Options};
