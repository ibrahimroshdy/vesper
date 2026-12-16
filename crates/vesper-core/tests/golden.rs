//! Golden frames: the wall's pixels, hashed, for every screen at several instants and through the
//! rotation. The hashes in `golden/frames.txt` were captured from the renderer before layouts
//! existed, so `Layout::default()` is proved to draw exactly the wall it replaced. Since decision
//! W13 (2026-11-13) the default top bar has the date beside the clock ("Thu 22 October"), so all
//! 70 frames were re-blessed then; nothing below the bar moved. The ten `calendar/` frames came
//! with the hub's calendar feeds (W17 to W21) and draw a calendar of their own; the 70 did not move.
//! The six `message/` frames came with messages (W23): the card over the default wall, day and
//! night; nothing else moved. The six `photo/` frames came with photos (W29 to W33): a photo screen
//! filled by day and by night, with its date, a photo whole on black, a photo still on its way,
//! and no photos at all; nothing else moved.
//!
//! Pixels are hashed per platform: tiny-skia's SIMD paths and the system maths library may differ
//! by a bit between an arm64 Mac and an amd64 runner, so each platform keeps its own file
//! (`golden/frames.<arch>-<os>.txt`). A platform with no file says so and passes; bless it there.
//!
//! A deliberate visual change re-blesses them: `VESPER_BLESS=1 cargo test -p vesper-core --test golden`.
use std::collections::BTreeMap;
use std::path::PathBuf;
use vesper_core::photo::Photo;
use vesper_core::scene::{rotation, Link, Model, Renderer, Screen, DEFAULT_DWELL};
use vesper_types::{HourlyPoint, Layout, WidgetSet};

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
        set.merge_json(&serde_json::from_str::<serde_json::Value>(&text).unwrap());
    }
    // The recorded weather has no forecast; give it one so the hourly bars and high / low print.
    let wx = set.weather.as_mut().unwrap();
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
    wx.payload.high_c = Some(28.4);
    wx.payload.low_c = Some(16.6);
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

/// FNV-1a, 64 bit: no dependency, stable across platforms.
fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Cairo noon, dusk, midnight and the deep small hours, all on 2026-10-22.
const INSTANTS: [(&str, &str); 4] = [
    ("noon", "2026-10-22T09:30:17Z"),
    ("dusk", "2026-10-22T14:58:41Z"),
    ("midnight", "2026-10-22T21:05:09Z"),
    ("deep", "2026-10-22T01:40:52Z"),
];

fn frame(cfg: &Layout, w: &WidgetSet, f: impl FnOnce(&mut Model)) -> String {
    let mut m = Model::new(0.0, cfg, w);
    m.rev = 1;
    m.endpoint = "http://localhost:7900";
    f(&mut m);
    // A fresh renderer per frame: no timing history, so the entrance animation always runs.
    let mut r = Renderer::new(1280, 800);
    r.render(&m);
    fnv(r.rgba())
}

fn frames() -> BTreeMap<String, String> {
    let cfg = Layout::default();
    let w = live();
    let empty = WidgetSet::default();
    let mut out = BTreeMap::new();
    // Every screen at rest, at every instant.
    for (name, iso) in INSTANTS {
        for s in Screen::ALL {
            let key = format!("pinned/{name}/{}", s.name().to_lowercase());
            out.insert(
                key,
                frame(&cfg, &w, |m| {
                    m.now = t(iso);
                    m.pin = Some(s);
                }),
            );
        }
    }
    // Through one whole rotation: mid-slide, mid-entrance and at rest in every slot.
    let list = rotation(&w, &cfg);
    let base = (t("2026-10-22T09:30:00Z") / DEFAULT_DWELL).floor() * DEFAULT_DWELL;
    for i in 0..list.len() {
        for ph in [0.45, 1.5, 6.0] {
            let now = base + i as f64 * DEFAULT_DWELL + ph;
            out.insert(
                format!("rotation/{i}/{ph}"),
                frame(&cfg, &w, |m| m.now = now),
            );
        }
    }
    // A bad homelab: HOMELAB comes round after every screen.
    let mut bad = w.clone();
    let mut hl = bad.homelab.clone().unwrap();
    hl.payload.checks[0].status = "DOWN".into();
    bad.homelab = Some(hl);
    for i in 0..4 {
        let now = base + i as f64 * DEFAULT_DWELL + 6.0;
        out.insert(format!("bad/{i}"), frame(&cfg, &bad, |m| m.now = now));
    }
    // Offline with data, offline with nothing, and nothing at all.
    let noon = t(INSTANTS[0].1);
    out.insert(
        "offline/data".into(),
        frame(&cfg, &w, |m| {
            m.now = noon;
            m.link = Link::Offline {
                last_ok: Some(noon - 600.0),
            };
        }),
    );
    out.insert(
        "offline/empty".into(),
        frame(&cfg, &empty, |m| {
            m.now = noon;
            m.link = Link::Offline { last_ok: None };
        }),
    );
    // The hub's calendar feeds (W17 to W21): AHEAD with markers, end times and what is under
    // way; the Agenda over the whole content, in a grid block (L) and in a card (M) beside a
    // countdown. A calendar of its own, so every frame above is untouched.
    let mut cal = w.clone();
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/calendar/widget.json"),
    )
    .unwrap();
    cal.merge_json(&serde_json::from_str::<serde_json::Value>(&text).unwrap());
    let agenda = agenda_layout();
    for (name, iso) in INSTANTS {
        out.insert(
            format!("calendar/{name}/ahead"),
            frame(&cfg, &cal, |m| {
                m.now = t(iso);
                m.pin = Some(Screen::Ahead);
            }),
        );
        out.insert(
            format!("calendar/{name}/agenda-hero"),
            frame(&agenda, &cal, |m| {
                m.now = t(iso);
                m.pin = Some(Screen::Custom(1));
            }),
        );
    }
    for (key, screen) in [
        ("calendar/noon/agenda-m", Screen::Custom(2)),
        ("calendar/noon/agenda-l", Screen::Custom(3)),
    ] {
        out.insert(
            key.into(),
            frame(&agenda, &cal, |m| {
                m.now = noon;
                m.pin = Some(screen);
            }),
        );
    }
    // Messages (W23): a short one, the longest the hub takes with the longest title, one with a
    // title and three more up, by day and by night.
    for (name, iso) in [INSTANTS[0], INSTANTS[2]] {
        let now = t(iso);
        let msg = |text: &str, title: Option<&str>, more: usize| {
            let at = |s: f64| {
                chrono::DateTime::from_timestamp(s as i64, 0)
                    .unwrap()
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
            };
            let mut items = vec![vesper_types::MessageItem {
                id: 10,
                text: text.into(),
                title: title.map(String::from),
                since: at(now - 20.0),
                until: at(now + 40.0),
            }];
            for i in 0..more {
                items.push(vesper_types::MessageItem {
                    id: i as i64 + 1,
                    text: "Earlier".into(),
                    title: None,
                    since: at(now - 30.0 - i as f64),
                    until: at(now + 300.0),
                });
            }
            let mut set = w.clone();
            set.messages = Some(vesper_types::WidgetData::ok(
                "messages",
                "Vesper",
                &at(now - 30.0),
                vesper_types::MessagesPayload {
                    items,
                    held_secs: 0,
                    held_since: Some(at(now - 30.0)),
                },
            ));
            set
        };
        let longest = "The washing machine has finished, the bread is out of the oven and \
                       everyone should come down for dinner before the food gets cold, thank you";
        for (key, set) in [
            ("short", msg("Dinner's ready", None, 0)),
            (
                "longest",
                msg(longest, Some("Upstairs and downstairs, please!"), 0),
            ),
            ("title-more", msg("The car is charged", Some("Garage"), 3)),
        ] {
            out.insert(
                format!("message/{name}/{key}"),
                frame(&cfg, &set, |m| {
                    m.now = now;
                    m.wall = Some("Kitchen");
                }),
            );
        }
    }
    // Photos (W29 to W33): synthetic gradients, every pixel known.
    let photos_layout = photos_layout();
    let mut with_photos = w.clone();
    with_photos.merge_json(&serde_json::json!({
        "id": "photos", "ok": true, "updatedAt": "2026-10-22T09:00:00.000Z", "source": "Folder",
        "stale": false, "payload": {"count": 2, "sources": [], "cacheUsed": 0, "cacheCap": 0}
    }));
    let wide = gradient(160, 84, Some("2024-05-12"));
    let tall = gradient(90, 120, None);
    let one = Screen::from_id("custom-1").unwrap();
    let dated = Screen::from_id("custom-2").unwrap();
    let cases: [(&str, &str, Screen, &WidgetSet, Option<&Photo>); 6] = [
        (
            "photo/noon/filled",
            "2026-10-22T09:30:17Z",
            one,
            &with_photos,
            Some(&wide),
        ),
        (
            "photo/midnight/filled",
            "2026-10-22T21:05:09Z",
            one,
            &with_photos,
            Some(&wide),
        ),
        (
            "photo/noon/caption",
            "2026-10-22T09:30:17Z",
            dated,
            &with_photos,
            Some(&wide),
        ),
        (
            "photo/noon/whole",
            "2026-10-22T09:30:17Z",
            one,
            &with_photos,
            Some(&tall),
        ),
        (
            "photo/noon/on-its-way",
            "2026-10-22T09:30:17Z",
            one,
            &with_photos,
            None,
        ),
        ("photo/noon/none", "2026-10-22T09:30:17Z", one, &w, None),
    ];
    for (key, iso, screen, set, photo) in cases {
        let list: Vec<Photo> = photo.into_iter().cloned().collect();
        let mut m = Model::new(t(iso), &photos_layout, set);
        (m.rev, m.endpoint, m.pin, m.photos) = (1, "http://localhost:7900", Some(screen), &list);
        let mut r = Renderer::new(1280, 800);
        r.render(&m);
        out.insert(key.to_string(), fnv(r.rgba()));
    }
    for s in Screen::ALL {
        out.insert(
            format!("empty/{}", s.name().to_lowercase()),
            frame(&cfg, &empty, |m| {
                m.now = noon;
                m.pin = Some(s);
            }),
        );
    }
    out
}

/// A photo screen, and one that writes the day each photo was taken under it.
fn photos_layout() -> Layout {
    serde_json::from_value(serde_json::json!({
        "custom": [
            {"id": "custom-1", "name": "Photos", "template": "photos"},
            {"id": "custom-2", "name": "Dated", "template": "photos"}
        ],
        "screens": {
            "custom-2": {"regions": {"photo": {"kind": "photo", "options": {"caption": true}}}}
        }
    }))
    .unwrap()
}

/// A photo of `w` by `h` pixels whose colour runs red across and green down (blue fixed), for
/// any visit.
fn gradient(w: u32, h: u32, taken: Option<&str>) -> Photo {
    let rgb: Vec<u8> = (0..h)
        .flat_map(|y| (0..w).flat_map(move |x| [(x * 255 / w) as u8, (y * 255 / h) as u8, 96]))
        .collect();
    Photo {
        rgb: rgb.into(),
        taken: taken.map(String::from),
        ..Photo::solid(vesper_core::photo::ANY, w, h, [0, 0, 0])
    }
}

/// Three custom screens holding the Agenda: over the whole content (Hero), in a card beside two
/// countdowns (M), and in a grid block (L).
fn agenda_layout() -> Layout {
    serde_json::from_value(serde_json::json!({
        "custom": [
            {"id": "custom-1", "name": "Agenda", "template": "hero"},
            {"id": "custom-2", "name": "Week", "template": "hero-3"},
            {"id": "custom-3", "name": "Grid", "template": "grid-2x2"}
        ],
        "screens": {
            "custom-1": {"regions": {"hero": {"kind": "agenda"}}},
            "custom-2": {"regions": {
                "hero": {"kind": "events"},
                "card1": {"kind": "countdown", "options": {"sources": ["calendar"]}},
                "card2": {"kind": "agenda", "options": {"days": 2}},
                "card3": {"kind": "countdown", "options": {"sources": ["calendar"], "match": "lunch"}}
            }},
            "custom-3": {"regions": {"a": {"kind": "agenda", "options": {"feeds": ["Family", "School"]}}}}
        }
    }))
    .unwrap()
}

#[test]
fn the_default_wall_draws_the_golden_frames() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "tests/golden/frames.{}-{}.txt",
        std::env::consts::ARCH,
        std::env::consts::OS
    ));
    let got = frames();
    if std::env::var("VESPER_BLESS").is_ok() {
        let text = got
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        return;
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!(
            "no golden frames for this platform at {}; bless them with VESPER_BLESS=1",
            path.display()
        );
        return;
    };
    let want: BTreeMap<String, String> = text
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let diff: Vec<String> = want
        .iter()
        .filter(|(k, v)| got.get(*k) != Some(v))
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(got.len(), want.len(), "frame count");
    assert!(diff.is_empty(), "frames differ from golden: {diff:?}");
}
