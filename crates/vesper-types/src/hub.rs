//! What a screen and the hub say to each other (JSON, camelCase). The owner-facing bodies live in
//! the server; these are the ones the kiosk reads and writes too.
//!
//! Times are RFC 3339 strings in UTC. Fields a screen leaves out take their defaults and unknown
//! fields are ignored, so a screen one release behind the hub still talks to it.

use crate::display::{short, DisplayInfo, DisplaySettings};
use crate::layout::{Layout, Profile};
use serde::{Deserialize, Serialize};

/// `POST /api/v1/enrol`: a screen introduces itself with the key it made on first boot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Enrol {
    pub key: String,
    pub profile: Profile,
    #[serde(default)]
    pub version: String,
    /// The installer's `--name`: shown with the waiting screen and prefilled when it is claimed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_name: Option<String>,
    /// What the screen read about its display (an older screen says nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplayInfo>,
}

impl Enrol {
    /// What the screen says about itself, within reason ([`DisplayInfo::tidy`]).
    pub fn tidy(&mut self) {
        self.version = short(&self.version, 64);
        if let Some(d) = self.display.as_mut() {
            d.tidy();
        }
    }
}

/// The answer to `Enrol`: the code to show while waiting, or `claimed` when the key already
/// belongs to a screen (it should go straight to `GET /api/v1/screen`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrolReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default)]
    pub claimed: bool,
    /// The owner's panel (`VESPER_PANEL_URL`, `https://vesper.example.com`), for the claim card's
    /// QR and address. `None` when the hub does not know it: the card then shows only the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_url: Option<String>,
    /// The hub's home time zone, for the claim card's clock: a waiting screen has no layout yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// `GET /api/v1/screen` with status 403: not claimed yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingState {
    /// Always `"pending"` from the hub; a screen needs only the code.
    #[serde(default)]
    pub state: String,
    pub code: String,
    /// The owner's panel, as in [`EnrolReply::panel_url`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_url: Option<String>,
    /// The hub's home time zone, as in [`EnrolReply::zone`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// Which screen this is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenRef {
    pub id: i64,
    pub slug: String,
    pub name: String,
}

/// `GET /api/v1/screen` with status 200: what to draw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenState {
    /// `wall` in what a device wrote to its disk before 0.7.
    #[serde(alias = "wall")]
    pub screen: ScreenRef,
    pub layout: Layout,
    /// The layout's revision; it goes up by one with every change.
    pub rev: u64,
    /// Show the screen's name full screen until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identify_until: Option<String>,
    /// How to drive the display: the mode, upside down or not, the edges, the text size. An
    /// older hub sends none: the defaults.
    #[serde(default)]
    pub display_settings: DisplaySettings,
    /// Show the calibration card until then (RFC 3339), and ask again every second meanwhile,
    /// so the panel's changes show at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibrate_until: Option<String>,
}

/// `POST /api/v1/screen/heartbeat`, every 30 seconds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Heartbeat {
    pub version: String,
    /// The page id it is showing (`"markets"`). A device from before 0.7 says `screen`.
    #[serde(alias = "screen")]
    pub page: String,
    /// When it switched to `page` (RFC 3339), so the panel can say how long is left. Before 0.7:
    /// `screenSince`.
    #[serde(alias = "screenSince", skip_serializing_if = "Option::is_none")]
    pub page_since: Option<String>,
    /// The layout revision it is drawing.
    pub rev: u64,
    pub width: u32,
    pub height: u32,
    pub uptime_secs: u64,
    /// The display as the screen reads it now (its mode can change from the panel).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplayInfo>,
}

impl Heartbeat {
    /// What the screen says about itself, within reason ([`DisplayInfo::tidy`]).
    pub fn tidy(&mut self) {
        self.version = short(&self.version, 64);
        self.page = short(&self.page, 64);
        self.page_since = self.page_since.take().map(|s| short(&s, 40));
        if let Some(d) = self.display.as_mut() {
            d.tidy();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Depth;
    use serde_json::json;

    #[test]
    fn a_screens_own_words_are_cut_short() {
        let mut hb = Heartbeat {
            version: "9".repeat(9000),
            page: "s".repeat(9000),
            page_since: Some("2".repeat(9000)),
            display: Some(DisplayInfo {
                connector: Some("H".repeat(9000)),
                ..Default::default()
            }),
            ..Default::default()
        };
        hb.tidy();
        assert!(serde_json::to_string(&hb).unwrap().len() < 600, "{hb:?}");
        let mut e = Enrol {
            key: "k".into(),
            profile: Profile {
                width: 1280,
                height: 800,
                depth: Depth::Rgb,
                refresh_secs: 1,
                animated: true,
            },
            version: " v0.6.3\n".into(),
            suggested_name: Some("Kitchen".into()),
            display: None,
        };
        e.tidy();
        assert_eq!(e.version, "v0.6.3");
        e.version = "9".repeat(9000);
        e.tidy();
        assert_eq!(e.version.len(), 64);
    }

    #[test]
    fn enrol_spells_its_fields_in_camel_case_and_the_name_is_optional() {
        let e = Enrol {
            key: "k".into(),
            profile: Profile {
                width: 1280,
                height: 800,
                depth: Depth::Rgb,
                refresh_secs: 1,
                animated: true,
            },
            version: "0.4.0".into(),
            suggested_name: Some("Kitchen".into()),
            display: Some(crate::DisplayInfo {
                kind: crate::DisplayKind::Png,
                mode: Some(crate::DisplayMode::new(1280, 800, 0)),
                ..Default::default()
            }),
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["suggestedName"], "Kitchen");
        assert_eq!(v["profile"]["refreshSecs"], 1);
        assert_eq!(serde_json::from_value::<Enrol>(v).unwrap(), e);
        let bare: Enrol = serde_json::from_value(json!({
            "key": "k",
            "profile": {"width": 1, "height": 1, "depth": "bw", "refreshSecs": 60, "animated": false}
        }))
        .unwrap();
        assert_eq!(bare.suggested_name, None);
        assert_eq!(bare.version, "");
        assert_eq!(
            bare.display, None,
            "an older screen says nothing about its screen"
        );
        assert_eq!(v_display(&e), "png");
    }

    fn v_display(e: &Enrol) -> String {
        serde_json::to_value(e).unwrap()["display"]["kind"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn screen_state_and_heartbeat_round_trip() {
        let s = ScreenState {
            screen: ScreenRef {
                id: 1,
                slug: "kitchen".into(),
                name: "Kitchen".into(),
            },
            layout: Layout::default(),
            rev: 3,
            identify_until: Some("2026-11-11T12:00:10Z".into()),
            display_settings: DisplaySettings {
                text_scale: 115,
                ..DisplaySettings::default()
            },
            calibrate_until: Some("2026-11-11T12:05:00Z".into()),
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["identifyUntil"], "2026-11-11T12:00:10Z");
        assert_eq!(v["displaySettings"]["textScale"], 115);
        assert_eq!(v["calibrateUntil"], "2026-11-11T12:05:00Z");
        assert_eq!(serde_json::from_value::<ScreenState>(v).unwrap(), s);
        let hb: Heartbeat =
            serde_json::from_value(json!({"page": "now", "uptimeSecs": 5, "extra": 1})).unwrap();
        assert_eq!((hb.page.as_str(), hb.uptime_secs, hb.rev), ("now", 5, 0));
        assert_eq!(hb.page_since, None);
        assert_eq!(hb.display, None);
        let hb: Heartbeat =
            serde_json::from_value(json!({"pageSince": "2026-11-11T12:00:00Z"})).unwrap();
        assert_eq!(
            serde_json::to_value(&hb).unwrap()["pageSince"],
            "2026-11-11T12:00:00Z"
        );
        let r: EnrolReply = serde_json::from_value(json!({"code": "KQ7DXM"})).unwrap();
        assert_eq!((r.code.as_deref(), r.claimed), (Some("KQ7DXM"), false));
    }

    #[test]
    fn a_screen_reads_the_hub_leniently() {
        // A claimed key: no code. An empty answer reads as the default.
        let r: EnrolReply = serde_json::from_value(json!({"claimed": true})).unwrap();
        assert_eq!((r.code, r.claimed), (None, true));
        assert_eq!(
            EnrolReply::default(),
            serde_json::from_value(json!({})).unwrap()
        );
        // The code is what a pending screen needs; `state` may be left out.
        let p: PendingState = serde_json::from_value(json!({"code": "KQ7DXM"})).unwrap();
        assert_eq!(p.code, "KQ7DXM");
        let p: PendingState =
            serde_json::from_value(json!({"state": "pending", "code": "PX4RTW"})).unwrap();
        assert_eq!((p.state.as_str(), p.code.as_str()), ("pending", "PX4RTW"));
    }

    #[test]
    fn the_panel_address_travels_with_the_code_and_an_older_hub_sends_none() {
        let r: EnrolReply = serde_json::from_value(
            json!({"code": "KQ7DXM", "panelUrl": "https://vesper.example.com"}),
        )
        .unwrap();
        assert_eq!(r.panel_url.as_deref(), Some("https://vesper.example.com"));
        let p: PendingState = serde_json::from_value(
            json!({"state": "pending", "code": "KQ7DXM", "panelUrl": "https://vesper.example.com"}),
        )
        .unwrap();
        assert_eq!(p.panel_url.as_deref(), Some("https://vesper.example.com"));
        // An older hub says nothing; a hub without the address leaves the key out.
        let p: PendingState = serde_json::from_value(json!({"code": "KQ7DXM"})).unwrap();
        assert_eq!(p.panel_url, None);
        let none = EnrolReply {
            code: Some("KQ7DXM".into()),
            ..EnrolReply::default()
        };
        assert!(serde_json::to_value(&none)
            .unwrap()
            .get("panelUrl")
            .is_none());
    }
}
