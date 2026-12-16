//! Every widget in every size it declares (spec 2026-11-12, A5): drawn alone in each region of
//! each template that accepts it, it stays inside the region, prints nothing under 22 design
//! units and every text clears its contrast floor, at day, dusk, night and deep, with data and
//! without. The three new templates (hero, hero-3, grid-2x2) render as whole screens too.
use serde_json::Value;
use std::path::PathBuf;
use vesper_core::palette::{Palette, Rgb};
use vesper_core::scene::{Model, Renderer, Screen, TextBox};
use vesper_core::widgets::{fits_region, templates, widgets, Opts, Region, Widget};
use vesper_types::{CustomScreen, HourlyPoint, Layout, Size, Slot, WidgetSet};

fn live() -> WidgetSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    for id in [
        "clock",
        "host",
        "weather",
        "prayer",
        "events",
        "markets",
        "homelab",
        "cluster",
        "homelab-gatus",
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
        set.merge_json(&serde_json::from_str::<Value>(&text).unwrap());
    }
    let wx = set.weather.as_mut().unwrap();
    wx.payload.hourly = Some(
        (0..24)
            .map(|i| HourlyPoint {
                time: format!("2026-10-22T{:02}:00", (9 + i) % 24),
                temperature_c: 22.0 + (i as f64 * 0.4).sin() * 6.0,
                weather_code: None,
            })
            .collect(),
    );
    wx.payload.high_c = Some(28.4);
    wx.payload.low_c = Some(16.6);
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// Cairo day, dusk, night and the deep small hours (the golden instants).
const INSTANTS: [(&str, &str); 4] = [
    ("day", "2026-10-22T09:30:17Z"),
    ("dusk", "2026-10-22T14:58:41Z"),
    ("night", "2026-10-22T21:05:09Z"),
    ("deep", "2026-10-22T01:40:52Z"),
];

/// A colour no widget draws: whatever is still this colour outside the region was never touched.
const SENTINEL: Rgb = Rgb(1, 254, 3);

/// The palette's floor at this solar elevation: 4.5:1 by day and by night, 2:1 in the dusk.
fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

fn layout() -> Layout {
    let mut l = Layout::default();
    l.custom.push(CustomScreen {
        id: "custom-1".into(),
        name: "Test".into(),
        template: "hero".into(),
    });
    l.rotation.push(Slot {
        screen: "custom-1".into(),
        enabled: true,
        dwell: 14,
        colour: None,
    });
    l
}

/// Two built-in placements draw a little past their region, exactly as the wall drew before
/// widgets (the golden frames hold them): SKY's sun dips under the sun's-times and moon blocks
/// at night, which are drawn over it; WEATHER's hottest hour's figure reaches one unit into the
/// gap above the hourly strip. Anywhere else both widgets stay inside.
const DRAWN_AS_BEFORE: [(&str, &str, &str); 2] = [
    ("sun-arc", "sky", "arc"),
    ("weather-24h", "weather", "hourly"),
];

/// How many pixels outside `reg` are no longer the sentinel (1280 x 800, one pixel a unit).
fn touched_outside(px: &[u8], reg: &Region) -> usize {
    let sentinel = u32::from_le_bytes([SENTINEL.0, SENTINEL.1, SENTINEL.2, 255]);
    let words: Vec<u32> = px
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    // Pixel centres inside the region: columns x0..x1, rows y0..y1.
    let (x0, x1) = (
        (reg.x - 0.5).ceil() as usize,
        (reg.right() - 0.5).floor() as usize + 1,
    );
    let (y0, y1) = (
        (reg.y - 0.5).ceil() as usize,
        (reg.bottom() - 0.5).floor() as usize + 1,
    );
    let mut n = 0;
    for (y, row) in words.chunks_exact(1280).enumerate() {
        let off = |s: &[u32]| s.iter().filter(|w| **w != sentinel).count();
        if y < y0 || y >= y1 {
            n += off(row);
        } else {
            n += off(&row[..x0.min(1280)]) + off(&row[x1.min(1280)..]);
        }
    }
    n
}

/// Every (widget, template, region) the registry allows.
fn placements() -> Vec<(&'static dyn Widget, &'static str, Region)> {
    let mut out = Vec::new();
    for w in widgets() {
        for t in templates() {
            for r in t.regions {
                if fits_region(*w, r) {
                    out.push((*w, t.id, *r));
                }
            }
        }
    }
    out
}

#[test]
fn every_widget_has_a_region_for_every_size_it_declares() {
    let all = placements();
    for w in widgets() {
        for size in w.sizes() {
            assert!(
                all.iter()
                    .any(|(p, _, r)| p.kind() == w.kind() && r.size == *size),
                "{} declares {} but no template region of that size takes it",
                w.kind(),
                size.id()
            );
        }
    }
    // The new templates hold the sizes they promise.
    let size_of = |t: &str| -> Vec<Size> {
        templates()
            .iter()
            .find(|x| x.id == t)
            .unwrap()
            .regions
            .iter()
            .map(|r| r.size)
            .collect()
    };
    assert_eq!(size_of("hero"), [Size::Hero]);
    assert_eq!(size_of("hero-3"), [Size::Hero, Size::M, Size::M, Size::M]);
    assert_eq!(size_of("grid-2x2"), [Size::L; 4]);
}

#[test]
fn every_widget_stays_in_its_region_with_text_22_and_up() {
    let l = layout();
    let (live, empty) = (live(), WidgetSet::default());
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    let mut bad = Vec::new();
    for (w, tpl, reg) in placements() {
        let opts = Opts::defaults(w);
        for (when, iso) in INSTANTS {
            // Without data a widget says so the same way at every hour: once is enough.
            let sets: &[(&str, &WidgetSet)] = if when == "day" {
                &[("data", &live), ("none", &empty)]
            } else {
                &[("data", &live)]
            };
            for &(data, set) in sets {
                let mut m = Model::new(t(iso), &l, set);
                m.pin = Some(Screen::Custom(1));
                r.reset_min_text();
                r.render_widget(&m, &reg, w, &opts, SENTINEL);
                let at = format!("{} in {tpl}.{} ({when}, {data})", w.kind(), reg.id);
                if r.min_text_size() < 22.0 {
                    bad.push(format!("{at}: text at {}", r.min_text_size()));
                }
                if DRAWN_AS_BEFORE.contains(&(w.kind(), tpl, reg.id)) {
                    continue;
                }
                let outside = touched_outside(r.rgba(), &reg);
                if outside > 0 {
                    bad.push(format!("{at}: {outside} pixels outside"));
                }
                for b in r.drawn_boxes() {
                    if b.text.trim().is_empty() {
                        continue;
                    }
                    let inside = b.x >= reg.x - 0.5
                        && b.x + b.w <= reg.right() + 0.5
                        && b.y - 0.72 * b.size >= reg.y - 0.5
                        && b.y <= reg.bottom() + 0.5;
                    if !inside {
                        bad.push(format!(
                            "{at}: {:?} at {:.0},{:.0} ({:.0} wide, {}) leaves {},{} {}x{}",
                            b.text, b.x, b.y, b.w, b.size, reg.x, reg.y, reg.w, reg.h
                        ));
                    }
                    if b.text.contains('\u{2026}') {
                        bad.push(format!("{at}: {:?} is cut", b.text));
                    }
                }
            }
        }
    }
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} problems:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The text a widget prints reads on what it prints on, at every instant: on its own blocks,
/// and on the field of a custom screen (paper) for what it draws straight onto the field.
#[test]
fn every_widgets_text_clears_its_contrast_floor_at_four_hours() {
    let l = layout();
    let (live, empty) = (live(), WidgetSet::default());
    // Colours do not depend on the panel's size: a quarter of the pixels is as good a read.
    let mut r = Renderer::new(640, 400);
    r.record_text(true);
    let mut bad = Vec::new();
    for (w, tpl, reg) in placements() {
        let opts = Opts::defaults(w);
        for (when, iso) in INSTANTS {
            let el =
                vesper_core::astro::solar_elevation((t(iso) / 60.0).floor() * 60.0, 30.05, 31.23);
            let pal = Palette::at(el);
            for set in [&live, &empty] {
                let mut m = Model::new(t(iso), &l, set);
                m.pin = Some(Screen::Custom(1));
                r.render_widget(&m, &reg, w, &opts, pal.paper);
                for b in r.drawn_boxes() {
                    let c = b.bg.contrast(b.fg);
                    if !b.text.trim().is_empty() && c < floor_at(el) {
                        bad.push(format!(
                            "{} in {tpl}.{} at {when}: {:?} {c:.2}:1 ({:?} on {:?})",
                            w.kind(),
                            reg.id,
                            b.text,
                            b.fg,
                            b.bg
                        ));
                    }
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} problems:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The new templates as whole screens, with their default widgets, at the four instants: the
/// wall draws them, the tab names them, nothing under 22.
#[test]
fn the_new_templates_draw_as_screens() {
    let w = live();
    for tpl in ["hero", "hero-3", "grid-2x2", "board-4x2"] {
        let mut l = layout();
        l.custom[0].template = tpl.into();
        assert_eq!(vesper_core::widgets::validate(&l), Ok(()), "{tpl}");
        for (when, iso) in INSTANTS {
            let mut m = Model::new(t(iso), &l, &w);
            m.rev = 1;
            m.pin = Some(Screen::Custom(1));
            let mut r = Renderer::new(1280, 800);
            r.record_text(true);
            r.reset_min_text();
            r.render(&m);
            assert!(r.min_text_size() >= 22.0, "{tpl} at {when}");
            assert!(
                r.drawn_text().iter().any(|s| s == "TEST"),
                "{tpl}: the tab names the screen"
            );
            let boxes: Vec<&TextBox> = r.drawn_boxes().iter().collect();
            assert!(boxes.len() > 3, "{tpl} at {when} draws little: {boxes:?}");
        }
    }
}

/// The per-second layer of a clock in a new template still equals a full redraw (the clock's
/// seconds box moves with its size and place).
#[test]
fn a_clock_in_a_new_template_keeps_partial_updates_equal_to_full_redraws() {
    let w = live();
    for tpl in ["hero", "hero-3", "grid-2x2"] {
        let mut l = layout();
        l.custom[0].template = tpl.into();
        let base = t("2026-10-22T09:30:20Z");
        let mut inc = Renderer::new(1280, 800);
        for s in 0..4 {
            let mut m = Model::new(base + s as f64, &l, &w);
            m.rev = 1;
            m.pin = Some(Screen::Custom(1));
            let d = inc.render(&m);
            if s > 0 {
                assert!(!d.full, "{tpl}: second {s} should be a partial update");
            }
            let mut fresh = Renderer::new(1280, 800);
            fresh.render(&m);
            assert!(inc.rgba() == fresh.rgba(), "{tpl}: differs at +{s}s");
        }
    }
}
