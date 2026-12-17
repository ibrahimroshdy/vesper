//! The boards of the wall (WORLD, HOMELAB, the agenda, AHEAD, MARKETS) on data a real home sends
//! them: many cities, long names, old readings, other alphabets, currencies. Every sweep runs in
//! both clock formats, at the three text sizes and on four screens, and asks the same thing: no
//! word over another, none outside the widget that drew it.
use serde_json::{json, Value};
use std::path::PathBuf;
use vesper_core::font::can_draw;
use vesper_core::palette::{Palette, Rgb};
use vesper_core::scene::{Link, Model, Renderer, Screen, TextBox};
use vesper_types::{Layout, WidgetSet};

const SIZES: [(u32, u32); 4] = [(1280, 800), (1920, 1080), (1024, 600), (1080, 1920)];
const SCALES: [f32; 3] = [1.0, 1.15, 1.3];
/// Thursday noon in Cairo.
const NOON: &str = "2026-10-22T09:30:00Z";

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

fn live() -> WidgetSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/live");
    let mut set = WidgetSet::default();
    for id in [
        "weather",
        "prayer",
        "events",
        "markets",
        "homelab-gatus",
        "cluster",
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
        set.merge_json(&serde_json::from_str::<Value>(&text).unwrap());
    }
    set
}

fn layout(v: Value) -> Layout {
    let l: Layout = serde_json::from_value(v).unwrap();
    l.validate().unwrap();
    l
}

/// One wall to draw.
#[derive(Clone, Copy)]
struct Wall<'a> {
    l: &'a Layout,
    w: &'a WidgetSet,
    screen: Screen,
    now: f64,
    size: (u32, u32),
    scale: f32,
    link: Link,
}

impl<'a> Wall<'a> {
    fn new(l: &'a Layout, w: &'a WidgetSet, screen: Screen, iso: &str) -> Self {
        Wall {
            l,
            w,
            screen,
            now: t(iso),
            size: (1280, 800),
            scale: 1.0,
            link: Link::Live,
        }
    }

    fn draw(self) -> (Renderer, Vec<TextBox>) {
        let mut m = Model::new(self.now, self.l, self.w);
        m.rev = 1;
        m.pin = Some(self.screen);
        m.link = self.link;
        let mut r = Renderer::with_scale(self.size.0, self.size.1, self.scale);
        r.record_text(true);
        r.render(&m);
        let boxes = r.drawn_boxes().to_vec();
        (r, boxes)
    }

    /// The colour of the field, beside the content.
    fn field(self) -> Rgb {
        let (r, _) = self.draw();
        let i = (400 * self.size.0 as usize + 6) * 4;
        Rgb(r.rgba()[i], r.rgba()[i + 1], r.rgba()[i + 2])
    }
}

fn joined(b: &[TextBox]) -> String {
    b.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

fn has(b: &[TextBox], text: &str) -> bool {
    b.iter().any(|t| t.text == text)
}

/// No word of a widget over another, none outside its widget's region, none the fonts lack.
fn tidy(b: &[TextBox], what: &str) {
    let words: Vec<&TextBox> = b.iter().filter(|t| t.region.is_some()).collect();
    assert!(!words.is_empty(), "{what}: nothing drawn");
    let at = |t: &TextBox| (t.x, t.x + t.w, t.y - 0.73 * t.size, t.y);
    for (i, a) in words.iter().enumerate() {
        let (l, r, top, foot) = at(a);
        let (rx, ry, rw, rh) = a.region.unwrap();
        assert!(
            l >= rx - 0.5 && r <= rx + rw + 0.5 && top >= ry - 0.5 && foot <= ry + rh + 0.5,
            "{what}: {:?} ({l:.0}..{r:.0}, {top:.0}..{foot:.0}) is outside its {rw:.0} by {rh:.0} at {rx:.0}, {ry:.0}",
            a.text
        );
        assert!(a.text.chars().all(can_draw), "{what}: {:?}", a.text);
        assert!(a.size >= 22.0, "{what}: {:?} at {}", a.text, a.size);
        for z in &words[i + 1..] {
            let (zl, zr, zt, zf) = at(z);
            assert!(
                r + 6.0 <= zl || zr + 6.0 <= l || foot <= zt || zf <= top,
                "{what}: {:?} ({l:.0}..{r:.0}) runs into {:?} ({zl:.0}..{zr:.0})",
                a.text,
                z.text
            );
        }
    }
}

/// `tidy` on every size of screen and text, in both clock formats.
fn sweep(l: &Layout, w: &WidgetSet, screen: Screen, iso: &str, what: &str) {
    for clock in [
        vesper_types::ClockFormat::H24,
        vesper_types::ClockFormat::H12,
    ] {
        let mut l = l.clone();
        l.formats.clock = clock;
        for size in SIZES {
            for scale in SCALES {
                let wall = Wall {
                    size,
                    scale,
                    ..Wall::new(&l, w, screen, iso)
                };
                tidy(
                    &wall.draw().1,
                    &format!("{what}, {clock:?}, {size:?} at {scale}"),
                );
            }
        }
    }
}

// ── WORLD ───────────────────────────────────────────────────────────────────

type City = (&'static str, f64, f64, &'static str);

const LA: City = ("Los Angeles", 34.05, -118.24, "America/Los_Angeles");
const SF: City = ("San Francisco", 37.77, -122.42, "America/Los_Angeles");
const NYC: City = ("New York", 40.71, -74.01, "America/New_York");
const RIO: City = ("Rio de Janeiro", -22.91, -43.18, "America/Sao_Paulo");
const BA: City = (
    "Buenos Aires",
    -34.61,
    -58.38,
    "America/Argentina/Buenos_Aires",
);
const LONDON: City = ("London", 51.51, -0.13, "Europe/London");
const PARIS: City = ("Paris", 48.85, 2.35, "Europe/Paris");
const BERLIN: City = ("Berlin", 52.52, 13.41, "Europe/Berlin");
const ROME: City = ("Rome", 41.89, 12.48, "Europe/Rome");
const DUBAI: City = ("Dubai", 25.07, 55.17, "Asia/Dubai");
const KOLKATA: City = ("Kolkata", 22.57, 88.36, "Asia/Kolkata");
const KATHMANDU: City = ("Kathmandu", 27.72, 85.32, "Asia/Kathmandu");
const SAIGON: City = ("Ho Chi Minh City", 10.82, 106.63, "Asia/Ho_Chi_Minh");
const SINGAPORE: City = ("Singapore", 1.29, 103.85, "Asia/Singapore");
const TOKYO: City = ("Tokyo", 35.69, 139.69, "Asia/Tokyo");
const SYDNEY: City = ("Sydney", -33.87, 151.21, "Australia/Sydney");
const AUCKLAND: City = ("Auckland", -36.85, 174.76, "Pacific/Auckland");
const EUCLA: City = ("Eucla", -31.68, 128.88, "Australia/Eucla");

/// WORLD with `home` and these cities on the map and the cards.
fn world(home: City, cities: &[City]) -> Layout {
    let place = |c: &City| json!({"name": c.0, "country": "", "lat": c.1, "lon": c.2, "zone": c.3});
    let list: Vec<Value> = cities.iter().map(place).collect();
    layout(json!({
        "home": place(&home),
        "zones": {"home": home.3, "strip": []},
        "screens": {"world": {"template": "map", "regions": {
            "map": {"kind": "world-map", "options": {"cities": list}},
            "cities": {"kind": "city-clocks", "options": {"cities": list}},
        }}},
    }))
}

/// A map label's block around its words: 14 units of room at each side, 42 tall.
fn blocks(b: &[TextBox], map: (f32, f32, f32, f32)) -> Vec<(f32, f32, f32, f32, &str)> {
    b.iter()
        .filter(|t| t.region == Some(map))
        .map(|t| (t.x - 14.0, t.y - 31.0, t.w + 28.0, 42.0, t.text.as_str()))
        .collect()
}

#[test]
fn the_maps_labels_never_cover_each_other_or_leave_the_map() {
    let sets: [(&str, City, &[City]); 7] = [
        ("Auckland at the edge", SYDNEY, &[AUCKLAND, TOKYO, LONDON]),
        ("across the Atlantic", LA, &[NYC, LONDON, TOKYO, SYDNEY]),
        ("long names", LA, &[RIO, LA, SAIGON, BA, SF]),
        (
            "south Asia",
            SINGAPORE,
            &[SAIGON, KOLKATA, KATHMANDU, DUBAI],
        ),
        ("Europe", LONDON, &[PARIS, BERLIN, ROME, LONDON, DUBAI]),
        ("quarter hours", KATHMANDU, &[KOLKATA, EUCLA, TOKYO]),
        ("alone", AUCKLAND, &[]),
    ];
    let w = WidgetSet::default();
    for (name, home, cities) in sets {
        let l = world(home, cities);
        for clock in [
            vesper_types::ClockFormat::H24,
            vesper_types::ClockFormat::H12,
        ] {
            let mut l = l.clone();
            l.formats.clock = clock;
            for size in SIZES {
                for scale in SCALES {
                    let (_, b) = Wall {
                        size,
                        scale,
                        ..Wall::new(&l, &w, Screen::World, "2026-10-22T18:30:00Z")
                    }
                    .draw();
                    let what = format!("{name}, {clock:?}, {size:?} at {scale}");
                    let map = b.iter().find_map(|t| t.region).expect("a map label");
                    let labels = blocks(&b, map);
                    let home_hm = labels
                        .iter()
                        .any(|l| l.4.starts_with(home.0) && l.4.contains(':'));
                    assert!(home_hm, "{what}: home has no name and time: {}", joined(&b));
                    for (i, a) in labels.iter().enumerate() {
                        assert!(
                            a.0 >= map.0
                                && a.1 >= map.1
                                && a.0 + a.2 <= map.0 + map.2
                                && a.1 + a.3 <= map.1 + map.3,
                            "{what}: {:?} leaves the map",
                            a.4
                        );
                        for z in &labels[i + 1..] {
                            assert!(
                                a.0 + a.2 <= z.0
                                    || z.0 + z.2 <= a.0
                                    || a.1 + a.3 <= z.1
                                    || z.1 + z.3 <= a.1,
                                "{what}: {:?} and {:?}",
                                a.4,
                                z.4
                            );
                        }
                    }
                }
            }
        }
    }
}

/// The cards under the map: "Ho Chi Minh City" had AM printed over its end.
#[test]
fn the_city_cards_keep_their_words_apart() {
    let w = WidgetSet::default();
    for (what, home, cities) in [
        ("five long names", LA, &[RIO, LA, SAIGON, BA, SF][..]),
        (
            "south Asia",
            SINGAPORE,
            &[SAIGON, KOLKATA, KATHMANDU, DUBAI],
        ),
        (
            "half and quarter hours",
            EUCLA,
            &[KATHMANDU, KOLKATA, LA, BA, SYDNEY],
        ),
        (
            "a very long name",
            LONDON,
            &[
                (
                    "San Fernando del Valle de Catamarca",
                    -28.47,
                    -65.79,
                    "America/Argentina/Catamarca",
                ),
                ("Thiruvananthapuram", 8.49, 76.95, "Asia/Kolkata"),
                SAIGON,
                NYC,
                TOKYO,
            ],
        ),
    ] {
        sweep(
            &world(home, cities),
            &w,
            Screen::World,
            "2026-10-22T18:30:00Z",
            what,
        );
    }
}

#[test]
fn a_difference_of_quarter_hours_says_its_minutes() {
    let w = WidgetSet::default();
    let l = world(SINGAPORE, &[KATHMANDU, KOLKATA, SAIGON, SYDNEY, SINGAPORE]);
    let wall = Wall::new(&l, &w, Screen::World, "2026-10-22T05:00:00Z");
    for size in [(1920, 1080), (1280, 800)] {
        let (_, b) = Wall { size, ..wall }.draw();
        for rel in [
            "2 h 15 m behind",
            "2 h 30 m behind",
            "1 h behind",
            "3 h ahead",
            "same time",
        ] {
            assert!(has(&b, rel), "{rel}: {}", joined(&b));
        }
    }
}

// ── HOMELAB ─────────────────────────────────────────────────────────────────

/// `n` checks, the first `down` of them down.
fn checks(labels: &[&str], down: usize) -> Value {
    let list: Vec<Value> = labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            json!({"key": format!("tools_{l}"), "label": l, "status": if i < down { "DOWN" } else { "UP" }, "latencyMs": 3.0})
        })
        .collect();
    json!({"id": "homelab", "ok": true, "updatedAt": NOON, "source": "Gatus", "stale": false,
        "payload": {"provenance": "", "isFixture": false, "summary": "", "checks": list}})
}

/// Three machines at 20, 50 and 30 %, and these alerts.
fn cluster(nodes: &[&str], alerts: &[&str]) -> Value {
    let nodes: Vec<Value> = nodes
        .iter()
        .map(|n| json!({"name": n, "cpuPct": 20, "memPct": 50, "diskPct": 30, "tempC": 55, "uptimeS": 200000, "load1": 1.0}))
        .collect();
    let alerts: Vec<Value> = alerts
        .iter()
        .map(|a| json!({"name": a, "severity": "warning"}))
        .collect();
    json!({"id": "cluster", "ok": true, "updatedAt": NOON, "source": "Prometheus", "stale": false,
        "payload": {"nodes": nodes, "podsRunning": 55, "podsTotal": 55, "podsUnhealthy": 0,
            "alerts": alerts, "proxmox": null}})
}

fn lab(parts: &[Value]) -> WidgetSet {
    let mut w = WidgetSet::default();
    w.merge_json(&Value::Array(parts.to_vec()));
    w
}

/// The same reading, not read again since `iso`.
fn since(mut v: Value, iso: &str) -> Value {
    v["updatedAt"] = json!(iso);
    v["stale"] = json!(true);
    v["ok"] = json!(false);
    v
}

const SERVICES: [&str; 5] = ["photos", "notes", "books", "media", "wiki"];
const NODES: [&str; 2] = ["k3s-node-01", "k3s-node-02"];

fn pal(iso: &str) -> Palette {
    Palette::at(vesper_core::astro::solar_elevation(t(iso), 30.05, 31.23))
}

#[test]
fn old_checks_are_not_good_news() {
    let l = Layout::default();
    let monday = "2026-10-19T09:30:00Z";
    let p = pal(NOON);
    let draw = |w: &WidgetSet| {
        let wall = Wall::new(&l, w, Screen::Homelab, NOON);
        (wall.field(), wall.draw().1)
    };

    // Both sources silent since Monday.
    let w = lab(&[
        since(checks(&SERVICES, 0), monday),
        since(cluster(&NODES, &["TargetDown"]), monday),
    ]);
    let (field, b) = draw(&w);
    let all = joined(&b);
    assert_eq!(field, p.paper, "{all}");
    assert!(
        all.contains("No answer from Gatus or Prometheus since Mon 12:30"),
        "{all}"
    );
    for old in [
        "services up",
        "pods running",
        "NOTHING",
        "TargetDown",
        "1 ALERT",
    ] {
        assert!(!all.contains(old), "{old}: {all}");
    }
    assert!(all.contains("photos"), "the checks are still listed: {all}");
    assert!(
        all.contains("as of Mon 12:30"),
        "the machines say when: {all}"
    );

    // Gatus alone: the cluster is news, the field is not green on half an answer.
    let w = lab(&[since(checks(&SERVICES, 2), monday), cluster(&NODES, &[])]);
    let (field, b) = draw(&w);
    let all = joined(&b);
    assert_eq!(field, p.paper, "{all}");
    assert!(
        all.contains("No answer from Gatus since Mon 12:30"),
        "{all}"
    );
    assert!(all.contains("55 of 55 pods running"), "{all}");
    assert!(!all.contains("is down") && !all.contains("2 DOWN"), "{all}");

    // Something live still says what it says.
    let w = lab(&[
        since(checks(&SERVICES, 2), monday),
        cluster(&NODES, &["TargetDown"]),
    ]);
    let (field, b) = draw(&w);
    assert_eq!(field, p.amber, "{}", joined(&b));
    assert!(has(&b, "1 ALERT"), "{}", joined(&b));
    let w = lab(&[
        checks(&SERVICES, 2),
        since(cluster(&NODES, &["TargetDown"]), monday),
    ]);
    let (field, b) = draw(&w);
    let all = joined(&b);
    assert_eq!(field, p.red, "{all}");
    assert!(has(&b, "2 DOWN"), "{all}");
    assert!(all.contains("3 of 5 services up"), "{all}");
    assert!(
        all.contains("No answer from Prometheus since Mon 12:30"),
        "{all}"
    );

    // A miss of a minute or two is no outage.
    let w = lab(&[
        since(checks(&SERVICES, 0), "2026-10-22T09:26:00Z"),
        cluster(&NODES, &[]),
    ]);
    let (field, b) = draw(&w);
    assert_eq!(field, p.green, "{}", joined(&b));
    assert!(joined(&b).contains("5 of 5 services up"), "{}", joined(&b));
}

/// A wall that has lost the hub: its own chip says so, and HOMELAB names the hub, not Gatus.
#[test]
fn a_wall_without_its_hub_does_not_vouch_for_the_homelab() {
    let l = Layout::default();
    let w = lab(&[checks(&SERVICES, 1), cluster(&NODES, &[])]);
    let mut wall = Wall::new(&l, &w, Screen::Homelab, "2026-10-22T10:30:00Z");
    wall.link = Link::Offline {
        last_ok: Some(t(NOON)),
    };
    let (_, b) = wall.draw();
    let all = joined(&b);
    assert_eq!(wall.field(), pal("2026-10-22T10:30:00Z").paper, "{all}");
    assert!(all.contains("No answer from the hub since 12:30"), "{all}");
    assert!(all.contains("OFFLINE"), "{all}");
    assert!(!all.contains("1 DOWN"), "{all}");
    tidy(&b, "offline");
    // Just lost: what was down still counts, beside the OFFLINE chip.
    wall.now = t(NOON) + 120.0;
    for size in SIZES {
        for scale in SCALES {
            wall.size = size;
            wall.scale = scale;
            let (_, b) = wall.draw();
            assert!(has(&b, "1 DOWN"), "{}", joined(&b));
            let bar: Vec<&TextBox> = b.iter().filter(|t| t.y < 60.0).collect();
            for (i, a) in bar.iter().enumerate() {
                for z in &bar[i + 1..] {
                    assert!(
                        a.x + a.w <= z.x || z.x + z.w <= a.x,
                        "{size:?} at {scale}: {:?} over {:?}",
                        a.text,
                        z.text
                    );
                }
            }
        }
    }
}

/// The headline is a sentence: all of it is there, at every size.
#[test]
fn the_headline_is_whole_however_small_the_strip() {
    let l = Layout::default();
    let (mon, tue) = ("2026-10-19T09:30:00Z", "2026-10-20T11:07:00Z");
    let mut new = checks(&SERVICES, 2);
    new["payload"]["checks"][4]["status"] = json!("UNKNOWN");
    let quiet = "No answer from Gatus";
    for (w, want) in [
        (
            lab(&[
                since(checks(&SERVICES, 0), mon),
                since(cluster(&NODES, &[]), mon),
            ]),
            format!("{quiet} or Prometheus since Mon 12:30"),
        ),
        (
            lab(&[
                since(checks(&SERVICES, 0), mon),
                since(cluster(&NODES, &[]), tue),
            ]),
            format!("{quiet} since Mon 12:30, none from Prometheus since Tue 14:07"),
        ),
        (
            lab(&[since(checks(&SERVICES, 0), mon), cluster(&NODES, &[])]),
            format!("{quiet} since Mon 12:30, 55 of 55 pods running"),
        ),
        (
            lab(&[new, cluster(&NODES, &[])]),
            "2 services up, 2 down, 1 not checked yet, 55 of 55 pods running".into(),
        ),
    ] {
        for size in SIZES {
            for scale in SCALES {
                let (_, b) = Wall {
                    size,
                    scale,
                    ..Wall::new(&l, &w, Screen::Homelab, NOON)
                }
                .draw();
                // The headline's is the first region drawn.
                let first = b.iter().find_map(|t| t.region);
                let said: Vec<&str> = b
                    .iter()
                    .filter(|t| t.region == first)
                    .map(|t| t.text.as_str())
                    .collect();
                assert_eq!(said.join(" "), want, "{size:?} at {scale}");
            }
        }
    }
}

/// The top bar's chip and how often HOMELAB comes round go by the same reading.
#[test]
fn old_checks_do_not_bring_homelab_round_more_often() {
    let l = Layout::default();
    let mut old = live();
    old.merge_json(&since(checks(&SERVICES, 3), "2026-10-22T05:00:00Z"));
    old.merge_json(&cluster(&NODES, &[]));
    let mut down = old.clone();
    down.merge_json(&checks(&SERVICES, 3));
    let turns = |w: &WidgetSet| {
        let mut n = 0;
        let mut last = None;
        for s in 0..14 * 32 {
            let m = Model::new(t(NOON) + s as f64, &l, w);
            let sch = vesper_core::scene::schedule(&m);
            if last != Some(sch.index) && sch.screen == Screen::Homelab {
                n += 1;
            }
            last = Some(sch.index);
        }
        n
    };
    assert!(turns(&old) <= 5, "{}", turns(&old));
    assert!(turns(&down) >= 10, "{}", turns(&down));
    let (_, b) = Wall::new(&l, &old, Screen::Now, NOON).draw();
    assert!(!joined(&b).contains("DOWN"), "{}", joined(&b));
}

/// The field, the chip and the NEEDS A LOOK rows come from one list.
#[test]
fn the_field_is_amber_whenever_something_needs_a_look() {
    let l = Layout::default();
    for (what, at, v, chip) in [
        ("memory", "memPct", 96.0, "MEMORY FULL"),
        ("disk", "diskPct", 90.0, "DISK FULL"),
        ("CPU", "cpuPct", 99.0, "CPU BUSY"),
        ("nothing", "memPct", 89.0, ""),
    ] {
        let mut c = cluster(&NODES, &[]);
        c["payload"]["nodes"][0][at] = json!(v);
        let w = lab(&[checks(&SERVICES, 0), c]);
        let wall = Wall::new(&l, &w, Screen::Homelab, NOON);
        let b = wall.draw().1;
        let all = joined(&b);
        let p = pal(NOON);
        if chip.is_empty() {
            assert_eq!(wall.field(), p.green, "{what}: {all}");
            assert!(all.contains("NOTHING NEEDS A LOOK"), "{what}: {all}");
        } else {
            assert_eq!(wall.field(), p.amber, "{what}: {all}");
            assert!(has(&b, "NEEDS A LOOK") && has(&b, chip), "{what}: {all}");
        }
    }
    // The Proxmox host's too.
    let mut c = cluster(&NODES, &[]);
    c["payload"]["proxmox"] = json!({"name": "pve", "cpuPct": 20, "memPct": 93, "diskPct": 10,
        "guestsRunning": 1, "guestsTotal": 1, "uptimeS": 300});
    let w = lab(&[checks(&SERVICES, 0), c]);
    let wall = Wall::new(&l, &w, Screen::Homelab, NOON);
    assert_eq!(wall.field(), pal(NOON).amber);
}

#[test]
fn no_checks_is_not_none_of_none() {
    let l = Layout::default();
    let w = lab(&[checks(&[], 0), cluster(&NODES, &[])]);
    let all = joined(&Wall::new(&l, &w, Screen::Homelab, NOON).draw().1);
    assert!(
        all.contains("No checks yet, 55 of 55 pods running"),
        "{all}"
    );
    let mut c = cluster(&NODES, &[]);
    c["payload"]["podsRunning"] = json!(0);
    c["payload"]["podsTotal"] = json!(0);
    let w = lab(&[checks(&[], 0), c]);
    let all = joined(&Wall::new(&l, &w, Screen::Homelab, NOON).draw().1);
    assert!(
        all.contains("No checks yet") && !all.contains("0 of 0"),
        "{all}"
    );
}

#[test]
fn long_names_stay_in_their_cards() {
    let l = Layout::default();
    let long = [
        "Home Assistant (living room)",
        "paperless-ngx-webserver-production",
        "Backup to the offsite storage box in a data centre a long way away, twice a day",
    ];
    let alert = "KubePersistentVolumeFillingUpInTheNextFourDaysPredictedByTheRecordingRule";
    for (what, nodes) in [
        (
            "clouds",
            [
                "ip-10-0-12-231.eu-central-1.compute.internal",
                "raspberrypi-livingroom-01",
                "gke-prod-default-pool-3f2a",
            ],
        ),
        (
            "alike",
            [
                "raspberrypi-livingroom-upstairs-01",
                "raspberrypi-livingroom-01",
                "nuc-kitchen-cupboard-under-the-stairs-01",
            ],
        ),
        (
            "no parts",
            [
                "averylonghostnamewithoutasingleseparatoranywhereinit",
                "node_with_underscores_all_over_the_place_01",
                "n",
            ],
        ),
    ] {
        for down in [0, 3] {
            let w = lab(&[checks(&long, down), cluster(&nodes, &[alert])]);
            sweep(&l, &w, Screen::Homelab, NOON, what);
        }
    }
    // Old readings say so within the same room.
    let w = lab(&[
        since(checks(&long, 1), "2026-10-19T09:30:00Z"),
        since(cluster(&NODES, &[alert]), "2026-10-19T09:37:00Z"),
    ]);
    sweep(&l, &w, Screen::Homelab, NOON, "old");
}

/// Gatus has no result for a check it has only just been given: neither up nor down.
#[test]
fn a_check_with_no_result_yet_is_neither_up_nor_down() {
    let l = Layout::default();
    let p = pal(NOON);
    // The first `down` are down, the last `waiting` have no result.
    let draw = |down: usize, waiting: usize| {
        let mut c = checks(&SERVICES, down);
        for i in SERVICES.len() - waiting..SERVICES.len() {
            c["payload"]["checks"][i]["status"] = json!("UNKNOWN");
        }
        let w = lab(&[c, cluster(&NODES, &[])]);
        let wall = Wall::new(&l, &w, Screen::Homelab, NOON);
        (wall.field(), wall.draw().1)
    };
    let (field, b) = draw(0, 1);
    let all = joined(&b);
    assert_eq!(field, p.green, "{all}");
    assert!(
        all.contains("4 services up, 1 not checked yet, 55 of 55 pods"),
        "{all}"
    );
    assert!(has(&b, "wiki") && has(&b, "No result yet"), "{all}");
    assert!(all.contains("NOTHING NEEDS A LOOK"), "{all}");
    for wrong in ["wiki is down", "DOWN", "4 of 5"] {
        assert!(!all.contains(wrong), "{wrong}: {all}");
    }
    // One down beside it: the count is of what is down, and only that.
    let (field, b) = draw(2, 1);
    let all = joined(&b);
    assert_eq!(field, p.red, "{all}");
    assert!(has(&b, "2 DOWN"), "{all}");
    assert!(
        all.contains("2 services up, 2 down, 1 not checked yet"),
        "{all}"
    );
    // None has a result: no reason for green, none for alarm.
    let (field, b) = draw(0, 5);
    let all = joined(&b);
    assert_eq!(field, p.paper, "{all}");
    assert!(all.contains("5 services not checked yet"), "{all}");
    assert!(has(&b, "The service checks have no results yet"), "{all}");
    assert!(!all.contains("DOWN") && !all.contains("is down"), "{all}");
    for waiting in [1, 2, 5] {
        tidy(&draw(0, waiting).1, "waiting");
    }
}

/// The checks alone on a screen of their own: nothing else there says that they are old.
#[test]
fn old_checks_on_their_own_say_when_they_are_from() {
    let l = layout(json!({
        "custom": [{"id": "custom-1", "name": "Checks", "template": "grid-2x2"}],
        "screens": {"custom-1": {"regions": {"a": {"kind": "service-checks", "options": {}}}}},
        "rotation": [{"screen": "custom-1", "enabled": true, "dwell": 14}],
    }));
    let w = lab(&[since(checks(&SERVICES, 1), "2026-10-19T09:30:00Z")]);
    let (_, b) = Wall::new(&l, &w, Screen::Custom(1), NOON).draw();
    assert!(has(&b, "as of Mon 12:30"), "{}", joined(&b));
    sweep(&l, &w, Screen::Custom(1), NOON, "old checks alone");
    let w = lab(&[checks(&SERVICES, 1)]);
    let (_, b) = Wall::new(&l, &w, Screen::Custom(1), NOON).draw();
    assert!(!joined(&b).contains("as of"), "{}", joined(&b));
}

/// A name cut short keeps whole parts, no dots, and still tells two machines apart.
#[test]
fn a_shortened_name_is_still_its_own() {
    let l = Layout::default();
    let nodes = [
        "raspberrypi-in-the-livingroom-01",
        "raspberrypi-in-the-big-kitchen-01",
        "nuc-01",
    ];
    let w = lab(&[checks(&SERVICES, 0), cluster(&nodes, &[])]);
    for scale in SCALES {
        let (_, b) = Wall {
            scale,
            ..Wall::new(&l, &w, Screen::Homelab, NOON)
        }
        .draw();
        let all = joined(&b);
        assert!(!all.contains("..") && !all.contains('…'), "{all}");
        assert!(
            all.contains("livingroom") && all.contains("kitchen"),
            "{all}"
        );
    }
}

// ── the agenda and AHEAD ────────────────────────────────────────────────────

fn calendar(items: Value) -> WidgetSet {
    let mut w = WidgetSet::default();
    w.merge_json(
        &json!({"id": "calendar", "ok": true, "updatedAt": NOON, "source": "hub", "stale": false,
        "payload": {"today": "2026-10-22", "horizonDays": 14, "items": items,
            "feeds": [{"name": "Family", "colour": "blue", "stale": false, "events": 5, "upcoming": 5,
                "skipped": 0, "firstOnly": 0}]}}),
    );
    w
}

fn item(title: &str, day: &str, time: Option<&str>, until: Option<(&str, &str)>) -> Value {
    json!({"uid": title, "summary": title, "startDate": day, "startTime": time,
        "allDay": time.is_none(), "recurring": false, "feed": "Family", "colour": "blue",
        "lastDate": until.map(|u| u.0), "endTime": until.map(|u| u.1)})
}

fn agenda() -> Layout {
    layout(json!({
        "custom": [{"id": "custom-1", "name": "Agenda", "template": "hero"}],
        "screens": {"custom-1": {"regions": {"hero": {"kind": "agenda", "options": {"days": 7}}}}},
        "rotation": [{"screen": "custom-1", "enabled": true, "dwell": 14},
            {"screen": "ahead", "enabled": true, "dwell": 14}],
    }))
}

#[test]
fn now_is_said_on_todays_row_only() {
    let l = agenda();
    let w = calendar(json!([item(
        "Conference",
        "2026-10-22",
        Some("09:00"),
        Some(("2026-10-24", "17:00"))
    )]));
    let (_, b) = Wall::new(&l, &w, Screen::Custom(1), NOON).draw();
    let words: Vec<&str> = b
        .iter()
        .filter(|t| t.region.is_some())
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(
        words,
        [
            "TODAY",
            "NOW",
            "Conference",
            "TOMORROW",
            "ALL DAY",
            "Conference",
            "SAT 24 OCT",
            "TO 17:00",
            "Conference"
        ]
    );
    // AHEAD lists it once, under way; its end is another day's, and says which.
    let (_, b) = Wall::new(&l, &w, Screen::Ahead, NOON).draw();
    assert!(has(&b, "NOW"), "{}", joined(&b));
    assert!(has(&b, "UNTIL SAT 17:00"), "{}", joined(&b));
    let w = calendar(json!([item(
        "Workshop",
        "2026-10-22",
        Some("09:00"),
        Some(("2026-10-22", "17:00"))
    )]));
    let (_, b) = Wall::new(&l, &w, Screen::Ahead, NOON).draw();
    assert!(has(&b, "UNTIL 17:00"), "{}", joined(&b));
}

#[test]
fn titles_in_any_alphabet_leave_no_empty_boxes() {
    let w = calendar(json!([
        item("عيد ميلاد سارة", "2026-10-22", Some("18:00"), None),
        item("🎂 Mia's birthday", "2026-10-23", None, None),
        item("Wycieczka do Łodzi", "2026-10-23", Some("08:00"), None),
        item("Γιορτή", "2026-10-24", None, None),
        item("Sinh nhật bà Nguyễn", "2026-10-24", None, None),
    ]));
    let l = agenda();
    for screen in [Screen::Custom(1), Screen::Ahead] {
        let (_, b) = Wall::new(&l, &w, screen, NOON).draw();
        tidy(&b, "titles");
        for want in [
            "Event",
            "Mia's birthday",
            "Wycieczka do Lodzi",
            "Sinh nhat bà Nguyen",
        ] {
            assert!(has(&b, want), "{want}: {}", joined(&b));
        }
        assert_eq!(b.iter().filter(|t| t.text == "Event").count(), 2);
        sweep(&l, &w, screen, NOON, "titles");
    }
}

/// A reading turns old by the minute, like the rest of the picture: not between two ticks.
#[test]
fn a_tick_is_a_full_redraw_as_the_checks_turn_old() {
    let l = Layout::default();
    let w = lab(&[
        since(checks(&SERVICES, 1), "2026-10-22T09:25:10.500Z"),
        cluster(&NODES, &[]),
    ]);
    for screen in [Screen::Homelab, Screen::Now] {
        let model = |now: f64| {
            let mut m = Model::new(now, &l, &w);
            m.rev = 1;
            m.pin = Some(screen);
            m
        };
        let mut part = Renderer::new(640, 400);
        part.render(&model(t(NOON) + 10.0));
        part.render(&model(t(NOON) + 11.0));
        let mut full = Renderer::new(640, 400);
        full.render(&model(t(NOON) + 11.0));
        assert!(part.rgba() == full.rgba(), "{screen:?}");
    }
}

/// A second drawn over the last one is the same picture as a whole frame, left out letters or not.
#[test]
fn a_tick_is_a_full_redraw_with_letters_the_fonts_lack() {
    let mut l = world(("Łódź 🏠", 51.76, 19.46, "Europe/Warsaw"), &[TOKYO]);
    l.home.as_mut().unwrap().country = "Česko".into();
    let w = live();
    for screen in Screen::ALL {
        let model = |now: f64| {
            let mut m = Model::new(now, &l, &w);
            m.rev = 1;
            m.pin = Some(screen);
            m.wall = Some("Küche šťáva 🍳");
            m
        };
        let mut part = Renderer::new(640, 400);
        part.render(&model(t(NOON) + 10.0));
        assert!(!part.render(&model(t(NOON) + 11.0)).full);
        let mut full = Renderer::new(640, 400);
        full.render(&model(t(NOON) + 11.0));
        assert!(part.rgba() == full.rgba(), "{screen:?}");
    }
}

#[test]
fn countries_take_their_article() {
    let holiday = |day: &str, name: &str, countries: &[&str]| json!({"date": day, "name": name, "kind": "public", "countries": countries});
    let mut w = WidgetSet::default();
    w.merge_json(
        &json!({"id": "holidays", "ok": true, "updatedAt": NOON, "source": "hub", "stale": false,
        "payload": {"today": "2026-10-22", "missing": [], "items": [
            holiday("2026-10-23", "A", &["GB"]),
            holiday("2026-10-24", "B", &["US", "NL", "FR"]),
            holiday("2026-10-25", "C", &["CZ", "PH"]),
            holiday("2026-10-26", "D", &["PL"]),
            holiday("2026-10-27", "E", &["IM", "AE"]),
        ]}}),
    );
    let l = Layout::default();
    let (_, b) = Wall::new(&l, &w, Screen::Ahead, NOON).draw();
    for want in [
        "Public holiday in the United Kingdom",
        "Public holiday in the United States, the Netherlands and France",
        "Public holiday in the Czech Republic and the Philippines",
        "Public holiday in Poland",
        "Public holiday in the Isle of Man and the United Arab Emirates",
    ] {
        assert!(has(&b, want), "{want}: {}", joined(&b));
    }
}

// ── MARKETS and MONEY ───────────────────────────────────────────────────────

/// Symbol, market, price, the day's move, its percentage, closed, struck at.
type Q = (
    &'static str,
    &'static str,
    f64,
    f64,
    f64,
    bool,
    &'static str,
);

fn markets(quotes: &[Q]) -> (Layout, WidgetSet) {
    let list: Vec<Value> = quotes
        .iter()
        .map(|q| {
            json!({"symbol": q.0, "label": "", "market": q.1, "last": q.2, "changeAbs": q.3,
                "changePct": q.4, "isClosed": q.5, "currency": "USD", "asOf": t(q.6)})
        })
        .collect();
    let mut w = WidgetSet::default();
    w.merge_json(
        &json!({"id": "markets", "ok": true, "updatedAt": NOON, "source": "Yahoo Finance",
        "stale": false, "payload": {"provenance": "", "isFixture": false, "quotes": list}}),
    );
    let syms: Vec<&str> = quotes.iter().map(|q| q.0).collect();
    (layout(json!({"markets": syms, "money": []})), w)
}

#[test]
fn a_price_has_the_figures_it_needs() {
    let at = NOON;
    let (l, w) = markets(&[
        ("EURUSD=X", "FX", 1.0834, -0.0043, -0.4, false, at),
        ("SAR=X", "FX", 3.7502, 0.0001, 0.003, false, at),
        ("JPY=X", "FX", 152.31, 0.41, 0.27, false, at),
        ("BTC-USD", "CRYPTO", 1234567.89, -12345.6, -0.99, false, at),
        ("SHIB-USD", "CRYPTO", 0.0001, 0.00001, 11.1, false, at),
        ("DOGE-USD", "CRYPTO", 0.1234, -0.002, -1.6, false, at),
        ("HG=F", "CMX", 4.5125, 0.004, 0.09, false, at),
        ("^NDX", "US", 999.996, 0.0, 0.0, false, at),
    ]);
    let (_, b) = Wall::new(&l, &w, Screen::Markets, NOON).draw();
    for want in [
        "1.0834",
        "-0.0043 today",
        "3.7502",
        "+0.0001 today",
        "152.31",
        "+0.41 today",
        "1,234,568",
        "-12,346 today",
        "0.0001",
        "+0.00001 today",
        "0.1234",
        "-0.0020 today",
        "4.51",
        "+0.004 today",
        "1,000",
    ] {
        assert!(has(&b, want), "{want}: {}", joined(&b));
    }
    for t in &b {
        assert!(
            !["+0.00 today", "-0.00 today", "1000.00"].contains(&t.text.as_str()),
            "{}",
            joined(&b)
        );
    }
}

/// A move is today's only on the day it was struck, by the exchange's own calendar.
#[test]
fn a_move_on_another_day_names_its_day() {
    let quotes = [
        // Friday's close in New York, Thursday's in Cairo, one from three weeks ago.
        (
            "^GSPC",
            "US",
            7738.99,
            16.4,
            0.21,
            true,
            "2026-10-23T20:00:00Z",
        ),
        (
            "^CASE30",
            "EGX",
            49281.2,
            -310.0,
            -0.6,
            true,
            "2026-10-22T11:30:00Z",
        ),
        ("OLD", "US", 12.5, 0.5, 4.0, true, "2026-10-02T20:00:00Z"),
        ("^TNX", "US", 4.12, 0.03, 0.7, true, "2026-10-23T20:00:00Z"),
    ];
    let (l, w) = markets(&quotes);
    let sunday = "2026-10-25T14:00:00Z";
    let (_, b) = Wall::new(&l, &w, Screen::Markets, sunday).draw();
    let all = joined(&b);
    for want in [
        "+16.40 Fri",
        "Fri 23:00",
        "-310 Thu",
        "Thu 14:30",
        "+0.50 2 Oct",
        "on Fri",
    ] {
        assert!(has(&b, want), "{want}: {all}");
    }
    assert!(
        !all.contains("today") && !all.contains("yesterday"),
        "{all}"
    );
    // Friday evening it still is today's, also past midnight on a wall east of New York.
    for iso in ["2026-10-23T20:30:00Z", "2026-10-23T22:30:00Z"] {
        let (_, b) = Wall::new(&l, &w, Screen::Markets, iso).draw();
        assert!(has(&b, "+16.40 today"), "{iso}: {}", joined(&b));
    }
}

#[test]
fn every_tile_keeps_its_words_apart() {
    for closed in [true, false] {
        let at = "2026-10-23T20:00:00Z";
        let (l, w) = markets(&[
            ("EURUSD=X", "FX", 1.0834, -0.0043, -0.4, closed, at),
            ("BTC-USD", "CRYPTO", 1234567.89, -12345.6, -0.99, closed, at),
            ("^TNX", "US", 4.998, -0.0004, -0.01, closed, at),
            ("^RUT", "US", 2499.5, -112.4, -10.21, closed, at),
            ("^GSPC", "US", 7738.99, 16.4, 0.21, closed, at),
            (
                "SHIB-USD", "CRYPTO", 0.00001234, 0.0000012, 11.1, closed, at,
            ),
            (
                "VANGUARDFTSE.L",
                "LSE",
                104321.5,
                -1432.75,
                -1.35,
                closed,
                at,
            ),
            ("HG=F", "CMX", 4.5125, 0.004, 0.09, closed, at),
        ]);
        let mut w = w;
        let quotes = &mut w.markets.as_mut().unwrap().payload.quotes;
        quotes[3].label = "iShares Core MSCI World UCITS ETF".into();
        for iso in ["2026-10-23T20:30:00Z", "2026-10-25T14:00:00Z"] {
            sweep(
                &l,
                &w,
                Screen::Markets,
                iso,
                &format!("closed {closed} at {iso}"),
            );
        }
        // The week before Christmas: the NYSE's holiday tile.
        let mut w = w.clone();
        w.merge_json(
            &json!({"id": "holidays", "ok": true, "updatedAt": NOON, "source": "hub",
            "stale": false, "payload": {"today": "2026-10-25", "missing": [], "items": [
                {"date": "2026-10-25", "name": "Thanksgiving Day", "kind": "market",
                 "exchange": "NYSE"}]}}),
        );
        sweep(&l, &w, Screen::Markets, "2026-10-25T14:00:00Z", "a holiday");
    }
}
