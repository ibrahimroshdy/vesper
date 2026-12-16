//! The widget registry (C2): templates of regions, the built-in screens as templates filled with
//! widgets, custom screens in the rotation, region choices, and the one validation a layout
//! must pass.
use serde_json::json;

use std::path::PathBuf;
use vesper_core::scene::{rotation, schedule, Model, Renderer, Screen};
use vesper_core::widgets::{
    self, fits_region, placements, screen_defaults, template, templates, validate, widget,
};
use vesper_types::{CustomScreen, Layout, Poster, Size, Slot, WidgetSet, WidgetSpec, SCREENS};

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
    set
}

fn t(iso: &str) -> f64 {
    vesper_core::timez::parse_iso(iso).unwrap()
}

fn spec(kind: &str, options: serde_json::Value) -> WidgetSpec {
    WidgetSpec {
        kind: kind.into(),
        options: options.as_object().cloned().unwrap_or_default(),
    }
}

fn choose(l: &mut Layout, screen: &str, region: &str, w: WidgetSpec) {
    l.screens
        .entry(screen.into())
        .or_default()
        .regions
        .insert(region.into(), w);
}

/// A layout with one custom screen, `custom-1` ("Kitchen", hero-3), rotating last.
fn kitchen() -> Layout {
    let mut l = Layout::default();
    l.custom.push(CustomScreen {
        id: "custom-1".into(),
        name: "Kitchen".into(),
        template: "hero-3".into(),
    });
    l.rotation.push(Slot {
        screen: "custom-1".into(),
        enabled: true,
        dwell: 14,
        colour: None,
    });
    l
}

#[test]
fn every_template_keeps_its_regions_on_the_wall_and_apart() {
    let ids: Vec<&str> = templates().iter().map(|t| t.id).collect();
    for want in [
        "now",
        "status",
        "map",
        "sky",
        "weather",
        "hero",
        "hero-3",
        "grid-2x2",
        "board-4x2",
    ] {
        assert!(ids.contains(&want), "{want} in {ids:?}");
    }
    for t in templates() {
        assert!(!t.regions.is_empty(), "{}", t.id);
        for (i, r) in t.regions.iter().enumerate() {
            if r.size == Size::Full {
                // A photo's region runs edge to edge between the two bars, and alone (W29).
                assert_eq!(
                    (r.x, r.y, r.w, r.h, t.regions.len()),
                    (0.0, 72.0, 1280.0, 672.0, 1),
                    "{}.{}",
                    t.id,
                    r.id
                );
                continue;
            }
            assert!(
                r.x >= 20.0 && r.right() <= 1260.0 && r.y >= 88.0 && r.bottom() <= 738.0,
                "{}.{} off the content area: {r:?}",
                t.id,
                r.id
            );
            for q in &t.regions[..i] {
                assert_ne!(q.id, r.id, "{}: two regions {}", t.id, r.id);
                let apart =
                    r.x >= q.right() || q.x >= r.right() || r.y >= q.bottom() || q.y >= r.bottom();
                assert!(apart, "{}: {} overlaps {}", t.id, r.id, q.id);
            }
        }
        // A new screen made from it shows something in every region.
        for r in t.regions {
            let (_, kind) = t
                .defaults
                .iter()
                .find(|(id, _)| *id == r.id)
                .unwrap_or_else(|| panic!("{}.{} has no default", t.id, r.id));
            let w = widget(kind).unwrap_or_else(|| panic!("no widget {kind}"));
            assert!(fits_region(w, r), "{kind} does not fit {}.{}", t.id, r.id);
        }
    }
}

#[test]
fn every_built_in_screen_is_a_template_filled_with_widgets() {
    for id in SCREENS {
        let (tpl, regions) = screen_defaults(id).unwrap_or_else(|| panic!("{id}"));
        let t = template(tpl).unwrap();
        assert_eq!(
            regions.keys().copied().collect::<Vec<_>>().len(),
            t.regions.len(),
            "{id}: a widget in every region"
        );
        for (rid, (kind, opts)) in &regions {
            let r = t.region(rid).unwrap();
            assert!(fits_region(widget(kind).unwrap(), r), "{id}.{rid}: {kind}");
            assert!(
                opts.is_empty(),
                "built-in screens use the widgets' defaults"
            );
        }
    }
    let kinds = |s: Screen| -> Vec<&str> {
        placements(&Layout::default(), s)
            .iter()
            .map(|p| p.widget.kind())
            .collect()
    };
    assert_eq!(
        kinds(Screen::Now),
        [
            "date",
            "clock",
            "sun-bar",
            "weather-now",
            "next-prayer",
            "moon"
        ]
    );
    assert_eq!(
        kinds(Screen::Homelab),
        [
            "homelab-status",
            "machines",
            "needs-a-look",
            "service-checks"
        ]
    );
    assert_eq!(kinds(Screen::World), ["world-map", "city-clocks"]);
    assert_eq!(
        kinds(Screen::Sky),
        ["sun-arc", "sun-bar", "moon", "next-prayer", "prayer-list"]
    );
    assert_eq!(
        kinds(Screen::Weather),
        ["weather-now", "weather-tiles", "weather-24h"]
    );
    assert_eq!(kinds(Screen::Markets), ["ticker-board"]);
    assert_eq!(kinds(Screen::Money), ["ticker-board"]);
    assert_eq!(kinds(Screen::Ahead), ["events"]);
}

#[test]
fn every_widget_kind_is_listed_once_with_its_sizes() {
    let mut seen = Vec::new();
    for w in widgets::widgets() {
        assert!(!seen.contains(&w.kind()), "{} twice", w.kind());
        seen.push(w.kind());
        // The top bar is on every screen and in no template region: it has no size class.
        assert!(
            !w.sizes().is_empty() || w.kind() == "top-bar",
            "{}",
            w.kind()
        );
        assert!(
            (1..=2).contains(&w.name().split(' ').count()),
            "{}: name {:?}",
            w.kind(),
            w.name()
        );
    }
    for kind in [
        "clock",
        "date",
        "sun-bar",
        "weather-now",
        "weather-tiles",
        "weather-24h",
        "next-prayer",
        "prayer-list",
        "sun-arc",
        "moon",
        "world-map",
        "city-clocks",
        "homelab-status",
        "machines",
        "needs-a-look",
        "service-checks",
        "ticker",
        "ticker-board",
        "events",
        "countdown",
    ] {
        assert!(seen.contains(&kind), "{kind}");
    }
    assert_eq!(widget("clock").unwrap().sizes(), [Size::Hero, Size::L]);
}

#[test]
fn templates_serialise_for_the_catalog() {
    let v = serde_json::to_value(template("hero-3").unwrap()).unwrap();
    assert_eq!(v["id"], "hero-3");
    assert_eq!(
        v["regions"][1],
        json!({"id": "card1", "x": 812.0, "y": 88.0, "w": 448.0, "h": 202.0, "size": "M"})
    );
    assert!(v.get("defaults").is_none());
    // What can go in a region: widgets of its size class that fit it.
    let t = template("hero-3").unwrap();
    let card = t.accepts("card1");
    assert!(card.contains(&"moon") && card.contains(&"weather-now"));
    assert!(!card.contains(&"world-map"));
    assert!(t.accepts("nope").is_empty());
}

#[test]
fn a_custom_screen_rotates_under_its_own_name() {
    let (l, w) = (kitchen(), live());
    assert_eq!(validate(&l), Ok(()));
    let list = rotation(&w, &l);
    assert_eq!(list.last(), Some(&Screen::Custom(1)), "{list:?}");
    assert_eq!(Screen::Custom(1).id(), "custom-1");
    assert_eq!(Screen::from_id("custom-1"), Some(Screen::Custom(1)));
    assert_eq!(Screen::parse("custom-1"), Some(Screen::Custom(1)));
    assert_eq!(Screen::parse("custom-01"), None);
    assert_eq!(Screen::Custom(1).title(&l), "KITCHEN");
    let kinds: Vec<&str> = placements(&l, Screen::Custom(1))
        .iter()
        .map(|p| p.widget.kind())
        .collect();
    assert_eq!(kinds, ["clock", "weather-now", "next-prayer", "moon"]);
    // Its turn comes, and the tab bar names it.
    let n = list.len() as f64;
    let base = (t("2026-10-22T09:30:00Z") / (14.0 * n)).floor() * 14.0 * n;
    let now = base + 14.0 * (n - 1.0) + 6.0;
    let mut m = Model::new(now, &l, &w);
    m.rev = 1;
    assert_eq!(schedule(&m).screen, Screen::Custom(1));
    let mut r = Renderer::new(1280, 800);
    r.record_text(true);
    r.reset_min_text();
    r.render(&m);
    assert!(r.drawn_text().iter().any(|s| s == "KITCHEN"));
    assert!(r.min_text_size() >= 22.0);
    // A slot naming a custom screen the layout does not declare never shows.
    let mut gone = l.clone();
    gone.custom.clear();
    assert!(!rotation(&w, &gone).contains(&Screen::Custom(1)));
}

#[test]
fn a_region_choice_swaps_the_widget_there_and_nothing_else() {
    let w = live();
    let mut l = Layout::default();
    choose(&mut l, "now", "card3", spec("weather-now", json!({})));
    let kinds: Vec<&str> = placements(&l, Screen::Now)
        .iter()
        .map(|p| p.widget.kind())
        .collect();
    assert_eq!(kinds[5], "weather-now");
    let frame = |l: &Layout| {
        let mut m = Model::new(t("2026-10-22T09:30:30Z"), l, &w);
        m.pin = Some(Screen::Now);
        let mut r = Renderer::new(1280, 800);
        r.render(&m);
        r.rgba().to_vec()
    };
    let (a, b) = (frame(&Layout::default()), frame(&l));
    let changed = |x0: usize, y0: usize, x1: usize, y1: usize| {
        (y0..y1).any(|y| (x0..x1).any(|x| a[(y * 1280 + x) * 4] != b[(y * 1280 + x) * 4]))
    };
    assert!(
        changed(812, 516, 1260, 718),
        "the moon's card became weather"
    );
    assert!(!changed(0, 0, 1280, 516), "nothing above it moved");
    assert!(!changed(0, 516, 812, 800), "nor beside it");
    // A kind this wall does not know (a newer hub) keeps the region's own widget.
    let mut newer = Layout::default();
    choose(&mut newer, "now", "card3", spec("aurora", json!({})));
    assert_eq!(placements(&newer, Screen::Now)[5].widget.kind(), "moon");
}

fn key(l: &Layout) -> String {
    let e = validate(l).expect_err("should be rejected");
    assert!(!e.message.is_empty());
    e.key
}

#[test]
fn validate_checks_templates_regions_and_kinds() {
    let mut l = kitchen();
    l.custom[0].template = "mosaic".into();
    assert_eq!(key(&l), "custom[0].template");

    let mut l = Layout::default();
    choose(&mut l, "now", "card9", spec("moon", json!({})));
    assert_eq!(key(&l), "screens.now.regions.card9");

    let mut l = Layout::default();
    choose(&mut l, "now", "card1", spec("aurora", json!({})));
    assert_eq!(key(&l), "screens.now.regions.card1.kind");

    // The map needs a hero region; a card is too small for it.
    let mut l = Layout::default();
    choose(&mut l, "now", "card1", spec("world-map", json!({})));
    assert_eq!(key(&l), "screens.now.regions.card1.kind");

    // A custom screen's regions come from its template.
    let mut l = kitchen();
    choose(&mut l, "custom-1", "card2", spec("moon", json!({})));
    assert_eq!(validate(&l), Ok(()));
    choose(&mut l, "custom-1", "clock", spec("moon", json!({})));
    assert_eq!(key(&l), "screens.custom-1.regions.clock");

    // Layout::validate runs first.
    let mut l = Layout::default();
    l.rotation[0].dwell = 3;
    assert_eq!(key(&l), "rotation[0].dwell");
}

#[test]
fn a_poster_is_checked_against_the_widgets_it_sits_behind() {
    // SKY's sun path is drawn on the field in ink: blue cannot carry it.
    let mut l = Layout::default();
    l.rotation[3].colour = Some(Poster::Blue);
    assert_eq!(key(&l), "rotation[3].colour");
    // With the path swapped for a clock (on its own block), blue is fine.
    choose(&mut l, "sky", "arc", spec("clock", json!({})));
    assert_eq!(validate(&l), Ok(()));
    // A custom screen with the map on it keeps the map's blue.
    let mut l = kitchen();
    l.custom[0].template = "hero".into();
    choose(&mut l, "custom-1", "hero", spec("world-map", json!({})));
    l.rotation[8].colour = Some(Poster::Pink);
    assert_eq!(key(&l), "rotation[8].colour");
    l.rotation[8].colour = Some(Poster::Blue);
    assert_eq!(validate(&l), Ok(()));
    // And the homelab still wears its status.
    let mut l = Layout::default();
    l.rotation[1].colour = Some(Poster::Paper);
    assert_eq!(key(&l), "rotation[1].colour");
}

#[test]
fn the_default_layouts_screens_all_validate_with_their_defaults_written_out() {
    // Writing every default into the layout changes nothing about what is drawn.
    let mut l = Layout::default();
    for id in SCREENS {
        let (_, regions) = screen_defaults(id).unwrap();
        for (rid, (kind, opts)) in regions {
            choose(
                &mut l,
                id,
                rid,
                WidgetSpec {
                    kind: kind.into(),
                    options: opts,
                },
            );
        }
    }
    assert_eq!(validate(&l), Ok(()));
    let w = live();
    for s in Screen::ALL {
        let frame = |l: &Layout| {
            let mut m = Model::new(t("2026-10-22T21:05:09Z"), l, &w);
            m.pin = Some(s);
            let mut r = Renderer::new(640, 400);
            r.render(&m);
            r.rgba().to_vec()
        };
        assert!(frame(&l) == frame(&Layout::default()), "{s:?}");
    }
}
