//! The message card (decisions W23 and W24): a message sent to this screen, over its pages until
//! it ends. The screen's own black top bar stays, with its clock ticking; below it one flat amber
//! field edge to edge, the title in heavy capitals, the text as big as fits, "+2 MORE" when more
//! than one is up. No rounded corners, shadows or gradients; nothing under 22 design units.
//!
//! The text wraps on spaces and steps down in size until it fits; only a word wider than the
//! whole line is broken, by letters, and never cut short. The hub's limits (140 characters of
//! text, 32 of title, only characters the fonts draw) make every message fit every canvas the
//! screen draws on (tested in `tests/messages.rs` at the extremes).
//!
//! While messages are up the rotation stands still (W24): `rotation_now` is the clock the
//! rotation runs on, the screen's clock less every second spent under messages, so the pages
//! come back exactly where they stopped.
//!
//! `plan` lays the card out as lines with their sizes and places; `draw` paints exactly that.

use super::claim::CardLine;
use super::Ctx;
use crate::font::{Anchor, Face, Fonts};
use crate::palette::Palette;
use crate::timez::parse_iso;
use vesper_types::{MessageItem, MessagesPayload, WidgetSet};

/// The field starts under the top bar.
const FIELD_Y: f32 = 72.0;
/// The margin at each side and above and below the words, design units.
pub const PAD_X: f32 = 48.0;
const PAD_TOP: f32 = 36.0;
const PAD_BOTTOM: f32 = 36.0;
/// The text: from as big as `BODY_MAX` down to `BODY_MIN` keeping whole words; only below that
/// are words broken, down to `FLOOR` at the very least.
pub const BODY_MAX: f32 = 200.0;
pub const BODY_MIN: f32 = 32.0;
/// The title, in capitals, on at most two lines.
pub const TITLE_MAX: f32 = 52.0;
pub const TITLE_MIN: f32 = 30.0;
/// "+2 MORE" under the text.
pub const MORE_SIZE: f32 = 30.0;
/// Nothing on a screen is drawn smaller (the design's floor).
pub const FLOOR: f32 = 22.0;
/// Room above a baseline (capitals with an accent: É) and below it (descenders), per unit of size.
const ASCENT: f32 = 0.95;
const DESCENT: f32 = 0.25;
const BODY_LH: f32 = 1.08;
const TITLE_LH: f32 = 1.1;
const TITLE_GAP: f32 = 24.0;
const MORE_GAP: f32 = 24.0;

/// The message a screen shows at `now` and how many others are up with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown<'a> {
    pub item: &'a MessageItem,
    /// Other messages up now ("+2 MORE").
    pub more: usize,
}

/// Up at `now` on the screen's clock. When it was sent does not matter: the hub sends only those
/// already sent, and a screen whose clock is a little behind the hub's still shows it at once.
fn up(i: &MessageItem, now: f64) -> bool {
    parse_iso(&i.until).is_some_and(|u| now < u)
}

/// The newest message up at `now` (a message ends on the screen's own clock, between two polls),
/// with the count of the others. `None` when none is up, or the hub sent none.
pub fn showing(w: &WidgetSet, now: f64) -> Option<Shown<'_>> {
    let p = &w.messages.as_ref()?.payload;
    let live: Vec<&MessageItem> = p.items.iter().filter(|i| up(i, now)).collect();
    // The latest sent; on a tie the first, as the hub lists them newest first.
    let newest = live
        .iter()
        .copied()
        .fold(None::<&MessageItem>, |a, b| match a {
            Some(a) if parse_iso(&b.since) <= parse_iso(&a.since) => Some(a),
            _ => Some(b),
        })?;
    Some(Shown {
        item: newest,
        more: live.len() - 1,
    })
}

/// A key for what the card shows at `now`: 0 when no message is up.
pub fn key(w: &WidgetSet, now: f64) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(s) = showing(w, now) else {
        return 0;
    };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (s.item, s.more).hash(&mut h);
    h.finish() | 1
}

/// The clock the rotation runs on at `now`: the screen's clock less the seconds it stood still
/// under messages (W24). Without the messages widget it is `now` itself.
pub fn rotation_now(w: &WidgetSet, now: f64) -> f64 {
    match w.messages.as_ref() {
        Some(m) => rotation_now_of(&m.payload, now),
        None => now,
    }
}

/// `rotation_now` from the payload: before the current run of messages, its start less what was
/// held before; during it, standing still there; after its last message has ended (the screen's
/// clock may pass it before the next poll says so), going again from where it stopped.
pub fn rotation_now_of(p: &MessagesPayload, now: f64) -> f64 {
    let held = p.held_secs.max(0) as f64;
    let Some(start) = p.held_since.as_deref().and_then(parse_iso) else {
        return now - held;
    };
    if now < start {
        return now - held;
    }
    let end = p
        .items
        .iter()
        .filter_map(|i| parse_iso(&i.until))
        .fold(start, f64::max);
    if now < end {
        start - held
    } else {
        now - held - (end - start)
    }
}

/// Break `s` into lines no wider than `width` at `size` on spaces. `None` when a word alone is
/// wider than the line.
fn words(
    fonts: &mut Fonts,
    face: Face,
    size: f32,
    track: f32,
    s: &str,
    width: f32,
) -> Option<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if fonts.measure(face, size, track, word) > width {
            return None;
        }
        let joined = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if fonts.measure(face, size, track, &joined) <= width {
            cur = joined;
        } else {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    Some(lines)
}

/// `words`, breaking a word wider than the line by letters (nothing is dropped).
fn letters(
    fonts: &mut Fonts,
    face: Face,
    size: f32,
    track: f32,
    s: &str,
    width: f32,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let fits = |fonts: &mut Fonts, t: &str| fonts.measure(face, size, track, t) <= width;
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

/// The height `n` lines take at `size` with line height `lh`, from the top of the first line's
/// accents to the bottom of the last line's descenders.
fn block(n: usize, size: f32, lh: f32) -> f32 {
    if n == 0 {
        return 0.0;
    }
    size * (ASCENT + DESCENT + lh * (n as f32 - 1.0))
}

fn title_track(size: f32) -> f32 {
    size * 0.04
}

/// The title's lines and size: as big as fits on at most two lines of whole words, else at
/// `TITLE_MIN` with a long word broken.
fn title_lines(fonts: &mut Fonts, title: &str, width: f32) -> (Vec<String>, f32) {
    let mut size = TITLE_MAX;
    while size >= TITLE_MIN {
        if let Some(l) = words(fonts, Face::Black, size, title_track(size), title, width) {
            if l.len() <= 2 {
                return (l, size);
            }
        }
        size -= 2.0;
    }
    let size = TITLE_MIN;
    (
        letters(fonts, Face::Black, size, title_track(size), title, width),
        size,
    )
}

/// The text's lines and size in `width` by `height`: the biggest size at which whole words fit,
/// down to `BODY_MIN`; then words broken, down to `FLOOR`.
fn body_lines(fonts: &mut Fonts, text: &str, width: f32, height: f32) -> (Vec<String>, f32) {
    let mut size = BODY_MAX;
    while size >= BODY_MIN {
        if let Some(l) = words(fonts, Face::Black, size, 0.0, text, width) {
            if block(l.len(), size, BODY_LH) <= height {
                return (l, size);
            }
        }
        size -= 2.0;
    }
    let mut size = BODY_MIN;
    loop {
        let l = letters(fonts, Face::Black, size, 0.0, text, width);
        if block(l.len(), size, BODY_LH) <= height || size <= FLOOR {
            return (l, size);
        }
        size = (size - 2.0).max(FLOOR);
    }
}

/// The "+N more" line's words.
pub fn more_words(more: usize) -> String {
    format!("+{more} MORE")
}

/// Lay the card out on a canvas of `dw` by `dh` design units (the screen's own, at its text size):
/// the title, the text and "+N MORE", left-aligned, the words centred in the field's height.
pub fn plan(
    item: &MessageItem,
    more: usize,
    p: &Palette,
    fonts: &mut Fonts,
    dw: f32,
    dh: f32,
) -> Vec<CardLine> {
    let (bg, fg) = p.message();
    let width = dw - 2.0 * PAD_X;
    let line = |text: String, face: Face, size: f32, track: f32, y: f32| CardLine {
        text,
        face,
        size,
        track,
        x: PAD_X,
        anchor: Anchor::Left,
        y,
        fg,
        bg,
    };
    let top = FIELD_Y + PAD_TOP;
    let bottom = dh
        - PAD_BOTTOM
        - if more > 0 {
            MORE_SIZE * (ASCENT + DESCENT) + MORE_GAP
        } else {
            0.0
        };
    let title = item
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| title_lines(fonts, &t.to_uppercase(), width));
    let title_h = title
        .as_ref()
        .map_or(0.0, |(l, s)| block(l.len(), *s, TITLE_LH) + TITLE_GAP);
    let (body, size) = body_lines(fonts, &item.text, width, (bottom - top - title_h).max(0.0));
    let total = title_h + block(body.len(), size, BODY_LH);
    let mut y = top + ((bottom - top - total) / 2.0).max(0.0);
    let mut out = Vec::new();
    if let Some((lines, ts)) = title {
        let mut b = y + ts * ASCENT;
        for l in lines {
            out.push(line(l, Face::Black, ts, title_track(ts), b));
            b += ts * TITLE_LH;
        }
        y += title_h;
    }
    let mut b = y + size * ASCENT;
    for l in body {
        out.push(line(l, Face::Black, size, 0.0, b));
        b += size * BODY_LH;
    }
    if more > 0 {
        out.push(line(
            more_words(more),
            Face::Bold,
            MORE_SIZE,
            1.5,
            dh - PAD_BOTTOM - MORE_SIZE * DESCENT,
        ));
    }
    out
}

/// Paint the card under the top bar (which the caller has drawn): the field, then `plan`.
pub(crate) fn draw(cx: &mut Ctx, shown: &Shown) {
    let (bg, _) = cx.pal.message();
    let (dw, dh) = (cx.cv.dw, cx.cv.dh);
    cx.block(-1000.0, FIELD_Y, dw + 2000.0, dh - FIELD_Y + 1000.0, bg);
    for l in plan(shown.item, shown.more, &cx.pal, cx.fonts, dw, dh) {
        cx.t(
            l.face, l.size, l.track, l.anchor, l.x, l.y, l.fg, 1.0, &l.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn set(items: serde_json::Value, held: i64, since: Option<&str>) -> WidgetSet {
        let mut payload = json!({"items": items, "heldSecs": held});
        if let Some(s) = since {
            payload["heldSince"] = json!(s);
        }
        WidgetSet::from_json(&json!([{
            "id": "messages", "ok": true, "updatedAt": "2026-12-14T12:00:00Z", "source": "Vesper",
            "stale": false, "payload": payload
        }]))
    }

    const T0: &str = "2026-12-14T12:00:00Z";

    fn at(s: &str) -> f64 {
        parse_iso(s).unwrap()
    }

    #[test]
    fn the_newest_up_shows_and_the_rest_are_counted() {
        let w = set(
            json!([
                {"id": 3, "text": "Three", "since": "2026-12-14T12:00:20Z", "until": "2026-12-14T12:01:00Z"},
                {"id": 2, "text": "Two", "since": "2026-12-14T12:00:10Z", "until": "2026-12-14T12:05:00Z"},
                {"id": 1, "text": "One", "since": "2026-12-14T12:00:00Z", "until": "2026-12-14T12:00:30Z"}
            ]),
            0,
            Some(T0),
        );
        let s = showing(&w, at("2026-12-14T12:00:25Z")).unwrap();
        assert_eq!((s.item.id, s.more), (3, 2));
        // One has ended on the screen's clock: the count drops before the next poll.
        let s = showing(&w, at("2026-12-14T12:00:40Z")).unwrap();
        assert_eq!((s.item.id, s.more), (3, 1));
        // The newest ends: the next newest shows.
        let s = showing(&w, at("2026-12-14T12:01:00Z")).unwrap();
        assert_eq!((s.item.id, s.more), (2, 0));
        assert_eq!(showing(&w, at("2026-12-14T12:05:00Z")), None);
        assert_ne!(
            key(&w, at("2026-12-14T12:00:25Z")),
            key(&w, at("2026-12-14T12:00:40Z"))
        );
        assert_eq!(key(&w, at("2026-12-14T12:05:00Z")), 0);
        assert_eq!(showing(&WidgetSet::default(), at(T0)), None);
    }

    /// The rotation stands still while a message is up and goes on from the same place when the
    /// last one ends, whether the hub has said so yet or not.
    #[test]
    fn the_rotation_stands_still_under_messages_and_resumes_where_it_stopped() {
        let start = at(T0);
        let w = set(
            json!([{"id": 1, "text": "Hi", "since": T0, "until": "2026-12-14T12:01:00Z"}]),
            40,
            Some(T0),
        );
        assert_eq!(rotation_now(&w, start - 10.0), start - 50.0);
        assert_eq!(rotation_now(&w, start), start - 40.0);
        assert_eq!(rotation_now(&w, start + 59.0), start - 40.0);
        // Ended on the screen's clock: on again from where it stopped.
        assert_eq!(rotation_now(&w, start + 60.0), start - 40.0);
        assert_eq!(rotation_now(&w, start + 75.0), start - 25.0);
        // The hub's next answer folds the minute in: the same clock.
        let after = set(json!([]), 100, None);
        assert_eq!(rotation_now(&after, start + 75.0), start - 25.0);
        // No widget (a hub before messages, a layout preview): the screen's clock.
        assert_eq!(rotation_now(&WidgetSet::default(), start), start);
    }

    #[test]
    fn overlapping_messages_hold_the_rotation_until_the_last_ends() {
        let start = at(T0);
        let w = set(
            json!([
                {"id": 2, "text": "B", "since": "2026-12-14T12:00:30Z", "until": "2026-12-14T12:02:00Z"},
                {"id": 1, "text": "A", "since": T0, "until": "2026-12-14T12:01:00Z"}
            ]),
            0,
            Some(T0),
        );
        assert_eq!(rotation_now(&w, start + 90.0), start);
        assert_eq!(rotation_now(&w, start + 130.0), start + 10.0);
    }
}
