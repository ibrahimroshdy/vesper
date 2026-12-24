//! Browser screens (spec "browser screens", 2026-11-13): a browser at `/display` is drawn at the shape
//! its window reports, so an iPad or a phone held upright, or a TV turned on its side, reaches
//! the renderer as a tall panel. The pages are checked at those shapes in tests/display_fit.rs;
//! here the cards a browser screen shows (the claim card above all: it is the first thing a new
//! page shows) keep the low-vision rule, stay on the canvas, and their QR still scans.
use vesper_core::scene::{claim_url, Card, Model, Renderer};
use vesper_types::{Layout, WidgetSet};

/// A TV on its side, an iPad upright (CSS pixels and its 2x pixels inside the hub's upright
/// cap), a phone upright, and a phone on its side.
const SHAPES: [(u32, u32); 5] = [
    (1080, 1920),
    (768, 1024),
    (1200, 1600),
    (390, 844),
    (844, 390),
];

/// The panel's address as an owner sets `VESPER_PANEL_URL`.
const PANEL: &str = "https://vesper.example.com";

const INSTANTS: [&str; 2] = ["2026-10-22T09:30:17Z", "2026-10-22T21:05:09Z"];

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

fn cards() -> Vec<Card<'static>> {
    vec![
        Card::Claim {
            code: "KQ7DXM",
            panel: Some(PANEL),
        },
        Card::Claim {
            code: "WWWWWW",
            panel: Some(PANEL),
        },
        Card::Claim {
            code: "KQ7DXM",
            panel: None,
        },
        Card::Identify { name: "Kitchen" },
        Card::Identify {
            name: "The big screen in the living room by the window, the one Mum looks at",
        },
        Card::Seeking {
            hub: "http://192.168.1.21:30790",
        },
    ]
}

fn draw(card: Card, pw: u32, ph: u32, iso: &str) -> Renderer {
    let (cfg, w) = (Layout::default(), WidgetSet::default());
    let mut m = Model::new(t(iso), &cfg, &w);
    m.card = Some(card);
    let mut r = Renderer::new(pw, ph);
    r.record_text(true);
    r.reset_min_text();
    r.render(&m);
    r
}

fn scan(r: &Renderer) -> Vec<String> {
    let (w, h) = r.size();
    let px = r.rgba();
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w as usize, h as usize, |x, y| {
        let i = (y * w as usize + x) * 4;
        ((px[i] as u32 * 299 + px[i + 1] as u32 * 587 + px[i + 2] as u32 * 114) / 1000) as u8
    });
    img.detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok().map(|(_, s)| s))
        .collect()
}

#[test]
fn every_card_keeps_its_text_at_22_and_on_the_canvas_at_tall_shapes() {
    let mut bad = Vec::new();
    for (pw, ph) in SHAPES {
        let st = vesper_core::gfx::Stage::of(pw, ph, 1.0);
        for card in cards() {
            for iso in INSTANTS {
                let r = draw(card, pw, ph, iso);
                if r.min_text_size() < 22.0 {
                    bad.push(format!(
                        "{card:?} at {pw}x{ph}: text at {}",
                        r.min_text_size()
                    ));
                }
                for b in r.drawn_boxes() {
                    if b.text.trim().is_empty() {
                        continue;
                    }
                    if b.text.contains('\u{2026}') {
                        bad.push(format!("{card:?} at {pw}x{ph}: {:?} is cut", b.text));
                    }
                    let top = b.y - 0.72 * b.size;
                    let inside =
                        b.x >= -0.5 && b.x + b.w <= st.w + 0.5 && top >= -0.5 && b.y <= st.h + 0.5;
                    if !inside {
                        bad.push(format!(
                            "{card:?} at {pw}x{ph}: {:?} at {:.0},{:.0} ({:.0} wide) leaves the {:.0} by {:.0} canvas",
                            b.text, b.x, b.y, b.w, st.w, st.h
                        ));
                    }
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_claim_card_qr_scans_at_tall_shapes() {
    for (pw, ph) in SHAPES {
        for iso in INSTANTS {
            let card = Card::Claim {
                code: "KQ7DXM",
                panel: Some(PANEL),
            };
            let r = draw(card, pw, ph, iso);
            assert_eq!(
                scan(&r),
                vec![claim_url(PANEL, "KQ7DXM")],
                "{pw}x{ph} at {iso}"
            );
        }
    }
}
