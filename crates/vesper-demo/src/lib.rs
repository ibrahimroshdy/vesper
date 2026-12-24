//! The screen's own renderer, for the demo in the documentation (`web/src/demo/`): the panel runs
//! in the visitor's browser on an example hub, and every picture in it is drawn here, so it is the
//! picture a screen shows. Built for `wasm32-unknown-unknown` by `tools/demo.sh`; no part of the
//! image.
//!
//! One picture is one [`Ask`] as JSON in, one BMP out (a browser shows it as it is, and nothing
//! has to be compressed ten times a second). The page's side of it: `take(len)` for a buffer, the
//! JSON written there, `draw(at, len)`, then [`drawn`] bytes from the address it gave.

use serde::Deserialize;
use std::cell::RefCell;
use vesper_core::panel::{Fit, Panel};
use vesper_core::scene::{Card, Model, Page};
use vesper_types::{DisplaySettings, Layout, WidgetSet};

/// Pictures are drawn no bigger than this, either way.
const MAX_SIDE: u32 = 1920;
/// Renderers kept, one per size: the mirror, a thumbnail and a picture frame's.
const KEEP: usize = 3;

/// One picture to draw.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ask {
    pub layout: Layout,
    /// As `/api/v1/widgets` answers.
    pub widgets: Vec<serde_json::Value>,
    /// Unix seconds.
    pub at: f64,
    pub width: u32,
    pub height: u32,
    /// Hold this page; without it, the one whose turn it is.
    #[serde(default)]
    pub page: Option<String>,
    /// The screen's edges, text size and turn.
    #[serde(default)]
    pub settings: DisplaySettings,
    /// The screen's name, for a top bar that shows it.
    #[serde(default)]
    pub screen: Option<String>,
    #[serde(default)]
    pub card: Option<AskCard>,
}

/// A card in place of the pages, as the hub draws them.
#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum AskCard {
    Claim { code: String, panel: String },
    Identify { name: String },
    Calibrate { mode: String },
}

#[derive(Default)]
struct State {
    panels: Vec<Panel>,
    rev: u64,
    out: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

impl State {
    fn picture(&mut self, ask: &Ask) -> Result<Vec<u8>, String> {
        let (w, h) = (ask.width, ask.height);
        if !(16..=MAX_SIDE).contains(&w) || !(16..=MAX_SIDE).contains(&h) {
            return Err(format!("no picture of {w} by {h}"));
        }
        let pin = match &ask.page {
            None => None,
            Some(p) => Some(Page::from_id(p).ok_or_else(|| format!("no page {p}"))?),
        };
        let mut widgets = WidgetSet::default();
        for v in &ask.widgets {
            widgets.merge_json(v);
        }
        let fit = Fit::from(&ask.settings);
        let at = self.panels.iter().position(|p| p.size() == (w, h));
        let mut panel = match at {
            Some(i) => self.panels.remove(i),
            None => {
                self.panels.truncate(KEEP - 1);
                Panel::new(w, h, fit)
            }
        };
        panel.set(w, h, fit);
        self.rev += 1;
        let mut m = Model::new(ask.at, &ask.layout, &widgets);
        m.rev = self.rev;
        m.pin = pin;
        m.screen = ask.screen.as_deref();
        m.card = ask.card.as_ref().map(|c| match c {
            AskCard::Claim { code, panel } => Card::Claim {
                code,
                panel: Some(panel),
            },
            AskCard::Identify { name } => Card::Identify { name },
            AskCard::Calibrate { mode } => Card::Calibrate {
                mode,
                text_scale: ask.settings.text_scale,
                ruler_px: None,
            },
        });
        panel.render(&m);
        let bmp = bmp(panel.rgba(), w, h);
        self.panels.insert(0, panel);
        Ok(bmp)
    }
}

/// Opaque RGBA as a 32-bit BMP, top row first.
fn bmp(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    const HEAD: u32 = 14 + 40;
    let mut out = Vec::with_capacity(HEAD as usize + rgba.len());
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(HEAD + rgba.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&HEAD.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    // A negative height is a picture that starts at its top.
    out.extend_from_slice(&(-(h as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for p in rgba.chunks_exact(4) {
        out.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    out
}

/// The picture an [`Ask`] in JSON describes, as a BMP.
pub fn picture(json: &[u8]) -> Result<Vec<u8>, String> {
    let ask: Ask = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    STATE.with_borrow_mut(|s| s.picture(&ask))
}

/// A buffer of `len` bytes for the page to write an ask into; `draw` takes it back.
#[no_mangle]
pub extern "C" fn take(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Draw the ask in the buffer `take(len)` gave. The address of the BMP, good until the next call,
/// or of the reason there is none: [`drawn`] tells them apart.
///
/// # Safety
/// `at` is what `take(len)` gave for the same `len`, and is not used again.
#[no_mangle]
pub unsafe extern "C" fn draw(at: *mut u8, len: usize) -> *const u8 {
    let json = Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len));
    let out = picture(&json);
    STATE.with_borrow_mut(|s| {
        s.out = match out {
            Ok(bmp) => bmp,
            Err(why) => why.into_bytes(),
        };
        s.out.as_ptr()
    })
}

/// How many bytes the last `draw` left. A picture starts with "BM"; words are why there is none.
#[no_mangle]
pub extern "C" fn drawn() -> usize {
    STATE.with_borrow(|s| s.out.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ask(more: serde_json::Value) -> Vec<u8> {
        let widgets: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/demo/widgets.json")).unwrap();
        let mut v = json!({
            "layout": Layout::default(), "widgets": widgets,
            "at": 1_792_661_400.0, "width": 640, "height": 400,
        });
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn a_page_is_drawn_as_the_screen_draws_it() {
        let got = picture(&ask(json!({"page": "weather"}))).unwrap();
        assert_eq!(&got[..2], b"BM");
        assert_eq!(got.len(), 54 + 640 * 400 * 4);
        let a: Ask = serde_json::from_slice(&ask(json!({}))).unwrap();
        let mut set = WidgetSet::default();
        a.widgets.iter().for_each(|w| set.merge_json(w));
        let mut m = Model::new(a.at, &a.layout, &set);
        m.pin = Some(Page::Weather);
        let mut p = Panel::new(640, 400, Fit::default());
        p.render(&m);
        let same = got[54..]
            .chunks_exact(4)
            .zip(p.rgba().chunks_exact(4))
            .all(|(b, r)| (b[2], b[1], b[0]) == (r[0], r[1], r[2]));
        assert!(same, "the demo's picture is not the screen's");
    }

    #[test]
    fn each_ask_is_drawn_afresh() {
        let day = picture(&ask(json!({"page": "now"}))).unwrap();
        let card = json!({"kind": "identify", "name": "Kitchen"});
        let named = picture(&ask(json!({"card": card}))).unwrap();
        assert!(day != named);
        assert!(day == picture(&ask(json!({"page": "now"}))).unwrap());
        let mode = json!({"kind": "calibrate", "mode": "1920 x 1080, 60 Hz"});
        assert!(named != picture(&ask(json!({"card": mode}))).unwrap());
    }

    /// Made-up prices are never signed with the name of the place real ones come from.
    #[test]
    fn the_prices_name_the_source_they_came_with() {
        let of = |source: &str| {
            let mut a: serde_json::Value =
                serde_json::from_slice(&ask(json!({"page": "markets"}))).unwrap();
            for w in a["widgets"].as_array_mut().unwrap() {
                if w["id"] == "markets" {
                    w["source"] = json!(source);
                }
            }
            picture(&serde_json::to_vec(&a).unwrap()).unwrap()
        };
        assert!(of("Yahoo Finance") != of("Example data"));
    }

    #[test]
    fn a_wrong_ask_says_why() {
        assert!(picture(b"{").is_err());
        let no = picture(&ask(json!({"page": "nowhere"}))).unwrap_err();
        assert_eq!(no, "no page nowhere");
        assert!(picture(&ask(json!({"width": 9000}))).is_err());
    }

    #[test]
    fn the_page_calls_it_through_memory() {
        let json = ask(json!({"page": "now"}));
        let at = take(json.len());
        let out = unsafe {
            std::ptr::copy_nonoverlapping(json.as_ptr(), at, json.len());
            draw(at, json.len())
        };
        let got = unsafe { std::slice::from_raw_parts(out, drawn()) };
        assert_eq!(got.len(), 54 + 640 * 400 * 4);
    }
}
