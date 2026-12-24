//! The poller: one background thread that keeps a shared snapshot of the
//! server's widgets fresh. Rendering never waits on the network.

use crate::http::{self, Url};
pub use crate::hub::ScreenStatus;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use vesper_core::scene::Link;
use vesper_types::{Layout, WidgetSet};

/// No answer for this long and the screen says OFFLINE (it keeps the last data on screen).
pub const OFFLINE_AFTER: f64 = 45.0;

#[derive(Debug, Default)]
pub struct Shared {
    pub widgets: WidgetSet,
    /// Bumped when `widgets` or `layout` actually changed.
    pub rev: u64,
    /// What the screen shows and how. The server's `/api/v1/config` sets its zones; the rest
    /// comes from the kiosk's own flags (`Shared::with_layout`).
    pub layout: Layout,
    pub version: String,
    pub last_ok: Option<f64>,
    pub failures: u32,
    /// Where the screen stands with its hub (`Direct` without `--hub`).
    pub screen: ScreenStatus,
    /// The hub's revision of the layout being drawn (sent back in the heartbeat).
    pub hub_rev: u64,
    /// The page id the screen is showing, set by the render loop (sent in the heartbeat).
    pub showing: std::borrow::Cow<'static, str>,
    /// When the screen moved to that page (unix seconds), once a frame has been drawn.
    pub showing_since: Option<f64>,
    /// When the data read from the disk cache was written: the OFFLINE marker's time until the
    /// hub answers.
    pub cached_at: Option<f64>,
    /// What the display reports about the screen (set by the render loop, sent to the hub).
    pub display: Option<vesper_types::DisplayInfo>,
    /// How the hub says to drive the display (the defaults until a claimed screen hears).
    pub settings: vesper_types::DisplaySettings,
    /// The render loop changed the page (a new mode): send a heartbeat on the next round.
    pub beat_now: bool,
    /// While the panel fits the display: until when to show the calibration card (unix seconds).
    pub calibrate_until: Option<f64>,
    /// The calibration card's words for the mode on now, and 10 cm in pixels when the page's
    /// size is known (kept up to date by the render loop with `display`).
    pub page_label: String,
    pub ruler_px: Option<u32>,
    /// The photos the screen holds, decoded: at most the one up now and the next (W31).
    pub photos: Vec<vesper_core::photo::Photo>,
    /// The photo visits the render loop needs ([`vesper_core::photo::ANY`] for a held photo
    /// page) and its photo field in pixels; the hub thread fetches what is missing.
    pub photo_want: Vec<i64>,
    pub photo_field: (u32, u32),
}

impl Shared {
    /// Calibrating now: the hub asked for the card and its time has not run out.
    pub fn calibrating(&self, now: f64) -> bool {
        matches!(self.screen, ScreenStatus::Claimed { .. })
            && self.calibrate_until.is_some_and(|t| now < t)
    }

    /// Note what the display reports, with the calibration card's words for it.
    pub fn set_display(&mut self, info: vesper_types::DisplayInfo, panel: (u32, u32)) {
        self.page_label = vesper_core::scene::calibration_mode(Some(&info), panel);
        self.ruler_px = vesper_core::scene::ruler_px(Some(&info));
        self.display = Some(info);
    }
}

impl Shared {
    /// A snapshot that starts from this layout.
    pub fn with_layout(layout: Layout) -> Self {
        Self {
            layout,
            ..Self::default()
        }
    }
}

/// Live while the server answered within `OFFLINE_AFTER`; otherwise offline since it last did,
/// or since the disk cache was written when it has not answered at all since the start.
pub fn link(s: &Shared, now: f64) -> Link {
    match s.last_ok {
        Some(t) if now - t <= OFFLINE_AFTER => Link::Live,
        Some(t) => Link::Offline { last_ok: Some(t) },
        None => Link::Offline {
            last_ok: s.cached_at,
        },
    }
}

pub fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Fold a `/api/v1/widgets` body into the snapshot. Returns whether anything changed, the clock
/// widget left out (`WidgetSet::without_clock`): it moves every poll and nothing draws from it,
/// so it alone is kept but is no change (no new revision, no data file written).
pub fn apply_widgets(s: &mut Shared, body: &[u8]) -> Result<bool, String> {
    let v: Value = serde_json::from_slice(body).map_err(|e| format!("widgets json: {e}"))?;
    let mut next = s.widgets.clone();
    next.merge_json(&v);
    let changed = next.without_clock() != s.widgets.without_clock();
    s.widgets = next;
    if changed {
        s.rev += 1;
    }
    Ok(changed)
}

/// Read the zones out of `/api/v1/config` into the layout.
pub fn apply_config(s: &mut Shared, body: &[u8]) -> Result<bool, String> {
    let v: Value = serde_json::from_slice(body).map_err(|e| format!("config json: {e}"))?;
    let zones = v.get("zones").ok_or("config has no zones")?;
    let home = zones
        .get("home")
        .and_then(Value::as_str)
        .ok_or("config zones.home missing")?
        .to_string();
    let strip: Vec<String> = zones
        .get("strip")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|z| z.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let zones = vesper_types::LayoutZones { home, strip };
    let changed = zones != s.layout.zones;
    if changed {
        s.layout.zones = zones;
        s.rev += 1;
    }
    Ok(changed)
}

fn poll_once(base: &Url, shared: &Mutex<Shared>, need_config: bool) -> Result<(), String> {
    let timeout = Duration::from_secs(4);
    let widgets = http::get(base, "/api/v1/widgets", timeout)?;
    let config = if need_config {
        http::get(base, "/api/v1/config", timeout).ok()
    } else {
        None
    };
    let health = if need_config {
        http::get(base, "/api/v1/health", timeout).ok()
    } else {
        None
    };
    let mut s = shared.lock().unwrap();
    apply_widgets(&mut s, &widgets)?;
    if let Some(c) = config {
        if let Err(e) = apply_config(&mut s, &c) {
            eprintln!("vesper-kiosk: {e}");
        }
    }
    if let Some(h) = health.and_then(|h| serde_json::from_slice::<Value>(&h).ok()) {
        if let Some(v) = h.get("version").and_then(Value::as_str) {
            s.version = v.to_string();
        }
    }
    s.last_ok = Some(unix_now());
    s.failures = 0;
    Ok(())
}

/// Backoff after `n` consecutive failures: 2, 4, 8, … capped at 30 s.
pub fn backoff(n: u32) -> Duration {
    Duration::from_secs((2u64 << n.min(4)).min(30))
}

pub fn spawn(
    base: Url,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    interval: Duration,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut since_config = u32::MAX;
        while !stop.load(Ordering::Relaxed) {
            let need_config = since_config >= 30;
            let wait = match poll_once(&base, &shared, need_config) {
                Ok(()) => {
                    since_config = if need_config { 0 } else { since_config + 1 };
                    interval
                }
                Err(e) => {
                    let mut s = shared.lock().unwrap();
                    s.failures += 1;
                    eprintln!("vesper-kiosk: poll failed ({}x): {e}", s.failures);
                    backoff(s.failures)
                }
            };
            // Sleep in small steps so shutdown is prompt.
            let mut left = wait;
            while left > Duration::ZERO && !stop.load(Ordering::Relaxed) {
                let step = left.min(Duration::from_millis(250));
                std::thread::sleep(step);
                left -= step;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(id: &str) -> Value {
        let p = format!(
            "{}/../../fixtures/live/{id}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn widgets_apply_once_then_are_unchanged() {
        let body =
            serde_json::to_vec(&Value::Array(vec![fixture("weather"), fixture("prayer")])).unwrap();
        let mut s = Shared::default();
        assert!(apply_widgets(&mut s, &body).unwrap());
        assert_eq!(s.rev, 1);
        assert!(s.widgets.weather.is_some() && s.widgets.prayer.is_some());
        assert!(
            !apply_widgets(&mut s, &body).unwrap(),
            "same data must not bump the revision"
        );
        assert_eq!(s.rev, 1);
    }

    /// The clock widget is read every second and no page draws from it: a poll where only it
    /// moved is no change (no new revision, no data file written), though it is kept.
    #[test]
    fn the_clock_alone_moving_is_no_change() {
        let mut clock = fixture("clock");
        let body = |clock: &Value| {
            serde_json::to_vec(&Value::Array(vec![fixture("weather"), clock.clone()])).unwrap()
        };
        let mut s = Shared::default();
        assert!(apply_widgets(&mut s, &body(&clock)).unwrap());
        let rev = s.rev;
        clock["updatedAt"] = Value::String("2026-10-21T10:00:59Z".into());
        clock["payload"]["home"]["seconds"] = Value::from(59);
        assert!(!apply_widgets(&mut s, &body(&clock)).unwrap());
        assert_eq!(s.rev, rev);
        assert_eq!(
            s.widgets.clock.as_ref().unwrap().payload.home.seconds,
            59,
            "kept"
        );
        let mut wx = fixture("weather");
        wx["updatedAt"] = Value::String("2026-10-21T11:00:00Z".into());
        let changed = serde_json::to_vec(&Value::Array(vec![wx, clock.clone()])).unwrap();
        assert!(apply_widgets(&mut s, &changed).unwrap());
        assert_eq!(s.rev, rev + 1);
    }

    #[test]
    fn a_failed_widget_keeps_the_last_good_payload_marked_stale() {
        let mut s = Shared::default();
        apply_widgets(
            &mut s,
            &serde_json::to_vec(&Value::Array(vec![fixture("weather")])).unwrap(),
        )
        .unwrap();
        let failed = serde_json::json!([{"id":"weather","ok":false,"updatedAt":"1970-01-01T00:00:00.000Z","source":"Open-Meteo","stale":true,"error":"timeout","payload":null}]);
        apply_widgets(&mut s, &serde_json::to_vec(&failed).unwrap()).unwrap();
        let w = s.widgets.weather.as_ref().unwrap();
        assert!(w.stale && !w.ok);
        assert_eq!(w.payload.temperature_c, 20.0, "last good value survives");
        assert_eq!(w.error.as_deref(), Some("timeout"));
    }

    #[test]
    fn config_gives_the_zones() {
        let mut s = Shared::default();
        let body = br#"{"timezone":"Africa/Cairo","zones":{"home":"Africa/Cairo","strip":["America/Toronto","Europe/London"]}}"#;
        assert!(apply_config(&mut s, body).unwrap());
        assert_eq!(
            s.layout.zones.strip,
            vec!["America/Toronto", "Europe/London"]
        );
        assert!(apply_config(&mut s, br#"{"zones":{}}"#).is_err());
    }

    #[test]
    fn backoff_grows_and_caps() {
        let secs: Vec<u64> = (1..=8).map(|n| backoff(n).as_secs()).collect();
        assert_eq!(secs, vec![4, 8, 16, 30, 30, 30, 30, 30]);
    }
}
