//! Everything the screen draws, with no I/O: sun and moon maths, the sun-driven
//! palette, and the scene renderer. Rendering is a pure function of its inputs,
//! so it is testable with golden images and runs identically on a Mac, in CI
//! and on the Pi.

pub mod astro;
pub mod calendar;
pub mod font;
pub mod format;
pub mod geo;
pub mod gfx;
pub mod holidays;
pub mod palette;
pub mod panel;
pub mod photo;
pub mod scene;
pub mod timez;
pub mod widgets;

/// Re-exported so downstream crates encode frames with the exact version the renderer uses.
pub use tiny_skia;
