//! The main loop: render once per second (every ~66 ms during the dusk/dawn
//! bloom), present only what changed, never block on the network.
//!
//! Without `--hub` the wall polls one server's `/api/v1/widgets` as it always has. With it, the
//! wall belongs to a hub (`crate::hub`): it enrols, shows its claim code, then draws the layout
//! and data the hub gives it, and starts from its disk copy when the hub is away.

use crate::display::{Display, PngDir};
use crate::http;
use crate::hub::{self, Hub, HubOptions};
use crate::poll::{self, Shared};
use anyhow::{anyhow, Context, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vesper_core::panel::{Fit, Panel};
use vesper_core::photo::panel_field_px;
use vesper_core::scene::{photo_visits, schedule, Model, PhotoVisits};
use vesper_types::{Depth, Layout, Profile};

#[derive(Debug, Clone)]
pub enum DisplayChoice {
    /// The first card with a connected screen, then the framebuffer.
    Auto,
    Drm(PathBuf),
    Fb(PathBuf),
    /// Write `frame.png` here; no real display.
    Png(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Options {
    pub endpoint: String,
    pub display: DisplayChoice,
    /// Only for `Png` (a real display reports its own size).
    pub size: (u32, u32),
    pub poll: Duration,
    /// Seconds each screen stays up (whole seconds, at least 1).
    pub dwell: u32,
    /// Hold one screen instead of rotating.
    pub pin: Option<vesper_core::scene::Screen>,
    /// Follow the sun, or pin day / night / deep.
    pub theme: vesper_core::palette::Theme,
    /// Stop after this many frames (tests, `--frames`).
    pub max_frames: Option<u64>,
    /// Belong to this hub (`http://host:port`) instead of polling `endpoint`. The hub's layout
    /// then replaces the one `dwell` and `theme` describe, once the wall is claimed.
    pub hub: Option<String>,
    /// Where a hub wall keeps its key and its last layout and data.
    pub state: PathBuf,
    /// Sent with the enrolment: the name the installer was given.
    pub suggested_name: Option<String>,
    /// This build's version: drawn quietly in the top bar and sent to the hub.
    pub version: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            endpoint: "http://localhost:7900".into(),
            display: DisplayChoice::Auto,
            size: (1680, 1050),
            poll: Duration::from_secs(10),
            dwell: vesper_types::DEFAULT_DWELL_SECS,
            pin: None,
            theme: vesper_core::palette::Theme::Auto,
            max_frames: None,
            hub: None,
            state: PathBuf::from("/var/lib/vesper"),
            suggested_name: None,
            version: vesper_types::release_label().into(),
        }
    }
}

#[cfg(target_os = "linux")]
fn open_display(choice: &DisplayChoice, size: (u32, u32)) -> Result<Box<dyn Display>> {
    use crate::{cards, drm_out::DrmDisplay, fbdev::FbDisplay};
    use std::path::Path;
    let fb = |p: &Path| FbDisplay::open(p).with_context(|| format!("open {}", p.display()));
    match choice {
        DisplayChoice::Png(dir) => Ok(Box::new(PngDir::new(dir.clone(), size)?)),
        DisplayChoice::Drm(p) => Ok(Box::new(DrmDisplay::open(p, None)?)),
        DisplayChoice::Fb(p) => Ok(Box::new(fb(p)?)),
        DisplayChoice::Auto => {
            let found = cards::cards(Path::new("/dev/dri"));
            match cards::first_open(&found, |p| DrmDisplay::open(p, None)) {
                Ok(d) => Ok(Box::new(d)),
                // `/dev/fb0` would take the picture and nobody would see it. Stop instead: the
                // service tries again every few seconds, and the log says why.
                Err(e) if e.held => Err(anyhow!("{e}")),
                Err(e) => {
                    eprintln!("vesper-kiosk: DRM unavailable ({e}); trying /dev/fb0");
                    Ok(Box::new(
                        fb(Path::new("/dev/fb0")).context("no DRM and no /dev/fb0")?,
                    ))
                }
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn open_display(choice: &DisplayChoice, size: (u32, u32)) -> Result<Box<dyn Display>> {
    match choice {
        DisplayChoice::Png(dir) => Ok(Box::new(PngDir::new(dir.clone(), size)?)),
        _ => Err(anyhow!(
            "DRM and framebuffer output exist only on Linux; use --png DIR here"
        )),
    }
}

impl Options {
    /// The layout the flags describe: today's wall, every screen staying `dwell`, in `theme`.
    /// The server's zones are folded in by the poller.
    pub fn layout(&self) -> Layout {
        Layout {
            theme: self.theme.into(),
            ..Layout::default().with_dwell(self.dwell.max(1))
        }
    }
}

/// When the screen on now came up, for the heartbeat's `screenSince`.
#[derive(Debug, Default)]
struct ScreenSince {
    on: Option<(vesper_core::scene::Screen, i64)>,
    since: f64,
}

impl ScreenSince {
    /// A rotating screen came up at the start of its turn; a held one (pinned, or the no-signal
    /// card) when it was first drawn.
    fn update(&mut self, sch: &vesper_core::scene::Schedule, now: f64) -> f64 {
        let on = Some((sch.screen, sch.index));
        if self.on != on {
            let held = sch.slide.is_none() && sch.phase >= sch.dwell;
            self.since = if held { now } else { now - sch.phase };
            self.on = on;
        }
        self.since
    }
}

/// Drive the screen the way the hub now says: a new mode first (the display falls back to the
/// screen's best when it will not set, and says so), then the panel fitted to the size it ended
/// up at, its edges, its turn and its text size. The next heartbeat carries what happened.
fn apply(
    display: &mut dyn Display,
    panel: &mut Panel,
    s: &mut crate::poll::Shared,
    before: vesper_types::DisplaySettings,
) {
    if s.settings.mode != before.mode {
        if let Err(e) = display.set_mode(s.settings.mode) {
            eprintln!("vesper-kiosk: could not change the mode: {e}");
        }
        s.set_display(display.info(), display.size());
        s.beat_now = true;
    }
    let (w, h) = display.size();
    panel.set(w, h, Fit::from(&s.settings));
}

/// The photo visits a wall holds: what it draws now (the photo up, and the one sliding out
/// while it slides), and the next one while that leaves room: never more than two (W31).
pub fn photo_want(v: &PhotoVisits) -> Vec<i64> {
    let mut want = v.drawn.clone();
    if want.len() < 2 {
        want.extend(v.next);
    }
    want
}

pub fn run(opts: Options, stop: Arc<AtomicBool>) -> Result<()> {
    // A hub's address is checked before the display is taken (https is refused here too).
    let base =
        http::parse_url(opts.hub.as_deref().unwrap_or(&opts.endpoint)).map_err(|e| anyhow!(e))?;
    let mut display = open_display(&opts.display, opts.size).context("opening the display")?;
    // On a real display, stop the kernel console drawing over the wall.
    #[cfg(target_os = "linux")]
    let _vt = (!matches!(opts.display, DisplayChoice::Png(_)))
        .then(crate::vt::GraphicsVt::enter)
        .flatten();
    let (w, h) = display.size();
    let endpoint = opts.hub.clone().unwrap_or_else(|| opts.endpoint.clone());
    let mut panel = Panel::new(w, h, Fit::default());
    // The settings the screen is driven with now (the hub's, once they arrive).
    let mut applied = vesper_types::DisplaySettings::default();

    let shared = Arc::new(Mutex::new(Shared::with_layout(opts.layout())));
    shared
        .lock()
        .unwrap()
        .set_display(display.info(), display.size());
    let poller = match &opts.hub {
        None => {
            eprintln!("vesper-kiosk: {w}x{h}, endpoint {endpoint}");
            poll::spawn(base, shared.clone(), stop.clone(), opts.poll)
        }
        Some(url) => {
            eprintln!(
                "vesper-kiosk: {w}x{h}, hub {url}, state {}",
                opts.state.display()
            );
            let mut hub = Hub::open(
                HubOptions {
                    hub: url.clone(),
                    state: opts.state.clone(),
                    suggested_name: opts.suggested_name.clone(),
                    profile: Profile {
                        width: w,
                        height: h,
                        depth: Depth::Rgb,
                        refresh_secs: 1,
                        animated: true,
                    },
                    version: opts.version.clone(),
                },
                poll::unix_now(),
            )
            .map_err(|e| anyhow!(e))
            .context("joining the hub")?;
            hub.load_cache(&mut shared.lock().unwrap());
            hub::spawn(hub, shared.clone(), stop.clone(), opts.poll)
        }
    };

    let mut since = ScreenSince::default();
    let mut frames = 0u64;
    let started = poll::unix_now();
    while !stop.load(Ordering::Relaxed) {
        let tick = Instant::now();
        let now = poll::unix_now();
        {
            let mut s = shared.lock().unwrap();
            if s.settings != applied {
                apply(&mut *display, &mut panel, &mut s, applied);
                applied = s.settings;
            }
            let link = poll::link(&s, now);
            let mut model = Model {
                now,
                rev: s.rev,
                layout: &s.layout,
                widgets: &s.widgets,
                link,
                version: Some(&opts.version),
                endpoint: &endpoint,
                wall: match &s.wall {
                    hub::WallStatus::Claimed { name, .. } => Some(name.as_str()),
                    _ => None,
                },
                pin: opts.pin,
                card: None,
                photos: &s.photos,
            };
            // What the rotation is on (the heartbeat reports it), then any card over it.
            let sch = schedule(&model);
            let showing = (sch.screen.id(), since.update(&sch, now));
            model.card = hub::card(&s, &endpoint, now);
            let want = photo_want(&photo_visits(&model));
            let damage = panel.render(&model);
            (s.showing, s.showing_since) = (showing.0, Some(showing.1));
            let field = panel_field_px(panel.size().0, panel.size().1, panel.fit());
            if field != s.photo_field {
                // A new mode: the photos held were prepared for the old one.
                s.photos.clear();
                s.photo_field = field;
            }
            s.photo_want = want;
            drop(s);
            if let Err(e) = display.present(panel.rgba(), &damage) {
                stop.store(true, Ordering::Relaxed);
                let _ = poller.join();
                return Err(anyhow!("display write failed: {e}"));
            }
        }
        frames += 1;
        if opts.max_frames.is_some_and(|m| frames >= m) {
            break;
        }
        // Next whole second (plus a hair), or ~15 fps while the palette blooms.
        let wait = if panel.animating(now) {
            Duration::from_millis(66)
        } else {
            let frac = poll::unix_now().fract();
            Duration::from_secs_f64((1.0 - frac) + 0.02)
        };
        let spent = tick.elapsed();
        if wait > spent && !stop.load(Ordering::Relaxed) {
            std::thread::sleep(wait - spent);
        }
    }
    stop.store(true, Ordering::Relaxed);
    let _ = poller.join();
    eprintln!(
        "vesper-kiosk: stopped after {frames} frames in {:.0}s",
        poll::unix_now() - started
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_core::scene::{schedule, Screen};
    use vesper_types::{ThemeChoice, WidgetSet};

    #[test]
    fn a_wall_holds_the_photo_it_draws_and_the_next_never_more_than_two() {
        use vesper_core::photo::ANY;
        let v = |drawn: Vec<i64>, next: Option<i64>| PhotoVisits { drawn, next };
        assert_eq!(photo_want(&v(vec![10], Some(12))), [10, 12]);
        assert_eq!(photo_want(&v(vec![], Some(12))), [12], "fetched ahead");
        assert_eq!(
            photo_want(&v(vec![9, 10], Some(11))),
            [9, 10],
            "sliding: no room"
        );
        assert_eq!(photo_want(&v(vec![ANY], None)), [ANY]);
        assert!(photo_want(&v(vec![], None)).is_empty());
    }

    #[test]
    fn the_flags_build_the_layout() {
        let o = Options::default();
        assert_eq!(o.layout(), Layout::default(), "no flags: today's wall");
        let o = Options {
            dwell: 5,
            theme: vesper_core::palette::Theme::Deep,
            ..Options::default()
        };
        let l = o.layout();
        assert!(l.rotation.iter().all(|s| s.dwell == 5));
        assert_eq!(l.theme, ThemeChoice::Deep);
        // --dwell 5: the rotation turns every 5 seconds.
        let w = WidgetSet::default();
        let a = schedule(&Model::new(1000.0, &l, &w));
        let b = schedule(&Model::new(1005.0, &l, &w));
        assert_eq!(b.index, a.index + 1);
        assert_eq!(a.dwell, 5.0);
    }

    fn pixel(png: &std::path::Path, x: u32, y: u32) -> [u8; 3] {
        let pm = vesper_core::tiny_skia::Pixmap::decode_png(&std::fs::read(png).unwrap()).unwrap();
        let i = ((y * pm.width() + x) * 4) as usize;
        let d = pm.data();
        [d[i], d[i + 1], d[i + 2]]
    }

    /// `--hub`: the wall makes its key, enrols with its display's size, and shows the code.
    #[test]
    fn a_hub_wall_enrols_and_shows_its_claim_code() {
        use crate::hub::tests::{fake, pending, state_dir};
        let hub = fake(pending());
        let state = state_dir("run-claim");
        let out = state_dir("run-claim-png");
        let o = Options {
            hub: Some(hub.url.clone()),
            state: state.clone(),
            suggested_name: Some("Desk".into()),
            display: DisplayChoice::Png(out.clone()),
            size: (640, 400),
            theme: vesper_core::palette::Theme::Day,
            max_frames: Some(3),
            ..Options::default()
        };
        run(o, Arc::new(AtomicBool::new(false))).unwrap();
        assert!(state.join("key").exists());
        let enrol = hub.reqs("POST", "/api/v1/enrol");
        let body: serde_json::Value = serde_json::from_str(&enrol[0].body).unwrap();
        assert_eq!(
            (&body["profile"]["width"], &body["profile"]["height"]),
            (&serde_json::json!(640), &serde_json::json!(400)),
            "the profile is the display's real size"
        );
        assert_eq!(body["suggestedName"], "Desk");
        assert_eq!(
            body["display"],
            serde_json::json!({"kind": "png", "mode": {"width": 640, "height": 400, "refreshHz": 0}, "modes": []}),
            "the wall says what it read about its screen"
        );
        // The claim card's field is the day yellow.
        assert_eq!(pixel(&out.join("frame.png"), 20, 380), [0xFF, 0xD4, 0x00]);
    }

    /// `--hub`, claimed: the hub's layout is drawn and the heartbeat carries the display's size.
    #[test]
    fn a_claimed_hub_wall_draws_and_reports() {
        use crate::hub::tests::{claimed, fake, state_dir};
        let hub = fake(claimed(None));
        let state = state_dir("run-claimed");
        let o = Options {
            hub: Some(hub.url.clone()),
            state: state.clone(),
            display: DisplayChoice::Png(state_dir("run-claimed-png")),
            size: (640, 400),
            max_frames: Some(2),
            ..Options::default()
        };
        run(o, Arc::new(AtomicBool::new(false))).unwrap();
        let beat: serde_json::Value =
            serde_json::from_str(&hub.reqs("POST", "/api/v1/wall/heartbeat")[0].body).unwrap();
        assert_eq!(
            (beat["width"].as_u64(), beat["height"].as_u64()),
            (Some(640), Some(400))
        );
        assert_eq!(beat["rev"], 7);
        assert_eq!(beat["display"]["kind"], "png");
        assert_eq!(beat["display"]["mode"]["width"], 640);
        assert!(vesper_core::scene::Screen::from_id(beat["screen"].as_str().unwrap()).is_some());

        assert!(state.join("layout.json").exists() && state.join("widgets.json").exists());
    }

    /// The owner's settings fit the frame: a 10% left edge on a screen hung upside down puts the
    /// black margin on the right of the picture the panel gets.
    #[test]
    fn a_claimed_wall_draws_fitted_to_its_settings() {
        use crate::hub::tests::{claimed_fitted, fake, state_dir};
        let settings = serde_json::json!({"rotate": 180, "edges": {"left": 10}});
        let hub = fake(claimed_fitted(settings.clone()));
        let state = state_dir("run-fitted");
        let out = state_dir("run-fitted-png");
        // The last state on disk, as a wall that has run before starts from.
        std::fs::create_dir_all(&state).unwrap();
        let cached = serde_json::json!({
            "wall": {"id": 3, "slug": "kitchen", "name": "Kitchen"},
            "layout": Layout::default(),
            "rev": 7,
            "displaySettings": settings,
        });
        std::fs::write(state.join("layout.json"), cached.to_string()).unwrap();
        let o = Options {
            hub: Some(hub.url.clone()),
            state: state.clone(),
            display: DisplayChoice::Png(out.clone()),
            size: (640, 400),
            theme: vesper_core::palette::Theme::Day,
            max_frames: Some(1),
            ..Options::default()
        };
        run(o, Arc::new(AtomicBool::new(false))).unwrap();
        let png = out.join("frame.png");
        for y in [100, 200, 300] {
            assert_eq!(
                pixel(&png, 600, y),
                [0, 0, 0],
                "the margin, now on the right"
            );
            assert_ne!(
                pixel(&png, 10, y),
                [0, 0, 0],
                "the picture reaches the left"
            );
        }
    }

    /// `screenSince`: when the rotation moved to the screen on now (a held screen: when it was
    /// first drawn), unchanged from frame to frame while it stays.
    #[test]
    fn screen_since_is_when_the_screen_came_up() {
        let (l, w) = (Layout::default(), vesper_types::WidgetSet::default());
        let mut track = ScreenSince::default();
        let at = |now: f64, pin| {
            let mut m = Model::new(now, &l, &w);
            m.pin = pin;
            schedule(&m)
        };
        // Rotating: the start of the turn, whichever frame sees it first.
        let base = 1_793_000_000.0_f64;
        let turn = (base / 14.0).floor() * 14.0;
        assert_eq!(track.update(&at(turn + 3.2, None), turn + 3.2), turn);
        assert_eq!(track.update(&at(turn + 9.0, None), turn + 9.0), turn);
        assert_eq!(
            track.update(&at(turn + 14.5, None), turn + 14.5),
            turn + 14.0
        );
        // Held on one screen: the first frame that drew it.
        let pin = Some(vesper_core::scene::Screen::Sky);
        assert_eq!(track.update(&at(base, pin), base), base);
        assert_eq!(track.update(&at(base + 40.0, pin), base + 40.0), base);
    }

    #[test]
    fn no_hub_is_the_wall_as_before() {
        let o = Options::default();
        assert_eq!(o.hub, None);
        assert_eq!(o.state, PathBuf::from("/var/lib/vesper"));
        let s = Shared::with_layout(o.layout());
        assert_eq!(crate::hub::card(&s, "", 0.0), None, "no card without a hub");
    }

    #[test]
    fn screen_pins_one_screen() {
        let o = Options {
            pin: Some(Screen::Sky),
            ..Options::default()
        };
        let (l, w) = (o.layout(), WidgetSet::default());
        let mut m = Model::new(1000.0, &l, &w);
        m.pin = o.pin;
        for dt in [0.0, 7.0, 60.0] {
            m.now = 1000.0 + dt;
            assert_eq!(schedule(&m).screen, Screen::Sky);
        }
    }
}
