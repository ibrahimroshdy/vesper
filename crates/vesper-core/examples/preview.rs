//! Render the wall to a PNG from recorded payloads.
//!
//!   cargo run -p vesper-core --release --example preview -- out.png \
//!       [--screen now|homelab|world|sky|weather|ahead] [--at ISO] [--size 1680x1050] \
//!       [--phase SECONDS_INTO_THE_SCREEN] [--offline] [--empty] [--layout LAYOUT.json] \
//!       [--claim CODE [--panel URL]] [--scale 100|115|130] [--data WIDGETS.json]
//!
//! `--data` merges more widget data over the recorded payloads: one widget object or an array,
//! as `/api/v1/widgets` serves them (a `holidays` list, say).
//! `--screen` pins that screen at rest. With `--phase` too, the screen is shown that many
//! seconds into its turn in the rotation (0.45 is mid-slide, 1.5 is mid entrance). `--claim`
//! shows the claim card a waiting wall shows instead of its screens: with `--panel` (the panel's
//! address, as `VESPER_PANEL_URL`) the code, the address and a QR; without it the code alone.
use std::path::PathBuf;
use vesper_core::scene::{rotation, schedule, Card, Link, Model, Renderer, Screen};
use vesper_types::{HourlyPoint, Layout, WidgetSet};

pub fn load(dir: &std::path::Path, set: &mut WidgetSet) {
    for id in [
        "clock", "host", "weather", "prayer", "events", "markets", "homelab", "cluster",
    ] {
        let path = dir.join(format!("{id}.json"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        set.merge_json(&v);
    }
    // A real Gatus capture, when there is one, replaces the v1 labelled-empty homelab fixture.
    if let Ok(text) = std::fs::read_to_string(dir.join("homelab-gatus.json")) {
        set.merge_json(&serde_json::from_str::<serde_json::Value>(&text).unwrap());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args
        .first()
        .cloned()
        .unwrap_or_else(|| "preview.png".into());
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let at = flag("--at").unwrap_or_else(|| "2026-10-22T09:30:00Z".into());
    let (w, h) = flag("--size")
        .and_then(|s| {
            s.split_once('x')
                .map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))
        })
        .unwrap_or((1680u32, 1050u32));
    let mut now = vesper_core::timez::parse_iso(&at).expect("--at must be RFC 3339");

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    if !args.contains(&"--empty".to_string()) {
        load(&dir, &mut set);
        if let Some(wx) = set.weather.as_mut() {
            wx.payload.is_day = vesper_core::astro::solar_elevation(now, 30.05, 31.23) > 0.0;
            if wx.payload.hourly.is_none() {
                wx.payload.hourly = Some(
                    (0..24)
                        .map(|i| HourlyPoint {
                            time: format!("2026-10-22T{:02}:00", (9 + i) % 24),
                            temperature_c: 22.0
                                + 6.0 * (((i as f64 + 20.0) / 24.0) * std::f64::consts::TAU).sin(),
                            weather_code: None,
                        })
                        .collect(),
                );
                wx.payload.high_c = Some(28.0);
                wx.payload.low_c = Some(17.0);
            }
        }
    }
    if let Some(p) = flag("--data") {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap())
            .expect("--data wants widget JSON");
        set.merge_json(&v);
    }
    let mut cfg: Layout = match flag("--layout") {
        Some(p) => serde_json::from_str(&std::fs::read_to_string(&p).unwrap())
            .expect("--layout wants a Layout as JSON"),
        None => Layout::default(),
    };
    if let Err(e) = cfg.validate() {
        eprintln!("warning: the layout would be rejected: {e}");
    }
    if let Some(t) = flag("--theme") {
        cfg.theme = vesper_core::palette::Theme::parse(&t)
            .expect("--theme wants auto|day|night|deep")
            .into();
    }
    let screen = flag("--screen").map(|s| Screen::parse(&s).expect("unknown --screen"));
    let phase: Option<f64> = flag("--phase").map(|p| p.parse().unwrap());
    let mut pin = screen;
    if let (Some(s), Some(ph)) = (screen, phase) {
        // Walk forward to the start of a turn of `s`, and stand `ph` seconds into it.
        assert!(
            rotation(&set, &cfg).contains(&s),
            "that screen is not in the rotation"
        );
        let mut t = now.floor();
        loop {
            let sch = schedule(&Model::new(t, &cfg, &set));
            if sch.screen == s && sch.phase < 1.0 {
                now = t - sch.phase + ph;
                break;
            }
            t += 1.0;
        }
        pin = None;
    }
    let link = if args.contains(&"--offline".to_string()) {
        Link::Offline {
            last_ok: Some(now - 900.0),
        }
    } else {
        Link::Live
    };
    let scale = flag("--scale").map_or(1.0, |s| s.parse::<f32>().unwrap() / 100.0);
    let mut r = Renderer::with_scale(w, h, scale);
    let mut m = Model::new(now, &cfg, &set);
    m.link = link;
    m.endpoint = "http://localhost:7900";
    m.pin = pin;
    let (claim, panel) = (flag("--claim"), flag("--panel"));
    m.card = claim.as_deref().map(|code| Card::Claim {
        code,
        panel: panel.as_deref(),
    });
    let t = std::time::Instant::now();
    let d = r.render(&m);
    eprintln!("rendered {w}x{h} in {:?} ({:?})", t.elapsed(), d.full);
    std::fs::write(&out, r.png().unwrap()).unwrap();
}
