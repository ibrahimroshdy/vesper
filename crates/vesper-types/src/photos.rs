//! The photos widget's payload: how many photos the hub can show, and each source's state for
//! the panel (decisions D41 to D47). No address, key or file name travels here: a source is
//! named by its kind alone.

use serde::{Deserialize, Serialize};

/// What the hub's photo sources hold, as the panel and the walls see it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotosPayload {
    /// Photos ready to show, every source together. A screen of photos with none leaves the
    /// rotation.
    pub count: u32,
    /// One entry per configured source, in the config's order (Immich, then the folder).
    #[serde(default)]
    pub sources: Vec<PhotoSource>,
    /// The hub's disk cache of prepared pictures: bytes in use and the cap (`cacheMb`).
    #[serde(default)]
    pub cache_used: u64,
    #[serde(default)]
    pub cache_cap: u64,
}

/// One source's last listing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoSource {
    /// `"immich"` or `"folder"`.
    pub kind: String,
    /// Photos from it the hub can show (after skipping videos, trashed, archived and refused
    /// pictures).
    pub count: u32,
    /// Albums asked for (Immich only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub albums: Option<u32>,
    /// When the list was last read in full (RFC 3339); `None` before the first good read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_at: Option<String>,
    /// The last read failed: the list is the last good one, kept.
    #[serde(default)]
    pub stale: bool,
    /// Why the last read failed, in plain words (never an address or a key).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Pictures left out: too many pixels, unreadable, or not a JPEG, PNG or WebP inside.
    #[serde(default)]
    pub skipped: u32,
}
