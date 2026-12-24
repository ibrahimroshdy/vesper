//! The cards a screen shows instead of its pages while it talks to the hub: the six-character
//! code to claim it, its own name when the panel asks "which one is this", and a calm note while it
//! looks for a hub it has never reached. Same frame as the pages (the black top bar, the clock
//! ticking), one flat colour field below it, huge type, nothing under 22 design units.
//!
//! `plan` lays a card out as lines of text with the colours they sit on; `draw` paints exactly
//! that plan, so the tests check the plan's sizes and contrast and know they are what is shown.
//!
//! When the hub knows the owner's panel (`VESPER_PANEL_URL`), the claim card also carries a QR
//! code of the panel's claim link (`claim_url`): scanned with a phone, it opens the panel's claim
//! sheet with the code already filled in. The code runs across the top; under it, the words on
//! the left and the QR on the right; `claim_qr` places it on whole device pixels so every module
//! is a crisp square at any panel size. Without the panel's address the card shows the code and
//! says to open the panel, with no QR and no address: it never names an address it was not given.

use super::{ascii_fold, Ctx};
use crate::font::{Anchor, Face, Fonts};
use crate::gfx::{Stage, DESIGN_H, DESIGN_W};
use crate::palette::{Palette, Rgb};
use qrcodegen::{QrCode, QrCodeEcc};

/// The panel's address as the owner reads it: `https://vesper.example.com/` is
/// `vesper.example.com` (the scheme and a trailing slash dropped).
pub fn panel_address(panel: &str) -> &str {
    let p = panel.trim().trim_end_matches('/');
    p.strip_prefix("https://")
        .or_else(|| p.strip_prefix("http://"))
        .unwrap_or(p)
}

/// The line the claim card shows when the hub does not know the panel's address.
pub const OPEN_PANEL: &str = "Open your Vesper panel and type this code";

/// The smallest the claim code is ever drawn, design units.
pub const CODE_MIN: f32 = 120.0;

/// The smallest the claim QR (quiet zone included) is ever drawn, design units.
pub const QR_MIN: f32 = 260.0;
/// The square the QR is fitted into, design units: right-aligned to the content edge, under the
/// code. Whole-pixel modules make it a little smaller on most panels.
const QR_BOX: f32 = 420.0;
/// The QR's vertical centre, design units: the code above it ends by about 350, the field at 800.
const QR_MID: f32 = 585.0;
/// The QR's right edge, design units (the content area's right edge).
const QR_RIGHT: f32 = 1240.0;
/// The QR's light margin, in modules (the QR standard's quiet zone).
const QUIET: u32 = 4;
/// The claim card's text column beside the QR: from here to a gap before the largest it can be.
const COL_X: f32 = 48.0;
const COL_W: f32 = QR_RIGHT - QR_BOX - 40.0 - COL_X;

/// What a screen can show instead of its pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Card<'a> {
    /// Waiting to be claimed: the code to type in the panel, and the panel's address as the owner
    /// set it (`https://vesper.example.com`), `None` when the hub does not know it.
    Claim {
        code: &'a str,
        panel: Option<&'a str>,
    },
    /// The panel asked this screen to show its name.
    Identify { name: &'a str },
    /// Never claimed, and the hub does not answer yet.
    Seeking { hub: &'a str },
    /// The panel is fitting this screen: corner brackets at the edges of the safe area, the
    /// mode ("1920 x 1080, 60 Hz"), a line at the screen's text size, and a 10 cm ruler when the
    /// screen's width in millimetres is known (`ruler_px` long, device pixels).
    Calibrate {
        mode: &'a str,
        text_scale: u16,
        ruler_px: Option<u32>,
    },
}

/// The words the calibration card names a screen's mode in: its mode ("1920 x 1080, 60 Hz"),
/// else the pixels the screen draws.
pub fn calibration_mode(info: Option<&vesper_types::DisplayInfo>, panel: (u32, u32)) -> String {
    match info.and_then(|i| i.mode) {
        Some(m) => m.label(),
        None => vesper_types::DisplayMode::new(panel.0, panel.1, 0).label(),
    }
}

/// How many device pixels 10 cm is on this screen: its mode's width over its width in
/// millimetres. `None` when the screen did not say how big it is.
pub fn ruler_px(info: Option<&vesper_types::DisplayInfo>) -> Option<u32> {
    let i = info?;
    let (mode, mm) = (i.mode?, i.size_mm?);
    (mm.width > 0).then(|| (100.0 * mode.width as f32 / mm.width as f32).round() as u32)
}

/// The calibration card's corner brackets: arm length and thickness, design units.
pub const BRACKET: (f32, f32) = (110.0, 14.0);

/// One line of a card: what, how big, where (`x` with its anchor, and the baseline, design
/// units), and the colours it is drawn in and on.
#[derive(Debug, Clone, PartialEq)]
pub struct CardLine {
    pub text: String,
    pub face: Face,
    pub size: f32,
    pub track: f32,
    pub x: f32,
    pub anchor: Anchor,
    pub y: f32,
    pub fg: Rgb,
    pub bg: Rgb,
}

/// The panel's claim link for a code: opens the Screens page of the panel at `panel` with the claim
/// sheet up and the code typed in (`/screens?claim=CODE`, the panel's `useUrlDetail("claim")`).
pub fn claim_url(panel: &str, code: &str) -> String {
    let mut q = String::new();
    for b in code.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            q.push(b as char);
        } else {
            q.push_str(&format!("%{b:02X}"));
        }
    }
    let base = panel.trim().trim_end_matches('/');
    format!("{base}/screens?claim={q}")
}

/// Where and how the claim QR is drawn on a panel of `pw` by `ph` pixels: device pixels, whole
/// modules, the quiet zone included in `count`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimQr {
    pub url: String,
    /// Modules across, the four-module quiet zone on each side included.
    pub count: u32,
    /// Device pixels per module.
    pub module_px: u32,
    /// Top-left corner of the light square, device pixels.
    pub x: u32,
    pub y: u32,
    /// The square and the modules. Always the daylight paper and black, whatever the hour: a
    /// phone camera reads dark modules on a light ground, and the night palette's dim cream on
    /// brown is too low in contrast (and inverted QRs are not read by every scanner). Scanning
    /// beats the night palette here; the square is small, so the screen still dims around it.
    pub light: Rgb,
    pub dark: Rgb,
    /// Dark modules, row by row, `count * count`, quiet zone included.
    modules: Vec<bool>,
}

/// Lay out the claim QR for `code` and the panel at `panel` on a `pw` by `ph` panel: ECC level
/// medium, the smallest version that holds the link, modules of whole pixels as big as fit
/// `QR_BOX`. `None` for a link too long for any QR (the hub refuses such an address at start).
pub fn claim_qr(panel: &str, code: &str, pw: u32, ph: u32) -> Option<ClaimQr> {
    let url = claim_url(panel, code);
    let qr = QrCode::encode_text(&url, QrCodeEcc::Medium).ok()?;
    let n = qr.size() as u32;
    let count = n + 2 * QUIET;
    let mut modules = vec![false; (count * count) as usize];
    for y in 0..n {
        for x in 0..n {
            modules[((y + QUIET) * count + x + QUIET) as usize] = qr.get_module(x as i32, y as i32);
        }
    }
    // Cards are laid out at 100% in the middle of the canvas (`box_offset`), in pixels here.
    let st = Stage::of(pw, ph, 1.0);
    let u = st.u;
    let (bx, by) = box_offset(st.w, st.h);
    let (ox, oy) = (bx * u, by * u);
    let module_px = ((QR_BOX * u) as u32 / count).max(1);
    let side = module_px * count;
    let right = (ox + QR_RIGHT * u).round() as u32;
    let mid = (oy + QR_MID * u).round() as u32;
    let day = Palette::signal();
    Some(ClaimQr {
        url,
        count,
        module_px,
        x: right.saturating_sub(side),
        y: mid.saturating_sub(side / 2),
        light: day.paper,
        dark: day.black,
        modules,
    })
}

impl ClaimQr {
    /// Whether the module at (`x`, `y`) is dark (quiet zone included, so the border is light).
    pub fn dark_at(&self, x: u32, y: u32) -> bool {
        self.modules[(y * self.count + x) as usize]
    }
}

/// The text may be this wide, design units (the content area is 1240; a margin for the
/// difference between measuring at design size and at the panel's pixel size).
const TEXT_W: f32 = 1160.0;
/// The field starts under the top bar.
const FIELD_Y: f32 = 72.0;

/// The card's field colour and the colour of its text, both from the palette pairs the screen's
/// contrast tests already hold at every hour.
fn colours(card: Card, p: &Palette) -> (Rgb, Rgb) {
    match card {
        Card::Claim { .. } => (p.yellow, p.ink),
        Card::Identify { .. } => (p.blue, p.white),
        Card::Seeking { .. } => (p.paper, p.ink),
        Card::Calibrate { .. } => (p.yellow, p.ink),
    }
}

/// Where a card's 1280 by 800 design sits on a canvas of `dw` by `dh` units: in the middle of
/// the extra width or height (cards are drawn at 100%, so the canvas is never smaller).
pub fn box_offset(dw: f32, dh: f32) -> (f32, f32) {
    (
        ((dw - DESIGN_W) / 2.0).max(0.0),
        ((dh - DESIGN_H) / 2.0).max(0.0),
    )
}

/// `plan` on a canvas of `dw` by `dh` units: the same lines, moved into the middle.
pub fn plan_on(card: Card, p: &Palette, fonts: &mut Fonts, dw: f32, dh: f32) -> Vec<CardLine> {
    let (ox, oy) = box_offset(dw, dh);
    let mut out = plan(card, p, fonts);
    for l in &mut out {
        l.x += ox;
        l.y += oy;
    }
    out
}

/// Lay a card out on the 1280 by 800 design. The claim code is as big as fits, never under
/// `CODE_MIN`; a name or an address that does not fit on one line wraps (never cut short).
pub fn plan(card: Card, p: &Palette, fonts: &mut Fonts) -> Vec<CardLine> {
    let (bg, fg) = colours(card, p);
    let line = |text: String, face: Face, size: f32, track: f32, y: f32| CardLine {
        text,
        face,
        size,
        track,
        x: 640.0,
        anchor: Anchor::Center,
        y,
        fg,
        bg,
    };
    // The claim card's text column, left of the QR.
    let left = |text: String, face: Face, size: f32, track: f32, y: f32| CardLine {
        x: COL_X,
        anchor: Anchor::Left,
        ..line(text, face, size, track, y)
    };
    let mut out = Vec::new();
    match card {
        Card::Claim { code, panel } => {
            let code = ascii_fold(code);
            out.push(left(
                "CLAIM THIS SCREEN".into(),
                Face::Black,
                44.0,
                4.0,
                150.0,
            ));
            // The code across the screen above the QR, as big as fits; its top sits at 172 (the
            // cap height is about 0.73 of the size), so it ends above the QR at any size.
            let size = fit(fonts, Face::Black, 12.0, &code, 200.0, CODE_MIN, TEXT_W);
            out.push(left(code, Face::Black, size, 12.0, 172.0 + 0.73 * size));
            match panel.map(panel_address).filter(|a| !a.is_empty()) {
                Some(address) => {
                    out.push(left(
                        "Scan it with your phone,".into(),
                        Face::Bold,
                        36.0,
                        0.0,
                        510.0,
                    ));
                    out.push(left(
                        "or type the code at".into(),
                        Face::Bold,
                        36.0,
                        0.0,
                        558.0,
                    ));
                    // As big as fits the column; a longer address wraps, never cut short.
                    let size = fit(fonts, Face::Black, 0.0, address, 52.0, 28.0, COL_W);
                    let mut y = 634.0;
                    for l in wrap_in(fonts, Face::Black, size, address, COL_W) {
                        out.push(left(l, Face::Black, size, 0.0, y));
                        y += size * 1.12;
                    }
                }
                // No address to give: the code and one plain line, no QR.
                None => {
                    let size = fit(fonts, Face::Bold, 0.0, OPEN_PANEL, 48.0, 28.0, TEXT_W);
                    out.push(left(OPEN_PANEL.into(), Face::Bold, size, 0.0, 540.0));
                }
            }
        }
        Card::Identify { name } => {
            let name = ascii_fold(name);
            out.push(line("THIS SCREEN IS".into(), Face::Black, 44.0, 4.0, 180.0));
            // As big as the name allows, wrapping onto up to four lines in 230..740.
            let (top, height) = (230.0, 510.0);
            let mut size = 240.0;
            let lines = loop {
                let lines = wrap(fonts, Face::Black, size, &name);
                if (lines.len() <= 4 && lines.len() as f32 * size * 1.08 <= height) || size <= 60.0
                {
                    break lines;
                }
                size -= 4.0;
            };
            let lh = size * 1.08;
            let first = top + (height - lh * lines.len() as f32) / 2.0 + size * 0.86;
            for (i, l) in lines.into_iter().enumerate() {
                out.push(line(l, Face::Black, size, 0.0, first + lh * i as f32));
            }
        }
        Card::Calibrate {
            mode,
            text_scale,
            ruler_px,
        } => {
            out.push(line(
                "Fit this screen".into(),
                Face::Black,
                72.0,
                0.0,
                250.0,
            ));
            let size = fit(fonts, Face::Bold, 0.0, mode, 40.0, 24.0, TEXT_W);
            out.push(line(mode.to_string(), Face::Bold, size, 0.0, 320.0));
            // The screen's body text at its text size: what reading it from the sofa looks like.
            let sample = 34.0 * text_scale.clamp(100, 130) as f32 / 100.0;
            out.push(line(
                "This is how big text is".into(),
                Face::Bold,
                sample,
                0.0,
                420.0,
            ));
            if ruler_px.is_some() {
                out.push(line("10 cm".into(), Face::Bold, 28.0, 0.0, 548.0));
            }
            out.push(line(
                "Bring the edges in until all four corners show".into(),
                Face::Bold,
                28.0,
                0.0,
                620.0,
            ));
        }
        Card::Seeking { hub } => {
            out.push(line(
                "Looking for the hub at".into(),
                Face::Black,
                64.0,
                0.0,
                420.0,
            ));
            let size = fit(fonts, Face::Black, 0.0, hub, 56.0, 30.0, TEXT_W);
            let mut y = 500.0;
            for l in wrap(fonts, Face::Black, size, hub) {
                out.push(line(l, Face::Black, size, 0.0, y));
                y += size * 1.15;
            }
            out.push(line(
                "The screen starts as soon as it answers".into(),
                Face::Medium,
                34.0,
                0.0,
                y + 40.0,
            ));
        }
    }
    out
}

/// The largest size from `max` down to `min` at which `s` fits `width` on one line.
fn fit(fonts: &mut Fonts, face: Face, track: f32, s: &str, max: f32, min: f32, width: f32) -> f32 {
    let mut size = max;
    while size > min && fonts.measure(face, size, track, s) > width {
        size -= 2.0;
    }
    size.max(min)
}

/// Break `s` into lines no wider than `TEXT_W` at `size`: on spaces, and inside a word only when
/// the word alone is wider than the screen. Nothing is dropped.
fn wrap(fonts: &mut Fonts, face: Face, size: f32, s: &str) -> Vec<String> {
    wrap_in(fonts, face, size, s, TEXT_W)
}

/// `wrap` into lines no wider than `width`.
fn wrap_in(fonts: &mut Fonts, face: Face, size: f32, s: &str, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let fits = |fonts: &mut Fonts, t: &str| fonts.measure(face, size, 0.0, t) <= width;
    for word in s.split_whitespace() {
        let joined = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if fits(fonts, &joined) {
            cur = joined;
            continue;
        }
        if !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        // A word wider than the screen: break it by characters.
        for ch in word.chars() {
            let mut next = cur.clone();
            next.push(ch);
            if !cur.is_empty() && !fits(fonts, &next) {
                lines.push(std::mem::replace(&mut cur, ch.to_string()));
            } else {
                cur = next;
            }
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Paint a card: the top bar (mark and name; the clock is the per-second layer), then the field
/// edge to edge below it, then the plan.
pub(crate) fn draw(cx: &mut Ctx, card: Card) {
    let p = cx.pal;
    let (dw, dh) = (cx.cv.dw, cx.cv.dh);
    let (ox, oy) = box_offset(dw, dh);
    // The bar and the field run edge to edge; what is on them sits in the middle.
    let (bg, fg) = colours(card, &p);
    if !matches!(card, Card::Calibrate { .. }) {
        cx.block(-1000.0, 0.0, dw + 2000.0, FIELD_Y, p.black);
        super::logo::draw(cx, 20.0, 12.0, 48.0, p.accent);
        cx.t(
            Face::Black,
            34.0,
            3.0,
            Anchor::Left,
            82.0,
            51.0,
            p.white,
            1.0,
            "VESPER",
        );
        cx.block(-1000.0, FIELD_Y, dw + 2000.0, dh + 1000.0, bg);
    }
    if let Card::Seeking { .. } = card {
        super::logo::draw(cx, 570.0 + ox, 150.0 + oy, 140.0, fg);
    }
    if let Card::Calibrate { ruler_px, .. } = card {
        // No top bar: the field edge to edge, a bracket in each corner of the safe area.
        cx.block(-1000.0, -1000.0, dw + 2000.0, dh + 2000.0, bg);
        let (l, t) = BRACKET;
        for (x, y, sx, sy) in [
            (0.0, 0.0, 1.0, 1.0),
            (dw, 0.0, -1.0, 1.0),
            (0.0, dh, 1.0, -1.0),
            (dw, dh, -1.0, -1.0),
        ] {
            let x0 = if sx > 0.0 { x } else { x - l };
            let y0 = if sy > 0.0 { y } else { y - t };
            cx.block(x0, y0, l, t, fg);
            let x1 = if sx > 0.0 { x } else { x - t };
            let y1 = if sy > 0.0 { y } else { y - l };
            cx.block(x1, y1, t, l, fg);
        }
        if let Some(px) = ruler_px {
            // Exactly 10 cm of the panel, its centimetres ticked.
            let len = (px as f32 / cx.cv.u).min(dw - 80.0);
            let (x0, y0) = ((dw - len) / 2.0, 470.0 + oy);
            cx.block(x0, y0, len, 18.0, fg);
            for k in 0..=10 {
                let x = x0 + len * k as f32 / 10.0 - if k == 10 { 4.0 } else { 0.0 };
                let h = if k % 5 == 0 { 34.0 } else { 24.0 };
                cx.block(x, y0, 4.0, h, fg);
            }
        }
    }
    for l in plan_on(card, &p, cx.fonts, dw, dh) {
        cx.t(
            l.face, l.size, l.track, l.anchor, l.x, l.y, l.fg, 1.0, &l.text,
        );
    }
    if let Card::Claim {
        code,
        panel: Some(panel),
    } = card
    {
        let (w, h) = (cx.cv.width() as u32, cx.cv.height() as u32);
        if let Some(q) = claim_qr(panel, code, w, h) {
            draw_qr(cx, &q);
        }
    }
}

/// The light square, then each run of dark modules in a row as one block.
fn draw_qr(cx: &mut Ctx, q: &ClaimQr) {
    let m = q.module_px;
    cx.cv.rect_px(q.x, q.y, m * q.count, m * q.count, q.light);
    for row in 0..q.count {
        let mut col = 0;
        while col < q.count {
            if !q.dark_at(col, row) {
                col += 1;
                continue;
            }
            let start = col;
            while col < q.count && q.dark_at(col, row) {
                col += 1;
            }
            cx.cv
                .rect_px(q.x + start * m, q.y + row * m, (col - start) * m, m, q.dark);
        }
    }
}
