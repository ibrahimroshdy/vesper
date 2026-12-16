//! The widgets, each a constructor returning a [`WidgetDef`]. Fetchers take an
//! `Arc<dyn Http>` and a clock, so tests inject recorded upstream responses and
//! a fixed instant.

pub mod build;
pub mod calendar;
pub mod clock;
pub mod cluster;
pub mod events;
pub mod holidays;
pub mod homelab;
pub mod host;
pub mod markets;
pub mod prayer;
pub mod weather;

pub use build::{build_widgets, build_widgets_with};
