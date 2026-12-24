//! The wire contract between `vesper serve` and `vesper kiosk`, and with the
//! v1 Node server. Field names are camelCase on the wire. Every widget travels
//! in the same envelope, so a number can never be shown without its source and
//! the time the upstream was actually read (spec 2026-10-18 §2.5).

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod calendar;
mod display;
mod hub;
mod layout;
mod message;
mod payloads;
mod photos;
mod widget;
pub use calendar::*;
pub use display::*;
pub use hub::*;
pub use layout::*;
pub use message::*;
pub use payloads::*;
pub use photos::*;
pub use widget::*;

/// This build's release label: `APP_VERSION` baked in when it was built (CI passes the release
/// tag, `vX.Y.Z`), else `v<workspace version>-dev`, so a build from source never passes for a
/// release. The hub, the screen, the User-Agent and `vesper version` all report this one label
/// (the hub lets a runtime `APP_VERSION` win, as the image sets it too).
pub fn release_label() -> &'static str {
    match option_env!("APP_VERSION") {
        Some(v) if !v.trim().is_empty() => v.trim(),
        _ => concat!("v", env!("CARGO_PKG_VERSION"), "-dev"),
    }
}

#[cfg(test)]
mod release_label_tests {
    #[test]
    fn a_source_build_says_dev_and_never_looks_like_a_release() {
        let l = super::release_label();
        assert!(l.starts_with('v'), "{l}");
        if option_env!("APP_VERSION").is_none_or(|v| v.trim().is_empty()) {
            assert_eq!(l, concat!("v", env!("CARGO_PKG_VERSION"), "-dev"));
        }
    }
}

/// ISO-8601 epoch used when a widget has never been read successfully, so the
/// page can say "never" instead of inventing a time.
pub const EPOCH: &str = "1970-01-01T00:00:00.000Z";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetData<P> {
    pub id: String,
    pub ok: bool,
    pub updated_at: String,
    pub source: String,
    pub stale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub payload: P,
}

impl<P> WidgetData<P> {
    /// A successful, fresh read.
    pub fn ok(id: &str, source: &str, updated_at: &str, payload: P) -> Self {
        Self {
            id: id.into(),
            ok: true,
            updated_at: updated_at.into(),
            source: source.into(),
            stale: false,
            error: None,
            payload,
        }
    }
}

impl WidgetData<Value> {
    /// A failed read: stale, the error named, no payload. A previous read keeps
    /// its ORIGINAL timestamp — the page must never claim a stale number was
    /// just fetched.
    pub fn failed(id: &str, source: &str, updated_at: Option<&str>, error: &str) -> Self {
        Self {
            id: id.into(),
            ok: false,
            updated_at: updated_at.unwrap_or(EPOCH).into(),
            source: source.into(),
            stale: true,
            error: Some(error.into()),
            payload: Value::Null,
        }
    }
}

/// The latest typed state of every widget the kiosk knows how to draw. A widget
/// whose payload does not parse is treated as absent (its slot collapses), never
/// as zeros.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetSet {
    pub clock: Option<WidgetData<ClockPayload>>,
    pub host: Option<WidgetData<HostPayload>>,
    pub weather: Option<WidgetData<WeatherPayload>>,
    pub prayer: Option<WidgetData<PrayerPayload>>,
    pub events: Option<WidgetData<EventsPayload>>,
    pub markets: Option<WidgetData<MarketsPayload>>,
    pub homelab: Option<WidgetData<HomelabPayload>>,
    pub calendar: Option<WidgetData<CalendarPayload>>,
    pub cluster: Option<WidgetData<ClusterPayload>>,
    /// The holidays the screen's layout asks for (spec 2026-11-12-vesper-your-calendar).
    pub holidays: Option<WidgetData<HolidaysPayload>>,
    /// The messages showing on this screen (W23); the hub sends it to a claimed screen only.
    pub messages: Option<WidgetData<MessagesPayload>>,
    /// The hub's photo sources (widget `photos`): how many photos there are to show.
    pub photos: Option<WidgetData<PhotosPayload>>,
}

impl WidgetSet {
    /// The set without the clock widget: it is read every second and no page draws from it,
    /// so it is left out of what a screen compares, keeps on disk, and what a still frame's tag is
    /// worked out from.
    pub fn without_clock(&self) -> WidgetSet {
        WidgetSet {
            clock: None,
            ..self.clone()
        }
    }

    pub fn from_json(v: &Value) -> Self {
        let mut s = Self::default();
        s.merge_json(v);
        s
    }

    /// Fold an `/api/v1/widgets` array (or a single widget object) into the set.
    /// Unknown ids are ignored. A failed widget (`ok: false`, null payload)
    /// keeps the previous payload but takes the new stale flag and error, so
    /// the last good value stays on screen marked stale.
    pub fn merge_json(&mut self, v: &Value) {
        match v {
            Value::Array(items) => items.iter().for_each(|i| self.merge_json(i)),
            Value::Object(_) => self.merge_one(v),
            _ => {}
        }
    }

    fn merge_one(&mut self, v: &Value) {
        let Some(id) = v.get("id").and_then(Value::as_str) else {
            return;
        };
        macro_rules! slot {
            ($field:ident) => {
                merge(&mut self.$field, v)
            };
        }
        // A calendar that names its feeds and has none is the hub saying there is no calendar:
        // the same as never having had one, everywhere. (Without `feeds` it is an older hub's
        // one feed with nothing coming up.)
        let no_feeds = |v: &Value| {
            let feeds = v.pointer("/payload/feeds").and_then(Value::as_array);
            feeds.is_some_and(Vec::is_empty)
        };
        if id == "calendar" && no_feeds(v) {
            self.calendar = None;
            return;
        }
        match id {
            "clock" => slot!(clock),
            "host" => slot!(host),
            "weather" => slot!(weather),
            "prayer" => slot!(prayer),
            "events" => slot!(events),
            "markets" => slot!(markets),
            "homelab" => slot!(homelab),
            "calendar" => slot!(calendar),
            "cluster" => slot!(cluster),
            "holidays" => slot!(holidays),
            "messages" => slot!(messages),
            "photos" => slot!(photos),
            _ => {}
        }
    }
}

fn merge<P: serde::de::DeserializeOwned>(slot: &mut Option<WidgetData<P>>, v: &Value) {
    if let Ok(fresh) = serde_json::from_value::<WidgetData<P>>(v.clone()) {
        *slot = Some(fresh);
        return;
    }
    // Failed read: payload is null. Keep the old payload, mark it stale.
    let failed = v.get("ok").and_then(Value::as_bool) == Some(false);
    if failed {
        if let Some(old) = slot.as_mut() {
            old.ok = false;
            old.stale = true;
            old.error = v.get("error").and_then(Value::as_str).map(str::to_owned);
        }
    }
}
