//! Messages on the wall (W23, W24): the card fits every allowed message on every canvas the wall
//! draws on, at every text size, in the widest letters the fonts have; every line clears its
//! contrast floor at every hour; nothing is under 22 units; nothing is cut short; the clock keeps
//! ticking in the top bar; and the rotation stands still under it and resumes where it stopped.
use std::path::PathBuf;
use vesper_core::font::{drawable, Face, Fonts};
use vesper_core::gfx::Stage;
use vesper_core::palette::Palette;
use vesper_core::scene::message::{self, plan, BODY_MIN, FLOOR, PAD_X};
use vesper_core::scene::{schedule, Model, Renderer, BAR_H};
use vesper_types::{
    Layout, MessageItem, MessagesPayload, WidgetData, WidgetSet, MESSAGE_ACTIVE_MAX,
    MESSAGE_TEXT_MAX, MESSAGE_TITLE_MAX,
};

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

fn iso(secs: f64) -> String {
    chrono::DateTime::from_timestamp(secs as i64, 0)
        .unwrap()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn live() -> WidgetSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    for id in ["clock", "weather", "prayer", "events", "markets", "homelab"] {
        let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
        set.merge_json(&serde_json::from_str::<serde_json::Value>(&text).unwrap());
    }
    set
}

fn item(id: i64, text: &str, title: Option<&str>, since: f64, until: f64) -> MessageItem {
    MessageItem {
        id,
        text: text.into(),
        title: title.map(String::from),
        since: iso(since),
        until: iso(until),
    }
}

fn with(mut w: WidgetSet, items: Vec<MessageItem>, held: i64, since: Option<f64>) -> WidgetSet {
    w.messages = Some(WidgetData {
        id: "messages".into(),
        ok: true,
        updated_at: iso(since.unwrap_or(0.0)),
        source: "Vesper".into(),
        stale: false,
        error: None,
        payload: MessagesPayload {
            items,
            held_secs: held,
            held_since: since.map(iso),
        },
    });
    w
}

/// Every panel shape the other fit tests use, two small ones, and the phone shapes.
const PANELS: [(u32, u32); 13] = [
    (1920, 1080),
    (3840, 2160),
    (1366, 768),
    (1024, 768),
    (2560, 1080),
    (1280, 800),
    (800, 480),
    (640, 400),
    (1080, 1920),
    (768, 1024),
    (1200, 1600),
    (390, 844),
    (844, 390),
];
const SCALES: [f32; 3] = [1.0, 1.15, 1.3];

/// The drawable character that is widest in the card's face, and the widest whose capital is
/// drawable too (for the title, drawn in capitals).
fn widest(fonts: &mut Fonts) -> (char, char) {
    let all = drawable();
    let w = |fonts: &mut Fonts, c: char| fonts.measure(Face::Black, 100.0, 0.0, &c.to_string());
    let body = all
        .iter()
        .copied()
        .max_by(|a, b| w(fonts, *a).total_cmp(&w(fonts, *b)))
        .unwrap();
    let title = all
        .iter()
        .copied()
        .filter(|c| {
            let up: String = c.to_uppercase().collect();
            up.chars().count() == 1 && up.chars().all(vesper_core::font::can_draw)
        })
        .max_by(|a, b| {
            let up = |c: char| c.to_uppercase().next().unwrap();
            w(fonts, up(*a)).total_cmp(&w(fonts, up(*b)))
        })
        .unwrap();
    (body, title)
}

/// The hardest messages the hub accepts: the widest letter 140 times with no space, the same in
/// words of every length a line may have to break, and an ordinary sentence of 140 characters.
fn extremes(fonts: &mut Fonts) -> Vec<(String, String)> {
    let (b, tl) = widest(fonts);
    let mut out = Vec::new();
    out.push(("one word".into(), b.to_string().repeat(MESSAGE_TEXT_MAX)));
    for n in [3, 7, 12, 20, 34, 69] {
        let mut s = String::new();
        while s.chars().count() + n < MESSAGE_TEXT_MAX {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(&b.to_string().repeat(n));
        }
        let room = MESSAGE_TEXT_MAX - s.chars().count();
        if room > 1 {
            s.push(' ');
            s.push_str(&b.to_string().repeat(room - 1));
        }
        assert!(s.chars().count() <= MESSAGE_TEXT_MAX);
        out.push((format!("words of {n}"), s));
    }
    let sentence = "The washing machine has finished, the bread is out of the oven and \
                    everyone should come down for dinner before the food gets cold, thank you";
    assert_eq!(sentence.chars().count(), MESSAGE_TEXT_MAX);
    out.push(("sentence".into(), sentence.into()));
    out.push(("short".into(), "Dinner's ready".into()));
    let _ = tl;
    out
}

fn titles(fonts: &mut Fonts) -> Vec<Option<String>> {
    let (_, tl) = widest(fonts);
    vec![
        None,
        Some(tl.to_string().repeat(MESSAGE_TITLE_MAX)),
        Some(format!(
            "{} {}",
            tl.to_string().repeat(15),
            tl.to_string().repeat(16)
        )),
        Some("Kitchen".into()),
    ]
}

/// The canvas, in design units, of every panel at every text size: the smallest is 16:10 at
/// 130%, 985 by 615.
#[test]
fn the_smallest_canvas_is_sixteen_by_ten_at_the_largest_text() {
    let mut least = (f32::MAX, f32::MAX);
    for (pw, ph) in PANELS {
        for s in SCALES {
            let st = Stage::of(pw, ph, s);
            least = (least.0.min(st.w), least.1.min(st.h));
        }
    }
    assert!((least.0 - 1280.0 / 1.3).abs() < 0.5, "{least:?}");
    assert!((least.1 - 800.0 / 1.3).abs() < 0.5, "{least:?}");
}

/// Every allowed message, at every panel and text size, day and night: on the canvas, under the
/// top bar, whole (no letter dropped, no ellipsis), no line over another, the text never under
/// `BODY_MIN` unless a single word is wider than the line, nothing under 22, every pairing clear.
#[test]
fn every_allowed_message_fits_every_wall() {
    let mut fonts = Fonts::new();
    let bodies = extremes(&mut fonts);
    let heads = titles(&mut fonts);
    let mut bad = Vec::new();
    let mut least_body = f32::MAX;
    for (pw, ph) in PANELS {
        for scale in SCALES {
            let st = Stage::of(pw, ph, scale);
            for el in [90.0, -90.0] {
                let p = Palette::at(el);
                for (name, text) in &bodies {
                    for title in &heads {
                        for more in [0, MESSAGE_ACTIVE_MAX - 1] {
                            let it = item(1, text, title.as_deref(), 0.0, 60.0);
                            let lines = plan(&it, more, &p, &mut fonts, st.w, st.h);
                            let at = format!(
                                "{pw}x{ph}@{scale} {name} title={} more={more}",
                                title.is_some()
                            );
                            // Each part's lines: the top of the first's accents, the bottom of the
                            // last's descenders. Parts in order, never over one another.
                            let mut parts: Vec<(u8, f32, f32)> = Vec::new();
                            let mut prev_y = f32::MIN;
                            let mut body = String::new();
                            let mut title_drawn = String::new();
                            for l in &lines {
                                let w = fonts.measure(l.face, l.size, l.track, &l.text);
                                let (top, bottom) = (l.y - 0.95 * l.size, l.y + 0.25 * l.size);
                                if l.size < FLOOR {
                                    bad.push(format!("{at}: {:?} at {}", l.text, l.size));
                                }
                                if l.x < PAD_X - 0.01 || l.x + w > st.w - PAD_X + 0.5 {
                                    bad.push(format!(
                                        "{at}: {:?} runs off ({} + {w} of {})",
                                        l.text, l.x, st.w
                                    ));
                                }
                                if l.y < prev_y + l.size {
                                    bad.push(format!(
                                        "{at}: {:?} too close to the line above",
                                        l.text
                                    ));
                                }
                                prev_y = l.y;
                                let part = match (l.face, l.track == 0.0) {
                                    (Face::Black, false) => 0,
                                    (Face::Black, true) => 1,
                                    _ => 2,
                                };
                                match parts.last_mut() {
                                    Some(p) if p.0 == part => p.2 = bottom,
                                    _ => parts.push((part, top, bottom)),
                                }
                                let c = l.bg.contrast(l.fg);
                                if c < 4.5 {
                                    bad.push(format!("{at}: {:?} {c:.2}:1", l.text));
                                }
                                if l.text.contains('…')
                                    && !text.contains('…')
                                    && !title.as_deref().is_some_and(|t| t.contains('…'))
                                {
                                    bad.push(format!("{at}: {:?} cut short", l.text));
                                }
                                match l.face {
                                    Face::Black if l.track == 0.0 => {
                                        least_body = least_body.min(l.size);
                                        body.push_str(&l.text.replace(' ', ""));
                                    }
                                    Face::Black => title_drawn.push_str(&l.text.replace(' ', "")),
                                    _ => assert_eq!(l.text, message::more_words(more)),
                                }
                            }
                            let mut above = BAR_H;
                            for (part, top, bottom) in &parts {
                                if *top < above - 0.01 || *bottom > st.h + 0.01 {
                                    bad.push(format!("{at}: part {part} at {top}..{bottom}, after {above}, of {}", st.h));
                                }
                                above = *bottom;
                            }
                            if body != text.replace(' ', "") {
                                bad.push(format!("{at}: the text drawn is not the text sent"));
                            }
                            if let Some(tt) = title {
                                if title_drawn != tt.to_uppercase().replace(' ', "") {
                                    bad.push(format!(
                                        "{at}: the title drawn is not the title sent"
                                    ));
                                }
                            }
                            let one_word = text.split(' ').any(|w| {
                                fonts.measure(Face::Black, BODY_MIN, 0.0, w) > st.w - 2.0 * PAD_X
                            });
                            let smallest = lines
                                .iter()
                                .filter(|l| l.face == Face::Black && l.track == 0.0)
                                .map(|l| l.size)
                                .fold(f32::MAX, f32::min);
                            if smallest < BODY_MIN && !one_word {
                                bad.push(format!("{at}: text at {smallest} with no word too wide"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} problems, first: {:#?}",
        bad.len(),
        &bad[..bad.len().min(12)]
    );
    assert!(least_body >= FLOOR, "{least_body}");
}

/// A short message is big: signage, not a notification.
#[test]
fn a_short_message_is_drawn_huge() {
    let mut fonts = Fonts::new();
    let it = item(1, "Dinner's ready", None, 0.0, 60.0);
    let lines = plan(&it, 0, &Palette::signal(), &mut fonts, 1280.0, 800.0);
    assert!(lines.iter().all(|l| l.size >= 150.0), "{lines:#?}");
}

/// Every line of the card clears the wall's text floor at every hour (4.5:1 by day and night,
/// 2:1 in the short dusk crossfade, as `every_text_pairing_clears_its_floor_at_every_hour`).
#[test]
fn the_card_clears_its_contrast_floor_at_every_hour() {
    let mut fonts = Fonts::new();
    let it = item(1, "Dinner's ready", Some("Kitchen"), 0.0, 60.0);
    for el in -90..=90 {
        let p = Palette::at(el as f64);
        let d = Palette::day_factor(el as f64);
        let floor = if (0.02..=0.98).contains(&d) { 2.0 } else { 4.5 };
        for l in plan(&it, 3, &p, &mut fonts, 1280.0, 800.0) {
            let c = l.bg.contrast(l.fg);
            assert!(c >= floor, "{el}: {:?} {c:.2}:1 under {floor}", l.text);
        }
    }
}

fn render(w: &WidgetSet, now: f64, pw: u32, ph: u32, scale: f32) -> Renderer {
    let layout = Layout::default();
    let mut m = Model::new(now, &layout, w);
    m.rev = 1;
    m.wall = Some("Kitchen");
    let mut r = Renderer::with_scale(pw, ph, scale);
    r.record_text(true);
    r.render(&m);
    r
}

/// Drawn for real at the hardest sizes: the strings and sizes are the plan's, the top bar and its
/// clock are there, nothing of the screen under it is, and nothing is under 22 units.
#[test]
fn the_card_is_drawn_over_the_screen_with_the_clock_ticking() {
    let now = t("2026-10-22T09:30:17Z");
    let mut fonts = Fonts::new();
    let (wide, _) = widest(&mut fonts);
    let long = wide.to_string().repeat(MESSAGE_TEXT_MAX);
    for (pw, ph, scale) in [
        (1280, 800, 1.3),
        (390, 844, 1.3),
        (3840, 2160, 1.0),
        (800, 480, 1.15),
    ] {
        for text in ["Dinner's ready", long.as_str()] {
            let w = with(
                live(),
                vec![item(1, text, Some("Kitchen"), now - 5.0, now + 55.0)],
                0,
                Some(now - 5.0),
            );
            let r = render(&w, now, pw, ph, scale);
            let drawn = r.drawn_text().join("\n");
            assert!(drawn.contains("KITCHEN"), "{pw}x{ph}: {drawn}");
            assert!(drawn.contains("12:30"), "the clock: {drawn}");
            assert!(
                !drawn.contains("PRAYER") && !drawn.contains("WEATHER"),
                "{drawn}"
            );
            assert!(
                r.min_text_size() >= FLOOR,
                "{pw}x{ph}@{scale}: {}",
                r.min_text_size()
            );
            let st = Stage::of(pw, ph, scale);
            let it = item(1, text, Some("Kitchen"), 0.0, 60.0);
            let want = plan(&it, 0, &Palette::signal(), &mut fonts, st.w, st.h);
            for l in &want {
                let b = r
                    .drawn_boxes()
                    .iter()
                    .find(|b| b.text == l.text && (b.y - l.y).abs() < 0.01)
                    .unwrap_or_else(|| panic!("{pw}x{ph}: {:?} not drawn", l.text));
                assert!(
                    b.x >= 0.0 && b.x + b.w <= st.w,
                    "{pw}x{ph}: {:?} off the canvas",
                    l.text
                );
            }
        }
    }
}

/// The frame under a message changes once a second only in the clock, and a partial update
/// equals drawing the frame afresh.
#[test]
fn a_second_under_a_message_redraws_only_the_clock() {
    let now = t("2026-10-22T09:30:17Z");
    let w = with(
        live(),
        vec![item(1, "Hi", None, now - 5.0, now + 55.0)],
        0,
        Some(now - 5.0),
    );
    let layout = Layout::default();
    let mut m = Model::new(now, &layout, &w);
    m.rev = 1;
    let mut r = Renderer::new(1280, 800);
    r.render(&m);
    m.now = now + 1.0;
    let d = r.render(&m);
    assert!(!d.full, "a partial update");
    let fresh = render(&w, now + 1.0, 1280, 800, 1.0);
    assert!(r.rgba() == fresh.rgba(), "partial equals full");
}

/// The message ends on the wall's own clock, to the second, before the hub's next answer: the
/// screen it covered comes back at once.
#[test]
fn the_card_goes_when_its_time_is_up_without_a_poll() {
    let now = t("2026-10-22T09:30:17Z");
    let w = with(
        live(),
        vec![item(1, "Hi", None, now - 5.0, now + 3.0)],
        0,
        Some(now - 5.0),
    );
    let layout = Layout::default();
    let mut m = Model::new(now, &layout, &w);
    m.rev = 1;
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.render(&m);
    assert!(r.drawn_text().iter().any(|s| s == "Hi"));
    m.now = now + 3.0;
    let d = r.render(&m);
    assert!(d.full);
    assert!(!r.drawn_text().iter().any(|s| s == "Hi"));
}

/// The rotation stands still while a message is up: the screen and how far into it the wall was
/// when the message came are where it goes on from when the last one ends.
#[test]
fn the_rotation_resumes_exactly_where_it_was() {
    let layout = Layout::default();
    let base = live();
    // The hub stamps a message to the second.
    let came = t("2026-10-22T09:30:17Z");
    let before = schedule(&Model::new(came, &layout, &base));
    // Two overlapping messages: 90 s and 120 s from 20 s in.
    let w = with(
        base.clone(),
        vec![
            item(2, "Second", None, came + 20.0, came + 140.0),
            item(1, "First", None, came, came + 90.0),
        ],
        0,
        Some(came),
    );
    for under in [0.0, 30.0, 89.0, 139.0] {
        let s = schedule(&Model::new(came + under, &layout, &w));
        assert_eq!(
            (s.screen, s.index),
            (before.screen, before.index),
            "{under}"
        );
        assert!(
            (s.phase - before.phase).abs() < 1e-6,
            "{under}: {} {}",
            s.phase,
            before.phase
        );
    }
    let after = schedule(&Model::new(came + 140.0 + 2.5, &layout, &w));
    assert_eq!((after.screen, after.index), (before.screen, before.index));
    assert!((after.phase - (before.phase + 2.5)).abs() < 1e-6);
    // Once the hub folds the 140 s in, the same.
    let folded = with(base, vec![], 140, None);
    let again = schedule(&Model::new(came + 142.5, &layout, &folded));
    assert_eq!((again.screen, again.index), (after.screen, after.index));
    assert!((again.phase - after.phase).abs() < 1e-6);
}

/// A card the hub puts up (Identify, the claim code) wins over a message.
#[test]
fn a_card_wins_over_a_message() {
    let now = t("2026-10-22T09:30:17Z");
    let w = with(
        live(),
        vec![item(1, "Hi", None, now - 5.0, now + 55.0)],
        0,
        Some(now - 5.0),
    );
    let layout = Layout::default();
    let mut m = Model::new(now, &layout, &w);
    m.card = Some(vesper_core::scene::Card::Identify { name: "Kitchen" });
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.render(&m);
    assert!(!r.drawn_text().iter().any(|s| s == "Hi"));
}
