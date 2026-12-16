//! Display fit (spec "display fit", 2026-11-12): the wall draws natively at any panel shape, no
//! letterbox. Every screen (the eight built-in ones and the four templates a screen can be made
//! from) at 1920x1080, 3840x2160, 1366x768, 1024x768, 2560x1080 and 1280x800, at day, dusk,
//! night and deep: no text under 22 units, every string inside its widget's region and on the
//! canvas, nothing cut short, every text pairing clear of its contrast floor, and every widget's
//! pixels inside its region. The 16:10 golden frames (tests/golden.rs) stay byte-identical.
use serde_json::Value;
use std::path::PathBuf;
use vesper_core::gfx::Stage;
use vesper_core::palette::{Palette, Rgb};
use vesper_core::scene::{Model, Renderer, Screen};
use vesper_core::widgets::{placements_on, Opts, Region};
use vesper_types::{CustomScreen, HourlyPoint, Layout, Slot, WidgetSet};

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

/// The panels the owner named: a TV at 1080p and at 4K, a cheap laptop panel, a 4:3 monitor,
/// an ultrawide, and the Pi's own 16:10.
pub const RESOLUTIONS: [(u32, u32); 6] = [
    (1920, 1080),
    (3840, 2160),
    (1366, 768),
    (1024, 768),
    (2560, 1080),
    (1280, 800),
];

/// Cairo day, dusk, night and the deep small hours (the golden instants).
const INSTANTS: [(&str, &str); 4] = [
    ("day", "2026-10-22T09:30:17Z"),
    ("dusk", "2026-10-22T14:58:41Z"),
    ("night", "2026-10-22T21:05:09Z"),
    ("deep", "2026-10-22T01:40:52Z"),
];

/// The palette's floor at this solar elevation: 4.5:1 by day and by night, 2:1 in the dusk.
fn floor_at(el: f64) -> f64 {
    let d = Palette::day_factor(el);
    if (0.02..=0.98).contains(&d) {
        2.0
    } else {
        4.5
    }
}

/// A layout with one custom screen on `template`, rotating last.
fn with_custom(template: &str) -> Layout {
    let mut l = Layout::default();
    l.custom.push(CustomScreen {
        id: "custom-1".into(),
        name: "Test".into(),
        template: template.into(),
    });
    l.rotation.push(Slot {
        screen: "custom-1".into(),
        enabled: true,
        dwell: 14,
        colour: None,
    });
    l
}

/// Every screen to check: the eight built-in ones, and a screen made from each new template.
pub fn screens() -> Vec<(String, Layout, Screen)> {
    let mut out: Vec<(String, Layout, Screen)> = Screen::ALL
        .into_iter()
        .map(|s| (s.name().to_lowercase(), Layout::default(), s))
        .collect();
    for tpl in ["hero", "hero-3", "grid-2x2", "board-4x2"] {
        out.push((tpl.to_string(), with_custom(tpl), Screen::Custom(1)));
    }
    out
}

/// Placements drawn exactly as the wall drew them before widgets, a little past their region
/// (tests/sizes.rs, `DRAWN_AS_BEFORE`): only in their native 16:10 regions.
fn drawn_as_before(kind: &str, r: &Region) -> bool {
    matches!(
        (kind, r.w, r.h),
        ("sun-arc", 720.0, 452.0) | ("weather-24h", 1240.0, 180.0)
    )
}

/// What is wrong with one whole screen's text at `scale` on a `pw` by `ph` panel.
pub fn screen_text_problems(pw: u32, ph: u32, scale: f32) -> Vec<String> {
    let w = live();
    let empty = WidgetSet::default();
    let st = Stage::of(pw, ph, scale);
    let mut r = Renderer::with_scale(pw, ph, scale);
    r.record_text(true);
    let mut bad = Vec::new();
    for (name, l, screen) in screens() {
        for (when, iso) in INSTANTS {
            let el =
                vesper_core::astro::solar_elevation((t(iso) / 60.0).floor() * 60.0, 30.05, 31.23);
            let sets: &[(&str, &WidgetSet)] = if when == "day" {
                &[("data", &w), ("none", &empty)]
            } else {
                &[("data", &w)]
            };
            for &(data, set) in sets {
                let mut m = Model::new(t(iso), &l, set);
                m.rev = 1;
                m.pin = Some(screen);
                r.reset_min_text();
                r.render(&m);
                let at = format!("{pw}x{ph} at {}% {name} ({when}, {data})", scale * 100.0);
                if r.min_text_size() < 22.0 {
                    bad.push(format!("{at}: text at {}", r.min_text_size()));
                }
                let placed = placements_on(&l, screen, st.w, st.h);
                // The frame's own words (the top bar, the tabs) never run into each other.
                let frame: Vec<_> = r
                    .drawn_boxes()
                    .iter()
                    .filter(|b| b.region.is_none() && !b.text.trim().is_empty())
                    .collect();
                for (i, a) in frame.iter().enumerate() {
                    for b in &frame[..i] {
                        let across = a.x < b.x + b.w + 6.0 && b.x < a.x + a.w + 6.0;
                        let down = a.y - 0.72 * a.size < b.y && b.y - 0.72 * b.size < a.y;
                        if across && down {
                            bad.push(format!("{at}: {:?} runs into {:?}", a.text, b.text));
                        }
                    }
                }
                for b in r.drawn_boxes() {
                    if b.text.trim().is_empty() {
                        continue;
                    }
                    if b.text.contains('\u{2026}') {
                        bad.push(format!("{at}: {:?} is cut", b.text));
                    }
                    let kind = b
                        .region
                        .and_then(|(x, y, w, h)| {
                            placed.iter().find(|p| {
                                let r = p.region;
                                (r.x, r.w) == (x, w)
                                    && ((r.y, r.h) == (y, h)
                                        || (r.after.is_some() && (r.bottom() - y - h).abs() < 0.01))
                            })
                        })
                        .map(|p| p.widget.kind())
                        .unwrap_or("");
                    // The clock's seconds, two digits in the hot red beside the hours on the
                    // yellow slab, are 4.06:1 at the brightest day: drawn so since v4 (the
                    // golden frames hold them; 72 units is large text, whose WCAG floor is 3:1).
                    let seconds = kind == "clock"
                        && b.text.len() == 2
                        && b.text.chars().all(|c| c.is_ascii_digit());
                    let c = b.bg.contrast(b.fg);
                    if c < floor_at(el) && !(seconds && c >= 3.0) {
                        bad.push(format!(
                            "{at}: [{kind}] {:?} {c:.2}:1 ({:?} on {:?})",
                            b.text, b.fg, b.bg
                        ));
                    }
                    let (top, bottom) = (b.y - 0.72 * b.size, b.y);
                    let (x0, y0, x1, y1) = match b.region {
                        Some((x, y, w, h)) => {
                            let reg = Region::new("", x, y, w, h, vesper_types::Size::L);
                            if drawn_as_before(kind, &reg) {
                                continue;
                            }
                            (x, y, x + w, y + h)
                        }
                        None => (0.0, 0.0, st.w, st.h),
                    };
                    let inside = b.x >= x0 - 0.5
                        && b.x + b.w <= x1 + 0.5
                        && top >= y0 - 0.5
                        && bottom <= y1 + 0.5;
                    if !inside {
                        bad.push(format!(
                            "{at}: [{kind}] {:?} at {:.0},{:.0} ({:.0} wide, size {}) leaves {x0:.0},{y0:.0} to {x1:.0},{y1:.0}",
                            b.text, b.x, b.y, b.w, b.size
                        ));
                    }
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    bad
}

/// A colour no widget draws.
const SENTINEL: Rgb = Rgb(1, 254, 3);

/// Pixels a widget touched outside its region (a pixel of anti-aliasing allowed at the edge).
fn touched_outside(px: &[u8], pw: u32, ph: u32, u: f32, reg: &Region) -> usize {
    let sentinel = [SENTINEL.0, SENTINEL.1, SENTINEL.2, 255];
    let x0 = (reg.x * u).floor() as i64 - 1;
    let y0 = (reg.y * u).floor() as i64 - 1;
    let x1 = ((reg.x + reg.w) * u).ceil() as i64 + 1;
    let y1 = ((reg.y + reg.h) * u).ceil() as i64 + 1;
    let mut n = 0;
    for y in 0..ph as i64 {
        for x in 0..pw as i64 {
            if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                continue;
            }
            let i = ((y * pw as i64 + x) * 4) as usize;
            if px[i..i + 4] != sentinel {
                n += 1;
            }
        }
    }
    n
}

/// What is wrong with any widget's pixels, drawn alone in its fitted region on a `pw` by `ph`
/// panel at `scale`.
pub fn widget_pixel_problems(pw: u32, ph: u32, scale: f32) -> Vec<String> {
    let (w, empty) = (live(), WidgetSet::default());
    let st = Stage::of(pw, ph, scale);
    let mut r = Renderer::with_scale(pw, ph, scale);
    let mut bad = Vec::new();
    for (name, l, screen) in screens() {
        for p in placements_on(&l, screen, st.w, st.h) {
            if drawn_as_before(p.widget.kind(), &p.region) {
                continue;
            }
            let opts: Opts = p.opts.clone();
            for (when, iso) in INSTANTS {
                let sets: &[(&str, &WidgetSet)] = if when == "day" {
                    &[("data", &w), ("none", &empty)]
                } else {
                    &[("data", &w)]
                };
                for &(data, set) in sets {
                    let mut m = Model::new(t(iso), &l, set);
                    m.pin = Some(screen);
                    r.render_widget(&m, &p.region, p.widget, &opts, SENTINEL);
                    let n = touched_outside(r.rgba(), pw, ph, st.u, &p.region);
                    if n > 0 {
                        bad.push(format!(
                            "{pw}x{ph} at {}% {name}.{} ({}) {when} {data}: {n} pixels outside {:?}",
                            scale * 100.0,
                            p.region.id,
                            p.widget.kind(),
                            (p.region.x, p.region.y, p.region.w, p.region.h)
                        ));
                    }
                }
            }
        }
    }
    bad
}

fn report(bad: Vec<String>) {
    // VESPER_FIT_DUMP=dir writes every problem out, one file per test thread.
    if let (Ok(dir), false) = (std::env::var("VESPER_FIT_DUMP"), bad.is_empty()) {
        let name = std::thread::current()
            .name()
            .unwrap_or("x")
            .replace("::", "-");
        let _ = std::fs::write(format!("{dir}/{name}.txt"), bad.join("\n"));
    }
    assert!(
        bad.is_empty(),
        "{} problems:\n{}",
        bad.len(),
        bad.iter().take(80).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn the_canvas_follows_the_panel_and_the_regions_follow_the_canvas() {
    let l = Layout::default();
    for (pw, ph) in RESOLUTIONS {
        let st = Stage::of(pw, ph, 1.0);
        let aspect = pw as f32 / ph as f32;
        if aspect >= 1.6 {
            assert_eq!(st.h, 800.0, "{pw}x{ph}");
            assert!((st.w - 800.0 * aspect).abs() < 0.01, "{pw}x{ph}: {}", st.w);
        } else {
            assert_eq!(st.w, 1280.0, "{pw}x{ph}");
            assert!((st.h - 1280.0 / aspect).abs() < 0.01, "{pw}x{ph}: {}", st.h);
        }
        for (name, l2, screen) in screens() {
            let l = if matches!(screen, Screen::Custom(_)) {
                &l2
            } else {
                &l
            };
            let placed = placements_on(l, screen, st.w, st.h);
            for (i, p) in placed.iter().enumerate() {
                let r = p.region;
                assert!(
                    r.x >= 19.99 && r.right() <= st.w - 19.99,
                    "{pw}x{ph} {name}.{}: {r:?} off the sides",
                    r.id
                );
                assert!(
                    r.y >= 87.99 && r.bottom() <= st.h - 61.99,
                    "{pw}x{ph} {name}.{}: {r:?} off the content",
                    r.id
                );
                for q in &placed[..i] {
                    let q = q.region;
                    let apart = r.x >= q.right() - 0.01
                        || q.x >= r.right() - 0.01
                        || r.y >= q.bottom() - 0.01
                        || q.y >= r.bottom() - 0.01;
                    assert!(apart, "{pw}x{ph} {name}: {} overlaps {}", r.id, q.id);
                }
            }
        }
    }
    // On 16:10 every region is exactly the template's.
    let a = vesper_core::widgets::placements(&l, Screen::Now);
    let b = placements_on(&l, Screen::Now, 1280.0, 800.0);
    for (a, b) in a.iter().zip(&b) {
        assert_eq!(a.region, b.region);
    }
    // A 16:9 TV widens every region by 1382 / 1240; a 4:3 monitor makes every one taller.
    let wide = placements_on(&l, Screen::Now, 1422.0, 800.0);
    assert!((wide[3].region.x - (20.0 + 792.0 * 1382.0 / 1240.0)).abs() < 0.01);
    assert_eq!(wide[3].region.h, 202.0);
    let tall = placements_on(&l, Screen::Now, 1280.0, 960.0);
    assert_eq!(tall[3].region.w, 448.0);
    assert!((tall[3].region.h - 202.0 * 810.0 / 650.0).abs() < 0.01);
}

/// One test per panel and text scale, so they run side by side.
macro_rules! fits {
    ($($name:ident: $w:expr, $h:expr, $scale:expr;)*) => {$(
        #[test]
        fn $name() {
            let mut bad = screen_text_problems($w, $h, $scale);
            // 3840x2160 has 1920x1080's design canvas exactly (both 16:9), so its regions are
            // the same; its widgets' pixels are checked at 1080p.
            if ($w, $h) != (3840, 2160) {
                bad.extend(widget_pixel_problems($w, $h, $scale));
            } else {
                assert_eq!(Stage::of($w, $h, $scale).w, Stage::of(1920, 1080, $scale).w);
            }
            report(bad);
        }
    )*};
}

fits! {
    fits_1920x1080_at_100: 1920, 1080, 1.0;
    fits_3840x2160_at_100: 3840, 2160, 1.0;
    fits_1366x768_at_100: 1366, 768, 1.0;
    fits_1024x768_at_100: 1024, 768, 1.0;
    fits_2560x1080_at_100: 2560, 1080, 1.0;
    fits_1280x800_at_100: 1280, 800, 1.0;
    fits_1920x1080_at_115: 1920, 1080, 1.15;
    fits_3840x2160_at_115: 3840, 2160, 1.15;
    fits_1366x768_at_115: 1366, 768, 1.15;
    fits_1024x768_at_115: 1024, 768, 1.15;
    fits_2560x1080_at_115: 2560, 1080, 1.15;
    fits_1280x800_at_115: 1280, 800, 1.15;
    fits_1920x1080_at_130: 1920, 1080, 1.3;
    fits_3840x2160_at_130: 3840, 2160, 1.3;
    fits_1366x768_at_130: 1366, 768, 1.3;
    fits_1024x768_at_130: 1024, 768, 1.3;
    fits_2560x1080_at_130: 2560, 1080, 1.3;
    fits_1280x800_at_130: 1280, 800, 1.3;
}

// Browser walls (spec "browser walls", 2026-11-13): a TV turned on its side, an iPad and a phone
// held upright, and a phone on its side. The hub draws a browser wall at the shape its window
// reports, so these shapes reach the renderer.
fits! {
    fits_portrait_1080x1920_at_100: 1080, 1920, 1.0;
    fits_portrait_768x1024_at_100: 768, 1024, 1.0;
    fits_portrait_390x844_at_100: 390, 844, 1.0;
    fits_phone_landscape_844x390_at_100: 844, 390, 1.0;
    fits_portrait_1080x1920_at_130: 1080, 1920, 1.3;
    fits_portrait_768x1024_at_130: 768, 1024, 1.3;
}
