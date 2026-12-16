//! Frame-time bench: a full screen, a per-second tick, and a slide frame.
use std::path::PathBuf;
use std::time::Instant;
use vesper_core::scene::{Model, Renderer, DEFAULT_DWELL};
use vesper_types::Layout;
use vesper_types::WidgetSet;

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    for id in [
        "clock", "host", "weather", "prayer", "events", "markets", "homelab", "cluster",
    ] {
        if let Ok(t) = std::fs::read_to_string(dir.join(format!("{id}.json"))) {
            set.merge_json(&serde_json::from_str::<serde_json::Value>(&t).unwrap());
        }
    }
    let cfg = Layout::default();
    let mut r = Renderer::new(1680, 1050);
    let t0 = vesper_core::timez::parse_iso("2026-10-22T09:30:00Z").unwrap();
    let mut full = Vec::new();
    let mut part = Vec::new();
    let mut slide = Vec::new();
    for slot in 0..8 {
        let base = ((t0 / DEFAULT_DWELL).floor() + slot as f64) * DEFAULT_DWELL;
        for (ph, bucket) in [(0.3, 0), (0.6, 0), (3.0, 1), (4.0, 2), (5.0, 2), (6.0, 2)] {
            let mut m = Model::new(base + ph, &cfg, &set);
            m.rev = 1;
            let t = Instant::now();
            let d = r.render(&m);
            let e = t.elapsed();
            match (bucket, d.full) {
                (0, _) => slide.push(e),
                (_, true) => full.push(e),
                _ => part.push(e),
            }
        }
    }
    let avg = |v: &Vec<std::time::Duration>| {
        if v.is_empty() {
            std::time::Duration::ZERO
        } else {
            v.iter().sum::<std::time::Duration>() / v.len() as u32
        }
    };
    println!("slide frame  avg {:?} over {}", avg(&slide), slide.len());
    println!("full screen  avg {:?} over {}", avg(&full), full.len());
    println!("seconds tick avg {:?} over {}", avg(&part), part.len());
}
