//! The templates and the built-in screens. Region rects are measured from the screens' own
//! drawing (v0.1.25), so each built-in screen draws exactly what it drew before.
//!
//! The content area runs from x 20 to 1260 and from y 88 (under the top bar) to 738 (above the
//! tab bar at 744).

use super::{Region, Template};
use vesper_types::Size::{Full, Hero, Strip, L, M, S};

/// NOW: the yellow slab (date, clock, the sun's day) and three cards beside it.
const NOW: &[Region] = &[
    Region::new("date", 20.0, 88.0, 780.0, 202.0, Strip),
    Region::new("clock", 20.0, 290.0, 780.0, 180.0, L),
    Region::new("sun", 20.0, 470.0, 780.0, 250.0, Strip),
    Region::new("card1", 812.0, 88.0, 448.0, 202.0, M),
    Region::new("card2", 812.0, 302.0, 448.0, 202.0, M),
    Region::new("card3", 812.0, 516.0, 448.0, 202.0, M),
];

/// HOMELAB: the headline, the machines, what needs a look, every check. The checks follow the
/// "needs a look" band down as it grows (it is 64 units with nothing to say, up to 184).
const STATUS: &[Region] = &[
    Region::new("headline", 20.0, 88.0, 1240.0, 70.0, Strip),
    Region::new("machines", 20.0, 158.0, 1240.0, 200.0, L),
    Region::new("needs", 20.0, 368.0, 1240.0, 184.0, Strip),
    Region::new("checks", 20.0, 564.0, 1240.0, 174.0, L).after("needs", 12.0),
];

/// WORLD: the map edge to edge, the cities' clocks under it.
const MAP: &[Region] = &[
    Region::new("map", 20.0, 88.0, 1240.0, 434.0, Hero),
    Region::new("cities", 20.0, 536.0, 1240.0, 184.0, Strip),
];

/// SKY: the sun's path, the sun's times and the moon under it, the next prayer and the day's
/// prayers on the right.
const SKY: &[Region] = &[
    Region::new("arc", 20.0, 88.0, 720.0, 452.0, L),
    Region::new("sun", 20.0, 540.0, 520.0, 180.0, M),
    Region::new("moon", 552.0, 540.0, 188.0, 180.0, S),
    Region::new("next", 752.0, 88.0, 508.0, 200.0, M),
    Region::new("list", 752.0, 300.0, 508.0, 420.0, L),
];

/// WEATHER: the temperature, four tiles, the next 24 hours.
const WEATHER: &[Region] = &[
    Region::new("now", 20.0, 88.0, 640.0, 440.0, L),
    Region::new("tiles", 672.0, 88.0, 586.0, 440.0, L),
    Region::new("hourly", 20.0, 540.0, 1240.0, 180.0, Strip),
];

/// One widget over the whole content area (MARKETS, MONEY, AHEAD, and new screens).
const HERO: &[Region] = &[Region::new("hero", 20.0, 88.0, 1240.0, 650.0, Hero)];

/// One big widget and three cards, NOW's arrangement.
const HERO_3: &[Region] = &[
    Region::new("hero", 20.0, 88.0, 780.0, 632.0, Hero),
    Region::new("card1", 812.0, 88.0, 448.0, 202.0, M),
    Region::new("card2", 812.0, 302.0, 448.0, 202.0, M),
    Region::new("card3", 812.0, 516.0, 448.0, 202.0, M),
];

/// Four equal blocks.
const GRID_2X2: &[Region] = &[
    Region::new("a", 20.0, 88.0, 614.0, 321.0, L),
    Region::new("b", 646.0, 88.0, 614.0, 321.0, L),
    Region::new("c", 20.0, 417.0, 614.0, 321.0, L),
    Region::new("d", 646.0, 417.0, 614.0, 321.0, L),
];

/// One photo edge to edge, between the top bar and the tab bar (decisions W29).
const PHOTOS: &[Region] = &[Region::new("photo", 0.0, 72.0, 1280.0, 672.0, Full)];

/// Eight tiles, MARKETS's grid, one widget each.
const BOARD_4X2: &[Region] = &[
    Region::new("t1", 20.0, 88.0, 304.0, 321.0, S),
    Region::new("t2", 332.0, 88.0, 304.0, 321.0, S),
    Region::new("t3", 644.0, 88.0, 304.0, 321.0, S),
    Region::new("t4", 956.0, 88.0, 304.0, 321.0, S),
    Region::new("t5", 20.0, 417.0, 304.0, 321.0, S),
    Region::new("t6", 332.0, 417.0, 304.0, 321.0, S),
    Region::new("t7", 644.0, 417.0, 304.0, 321.0, S),
    Region::new("t8", 956.0, 417.0, 304.0, 321.0, S),
];

const TEMPLATES: &[Template] = &[
    Template {
        id: "now",
        name: "Now",
        regions: NOW,
        defaults: &[
            ("date", "date"),
            ("clock", "clock"),
            ("sun", "sun-bar"),
            ("card1", "weather-now"),
            ("card2", "next-prayer"),
            ("card3", "moon"),
        ],
    },
    Template {
        id: "status",
        name: "Status",
        regions: STATUS,
        defaults: &[
            ("headline", "homelab-status"),
            ("machines", "machines"),
            ("needs", "needs-a-look"),
            ("checks", "service-checks"),
        ],
    },
    Template {
        id: "map",
        name: "Map",
        regions: MAP,
        defaults: &[("map", "world-map"), ("cities", "city-clocks")],
    },
    Template {
        id: "sky",
        name: "Sky",
        regions: SKY,
        defaults: &[
            ("arc", "sun-arc"),
            ("sun", "sun-bar"),
            ("moon", "moon"),
            ("next", "next-prayer"),
            ("list", "prayer-list"),
        ],
    },
    Template {
        id: "weather",
        name: "Weather",
        regions: WEATHER,
        defaults: &[
            ("now", "weather-now"),
            ("tiles", "weather-tiles"),
            ("hourly", "weather-24h"),
        ],
    },
    Template {
        id: "hero",
        name: "Hero",
        regions: HERO,
        defaults: &[("hero", "clock")],
    },
    Template {
        id: "hero-3",
        name: "Hero and 3",
        regions: HERO_3,
        defaults: &[
            ("hero", "clock"),
            ("card1", "weather-now"),
            ("card2", "next-prayer"),
            ("card3", "moon"),
        ],
    },
    Template {
        id: "grid-2x2",
        name: "Grid",
        regions: GRID_2X2,
        defaults: &[
            ("a", "clock"),
            ("b", "weather-now"),
            ("c", "next-prayer"),
            ("d", "events"),
        ],
    },
    Template {
        id: "board-4x2",
        name: "Board",
        regions: BOARD_4X2,
        defaults: &[
            ("t1", "ticker"),
            ("t2", "ticker"),
            ("t3", "ticker"),
            ("t4", "ticker"),
            ("t5", "ticker"),
            ("t6", "ticker"),
            ("t7", "ticker"),
            ("t8", "ticker"),
        ],
    },
    Template {
        id: "photos",
        name: "Photos",
        regions: PHOTOS,
        defaults: &[("photo", "photo")],
    },
];

/// Every template, built-in screens' first.
pub fn templates() -> &'static [Template] {
    TEMPLATES
}

/// A built-in screen: its template, the widget in each region, and what it says, in one block
/// over the whole content area, when none of its widgets has anything to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuiltinScreen {
    pub id: &'static str,
    pub template: &'static str,
    pub widgets: &'static [(&'static str, &'static str)],
    pub empty: Option<&'static str>,
}

const fn screen(
    id: &'static str,
    template: &'static str,
    widgets: &'static [(&'static str, &'static str)],
) -> BuiltinScreen {
    BuiltinScreen {
        id,
        template,
        widgets,
        empty: None,
    }
}

/// The eight screens the wall always had, as templates and widgets. MARKETS and MONEY share the
/// ticker board, which reads `layout.markets` or `layout.money` by the screen it is on.
pub const BUILTIN: [BuiltinScreen; 8] = [
    screen("now", "now", TEMPLATES[0].defaults),
    screen("homelab", "status", TEMPLATES[1].defaults),
    screen("world", "map", TEMPLATES[2].defaults),
    screen("sky", "sky", TEMPLATES[3].defaults),
    BuiltinScreen {
        empty: Some("No weather data"),
        ..screen("weather", "weather", TEMPLATES[4].defaults)
    },
    screen("markets", "hero", &[("hero", "ticker-board")]),
    screen("money", "hero", &[("hero", "ticker-board")]),
    screen("ahead", "hero", &[("hero", "events")]),
];

pub fn builtin(id: &str) -> Option<&'static BuiltinScreen> {
    BUILTIN.iter().find(|b| b.id == id)
}
