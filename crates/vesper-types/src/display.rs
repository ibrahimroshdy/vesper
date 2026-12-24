//! A screen's display as the screen reads it (spec "display fit"): which output it drives, the mode on
//! now, every mode the output offers and, when the kernel knows it, the panel's physical size.
//!
//! An installed screen (`vesper kiosk`) reports it in its enrolment and every heartbeat; a browser screen
//! (`/display`) reports its window. The hub keeps the last report per screen and the panel reads it
//! to say what was detected and to offer only modes the screen can show.

use serde::{Deserialize, Serialize};

/// One mode a screen can show: its pixels and how often it redraws (whole hertz, as the kernel
/// reports it; 0 when the display does not say, a framebuffer or a browser).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub refresh_hz: u32,
}

impl DisplayMode {
    pub const fn new(width: u32, height: u32, refresh_hz: u32) -> Self {
        Self {
            width,
            height,
            refresh_hz,
        }
    }

    /// `1920 x 1080, 60 Hz` (without the refresh when it is not known).
    pub fn label(&self) -> String {
        if self.refresh_hz > 0 {
            format!("{} x {}, {} Hz", self.width, self.height, self.refresh_hz)
        } else {
            format!("{} x {}", self.width, self.height)
        }
    }
}

/// Modes in the order the panel lists them: most pixels first, then the wider, then the faster;
/// each one once.
pub fn sort_modes(modes: &mut Vec<DisplayMode>) {
    modes.sort_by(|a, b| {
        let area = |m: &DisplayMode| m.width as u64 * m.height as u64;
        area(b)
            .cmp(&area(a))
            .then(b.width.cmp(&a.width))
            .then(b.refresh_hz.cmp(&a.refresh_hz))
    });
    modes.dedup();
}

/// What drives the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayKind {
    /// Kernel modesetting: the kiosk picks and sets the mode.
    Drm,
    /// `/dev/fb0`: whatever mode the firmware set; nothing to choose.
    Fbdev,
    /// A directory of PNG frames (development).
    Png,
    /// A browser at `/display`.
    Browser,
    /// A screen that did not say (an older one).
    #[default]
    Unknown,
}

/// A screen's physical size, millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeMm {
    pub width: u32,
    pub height: u32,
}

/// What a screen knows about its display.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplayInfo {
    pub kind: DisplayKind,
    /// The output it drives, as the kernel names it (`HDMI-A-1`); DRM only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector: Option<String>,
    /// The mode on now: the pixels the screen draws. A browser's is its window in device pixels.
    pub mode: Option<DisplayMode>,
    /// The mode the screen says suits it best (DRM's preferred flag).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred: Option<DisplayMode>,
    /// Every mode the output offers, each once, most pixels first (`sort_modes`). Empty when the
    /// screen cannot change its mode (a framebuffer, a PNG directory, a browser).
    pub modes: Vec<DisplayMode>,
    /// The panel's physical size when the kernel gives it (the connector's EDID); `None` for a
    /// framebuffer, a PNG directory, a browser, or a screen that reports 0 by 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<SizeMm>,
    /// A browser's `devicePixelRatio`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixel_ratio: Option<f32>,
    /// Set when the mode asked for could not be set and the screen fell back to the preferred one:
    /// what it tried, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// What a browser screen measured about itself (spec "browser screens"); `None` for every other
    /// screen and for a browser screen older than these fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<BrowserInfo>,
}

impl DisplayInfo {
    /// The size in millimetres from a connector's report: 0 by 0 (a projector, a screen whose
    /// EDID says nothing) is unknown.
    pub fn size_from(mm: Option<(u32, u32)>) -> Option<SizeMm> {
        match mm {
            Some((w, h)) if w > 0 && h > 0 => Some(SizeMm {
                width: w,
                height: h,
            }),
            _ => None,
        }
    }

    /// Whether the screen offered this mode.
    pub fn offers(&self, m: &DisplayMode) -> bool {
        self.modes.contains(m)
    }

    /// Keep what a screen said within reason before it is stored: anyone on the network can enrol
    /// one, so its words are cut short, control characters dropped, its modes kept to as many as
    /// a screen could have, and a reading out of any real range (a pixel ratio of infinity, a
    /// screen 100,000 pixels wide) is no reading.
    pub fn tidy(&mut self) {
        self.connector = self.connector.take().map(|s| short(&s, 40));
        self.fallback = self.fallback.take().map(|s| short(&s, 200));
        self.modes.truncate(256);
        self.pixel_ratio = self
            .pixel_ratio
            .filter(|r| r.is_finite() && (0.1..=16.0).contains(r));
        if let Some(b) = self.browser.as_mut() {
            b.tidy();
        }
    }
}

/// A size in pixels (a browser's are CSS pixels unless it says otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
}

impl Pixels {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// A size a screen could have: 1 to 16384 each way.
    fn real(self) -> Option<Self> {
        let ok = |v: u32| (1..=16_384).contains(&v);
        (ok(self.width) && ok(self.height)).then_some(self)
    }
}

/// Which way up a browser screen's display is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Landscape,
    Portrait,
}

/// How a browser screen keeps its screen from sleeping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WakeMethod {
    /// The Screen Wake Lock API.
    WakeLock,
    /// A tiny muted video kept playing, for a browser without the API.
    Video,
    /// Nothing holds the screen on (not tapped yet, or both ways failed).
    #[default]
    None,
}

/// What a browser screen (`/display`) measures about itself and sends in its enrolment and every
/// heartbeat, so the panel can say what the device is and how well it keeps up. Every field may
/// be left out; the hub keeps the last report with the screen's display.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrowserInfo {
    /// The browser, from its user agent on the screen: `Chrome`, `Safari`, `Samsung Internet`.
    pub name: String,
    /// Its version as the user agent gives it: `38.0.2125.102`.
    pub version: String,
    /// The system under it: `webOS TV`, `Tizen`, `Android 9`, `iPadOS`, `Windows`.
    pub os: String,
    /// The browser's own words (`navigator.userAgent`), at most 400 characters.
    pub user_agent: String,
    /// The whole screen, CSS pixels (`screen.width` by `screen.height`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<Pixels>,
    /// The window the screen fills, CSS pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<Pixels>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<Orientation>,
    /// The display's refresh rate, measured with `requestAnimationFrame`, whole hertz.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_hz: Option<u32>,
    /// Pictures actually shown per second, lately.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<f32>,
    /// How long a picture took to arrive from the hub, milliseconds (the median of the last few).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_ms: Option<u32>,
    /// The size of the last picture the hub sent, its own pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<Pixels>,
    /// The page is full screen now.
    pub fullscreen: bool,
    /// The browser can put a page full screen (an iPhone's Safari cannot).
    pub can_fullscreen: bool,
    pub wake: WakeMethod,
    /// Opened from the home screen (installed), not in a browser tab.
    pub installed: bool,
}

/// At most `n` characters of `s`, trimmed, without control characters.
pub(crate) fn short(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(n)
        .collect()
}

impl BrowserInfo {
    /// See [`DisplayInfo::tidy`].
    pub fn tidy(&mut self) {
        self.name = short(&self.name, 40);
        self.version = short(&self.version, 40);
        self.os = short(&self.os, 40);
        self.user_agent = short(&self.user_agent, 400);
        for p in [&mut self.screen, &mut self.window, &mut self.frame] {
            *p = p.and_then(Pixels::real);
        }
        self.refresh_hz = self.refresh_hz.filter(|hz| (1..=1000).contains(hz));
        self.fps = self
            .fps
            .filter(|f| f.is_finite() && (0.0..=1000.0).contains(f));
        self.frame_ms = self.frame_ms.filter(|ms| *ms <= 600_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn modes_sort_biggest_first_and_once() {
        let mut m = vec![
            DisplayMode::new(1280, 720, 60),
            DisplayMode::new(1920, 1080, 50),
            DisplayMode::new(1920, 1080, 60),
            DisplayMode::new(3840, 2160, 30),
            DisplayMode::new(1920, 1080, 60),
            DisplayMode::new(1024, 768, 60),
            DisplayMode::new(1280, 1024, 60),
        ];
        sort_modes(&mut m);
        assert_eq!(
            m,
            vec![
                DisplayMode::new(3840, 2160, 30),
                DisplayMode::new(1920, 1080, 60),
                DisplayMode::new(1920, 1080, 50),
                DisplayMode::new(1280, 1024, 60),
                DisplayMode::new(1280, 720, 60),
                DisplayMode::new(1024, 768, 60),
            ]
        );
        assert_eq!(m[1].label(), "1920 x 1080, 60 Hz");
        assert_eq!(DisplayMode::new(800, 480, 0).label(), "800 x 480");
    }

    #[test]
    fn display_info_round_trips_in_camel_case_and_reads_leniently() {
        let d = DisplayInfo {
            kind: DisplayKind::Drm,
            connector: Some("HDMI-A-1".into()),
            mode: Some(DisplayMode::new(1920, 1080, 60)),
            preferred: Some(DisplayMode::new(1920, 1080, 60)),
            modes: vec![DisplayMode::new(1920, 1080, 60)],
            size_mm: DisplayInfo::size_from(Some((1210, 680))),
            pixel_ratio: None,
            fallback: None,
            browser: None,
        };
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!(
            v["mode"],
            json!({"width": 1920, "height": 1080, "refreshHz": 60})
        );
        assert_eq!(v["sizeMm"], json!({"width": 1210, "height": 680}));
        assert_eq!(v["kind"], "drm");
        assert!(v.get("pixelRatio").is_none());
        assert_eq!(serde_json::from_value::<DisplayInfo>(v).unwrap(), d);
        // A browser says less; unknown fields are ignored.
        let b: DisplayInfo = serde_json::from_value(json!({
            "kind": "browser",
            "mode": {"width": 2560, "height": 1440},
            "pixelRatio": 2.0,
            "later": true
        }))
        .unwrap();
        assert_eq!(b.mode, Some(DisplayMode::new(2560, 1440, 0)));
        assert_eq!(b.pixel_ratio, Some(2.0));
        assert!(b.modes.is_empty() && b.size_mm.is_none());
        assert_eq!(DisplayInfo::size_from(Some((0, 0))), None);
        assert!(d.offers(&DisplayMode::new(1920, 1080, 60)));
        assert!(!d.offers(&DisplayMode::new(1920, 1080, 50)));
    }
}

/// How far in from each side of the panel the screen draws, percent of the panel's width (left,
/// right) or height (top, bottom): a TV's overscan crops the edges, and this brings the picture
/// back inside. The margin is the black of the bars.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// The most an edge may come in, percent.
pub const EDGE_MAX: f32 = 10.0;
/// Edges move in steps of this, percent.
pub const EDGE_STEP: f32 = 0.5;
/// The text sizes a screen can be set to, percent.
pub const TEXT_SCALES: [u16; 3] = [100, 115, 130];

/// How big the hub draws a browser screen's pictures: the display's own pixels, or fewer for a
/// slow TV. Always at the screen's shape, so the picture fills it exactly; the browser scales it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RenderSize {
    /// The window's pixels, as it last reported them.
    #[default]
    #[serde(rename = "match")]
    Match,
    /// Half the window's pixels each way: a quarter of the work, for a slow TV.
    #[serde(rename = "half")]
    Half,
    /// The screen's shape inside 1280 by 720 (720 by 1280 for an upright screen).
    #[serde(rename = "1280x720")]
    Hd,
    /// The screen's shape inside 1920 by 1080 (1080 by 1920 upright).
    #[serde(rename = "1920x1080")]
    FullHd,
}

impl RenderSize {
    pub fn is_match(&self) -> bool {
        *self == RenderSize::Match
    }

    /// The pixels to draw for a window of `screen` pixels (before the hub's own cap).
    pub fn apply(self, screen: (u32, u32)) -> (u32, u32) {
        let (w, h) = (screen.0.max(1), screen.1.max(1));
        let inside = |long: u32, short: u32| {
            let (bw, bh) = if h > w { (short, long) } else { (long, short) };
            let k = (bw as f64 / w as f64).min(bh as f64 / h as f64);
            (
                ((w as f64 * k).round() as u32).max(1),
                ((h as f64 * k).round() as u32).max(1),
            )
        };
        match self {
            RenderSize::Match => (w, h),
            RenderSize::Half => ((w / 2).max(1), (h / 2).max(1)),
            RenderSize::Hd => inside(1280, 720),
            RenderSize::FullHd => inside(1920, 1080),
        }
    }
}

/// How the owner set a screen to drive its display (per screen, on the hub; not part of a layout).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplaySettings {
    /// The mode to set; `None` is the display's own best (its preferred mode).
    pub mode: Option<DisplayMode>,
    /// 0, or 180 for a screen hung upside down. Portrait (90, 270) is not supported yet.
    pub rotate: u16,
    pub edges: Edges,
    /// 100, 115 or 130: everything on the screen that much bigger, for reading from further away.
    pub text_scale: u16,
    /// A browser screen's picture size; off the wire at its default, so older screens and hubs
    /// read the settings as before.
    #[serde(skip_serializing_if = "RenderSize::is_match")]
    pub render_size: RenderSize,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            mode: None,
            rotate: 0,
            edges: Edges::default(),
            text_scale: 100,
            render_size: RenderSize::Match,
        }
    }
}

impl DisplaySettings {
    /// The text scale as a factor (1.0, 1.15, 1.3).
    pub fn scale(&self) -> f32 {
        self.text_scale as f32 / 100.0
    }

    /// Whether the picture is turned over (a screen hung upside down).
    pub fn upside_down(&self) -> bool {
        self.rotate == 180
    }

    /// The settings a screen can use: rotate 0 or 180, each edge 0 to 10 percent in steps of 0.5,
    /// a text size of 100, 115 or 130, and a mode the screen's display offered (`screen`, its last
    /// report). Errors name the dotted key (`display.edges.left`).
    pub fn validate(&self, screen: Option<&DisplayInfo>) -> Result<(), crate::LayoutError> {
        use crate::LayoutError as E;
        if !matches!(self.rotate, 0 | 180) {
            return Err(E::new(
                "display.rotate",
                "0 or 180 (upside down); portrait screens are not supported yet",
            ));
        }
        for (k, v) in [
            ("top", self.edges.top),
            ("right", self.edges.right),
            ("bottom", self.edges.bottom),
            ("left", self.edges.left),
        ] {
            let steps = v / EDGE_STEP;
            if !v.is_finite()
                || !(0.0..=EDGE_MAX).contains(&v)
                || (steps - steps.round()).abs() > 1e-4
            {
                return Err(E::new(
                    format!("display.edges.{k}"),
                    "0 to 10 percent, in steps of 0.5",
                ));
            }
        }
        if !TEXT_SCALES.contains(&self.text_scale) {
            return Err(E::new("display.textScale", "100, 115 or 130"));
        }
        if !self.render_size.is_match() && !screen.is_some_and(|s| s.kind == DisplayKind::Browser) {
            return Err(E::new(
                "display.renderSize",
                "only a browser screen is drawn at a chosen size; this one draws its own pictures",
            ));
        }
        if let Some(m) = &self.mode {
            match screen {
                Some(s) if s.offers(m) => {}
                Some(s) if !s.modes.is_empty() => {
                    return Err(E::new(
                        "display.mode",
                        format!("{} is not a mode this screen offers", m.label()),
                    ))
                }
                _ => {
                    return Err(E::new(
                        "display.mode",
                        "this screen reports no modes to choose from",
                    ))
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    use serde_json::json;

    fn tv() -> DisplayInfo {
        DisplayInfo {
            kind: DisplayKind::Drm,
            mode: Some(DisplayMode::new(1920, 1080, 60)),
            modes: vec![
                DisplayMode::new(1920, 1080, 60),
                DisplayMode::new(1280, 720, 60),
            ],
            ..DisplayInfo::default()
        }
    }

    #[test]
    fn the_defaults_are_the_screens_own_mode_upright_edge_to_edge_at_100() {
        let d = DisplaySettings::default();
        assert_eq!(
            serde_json::to_value(d).unwrap(),
            json!({"mode": null, "rotate": 0, "edges": {"top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0}, "textScale": 100})
        );
        assert_eq!(
            serde_json::from_value::<DisplaySettings>(json!({})).unwrap(),
            d
        );
        assert_eq!(d.validate(None), Ok(()));
        assert_eq!(d.scale(), 1.0);
        let s: DisplaySettings = serde_json::from_value(
            json!({"rotate": 180, "edges": {"left": 2.5}, "textScale": 130, "mode": {"width": 1280, "height": 720, "refreshHz": 60}}),
        )
        .unwrap();
        assert!(s.upside_down());
        assert_eq!(s.edges.left, 2.5);
        assert_eq!(s.scale(), 1.3);
        assert_eq!(s.validate(Some(&tv())), Ok(()));
    }

    #[test]
    fn validation_names_the_dotted_key() {
        let key =
            |s: DisplaySettings, screen: Option<&DisplayInfo>| s.validate(screen).unwrap_err().key;
        let d = DisplaySettings::default();
        assert_eq!(
            key(DisplaySettings { rotate: 90, ..d }, None),
            "display.rotate"
        );
        for (edges, k) in [
            (
                Edges {
                    left: 10.5,
                    ..Edges::default()
                },
                "display.edges.left",
            ),
            (
                Edges {
                    top: -0.5,
                    ..Edges::default()
                },
                "display.edges.top",
            ),
            (
                Edges {
                    right: 1.25,
                    ..Edges::default()
                },
                "display.edges.right",
            ),
            (
                Edges {
                    bottom: f32::NAN,
                    ..Edges::default()
                },
                "display.edges.bottom",
            ),
        ] {
            assert_eq!(key(DisplaySettings { edges, ..d }, None), k);
        }
        assert_eq!(
            key(
                DisplaySettings {
                    text_scale: 120,
                    ..d
                },
                None
            ),
            "display.textScale"
        );
        let odd = Some(DisplayMode::new(1920, 1080, 50));
        let e = DisplaySettings { mode: odd, ..d }
            .validate(Some(&tv()))
            .unwrap_err();
        assert_eq!(e.key, "display.mode");
        assert!(e.message.contains("1920 x 1080, 50 Hz"), "{}", e.message);
        let browser = DisplayInfo {
            kind: DisplayKind::Browser,
            ..DisplayInfo::default()
        };
        assert_eq!(
            key(DisplaySettings { mode: odd, ..d }, Some(&browser)),
            "display.mode"
        );
        assert_eq!(
            key(DisplaySettings { mode: odd, ..d }, None),
            "display.mode"
        );
        assert_eq!(
            DisplaySettings {
                edges: Edges {
                    top: 10.0,
                    right: 0.5,
                    bottom: 7.5,
                    left: 0.0
                },
                ..d
            }
            .validate(None),
            Ok(())
        );
    }
}

#[cfg(test)]
mod browser_tests {
    use super::*;
    use serde_json::json;

    fn browser_screen() -> DisplayInfo {
        DisplayInfo {
            kind: DisplayKind::Browser,
            mode: Some(DisplayMode::new(1920, 1080, 60)),
            pixel_ratio: Some(1.0),
            ..DisplayInfo::default()
        }
    }

    #[test]
    fn a_browser_screen_says_what_it_measured_and_an_older_one_still_parses() {
        let v = json!({
            "kind": "browser",
            "mode": {"width": 1920, "height": 1080, "refreshHz": 60},
            "pixelRatio": 1.0,
            "browser": {
                "name": "Chrome", "version": "38.0.2125.102", "os": "webOS TV",
                "userAgent": "Mozilla/5.0 (Web0S; Linux/SmartTV) Chrome/38.0.2125.102",
                "screen": {"width": 1920, "height": 1080},
                "window": {"width": 1920, "height": 1080},
                "orientation": "landscape", "refreshHz": 60, "fps": 1.0, "frameMs": 140,
                "frame": {"width": 1920, "height": 1080},
                "fullscreen": true, "canFullscreen": true, "wake": "video", "installed": false,
                "later": "ignored"
            }
        });
        let d: DisplayInfo = serde_json::from_value(v.clone()).unwrap();
        let b = d.browser.as_ref().unwrap();
        assert_eq!((b.name.as_str(), b.os.as_str()), ("Chrome", "webOS TV"));
        assert_eq!(b.wake, WakeMethod::Video);
        assert_eq!(b.orientation, Some(Orientation::Landscape));
        assert_eq!(b.window, Some(Pixels::new(1920, 1080)));
        assert_eq!((b.refresh_hz, b.frame_ms), (Some(60), Some(140)));
        assert!(b.fullscreen && b.can_fullscreen && !b.installed);
        // It writes back in the same words (the unknown field dropped).
        let back = serde_json::to_value(&d).unwrap();
        assert_eq!(back["browser"]["wake"], "video");
        assert_eq!(back["browser"]["userAgent"], v["browser"]["userAgent"]);
        assert!(back["browser"].get("later").is_none());
        // Every field may be left out: an older browser screen, a screen that is not a browser.
        let bare: DisplayInfo =
            serde_json::from_value(json!({"kind": "browser", "browser": {}})).unwrap();
        assert_eq!(bare.browser, Some(BrowserInfo::default()));
        assert_eq!(bare.browser.unwrap().wake, WakeMethod::None);
        assert_eq!(
            serde_json::from_value::<DisplayInfo>(json!({"kind": "drm"}))
                .unwrap()
                .browser,
            None
        );
        assert!(serde_json::to_value(DisplayInfo::default())
            .unwrap()
            .get("browser")
            .is_none());
        assert_eq!(
            serde_json::to_value(WakeMethod::WakeLock).unwrap(),
            "wake-lock"
        );
        assert_eq!(
            serde_json::to_value(Orientation::Portrait).unwrap(),
            "portrait"
        );
    }

    #[test]
    fn what_a_browser_says_is_kept_short_and_in_range() {
        let mut d = DisplayInfo {
            browser: Some(BrowserInfo {
                name: "Chrome\u{0}\n".repeat(30),
                version: "9".repeat(100),
                os: "  webOS TV  ".into(),
                user_agent: "x".repeat(5000),
                screen: Some(Pixels::new(100_000, 1080)),
                window: Some(Pixels::new(1920, 0)),
                refresh_hz: Some(5000),
                fps: Some(f32::NAN),
                frame_ms: Some(10_000_000),
                frame: Some(Pixels::new(1920, 1080)),
                ..BrowserInfo::default()
            }),
            pixel_ratio: Some(f32::INFINITY),
            ..browser_screen()
        };
        d.tidy();
        let b = d.browser.unwrap();
        assert!(b.name.chars().count() <= 40 && !b.name.contains(['\u{0}', '\n']));
        assert_eq!(b.version.chars().count(), 40);
        assert_eq!(b.os, "webOS TV");
        assert_eq!(b.user_agent.chars().count(), 400);
        assert_eq!(b.screen, None, "a screen 100,000 pixels wide is no reading");
        assert_eq!(b.window, None, "nor one 0 high");
        assert_eq!(b.refresh_hz, None);
        assert_eq!(b.fps, None);
        assert_eq!(b.frame_ms, None);
        assert_eq!(b.frame, Some(Pixels::new(1920, 1080)));
        assert_eq!(d.pixel_ratio, None);
        // A believable report is kept as it came.
        let mut ok = DisplayInfo {
            browser: Some(BrowserInfo {
                name: "Safari".into(),
                version: "17.4".into(),
                fps: Some(0.97),
                refresh_hz: Some(120),
                frame_ms: Some(85),
                ..BrowserInfo::default()
            }),
            pixel_ratio: Some(2.0),
            ..browser_screen()
        };
        let before = ok.clone();
        ok.tidy();
        assert_eq!(ok, before);
    }

    /// Anyone on the network can enrol a screen, so an installed screen's words are no safer than a
    /// browser's.
    #[test]
    fn what_a_drawing_screen_says_is_kept_short_too() {
        let mut d = DisplayInfo {
            connector: Some("H".repeat(5000)),
            fallback: Some("x".repeat(5000)),
            modes: (0..5000).map(|w| DisplayMode::new(w, 800, 60)).collect(),
            ..DisplayInfo::default()
        };
        d.tidy();
        assert_eq!(d.connector.unwrap().len(), 40);
        assert_eq!(d.fallback.unwrap().len(), 200);
        assert_eq!(d.modes.len(), 256);
        let mut ok = DisplayInfo {
            connector: Some("HDMI-A-1".into()),
            modes: vec![DisplayMode::new(1920, 1080, 60)],
            ..DisplayInfo::default()
        };
        let before = ok.clone();
        ok.tidy();
        assert_eq!(ok, before);
    }

    #[test]
    fn a_render_size_keeps_the_screens_shape() {
        let tv = (1920, 1080);
        let ipad_upright = (1536, 2048);
        assert_eq!(RenderSize::Match.apply(tv), tv);
        assert_eq!(RenderSize::Half.apply(tv), (960, 540));
        assert_eq!(RenderSize::Hd.apply(tv), (1280, 720));
        assert_eq!(RenderSize::FullHd.apply(tv), (1920, 1080));
        // A 4:3 screen keeps 4:3 inside the box; an upright one turns the box.
        assert_eq!(RenderSize::Hd.apply((1024, 768)), (960, 720));
        assert_eq!(RenderSize::Hd.apply(ipad_upright), (720, 960));
        assert_eq!(RenderSize::FullHd.apply(ipad_upright), (1080, 1440));
        // A small window is drawn up to the size asked for: the owner picked it.
        assert_eq!(RenderSize::FullHd.apply((960, 540)), (1920, 1080));
        assert_eq!(RenderSize::Half.apply(ipad_upright), (768, 1024));
        assert_eq!(RenderSize::Half.apply((1, 1)), (1, 1));
        for (r, word) in [
            (RenderSize::Match, "match"),
            (RenderSize::Half, "half"),
            (RenderSize::Hd, "1280x720"),
            (RenderSize::FullHd, "1920x1080"),
        ] {
            assert_eq!(serde_json::to_value(r).unwrap(), word);
            assert_eq!(
                serde_json::from_value::<RenderSize>(json!(word)).unwrap(),
                r
            );
        }
    }

    #[test]
    fn a_render_size_is_a_browser_screens_setting_and_off_the_wire_by_default() {
        let d = DisplaySettings::default();
        assert!(serde_json::to_value(d).unwrap().get("renderSize").is_none());
        let half = DisplaySettings {
            render_size: RenderSize::Half,
            ..d
        };
        assert_eq!(serde_json::to_value(half).unwrap()["renderSize"], "half");
        assert_eq!(
            serde_json::from_value::<DisplaySettings>(json!({"renderSize": "1280x720"}))
                .unwrap()
                .render_size,
            RenderSize::Hd
        );
        assert_eq!(half.validate(Some(&browser_screen())), Ok(()));
        let tv = DisplayInfo {
            kind: DisplayKind::Drm,
            ..DisplayInfo::default()
        };
        assert_eq!(
            half.validate(Some(&tv)).unwrap_err().key,
            "display.renderSize"
        );
        assert_eq!(half.validate(None).unwrap_err().key, "display.renderSize");
    }
}
