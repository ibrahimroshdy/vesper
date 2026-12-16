//! The photo widget (decisions W29 to W33): one photo edge to edge on a black field, the next
//! one each time the rotation comes round to its screen. The hub picks and prepares the photo
//! (`Model::photos`, one per visit); this draws it, filled or whole (`photo::place`), dimmed at
//! night by the palette (`Palette::photo`), with the day it was taken under it when asked.

use super::{Ctx, Screen};
use crate::font::{Anchor, Face};
use crate::palette::{Palette, Rgb};
use crate::photo;
use crate::timez::Local;
use crate::widgets::{Opts, Region, Scope, Widget};
use vesper_types::{DataKey, Layout, OptionSpec, Size};

pub struct PhotoView;

/// Text size of the caption and of the words drawn while a photo is on its way.
const CAPTION: f32 = 26.0;
const CAPTION_PAD: f32 = 14.0;
const CAPTION_INSET: f32 = 24.0;

/// "2024-05-12" in the layout's long date ("12 May 2024").
fn taken_words(cx: &Ctx, ymd: &str) -> Option<String> {
    let mut it = ymd.splitn(3, '-');
    let (y, m, d) = (it.next()?, it.next()?, it.next()?);
    let (year, month, day) = (
        y.parse::<i32>().ok()?,
        m.parse::<u32>().ok()?,
        d.get(..2)?.parse::<u32>().ok()?,
    );
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let l = Local {
        h: 0,
        m: 0,
        s: 0,
        weekday: 0,
        year,
        month,
        day,
        offset_min: 0,
    };
    Some(crate::format::long_date(cx.m.formats().date, &l))
}

impl Widget for PhotoView {
    fn kind(&self) -> &'static str {
        "photo"
    }
    fn name(&self) -> &'static str {
        "Photo"
    }
    fn icon(&self) -> &'static str {
        "photo"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Full]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![OptionSpec::toggle("caption", "Date taken", false)]
    }
    /// The photo sources are the hub's own, sent to every wall with the default set.
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        Vec::new()
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets
            .photos
            .as_ref()
            .is_some_and(|p| p.payload.count > 0)
    }
    fn empty(&self) -> Option<&'static str> {
        Some("No photos to show")
    }
    fn own_field(&self, p: &Palette) -> Rgb {
        p.black
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        cx.block(r.x, r.y, r.w, r.h, p.black);
        let Some(ph) = photo::for_visit(cx.m.photos, cx.sch.index) else {
            // Between the hub's list and the picture itself: plain words, never a blank box.
            let c = p.quiet_on_black();
            cx.t(
                Face::Black,
                CAPTION,
                0.0,
                Anchor::Center,
                r.x + r.w / 2.0,
                r.y + r.h / 2.0 + 0.36 * CAPTION,
                c,
                1.0,
                "Photo on its way",
            );
            return r.h;
        };
        cx.cv.photo(r.x, r.y, r.w, r.h, ph, p.photo);
        if o.flag("caption") {
            if let Some(words) = ph.taken.as_deref().and_then(|d| taken_words(cx, d)) {
                let tw = cx.cv.measure(cx.fonts, Face::Black, CAPTION, 0.0, &words);
                let bh = CAPTION + 2.0 * CAPTION_PAD;
                let (bx, by) = (r.x + CAPTION_INSET, r.y + r.h - CAPTION_INSET - bh);
                cx.block(bx, by, tw + 2.0 * CAPTION_PAD, bh, p.black);
                cx.t(
                    Face::Black,
                    CAPTION,
                    0.0,
                    Anchor::Left,
                    bx + CAPTION_PAD,
                    by + CAPTION_PAD + 0.8 * CAPTION,
                    p.white,
                    1.0,
                    &words,
                );
            }
        }
        r.h
    }
}
