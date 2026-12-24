//! A screen that belongs to a hub (`vesper kiosk --hub URL`).
//!
//! On first start it makes a key (32 random bytes, base64url, file `key`, mode 0600, in the state
//! directory) and enrols with it, sending its display profile; the hub answers with a
//! six-character code the screen shows until the owner claims it in the panel. Then, every poll: its layout
//! (`GET /api/v1/screen`), the shared data (`GET /api/v1/widgets`), and every 30 seconds a heartbeat.
//! A key the hub has forgotten (401) is thrown away and the screen enrols again with a fresh one.
//!
//! The last layout and the last data are kept on disk (`layout.json`, `widgets.json`, written
//! whole and renamed into place), so a screen that starts while the hub is away draws yesterday's
//! screen with the OFFLINE marker instead of a blank screen. A screen that has never been claimed and
//! cannot reach the hub says it is looking for it.

use crate::http::{self, Url};
use crate::poll::{self, Shared};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use vesper_core::scene::Card;
use vesper_types::{Enrol, EnrolReply, Heartbeat, PendingState, Profile, ScreenState};

/// Seconds between heartbeats.
pub const HEARTBEAT_EVERY: f64 = 30.0;

// The wire shapes are the hub's own (`vesper_types::hub`): `layout.json` on disk is a
// `ScreenState` too, written without its `identifyUntil`.

/// Where a screen stands with its hub.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ScreenStatus {
    /// No hub: the legacy `--endpoint` screen.
    #[default]
    Direct,
    /// Never claimed, and the hub has not answered.
    Seeking,
    /// Enrolled, waiting for the owner to type this code in the panel, at the panel's address
    /// when the hub sent one (`VESPER_PANEL_URL`).
    Pending { code: String, panel: Option<String> },
    /// Claimed: this screen's name, and until when to show it full screen.
    Claimed {
        name: String,
        identify_until: Option<f64>,
    },
}

pub struct HubOptions {
    /// `http://host:port`; https is refused (the client has no TLS).
    pub hub: String,
    /// Where the key and the disk cache live (`/var/lib/vesper`).
    pub state: PathBuf,
    /// Sent once with the enrolment (the installer's `--name`).
    pub suggested_name: Option<String>,
    pub profile: Profile,
    pub version: String,
}

pub struct Hub {
    base: Url,
    opts: HubOptions,
    key: String,
    need_enrol: bool,
    started: f64,
    last_heartbeat: Option<f64>,
    /// What `layout.json` holds now, so it is rewritten only when it changes.
    saved: Option<ScreenState>,
    /// Photo visits the hub had none for, or that failed, and when to ask again.
    photo_retry: Vec<(i64, f64)>,
}

/// Seconds before asking again for a photo the hub had none for, or that failed.
pub const PHOTO_RETRY: f64 = 15.0;
/// How long a photo may take to come.
const PHOTO_TIMEOUT: Duration = Duration::from_secs(10);
/// Less time than this left before the next round: the photo waits for the gap after it.
const PHOTO_LEAST: Duration = Duration::from_millis(500);

/// The card the screen shows instead of its pages, if any. Identify wins over the calibration
/// card for its ten seconds.
pub fn card<'a>(s: &'a Shared, hub: &'a str, now: f64) -> Option<Card<'a>> {
    let calibrate = Card::Calibrate {
        mode: &s.page_label,
        text_scale: s.settings.text_scale,
        ruler_px: s.ruler_px,
    };
    match &s.screen {
        ScreenStatus::Direct => None,
        ScreenStatus::Seeking => Some(Card::Seeking { hub }),
        ScreenStatus::Pending { code, panel } => Some(Card::Claim {
            code,
            panel: panel.as_deref(),
        }),
        ScreenStatus::Claimed {
            name,
            identify_until: Some(t),
        } if now < *t => Some(Card::Identify { name }),
        ScreenStatus::Claimed { .. } if s.calibrating(now) => Some(calibrate),
        ScreenStatus::Claimed { .. } => None,
    }
}

/// Put the claim card's clock in the hub's zone: a screen with no layout yet has only the built-in
/// one (an older hub sends none, and nothing changes).
fn in_zone(s: &mut Shared, zone: Option<String>) {
    if let Some(z) = zone.filter(|z| *z != s.layout.zones.home) {
        s.layout.zones.home = z;
        s.layout.home = None;
        s.rev += 1;
    }
}

/// `identifyUntil` (RFC 3339, as the hub sends it) as unix seconds.
fn until(v: &str) -> Option<f64> {
    vesper_core::timez::parse_iso(v)
}

/// Unix seconds as `YYYY-MM-DDTHH:MM:SSZ` (whole seconds, UTC).
fn iso_utc(unix: f64) -> String {
    let secs = unix.floor() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

const B64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding (RFC 4648 section 5).
fn b64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..=chunk.len() {
            out.push(B64URL[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// A new screen key: 32 bytes from the kernel's random source, base64url.
fn new_key() -> std::io::Result<String> {
    use std::io::Read;
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b64url(&b))
}

/// Write `bytes` to `path` whole: a temporary file beside it, then a rename, so a power cut
/// leaves the old file or the new one, never half of either. `private` makes it mode 0600.
fn write_atomic(path: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut f = o.open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// The data a screen holds, as an `/api/v1/widgets` array (what `WidgetSet::merge_json` reads),
/// for the disk copy. A stale widget keeps its last payload and its stale mark. The clock widget
/// is left out: it moves every poll, and with it the file would be rewritten and synced each time.
fn widgets_json(w: &vesper_types::WidgetSet) -> serde_json::Value {
    let mut out = Vec::new();
    let mut add = |v: Result<serde_json::Value, serde_json::Error>| {
        if let Ok(v) = v {
            out.push(v);
        }
    };
    macro_rules! each {
        ($($f:ident),*) => {
            $(if let Some(x) = &w.$f {
                add(serde_json::to_value(x));
            })*
        };
    }
    each!(host, weather, prayer, events, markets, homelab, calendar, cluster, messages);
    serde_json::Value::Array(out)
}

fn modified(path: &Path) -> Option<f64> {
    let t = std::fs::metadata(path).ok()?.modified().ok()?;
    t.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs_f64())
}

impl Hub {
    /// Parse the URL, make the state directory, read the key or make one.
    pub fn open(opts: HubOptions, now: f64) -> Result<Hub, String> {
        let base = http::parse_url(&opts.hub)?;
        if !opts.state.is_dir() {
            let mut b = std::fs::DirBuilder::new();
            b.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                b.mode(0o700);
            }
            b.create(&opts.state)
                .map_err(|e| format!("state directory {}: {e}", opts.state.display()))?;
        }
        let mut hub = Hub {
            base,
            opts,
            key: String::new(),
            need_enrol: false,
            started: now,
            last_heartbeat: None,
            saved: None,
            photo_retry: Vec::new(),
        };
        let stored = std::fs::read_to_string(hub.path("key")).unwrap_or_default();
        let stored = stored.trim();
        let usable = !stored.is_empty()
            && stored
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if usable {
            hub.key = stored.to_string();
        } else {
            hub.fresh_key()?;
        }
        Ok(hub)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.opts.state.join(name)
    }

    /// Make and store a new key; the next round enrols it.
    fn fresh_key(&mut self) -> Result<(), String> {
        let key = new_key().map_err(|e| format!("random key: {e}"))?;
        write_atomic(&self.path("key"), key.as_bytes(), true)
            .map_err(|e| format!("write {}: {e}", self.path("key").display()))?;
        self.key = key;
        self.need_enrol = true;
        Ok(())
    }

    /// Start from the disk: the last layout (then the screen counts as claimed) and the last data.
    pub fn load_cache(&mut self, s: &mut Shared) {
        let screen = std::fs::read(self.path("layout.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<ScreenState>(&b).ok());
        match screen {
            Some(w) => {
                s.layout = w.layout.clone();
                s.hub_rev = w.rev;
                s.settings = w.display_settings;
                s.screen = ScreenStatus::Claimed {
                    name: w.screen.name.clone(),
                    identify_until: None,
                };
                s.rev += 1;
                self.saved = Some(w);
            }
            None => s.screen = ScreenStatus::Seeking,
        }
        let data = std::fs::read(self.path("widgets.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        if let Some(v) = data {
            s.widgets.merge_json(&v);
            s.cached_at = modified(&self.path("widgets.json"));
            s.rev += 1;
        }
    }

    /// One round with the hub. `Ok` when it answered.
    pub fn cycle(&mut self, shared: &Mutex<Shared>, now: f64) -> Result<(), String> {
        let t = Duration::from_secs(4);
        let mut claimed = false;
        // A second pass only after a 401, with the fresh key.
        for pass in 0..2 {
            if self.need_enrol {
                self.enrol(shared, t)?;
            }
            let r = http::get_auth(&self.base, "/api/v1/screen", Some(&self.key), t)?;
            match r.status {
                200 => {
                    let st: ScreenState =
                        serde_json::from_slice(&r.body).map_err(|e| format!("screen json: {e}"))?;
                    self.apply_screen(shared, st);
                    claimed = true;
                    break;
                }
                403 => {
                    let p: PendingState = serde_json::from_slice(&r.body)
                        .map_err(|e| format!("pending json: {e}"))?;
                    let mut s = shared.lock().unwrap();
                    s.screen = ScreenStatus::Pending {
                        code: p.code,
                        panel: p.panel_url,
                    };
                    in_zone(&mut s, p.zone);
                    // A screen waiting to be claimed drives its display the plain way.
                    s.settings = vesper_types::DisplaySettings::default();
                    s.calibrate_until = None;
                    break;
                }
                401 if pass == 0 => self.forget(shared)?,
                c => return Err(format!("screen: HTTP {c}")),
            }
        }
        if claimed {
            let r = http::get_auth(&self.base, "/api/v1/widgets", Some(&self.key), t)?;
            if !(200..300).contains(&r.status) {
                return Err(format!("widgets: HTTP {}", r.status));
            }
            let changed = {
                let mut s = shared.lock().unwrap();
                poll::apply_widgets(&mut s, &r.body)?
                    .then(|| serde_json::to_vec(&widgets_json(&s.widgets)).unwrap_or_default())
            };
            if let Some(bytes) = changed {
                if let Err(e) = write_atomic(&self.path("widgets.json"), &bytes, false) {
                    eprintln!("vesper-kiosk: cannot keep the data on disk: {e}");
                }
            }
            let beat_now = std::mem::take(&mut shared.lock().unwrap().beat_now);
            if beat_now
                || self
                    .last_heartbeat
                    .is_none_or(|t| now - t >= HEARTBEAT_EVERY - 0.5)
            {
                self.heartbeat(shared, now, t)?;
                self.last_heartbeat = Some(now);
            }
        }
        let mut s = shared.lock().unwrap();
        s.last_ok = Some(now);
        s.failures = 0;
        Ok(())
    }

    /// Fetch the photos the render loop wants and the screen does not hold, one at a time, each
    /// prepared by the hub at the screen's photo field (`GET /api/v1/screen/photo`). Those it no
    /// longer wants are dropped first, so the screen never holds more than two (W31). All of it
    /// within `budget` (the time to the next round): a slow or silent hub delays no heartbeat,
    /// layout or message. A photo that fails is asked again `PHOTO_RETRY` after it failed.
    pub fn fetch_photos(&mut self, shared: &Mutex<Shared>, now: f64, budget: Duration) {
        let started = Instant::now();
        let (missing, field) = {
            let mut s = shared.lock().unwrap();
            if !matches!(s.screen, ScreenStatus::Claimed { .. }) {
                s.photos.clear();
                return;
            }
            let want = s.photo_want.clone();
            s.photos.retain(|p| want.contains(&p.visit));
            let missing: Vec<i64> = want
                .iter()
                .filter(|v| !s.photos.iter().any(|p| p.visit == **v))
                .copied()
                .collect();
            self.photo_retry
                .retain(|(v, t)| want.contains(v) && now < *t);
            (missing, s.photo_field)
        };
        for v in missing {
            if self.photo_retry.iter().any(|(r, _)| *r == v) {
                continue;
            }
            let left = budget.saturating_sub(started.elapsed());
            if left < PHOTO_LEAST {
                return;
            }
            let visit = if v == vesper_core::photo::ANY {
                String::new()
            } else {
                format!("visit={v}&")
            };
            let path = format!("/api/v1/screen/photo?{visit}w={}&h={}", field.0, field.1);
            let got = http::get_auth(&self.base, &path, Some(&self.key), PHOTO_TIMEOUT.min(left))
                .and_then(|r| match r.status {
                    200 => {
                        let (w, h, rgb) = vesper_core::photo::decode_jpeg(&r.body)?;
                        Ok(vesper_core::photo::Photo {
                            visit: v,
                            id: r.header("etag").unwrap_or_default().to_owned(),
                            width: w,
                            height: h,
                            rgb: rgb.into(),
                            taken: r
                                .header("x-vesper-photo-taken")
                                .filter(|t| t.len() == 10)
                                .map(str::to_owned),
                        })
                    }
                    204 => Err("none to show yet".into()),
                    c => Err(format!("HTTP {c}")),
                });
            match got {
                Ok(p) => {
                    let mut s = shared.lock().unwrap();
                    // Still wanted, at this size: drawn from the next frame.
                    if s.photo_want.contains(&v) && s.photo_field == field {
                        s.photos.push(p);
                        s.rev += 1;
                    }
                }
                Err(e) => {
                    if e != "none to show yet" {
                        eprintln!("vesper-kiosk: photo: {e}");
                    }
                    // From when it failed, not from when this round of fetching began.
                    let failed = now + started.elapsed().as_secs_f64();
                    self.photo_retry.push((v, failed + PHOTO_RETRY));
                }
            }
        }
    }

    fn enrol(&mut self, shared: &Mutex<Shared>, t: Duration) -> Result<(), String> {
        let display = shared.lock().unwrap().display.clone();
        let body = serde_json::to_value(Enrol {
            key: self.key.clone(),
            profile: self.opts.profile,
            version: self.opts.version.clone(),
            suggested_name: self.opts.suggested_name.clone(),
            display,
        })
        .map_err(|e| format!("enrol json: {e}"))?;
        let r = http::post_json(&self.base, "/api/v1/enrol", Some(&self.key), &body, t)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("enrol: HTTP {}", r.status));
        }
        let reply: EnrolReply = serde_json::from_slice(&r.body).unwrap_or_default();
        if let Some(code) = reply.code.filter(|_| !reply.claimed) {
            let mut s = shared.lock().unwrap();
            s.screen = ScreenStatus::Pending {
                code,
                panel: reply.panel_url,
            };
            in_zone(&mut s, reply.zone);
        }
        self.need_enrol = false;
        Ok(())
    }

    /// The hub no longer knows this key: drop it and the layout that came with it, make a new
    /// one, and enrol again.
    fn forget(&mut self, shared: &Mutex<Shared>) -> Result<(), String> {
        eprintln!("vesper-kiosk: the hub forgot this screen; enrolling again with a new key");
        let _ = std::fs::remove_file(self.path("layout.json"));
        self.saved = None;
        self.last_heartbeat = None;
        {
            let mut s = shared.lock().unwrap();
            s.screen = ScreenStatus::Seeking;
            s.settings = vesper_types::DisplaySettings::default();
            s.calibrate_until = None;
        }
        let _ = std::fs::remove_file(self.path("key"));
        self.fresh_key()
    }

    fn apply_screen(&mut self, shared: &Mutex<Shared>, st: ScreenState) {
        let identify_until = st.identify_until.as_deref().and_then(until);
        {
            let mut s = shared.lock().unwrap();
            s.screen = ScreenStatus::Claimed {
                name: st.screen.name.clone(),
                identify_until,
            };
            // A new revision: say so in a heartbeat this round, so the panel sees the screen on it.
            if s.hub_rev != st.rev {
                s.beat_now = true;
            }
            s.hub_rev = st.rev;
            s.calibrate_until = st.calibrate_until.as_deref().and_then(until);
            // The hub validated them against what this screen reported; a value this build cannot
            // use (a newer hub) is ignored rather than drawn wrong.
            match st.display_settings.validate(s.display.as_ref()) {
                Ok(()) => s.settings = st.display_settings,
                Err(e) => eprintln!("vesper-kiosk: display settings not used: {e}"),
            }
            match st.layout.validate() {
                Ok(()) if s.layout != st.layout => {
                    s.layout = st.layout.clone();
                    s.rev += 1;
                }
                Ok(()) => {}
                // The hub validates every edit; if one slips through, keep drawing the last one.
                Err(e) => eprintln!("vesper-kiosk: the hub sent a layout it should not have: {e}"),
            }
        }
        let keep = ScreenState {
            identify_until: None,
            calibrate_until: None,
            ..st
        };
        if self.saved.as_ref() != Some(&keep) {
            match serde_json::to_vec(&keep) {
                Ok(b) => match write_atomic(&self.path("layout.json"), &b, false) {
                    Ok(()) => self.saved = Some(keep),
                    Err(e) => eprintln!("vesper-kiosk: cannot keep the layout on disk: {e}"),
                },
                Err(e) => eprintln!("vesper-kiosk: layout json: {e}"),
            }
        }
    }

    fn heartbeat(&mut self, shared: &Mutex<Shared>, now: f64, t: Duration) -> Result<(), String> {
        let (page, since, rev, display) = {
            let s = shared.lock().unwrap();
            let page = if s.showing.is_empty() {
                "now"
            } else {
                &s.showing
            };
            (
                page.to_owned(),
                s.showing_since.map(iso_utc),
                s.hub_rev,
                s.display.clone(),
            )
        };
        let body = serde_json::to_value(Heartbeat {
            version: self.opts.version.clone(),
            page,
            page_since: since,
            rev,
            // The pixels it draws now: a mode changed from the panel shows here too.
            width: display
                .as_ref()
                .and_then(|d| d.mode)
                .map_or(self.opts.profile.width, |m| m.width),
            height: display
                .as_ref()
                .and_then(|d| d.mode)
                .map_or(self.opts.profile.height, |m| m.height),
            uptime_secs: (now - self.started).max(0.0).round() as u64,
            display,
        })
        .map_err(|e| format!("heartbeat json: {e}"))?;
        let r = http::post_json(
            &self.base,
            "/api/v1/screen/heartbeat",
            Some(&self.key),
            &body,
            t,
        )?;
        match r.status {
            200..=299 => Ok(()),
            // Forgotten between two polls: the next round finds out and enrols again.
            c => Err(format!("heartbeat: HTTP {c}")),
        }
    }
}

/// The hub thread: a round every `interval`, backing off while the hub is away.
pub fn spawn(
    mut hub: Hub,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    interval: Duration,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            let wait = match hub.cycle(&shared, poll::unix_now()) {
                // While the panel fits the display, every second: its changes show at once.
                Ok(()) if shared.lock().unwrap().calibrating(poll::unix_now()) => {
                    Duration::from_secs(1).min(interval)
                }
                Ok(()) => interval,
                Err(e) => {
                    let mut s = shared.lock().unwrap();
                    s.failures += 1;
                    eprintln!("vesper-kiosk: hub round failed ({}x): {e}", s.failures);
                    poll::backoff(s.failures)
                }
            };
            // The next round at `until`, however long the photos between take.
            let until = Instant::now() + wait;
            while !stop.load(Ordering::Relaxed) {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                // Photos between rounds: the next one is asked for as soon as it is known.
                hub.fetch_photos(&shared, poll::unix_now(), left);
                let left = until.saturating_duration_since(Instant::now());
                std::thread::sleep(left.min(Duration::from_millis(250)));
            }
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::io::Write;
    use vesper_types::{Depth, Layout, ScreenRef, ThemeChoice, WidgetSet};

    // ---- a fake hub on a local port ----

    #[derive(Debug, Clone)]
    pub(crate) struct Req {
        pub(crate) method: String,
        pub(crate) path: String,
        pub(crate) key: Option<String>,
        pub(crate) body: String,
    }

    pub(crate) type ScreenAnswer = Box<dyn FnMut(&str) -> (u16, String) + Send>;

    pub(crate) struct Fake {
        pub(crate) url: String,
        log: Arc<Mutex<Vec<Req>>>,
    }

    impl Fake {
        pub(crate) fn reqs(&self, method: &str, path: &str) -> Vec<Req> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.method == method && r.path == path)
                .cloned()
                .collect()
        }
    }

    fn fixture(id: &str) -> Value {
        let p = format!(
            "{}/../../fixtures/live/{id}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    pub(crate) fn fake(mut screen: ScreenAnswer) -> Fake {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let log = Arc::new(Mutex::new(Vec::new()));
        let seen = log.clone();
        let widgets = Value::Array(vec![fixture("weather"), fixture("prayer")]).to_string();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let Ok(mut c) = c else { continue };
                let raw = crate::http::tests::read_request(&mut c);
                let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
                let mut first = head.lines().next().unwrap_or("").split(' ');
                let (method, path) = (
                    first.next().unwrap_or("").to_string(),
                    first.next().unwrap_or("").to_string(),
                );
                let key = head.lines().find_map(|l| {
                    l.strip_prefix("Authorization: Bearer ")
                        .map(|k| k.trim().to_string())
                });
                seen.lock().unwrap().push(Req {
                    method: method.clone(),
                    path: path.clone(),
                    key: key.clone(),
                    body: body.to_string(),
                });
                // A photo for any visit but 13 (none to show), dated, tagged by its visit.
                if method == "GET" && path.starts_with("/api/v1/screen/photo?") {
                    if path.contains("visit=13&") {
                        let _ = write!(c, "HTTP/1.1 204 X\r\nConnection: close\r\n\r\n");
                        continue;
                    }
                    let jpg = std::fs::read(format!(
                        "{}/../../fixtures/photos/red-64x36.jpg",
                        env!("CARGO_MANIFEST_DIR")
                    ))
                    .unwrap();
                    let _ = write!(
                        c,
                        "HTTP/1.1 200 X\r\nContent-Type: image/jpeg\r\nETag: \"{}\"\r\nX-Vesper-Photo-Taken: 2024-05-12\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        path.len(),
                        jpg.len()
                    );
                    let _ = c.write_all(&jpg);
                    continue;
                }
                let (status, text) = match (method.as_str(), path.as_str()) {
                    ("POST", "/api/v1/enrol") => (200, r#"{"code":"KQ7DXM"}"#.to_string()),
                    ("GET", "/api/v1/screen") => screen(key.as_deref().unwrap_or("")),
                    ("GET", "/api/v1/widgets") => (200, widgets.clone()),
                    ("POST", "/api/v1/screen/heartbeat") => (204, String::new()),
                    _ => (404, r#"{"error":"not found"}"#.to_string()),
                };
                let _ = write!(
                    c,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        Fake { url, log }
    }

    pub(crate) fn pending() -> ScreenAnswer {
        Box::new(|_| (403, r#"{"state":"pending","code":"KQ7DXM"}"#.into()))
    }

    fn kitchen_layout() -> Layout {
        Layout {
            theme: ThemeChoice::Night,
            ..Layout::default().with_dwell(20)
        }
    }

    pub(crate) fn claimed(identify: Option<&'static str>) -> ScreenAnswer {
        Box::new(move |_| {
            let mut v = json!({
                "screen": {"id": 3, "slug": "kitchen", "name": "Kitchen"},
                "layout": kitchen_layout(),
                "rev": 7,
            });
            if let Some(t) = identify {
                v["identifyUntil"] = json!(t);
            }
            (200, v.to_string())
        })
    }

    /// Claimed, with the owner's display settings: edges, upside down, text size.
    pub(crate) fn claimed_fitted(settings: Value) -> ScreenAnswer {
        Box::new(move |_| {
            let v = json!({
                "screen": {"id": 3, "slug": "kitchen", "name": "Kitchen"},
                "layout": kitchen_layout(),
                "rev": 7,
                "displaySettings": settings.clone(),
            });
            (200, v.to_string())
        })
    }

    pub(crate) fn state_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "vesper-hub-test-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn profile() -> Profile {
        Profile {
            width: 1680,
            height: 1050,
            depth: Depth::Rgb,
            refresh_secs: 1,
            animated: true,
        }
    }

    fn opts(hub: &str, state: &Path) -> HubOptions {
        HubOptions {
            hub: hub.into(),
            state: state.into(),
            suggested_name: Some("Kitchen".into()),
            profile: profile(),
            version: "0.3.0".into(),
        }
    }

    /// A port nothing listens on.
    fn dead_url() -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        format!("http://127.0.0.1:{port}")
    }

    const T0: f64 = 1_793_000_000.0;

    // ---- the tests ----

    #[test]
    fn the_claim_card_carries_the_panel_address_the_hub_sends() {
        let answer: ScreenAnswer = Box::new(|_| {
            (
                403,
                r#"{"state":"pending","code":"KQ7DXM","panelUrl":"https://vesper.example.com"}"#
                    .into(),
            )
        });
        let h = fake(answer);
        let dir = state_dir("panel-url");
        let mut hub = Hub::open(opts(&h.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        hub.cycle(&shared, T0).unwrap();
        let s = shared.lock().unwrap();
        assert_eq!(
            card(&s, &h.url, T0),
            Some(Card::Claim {
                code: "KQ7DXM",
                panel: Some("https://vesper.example.com"),
            })
        );
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_waiting_screens_clock_is_in_the_zone_the_hub_sends() {
        let answer: ScreenAnswer = Box::new(|_| {
            (
                403,
                r#"{"state":"pending","code":"KQ7DXM","zone":"America/New_York"}"#.into(),
            )
        });
        let h = fake(answer);
        let dir = state_dir("zone");
        let mut hub = Hub::open(opts(&h.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        hub.cycle(&shared, T0).unwrap();
        let rev = {
            let s = shared.lock().unwrap();
            assert_eq!(s.layout.zones.home, "America/New_York");
            s.rev
        };
        hub.cycle(&shared, T0 + 10.0).unwrap();
        assert_eq!(
            shared.lock().unwrap().rev,
            rev,
            "the same answer redraws nothing"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_hubs_display_settings_reach_the_screen_and_a_pending_screen_drops_them() {
        let settings = json!({"rotate": 180, "edges": {"left": 2.5}, "textScale": 130});
        let fitted = fake(claimed_fitted(settings));
        let dir = state_dir("fitted");
        let mut hub = Hub::open(opts(&fitted.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        hub.cycle(&shared, T0).unwrap();
        let s = shared.lock().unwrap().settings;
        assert!(s.upside_down());
        assert_eq!((s.edges.left, s.text_scale), (2.5, 130));
        // They are kept on disk with the layout.
        let saved: ScreenState =
            serde_json::from_slice(&std::fs::read(dir.join("layout.json")).unwrap()).unwrap();
        assert_eq!(saved.display_settings, s);
        // The same key later waiting to be claimed again: the plain defaults.
        let p = fake(pending());
        let mut hub = Hub::open(opts(&p.url, &dir), T0).unwrap();
        hub.cycle(&shared, T0).unwrap();
        assert_eq!(
            shared.lock().unwrap().settings,
            vesper_types::DisplaySettings::default()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn calibration_shows_the_card_until_its_time_and_identify_comes_first() {
        let answer: ScreenAnswer = Box::new(|_| {
            let v = json!({
                "screen": {"id": 3, "slug": "kitchen", "name": "Kitchen"},
                "layout": kitchen_layout(),
                "rev": 7,
                "displaySettings": {"textScale": 115},
                "calibrateUntil": iso_utc(T0 + 300.0),
            });
            (200, v.to_string())
        });
        let h = fake(answer);
        let dir = state_dir("calibrate");
        let mut hub = Hub::open(opts(&h.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        shared.lock().unwrap().set_display(
            vesper_types::DisplayInfo {
                kind: vesper_types::DisplayKind::Drm,
                mode: Some(vesper_types::DisplayMode::new(1920, 1080, 60)),
                size_mm: Some(vesper_types::SizeMm {
                    width: 1210,
                    height: 680,
                }),
                ..Default::default()
            },
            (1920, 1080),
        );
        hub.cycle(&shared, T0).unwrap();
        let s = shared.lock().unwrap();
        assert!(s.calibrating(T0 + 10.0) && !s.calibrating(T0 + 301.0));
        assert_eq!(
            card(&s, &h.url, T0 + 10.0),
            Some(Card::Calibrate {
                mode: "1920 x 1080, 60 Hz",
                text_scale: 115,
                ruler_px: Some(159),
            })
        );
        assert_eq!(card(&s, &h.url, T0 + 301.0), None, "back to the rotation");
        drop(s);
        // The card is not kept on disk: a restart goes back to the rotation.
        let saved: ScreenState =
            serde_json::from_slice(&std::fs::read(dir.join("layout.json")).unwrap()).unwrap();
        assert_eq!(saved.calibrate_until, None);
        // Identify wins for its ten seconds.
        let mut s = shared.lock().unwrap();
        s.screen = ScreenStatus::Claimed {
            name: "Kitchen".into(),
            identify_until: Some(T0 + 10.0),
        };
        assert_eq!(
            card(&s, &h.url, T0 + 5.0),
            Some(Card::Identify { name: "Kitchen" })
        );
        // A screen waiting to be claimed never calibrates.
        s.screen = ScreenStatus::Pending {
            code: "KQ7DXM".into(),
            panel: None,
        };
        assert!(!s.calibrating(T0 + 5.0));
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A new revision from the hub is reported at once, not up to 30 seconds later, so the
    /// panel does not see the screen behind while it is already drawing the change.
    #[test]
    fn a_heartbeat_goes_at_once_when_a_new_revision_arrives() {
        let rev = Arc::new(std::sync::atomic::AtomicU64::new(7));
        let r = rev.clone();
        let answer: ScreenAnswer = Box::new(move |_| {
            let v = json!({
                "screen": {"id": 3, "slug": "kitchen", "name": "Kitchen"},
                "layout": kitchen_layout(),
                "rev": r.load(Ordering::SeqCst),
            });
            (200, v.to_string())
        });
        let h = fake(answer);
        let dir = state_dir("beat-rev");
        let mut hub = Hub::open(opts(&h.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        hub.cycle(&shared, T0).unwrap();
        hub.cycle(&shared, T0 + 10.0).unwrap();
        assert_eq!(h.reqs("POST", "/api/v1/screen/heartbeat").len(), 1);
        rev.store(8, Ordering::SeqCst);
        hub.cycle(&shared, T0 + 20.0).unwrap();
        let beats = h.reqs("POST", "/api/v1/screen/heartbeat");
        assert_eq!(beats.len(), 2, "at once, not at T0 + 30");
        let b: Value = serde_json::from_str(&beats[1].body).unwrap();
        assert_eq!(b["rev"], 8);
        // The same revision again: no extra beat.
        hub.cycle(&shared, T0 + 25.0).unwrap();
        assert_eq!(h.reqs("POST", "/api/v1/screen/heartbeat").len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_heartbeat_goes_at_once_when_the_page_changed() {
        let h = fake(claimed(None));
        let dir = state_dir("beat-now");
        let mut hub = Hub::open(opts(&h.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        hub.cycle(&shared, T0).unwrap();
        hub.cycle(&shared, T0 + 10.0).unwrap();
        assert_eq!(h.reqs("POST", "/api/v1/screen/heartbeat").len(), 1);
        // A new mode from the panel: the beat goes at once and says the new size.
        {
            let mut s = shared.lock().unwrap();
            s.set_display(
                vesper_types::DisplayInfo {
                    kind: vesper_types::DisplayKind::Drm,
                    mode: Some(vesper_types::DisplayMode::new(1280, 720, 60)),
                    ..Default::default()
                },
                (1280, 720),
            );
            s.beat_now = true;
        }
        hub.cycle(&shared, T0 + 20.0).unwrap();
        let beats = h.reqs("POST", "/api/v1/screen/heartbeat");
        assert_eq!(beats.len(), 2);
        assert!(!shared.lock().unwrap().beat_now);
        let b: Value = serde_json::from_str(&beats[1].body).unwrap();
        assert_eq!(
            (b["width"].as_u64(), b["height"].as_u64()),
            (Some(1280), Some(720))
        );
        assert_eq!(b["display"]["mode"]["refreshHz"], 60);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The disk copy leaves out the clock widget: it is read every second, so with it the file
    /// would be rewritten (and synced) on every poll.
    #[test]
    fn the_data_on_disk_leaves_out_the_clock() {
        let mut w = vesper_types::WidgetSet::default();
        w.merge_json(&Value::Array(vec![fixture("clock"), fixture("weather")]));
        assert!(w.clock.is_some());
        let v = widgets_json(&w);
        let ids: Vec<&str> = v
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|x| x["id"].as_str())
            .collect();
        assert_eq!(ids, ["weather"]);
    }

    /// A message up when the screen restarts is still up after it (until its own end), and the
    /// rotation's hold with it.
    #[test]
    fn messages_are_kept_on_disk_with_the_data() {
        let m = json!({"id":"messages","ok":true,"updatedAt":"2026-12-14T12:00:00Z","source":"Vesper","stale":false,
            "payload":{"items":[{"id":4,"text":"Dinner's ready","title":"Kitchen","since":"2026-12-14T12:00:00Z","until":"2026-12-14T12:01:00Z"}],
            "heldSecs":30,"heldSince":"2026-12-14T12:00:00Z"}});
        let mut w = vesper_types::WidgetSet::default();
        w.merge_json(&Value::Array(vec![fixture("weather"), m]));
        let back = vesper_types::WidgetSet::from_json(&widgets_json(&w));
        assert_eq!(back.messages, w.messages);
        assert_eq!(back.messages.unwrap().payload.held_secs, 30);
    }

    #[test]
    fn keys_are_32_random_bytes_in_base64url() {
        assert_eq!(b64url(b""), "");
        assert_eq!(b64url(b"f"), "Zg");
        assert_eq!(b64url(b"fo"), "Zm8");
        assert_eq!(b64url(b"foo"), "Zm9v");
        assert_eq!(b64url(&[0xfb, 0xff, 0xfe]), "-__-");
        let (a, b) = (new_key().unwrap(), new_key().unwrap());
        assert_eq!(a.len(), 43, "32 bytes, no padding");
        assert_ne!(a, b);
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn first_start_makes_a_private_key_and_enrols() {
        let hub = fake(pending());
        let dir = state_dir("enrol");
        let mut h = Hub::open(opts(&hub.url, &dir), T0).unwrap();
        let key = std::fs::read_to_string(dir.join("key")).unwrap();
        assert_eq!(key.trim().len(), 43);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("key"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the key is the owner's alone");
        }
        let shared = Mutex::new(Shared::default());
        h.cycle(&shared, T0).unwrap();
        let enrol = hub.reqs("POST", "/api/v1/enrol");
        assert_eq!(enrol.len(), 1);
        let body: Value = serde_json::from_str(&enrol[0].body).unwrap();
        assert_eq!(body["key"], key.trim());
        assert_eq!(body["version"], "0.3.0");
        assert_eq!(body["suggestedName"], "Kitchen");
        assert_eq!(body["profile"]["width"], 1680);
        assert_eq!(body["profile"]["height"], 1050);
        assert_eq!(body["profile"]["depth"], "rgb");
        assert_eq!(body["profile"]["refreshSecs"], 1);
        assert_eq!(body["profile"]["animated"], true);
        let screen = hub.reqs("GET", "/api/v1/screen");
        assert_eq!(screen[0].key.as_deref(), Some(key.trim()));
        let s = shared.lock().unwrap();
        assert_eq!(
            s.screen,
            ScreenStatus::Pending {
                code: "KQ7DXM".into(),
                panel: None,
            }
        );
        assert_eq!(s.last_ok, Some(T0), "the hub answered");
        assert_eq!(
            card(&s, &hub.url, T0),
            Some(Card::Claim {
                code: "KQ7DXM",
                panel: None
            })
        );
        drop(s);
        assert!(
            hub.reqs("GET", "/api/v1/widgets").is_empty()
                && hub.reqs("POST", "/api/v1/screen/heartbeat").is_empty(),
            "a waiting screen reads no data and sends no heartbeat"
        );

        // Restarted: the same key, no second enrolment.
        let mut again = Hub::open(opts(&hub.url, &dir), T0 + 60.0).unwrap();
        again.cycle(&shared, T0 + 60.0).unwrap();
        assert_eq!(hub.reqs("POST", "/api/v1/enrol").len(), 1);
        assert_eq!(
            std::fs::read_to_string(dir.join("key")).unwrap(),
            key,
            "the key survives a restart"
        );
    }

    #[test]
    fn no_suggested_name_sends_none() {
        let hub = fake(pending());
        let dir = state_dir("noname");
        let mut o = opts(&hub.url, &dir);
        o.suggested_name = None;
        let mut h = Hub::open(o, T0).unwrap();
        h.cycle(&Mutex::new(Shared::default()), T0).unwrap();
        let body: Value = serde_json::from_str(&hub.reqs("POST", "/api/v1/enrol")[0].body).unwrap();
        assert!(body.get("suggestedName").is_none(), "{body}");
    }

    #[test]
    fn a_claimed_screen_draws_its_layout_and_keeps_it_on_disk() {
        let hub = fake(claimed(None));
        let dir = state_dir("claimed");
        let mut h = Hub::open(opts(&hub.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        h.cycle(&shared, T0).unwrap();
        let s = shared.lock().unwrap();
        assert_eq!(s.layout, kitchen_layout());
        assert_eq!(s.hub_rev, 7);
        assert!(s.widgets.weather.is_some() && s.widgets.prayer.is_some());
        assert_eq!(
            s.screen,
            ScreenStatus::Claimed {
                name: "Kitchen".into(),
                identify_until: None
            }
        );
        assert_eq!(
            card(&s, &hub.url, T0),
            None,
            "a claimed screen shows its pages"
        );
        let rev = s.rev;
        drop(s);
        let widgets = hub.reqs("GET", "/api/v1/widgets");
        assert!(
            widgets[0].key.is_some(),
            "data is read with the screen's key"
        );

        let cached: ScreenState =
            serde_json::from_slice(&std::fs::read(dir.join("layout.json")).unwrap()).unwrap();
        assert_eq!(cached.layout, kitchen_layout());
        assert_eq!((cached.rev, cached.screen.name.as_str()), (7, "Kitchen"));
        let data: Value =
            serde_json::from_slice(&std::fs::read(dir.join("widgets.json")).unwrap()).unwrap();
        assert_eq!(WidgetSet::from_json(&data), shared.lock().unwrap().widgets);
        assert!(
            !dir.join("layout.json.tmp").exists() && !dir.join("widgets.json.tmp").exists(),
            "written whole and renamed into place"
        );

        // Nothing changed: the render revision stays and the files are not rewritten.
        let before = std::fs::metadata(dir.join("layout.json"))
            .unwrap()
            .modified()
            .unwrap();
        std::thread::sleep(Duration::from_millis(20));
        h.cycle(&shared, T0 + 10.0).unwrap();
        assert_eq!(shared.lock().unwrap().rev, rev);
        let after = std::fs::metadata(dir.join("layout.json"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn a_heartbeat_goes_every_30_seconds() {
        let hub = fake(claimed(None));
        let dir = state_dir("heartbeat");
        let mut h = Hub::open(opts(&hub.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        {
            let mut s = shared.lock().unwrap();
            s.showing = "sky".into();
            s.showing_since = Some(T0 - 6.0);
        }
        for dt in [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 61.0] {
            h.cycle(&shared, T0 + dt).unwrap();
        }
        let beats = hub.reqs("POST", "/api/v1/screen/heartbeat");
        assert_eq!(beats.len(), 3, "at 0, 30 and 61 s");
        let b: Value = serde_json::from_str(&beats[1].body).unwrap();
        assert_eq!(
            b,
            json!({"version": "0.3.0", "page": "sky", "pageSince": iso_utc(T0 - 6.0), "rev": 7, "width": 1680, "height": 1050, "uptimeSecs": 30})
        );
        assert!(beats.iter().all(|r| r.key.is_some()));
    }

    #[test]
    fn a_forgotten_screen_enrols_again_with_a_fresh_key() {
        let dir = state_dir("forgotten");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("key"), "old-key-the-hub-forgot").unwrap();
        let cached = ScreenState {
            screen: ScreenRef {
                id: 1,
                slug: "kitchen".into(),
                name: "Kitchen".into(),
            },
            layout: kitchen_layout(),
            rev: 4,
            identify_until: None,
            display_settings: Default::default(),
            calibrate_until: None,
        };
        std::fs::write(
            dir.join("layout.json"),
            serde_json::to_vec(&cached).unwrap(),
        )
        .unwrap();
        let hub = fake(Box::new(|key| {
            if key == "old-key-the-hub-forgot" {
                (401, r#"{"error":"unknown screen"}"#.into())
            } else {
                (403, r#"{"state":"pending","code":"PX4RTW"}"#.into())
            }
        }));
        let mut h = Hub::open(opts(&hub.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        h.load_cache(&mut shared.lock().unwrap());
        h.cycle(&shared, T0).unwrap();
        let key = std::fs::read_to_string(dir.join("key")).unwrap();
        assert_ne!(key, "old-key-the-hub-forgot");
        assert_eq!(key.trim().len(), 43);
        let enrol = hub.reqs("POST", "/api/v1/enrol");
        assert_eq!(enrol.len(), 1);
        let body: Value = serde_json::from_str(&enrol[0].body).unwrap();
        assert_eq!(body["key"], key.trim());
        assert!(
            !dir.join("layout.json").exists(),
            "the forgotten screen's layout goes with its key"
        );
        assert_eq!(
            shared.lock().unwrap().screen,
            ScreenStatus::Pending {
                code: "PX4RTW".into(),
                panel: None,
            }
        );
    }

    #[test]
    fn an_unreachable_hub_starts_the_screen_from_its_disk_offline() {
        // A run with the hub up fills the cache.
        let hub = fake(claimed(None));
        let dir = state_dir("offline");
        let mut h = Hub::open(opts(&hub.url, &dir), T0).unwrap();
        let first = Mutex::new(Shared::default());
        h.cycle(&first, T0).unwrap();
        let first = first.into_inner().unwrap();

        // Restart with the hub gone.
        let mut h = Hub::open(opts(&dead_url(), &dir), T0 + 3600.0).unwrap();
        let mut s = Shared::default();
        h.load_cache(&mut s);
        assert_eq!(s.layout, first.layout);
        assert_eq!(s.widgets, first.widgets);
        assert_eq!(s.hub_rev, 7);
        assert!(s.rev > 0, "the cache counts as a change to draw");
        assert!(matches!(&s.screen, ScreenStatus::Claimed { name, .. } if name == "Kitchen"));
        let cached_at = s.cached_at.expect("when the cache was written");
        let shared = Mutex::new(s);
        assert!(h.cycle(&shared, T0 + 3600.0).is_err());
        let s = shared.lock().unwrap();
        assert_eq!(card(&s, "x", T0 + 3600.0), None, "its pages, not a card");
        assert_eq!(
            poll::link(&s, T0 + 3600.0),
            vesper_core::scene::Link::Offline {
                last_ok: Some(cached_at)
            },
            "with the OFFLINE marker"
        );
        // And the screen really prints it.
        let model = vesper_core::scene::Model {
            link: poll::link(&s, T0 + 3600.0),
            pin: Some(vesper_core::scene::Page::Now),
            ..vesper_core::scene::Model::new(T0 + 3600.0, &s.layout, &s.widgets)
        };
        let mut r = vesper_core::scene::Renderer::new(640, 400);
        r.record_text(true);
        r.render(&model);
        assert!(
            r.drawn_text().iter().any(|t| t.starts_with("OFFLINE")),
            "{:?}",
            r.drawn_text()
        );
    }

    #[test]
    fn a_screen_never_claimed_and_no_hub_looks_for_the_hub() {
        let dir = state_dir("seeking");
        let url = dead_url();
        let mut h = Hub::open(opts(&url, &dir), T0).unwrap();
        let mut s = Shared::default();
        h.load_cache(&mut s);
        assert_eq!(s.screen, ScreenStatus::Seeking);
        let shared = Mutex::new(s);
        assert!(h.cycle(&shared, T0).is_err());
        let s = shared.lock().unwrap();
        assert_eq!(card(&s, &url, T0), Some(Card::Seeking { hub: &url }));
    }

    #[test]
    fn identify_shows_the_name_until_the_time_passes() {
        let hub = fake(claimed(Some("2026-11-11T12:00:10Z")));
        let dir = state_dir("identify");
        let now = vesper_core::timez::parse_iso("2026-11-11T12:00:00Z").unwrap();
        let mut h = Hub::open(opts(&hub.url, &dir), now).unwrap();
        let shared = Mutex::new(Shared::default());
        h.cycle(&shared, now).unwrap();
        let s = shared.lock().unwrap();
        assert_eq!(
            card(&s, &hub.url, now + 9.0),
            Some(Card::Identify { name: "Kitchen" })
        );
        assert_eq!(card(&s, &hub.url, now + 10.5), None);
        drop(s);
        let cached: Value =
            serde_json::from_slice(&std::fs::read(dir.join("layout.json")).unwrap()).unwrap();
        assert!(
            cached.get("identifyUntil").is_none(),
            "identify is never replayed from disk"
        );
        assert_eq!(until("2026-11-11T12:00:10Z"), Some(now + 10.0));
        assert_eq!(until("soon"), None);
    }

    #[test]
    fn the_data_on_disk_reads_back_as_it_was_stale_marks_included() {
        let mut set = WidgetSet::default();
        for id in [
            "weather", "prayer", "markets", "homelab", "cluster", "host", "events",
        ] {
            set.merge_json(&fixture(id));
        }
        let failed = json!({"id":"weather","ok":false,"updatedAt":"1970-01-01T00:00:00.000Z","source":"Open-Meteo","stale":true,"error":"timeout","payload":null});
        set.merge_json(&failed);
        assert!(set.weather.as_ref().unwrap().stale);
        let back = WidgetSet::from_json(&widgets_json(&set));
        assert_eq!(back, set);
    }

    #[test]
    fn times_go_out_as_iso_8601_utc() {
        assert_eq!(iso_utc(0.0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400.0), "2000-02-29T00:00:00Z");
        for iso in [
            "2026-11-11T12:00:10Z",
            "2026-12-31T23:59:59Z",
            "2028-02-29T06:07:08Z",
        ] {
            let t = vesper_core::timez::parse_iso(iso).unwrap();
            assert_eq!(iso_utc(t), iso);
            assert_eq!(iso_utc(t + 0.9), iso, "whole seconds");
        }
    }

    #[test]
    fn a_heartbeat_before_the_first_frame_leaves_page_since_out() {
        let hub = fake(claimed(None));
        let dir = state_dir("nosince");
        let mut h = Hub::open(opts(&hub.url, &dir), T0).unwrap();
        h.cycle(&Mutex::new(Shared::default()), T0).unwrap();
        let b: Value =
            serde_json::from_str(&hub.reqs("POST", "/api/v1/screen/heartbeat")[0].body).unwrap();
        assert!(b.get("pageSince").is_none(), "{b}");
    }

    #[test]
    fn a_claimed_screen_fetches_the_photo_up_now_and_the_next_and_holds_no_more() {
        use vesper_core::photo::ANY;
        let f = fake(claimed(None));
        let dir = state_dir("photos");
        let mut hub = Hub::open(opts(&f.url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        // Not claimed yet: nothing is asked for.
        shared.lock().unwrap().photo_want = vec![100, 101];
        shared.lock().unwrap().photo_field = (64, 36);
        hub.fetch_photos(&shared, T0, ROUND);
        assert!(f
            .reqs("GET", "/api/v1/screen/photo?visit=100&w=64&h=36")
            .is_empty());
        hub.cycle(&shared, T0).unwrap();
        let rev = shared.lock().unwrap().rev;
        hub.fetch_photos(&shared, T0, ROUND);
        {
            let s = shared.lock().unwrap();
            assert_eq!(
                s.photos.iter().map(|p| p.visit).collect::<Vec<_>>(),
                [100, 101]
            );
            let p = &s.photos[0];
            assert_eq!((p.width, p.height), (64, 36));
            assert_eq!(p.taken.as_deref(), Some("2024-05-12"));
            assert!(p.id.starts_with('"'));
            assert_eq!(s.rev, rev + 2, "each photo that arrives is drawn");
        }
        let r = f.reqs("GET", "/api/v1/screen/photo?visit=100&w=64&h=36");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].key.as_deref(), Some(hub.key.as_str()));
        // The rotation moves on: 100 is dropped before 102 is fetched; 101 is not asked again.
        shared.lock().unwrap().photo_want = vec![101, 102];
        hub.fetch_photos(&shared, T0 + 30.0, ROUND);
        assert_eq!(
            shared
                .lock()
                .unwrap()
                .photos
                .iter()
                .map(|p| p.visit)
                .collect::<Vec<_>>(),
            [101, 102]
        );
        assert_eq!(
            f.reqs("GET", "/api/v1/screen/photo?visit=101&w=64&h=36")
                .len(),
            1
        );
        // Held on the photo page: whichever photo is current, no visit sent.
        shared.lock().unwrap().photo_want = vec![ANY];
        hub.fetch_photos(&shared, T0 + 40.0, ROUND);
        assert_eq!(shared.lock().unwrap().photos.len(), 1);
        assert_eq!(f.reqs("GET", "/api/v1/screen/photo?w=64&h=36").len(), 1);
        // None to show for a visit: asked again only after a while.
        shared.lock().unwrap().photo_want = vec![13];
        hub.fetch_photos(&shared, T0 + 50.0, ROUND);
        hub.fetch_photos(&shared, T0 + 51.0, ROUND);
        assert!(shared.lock().unwrap().photos.is_empty());
        let asked = || {
            f.reqs("GET", "/api/v1/screen/photo?visit=13&w=64&h=36")
                .len()
        };
        assert_eq!(asked(), 1);
        hub.fetch_photos(&shared, T0 + 50.0 + PHOTO_RETRY + 1.0, ROUND);
        assert_eq!(asked(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Time enough for every photo the fake hub answers.
    const ROUND: Duration = Duration::from_secs(30);

    #[test]
    fn a_silent_hub_holds_the_photos_no_longer_than_the_time_to_the_next_round() {
        // A hub that takes the connection and never answers (its backlog accepts it).
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", silent.local_addr().unwrap().port());
        let dir = state_dir("silent");
        let mut hub = Hub::open(opts(&url, &dir), T0).unwrap();
        let shared = Mutex::new(Shared::default());
        {
            let mut s = shared.lock().unwrap();
            s.screen = ScreenStatus::Claimed {
                name: "Kitchen".into(),
                identify_until: None,
            };
            s.photo_want = vec![100, 101];
            s.photo_field = (64, 36);
        }
        let started = Instant::now();
        hub.fetch_photos(&shared, T0, Duration::from_millis(1200));
        let took = started.elapsed();
        assert!(took < Duration::from_millis(1700), "{took:?}");
        // The first photo took the round: the second waits for the next gap.
        assert_eq!(hub.photo_retry.len(), 1);
        let (v, again) = hub.photo_retry[0];
        assert_eq!(v, 100);
        // Asked again fifteen seconds after it failed, not after the round began.
        assert!(again >= T0 + 1.0 + PHOTO_RETRY, "{again}");
        // Under half a second to the next round: nothing is asked.
        hub.photo_retry.clear();
        let started = Instant::now();
        hub.fetch_photos(&shared, T0, Duration::from_millis(400));
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(hub.photo_retry.is_empty());
        drop(silent);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_hub_must_be_plain_http() {
        let dir = state_dir("https");
        assert!(Hub::open(opts("https://vesper.example.com", &dir), T0).is_err());
    }
}
