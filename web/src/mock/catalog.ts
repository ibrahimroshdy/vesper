/**
 * The mock hub's widget catalog (plan C2 to C4): page templates with their regions, the
 * widgets of the spec's A3 table with typed options, and today's eight pages as templates
 * pre-filled with widgets. Invented for the panel to be built against: the real catalog comes
 * from vesper-core's registry, measured from the scene code, and the region rectangles, option
 * ids and `fits` lists here are the mock's own. The panel reads whatever the hub serves.
 */
import { readFileSync } from "node:fs";
import type {
  CalendarCatalog,
  Catalog,
  OptionSpec,
  Poster,
  PageDef,
  PageTemplate,
  Size,
  WidgetDef,
  WidgetSpec,
} from "../api/types";
import { POSTERS } from "../api/types";
import { datePresets, dateLine, partsIn, timePresets } from "../lib/datetime";
import { DAY, MARKERS, NIGHT } from "./palette";
import { allZones } from "./zones";

/**
 * The hub's own catalog, as committed (`fixtures/hub/catalog.json`). Your calendar's part of it
 * (the methods, the countries and zones, the closures' years) and the top bar are the mock's too;
 * the documentation's demo, whose pictures are the screen's own, takes all of it.
 */
const HUB = JSON.parse(readFileSync(new URL("../../../fixtures/hub/catalog.json", import.meta.url), "utf8")) as {
  calendar: CalendarCatalog;
  templates: PageTemplate[];
  pages: PageDef[];
  widgets: WidgetDef[];
};
const WHOLE = import.meta.env?.VITE_DEMO === "1";
export const CALENDAR = HUB.calendar;
export const TOP_BAR_DEF = HUB.widgets.find((w) => w.kind === "top-bar")!;

/* ---------- templates (design units, the screen's 1280 by 800; content sits under the 72 bar) ---------- */

const MOCK_TEMPLATES: PageTemplate[] = [
  {
    id: "now",
    name: "Now",
    regions: [
      { id: "slab", x: 20, y: 88, w: 772, h: 546, size: "L" },
      { id: "card1", x: 812, y: 88, w: 448, h: 170, size: "M" },
      { id: "card2", x: 812, y: 276, w: 448, h: 170, size: "M" },
      { id: "card3", x: 812, y: 464, w: 448, h: 170, size: "M" },
      { id: "sun", x: 20, y: 650, w: 1240, h: 80, size: "strip" },
    ],
  },
  {
    id: "status",
    name: "Status",
    regions: [
      { id: "headline", x: 20, y: 88, w: 1240, h: 80, size: "strip" },
      { id: "machines", x: 20, y: 184, w: 610, h: 440, size: "L" },
      { id: "checks", x: 650, y: 184, w: 610, h: 440, size: "L" },
      { id: "look", x: 20, y: 640, w: 1240, h: 90, size: "strip" },
    ],
  },
  {
    id: "map",
    name: "Map",
    regions: [
      { id: "map", x: 20, y: 88, w: 1240, h: 540, size: "hero" },
      { id: "clocks", x: 20, y: 644, w: 1240, h: 86, size: "strip" },
    ],
  },
  {
    id: "sky",
    name: "Sky",
    regions: [
      { id: "arc", x: 20, y: 88, w: 800, h: 400, size: "L" },
      { id: "moon", x: 840, y: 88, w: 420, h: 190, size: "M" },
      { id: "prayer", x: 840, y: 298, w: 420, h: 190, size: "M" },
      { id: "prayers", x: 20, y: 504, w: 1240, h: 226, size: "L" },
    ],
  },
  {
    id: "weather",
    name: "Weather",
    regions: [
      { id: "now", x: 20, y: 88, w: 640, h: 440, size: "L" },
      { id: "tiles", x: 672, y: 88, w: 588, h: 440, size: "L" },
      { id: "hours", x: 20, y: 540, w: 1240, h: 184, size: "strip" },
    ],
  },
  {
    // The plan's A4 draws this as 8 S tiles; C1 and A3 make MARKETS and MONEY one ticker-board
    // (hero) that reads `markets` and `money`. The mock follows C1: one region, the board draws
    // its own 4 by 2 grid.
    id: "board-4x2",
    name: "Board",
    regions: [{ id: "board", x: 20, y: 88, w: 1240, h: 642, size: "hero" }],
  },
  {
    id: "list",
    name: "List",
    regions: [{ id: "list", x: 20, y: 88, w: 1240, h: 642, size: "hero" }],
  },
  {
    id: "hero",
    name: "One big",
    regions: [{ id: "main", x: 20, y: 88, w: 1240, h: 642, size: "hero" }],
  },
  {
    id: "hero-3",
    name: "Big and three",
    regions: [
      { id: "main", x: 20, y: 88, w: 800, h: 642, size: "hero" },
      { id: "side1", x: 840, y: 88, w: 420, h: 202, size: "M" },
      { id: "side2", x: 840, y: 308, w: 420, h: 202, size: "M" },
      { id: "side3", x: 840, y: 528, w: 420, h: 202, size: "M" },
    ],
  },
  {
    // The photo, edge to edge between the bars (W29), as the hub's own template.
    id: "photos",
    name: "Photos",
    regions: [{ id: "photo", x: 0, y: 72, w: 1280, h: 672, size: "full" }],
  },
  {
    id: "grid-2x2",
    name: "Four",
    regions: [
      { id: "a", x: 20, y: 88, w: 612, h: 313, size: "L" },
      { id: "b", x: 648, y: 88, w: 612, h: 313, size: "L" },
      { id: "c", x: 20, y: 417, w: 612, h: 313, size: "L" },
      { id: "d", x: 648, y: 417, w: 612, h: 313, size: "L" },
    ],
  },
];

/* ---------- options ---------- */

const toggle = (key: string, label: string, def = true): OptionSpec => ({ key, type: "toggle", label, default: def, affects: "self" });
/**
 * A place that is the layout's home until the owner picks another. Only the map has one, as on
 * the hub: weather and prayers are read for the layout's place and have no place option
 * (decisions W1), so a weather or prayer widget sent with one is refused.
 */
const place = (key = "place", label = "Place"): OptionSpec => ({ key, type: "place", label, default: null, affects: "self", inherit: "home" });

const PRAYER_METHODS = [
  { id: "egypt", label: "Egyptian Authority", example: "Cairo" },
  { id: "mwl", label: "Muslim World League" },
  { id: "makkah", label: "Umm al-Qura" },
  { id: "isna", label: "North America" },
  { id: "karachi", label: "Karachi" },
  { id: "gulf", label: "Gulf Region" },
  { id: "turkey", label: "Diyanet" },
];

const ALL: Poster[] = [...POSTERS];
/** As vesper-types `FITS`: WORLD's map keeps its blue; SKY's arc reads on yellow, sky and pink only. */
const MAP_ONLY: Poster[] = ["blue"];
const ARC_ONLY: Poster[] = ["yellow", "sky", "pink"];

function fitsFor(sizes: Size[], posters: Poster[]): Partial<Record<Size, Poster[]>> {
  return Object.fromEntries(sizes.map((s) => [s, posters]));
}

function w(kind: string, name: string, icon: string, sizes: Size[], options: OptionSpec[], posters: Poster[] = ALL): WidgetDef {
  return { kind, name, icon, sizes, options, fits: fitsFor(sizes, posters) };
}

const MOCK_WIDGETS: WidgetDef[] = [
  w("clock", "Clock", "clock", ["hero", "L"], [
    toggle("seconds", "Seconds"),
    {
      key: "hours",
      type: "choice",
      label: "Hours",
      default: null,
      inherit: "formats.clock",
      affects: "self",
      choices: [
        { id: "24h", label: "24 hour", example: "14:05" },
        { id: "12h", label: "12 hour", example: "2:05 PM" },
      ],
    },
    toggle("ampm", "AM, PM", false),
  ]),
  w("date", "Date", "calendar", ["L", "M", "strip"], [
    toggle("weekday", "Weekday"),
    { key: "format", type: "dateFormat", label: "Format", default: null, inherit: "formats.date", affects: "self" },
    toggle("hijri", "Hijri line", false),
  ]),
  w("sun-bar", "Sun bar", "sun", ["strip"], [
    {
      key: "show",
      type: "multi",
      label: "Show",
      default: ["sunrise", "daylight", "sunset"],
      affects: "self",
      min: 1,
      max: 3,
      choices: [
        { id: "sunrise", label: "Sunrise", icon: "sunrise" },
        { id: "daylight", label: "Daylight", icon: "sun" },
        { id: "sunset", label: "Sunset", icon: "sunset" },
      ],
    },
  ]),
  w("weather-now", "Now", "cloud", ["L", "M"], [toggle("feels", "Feels like"), toggle("condition", "Condition")]),
  w("weather-tiles", "Tiles", "tiles", ["strip", "L"], [
    {
      key: "show",
      type: "multi",
      label: "Show",
      default: ["humidity", "wind", "rain", "hilo"],
      affects: "self",
      min: 1,
      max: 4,
      choices: [
        { id: "humidity", label: "Humidity", icon: "drop" },
        { id: "wind", label: "Wind", icon: "wind" },
        { id: "rain", label: "Rain", icon: "rain" },
        { id: "hilo", label: "High, low", icon: "hilo" },
      ],
    },
    {
      key: "wind",
      type: "choice",
      label: "Wind",
      default: null,
      inherit: "units.wind",
      affects: "self",
      choices: [
        { id: "kmh", label: "km/h" },
        { id: "mph", label: "mph" },
      ],
    },
    {
      key: "rain",
      type: "choice",
      label: "Rain",
      default: null,
      inherit: "units.rain",
      affects: "self",
      choices: [
        { id: "mm", label: "mm" },
        { id: "in", label: "in" },
      ],
    },
  ]),
  w("weather-24h", "Next hours", "hours", ["strip"], [
    { key: "hours", type: "count", label: "Hours", default: 24, affects: "self", min: 12, max: 36, step: 12, presets: [12, 24, 36] },
    { key: "every", type: "count", label: "Label every", default: 3, affects: "self", min: 1, max: 6, step: 1, presets: [1, 2, 3, 6] },
  ]),
  w("next-prayer", "Next prayer", "crescent", ["M", "L"], [
    { key: "method", type: "choice", label: "Method", default: "egypt", affects: "self", choices: PRAYER_METHODS },
    toggle("countdown", "Countdown"),
  ]),
  w("prayer-list", "Prayers", "list", ["L"], [
    { key: "prayers", type: "prayers", label: "Prayers", default: ["fajr", "dhuhr", "asr", "maghrib", "isha"], affects: "self", min: 1 },
    toggle("dimPast", "Dim past"),
  ]),
  w("sun-arc", "Sun arc", "arc", ["L"], [toggle("prayerTicks", "Prayer ticks"), toggle("hourTicks", "Hour ticks", false)], ARC_ONLY),
  w("moon", "Moon", "moon", ["M", "S"], [toggle("next", "Next phase")]),
  w("world-map", "Map", "globe", ["hero"], [
    place("home", "Home"),
    { key: "cities", type: "places", label: "Cities", default: null, inherit: "zones.strip", affects: "self", max: 5 },
    toggle("veil", "Night veil"),
  ], MAP_ONLY),
  w("city-clocks", "Clocks", "clock", ["strip"], [
    { key: "cities", type: "places", label: "Cities", default: null, inherit: "zones.strip", affects: "self", min: 1, max: 5 },
    toggle("aheadBehind", "Ahead, behind"),
  ]),
  w("homelab-status", "Headline", "pulse", ["strip"], [
    {
      key: "parts",
      type: "multi",
      label: "Parts",
      default: ["services", "pods"],
      affects: "self",
      min: 1,
      max: 2,
      choices: [
        { id: "services", label: "Services", icon: "check" },
        { id: "pods", label: "Pods", icon: "box" },
      ],
    },
  ], []),
  w("machines", "Machines", "server", ["L"], [
    // Unset: the first three machines.
    { key: "machines", type: "machines", label: "Machines", default: null, affects: "self", max: 3 },
    {
      key: "bars",
      type: "multi",
      label: "Bars",
      default: ["cpu", "mem", "disk"],
      affects: "self",
      min: 1,
      max: 3,
      choices: [
        { id: "cpu", label: "CPU" },
        { id: "mem", label: "Memory" },
        { id: "disk", label: "Disk" },
      ],
    },
  ], []),
  w("needs-a-look", "Needs a look", "alert", ["strip"], [
    { key: "lines", type: "count", label: "Lines", default: 2, affects: "self", min: 1, max: 3, step: 1, presets: [1, 2, 3] },
  ], []),
  // Unset: every check.
  w("service-checks", "Checks", "check", ["L"], [{ key: "checks", type: "checks", label: "Checks", default: null, affects: "self" }], []),
  // A3 says S only; the mock lets a ticker into M too, so the symbol control is reachable in the
  // v2.0 templates (no template has an S region but board-4x2 in A4's 8 x S reading).
  w("ticker", "Ticker", "chart", ["S", "M"], [
    { key: "symbol", type: "symbol", label: "Symbol", default: "^GSPC", affects: "self" },
    { key: "label", type: "text", label: "Label", default: "", affects: "self", maxLen: 14 },
    {
      key: "decimals",
      type: "choice",
      label: "Decimals",
      default: "auto",
      affects: "self",
      choices: [
        { id: "auto", label: "Auto" },
        { id: "0", label: "None" },
        { id: "2", label: "Two" },
      ],
    },
  ]),
  w("ticker-board", "Board", "chart", ["hero"], [
    // Unset: the layout's own list (C1: MARKETS reads `markets`, MONEY reads `money`).
    { key: "symbols", type: "symbols", label: "Symbols", default: null, inherit: "markets", affects: "self", max: 8 },
    toggle("closed", "Closed tiles"),
  ]),
  w("events", "Events", "calendar", ["hero", "L"], [
    {
      key: "sources",
      type: "multi",
      label: "Sources",
      default: ["curated", "calendar"],
      affects: "self",
      min: 1,
      max: 2,
      choices: [
        { id: "curated", label: "Dates", icon: "star" },
        { id: "calendar", label: "Calendar", icon: "calendar" },
      ],
    },
    { key: "rows", type: "count", label: "Rows", default: 5, affects: "self", min: 3, max: 7, step: 1, presets: [3, 5, 7] },
    { key: "near", type: "count", label: "Near", default: 3, affects: "self", min: 1, max: 7, step: 1, presets: [1, 3, 7] },
    { key: "window", type: "count", label: "Countdown", default: 7, affects: "self", min: 1, max: 30, step: 1, presets: [1, 7, 14, 30] },
  ]),
  w("countdown", "Countdown", "timer", ["M", "L"], [
    {
      key: "event",
      type: "choice",
      label: "Event",
      default: "next",
      affects: "self",
      choices: [
        { id: "next", label: "The next one" },
        { id: "ramadan", label: "Ramadan" },
        { id: "eid-fitr", label: "Eid al-Fitr" },
        { id: "eid-adha", label: "Eid al-Adha" },
        { id: "new-year", label: "New Year" },
        { id: "fomc", label: "Fed decision" },
      ],
    },
    { key: "label", type: "text", label: "Label", default: "", affects: "self", maxLen: 20 },
    // No A3 widget declares a poster option; the mock gives the countdown one so C3's `poster`
    // control is built and tested against something.
    { key: "tile", type: "poster", label: "Tile", default: null, affects: "self" },
  ]),
  w("agenda", "Agenda", "calendar", ["hero", "L", "M"], [
    { key: "feeds", type: "feeds", label: "Feeds", default: null, affects: "self" },
    { key: "days", type: "count", label: "Days", default: 3, affects: "self", min: 1, max: 7, step: 1, presets: [1, 3, 5, 7] },
  ]),
  w("photo", "Photo", "photo", ["full"], [toggle("caption", "Date taken", false)]),
];

/* ---------- today's pages ---------- */

const spec = (kind: string, options: Record<string, unknown> = {}): WidgetSpec => ({ kind, options });

const MOCK_PAGES: PageDef[] = [
  {
    id: "now",
    name: "NOW",
    template: "now",
    custom: false,
    regions: { slab: spec("clock"), card1: spec("weather-now"), card2: spec("next-prayer"), card3: spec("moon"), sun: spec("sun-bar") },
  },
  {
    id: "homelab",
    name: "HOMELAB",
    template: "status",
    custom: false,
    regions: { headline: spec("homelab-status"), machines: spec("machines"), checks: spec("service-checks"), look: spec("needs-a-look") },
  },
  { id: "world", name: "WORLD", template: "map", custom: false, regions: { map: spec("world-map"), clocks: spec("city-clocks") } },
  {
    id: "sky",
    name: "SKY",
    template: "sky",
    custom: false,
    regions: { arc: spec("sun-arc"), moon: spec("moon"), prayer: spec("next-prayer"), prayers: spec("prayer-list") },
  },
  {
    id: "weather",
    name: "WEATHER",
    template: "weather",
    custom: false,
    regions: { now: spec("weather-now"), tiles: spec("weather-tiles"), hours: spec("weather-24h") },
  },
  { id: "markets", name: "MARKETS", template: "board-4x2", custom: false, regions: { board: spec("ticker-board") } },
  { id: "money", name: "MONEY", template: "board-4x2", custom: false, regions: { board: spec("ticker-board") } },
  { id: "ahead", name: "AHEAD", template: "list", custom: false, regions: { list: spec("events") } },
];

export const TEMPLATES = WHOLE ? HUB.templates : MOCK_TEMPLATES;
export const WIDGETS = WHOLE ? HUB.widgets.filter((w) => w !== TOP_BAR_DEF) : MOCK_WIDGETS;
export const BUILTIN_PAGES = WHOLE ? HUB.pages : MOCK_PAGES;

/** The real catalog's dwell bounds (vesper-types MIN/MAX/DEFAULT_DWELL_SECS). */
export const DWELL = { min: 8, max: 60, default: 14 };

/* ---------- the whole catalog, as GET /api/v1/catalog answers it ---------- */

export function catalog(now: number): Catalog {
  const fmt = (o: Intl.DateTimeFormatOptions, locale = "en-GB") =>
    new Intl.DateTimeFormat(locale, { timeZone: "Africa/Cairo", ...o }).format(now);
  return {
    templates: TEMPLATES,
    pages: BUILTIN_PAGES,
    widgets: [...WIDGETS, TOP_BAR_DEF],
    posters: POSTERS.map((p) => ({ id: p, day: DAY[p]!, night: NIGHT[p]! })),
    markerColours: MARKERS,
    dateFormats: (["weekday-day-month", "day-month-year", "month-day-year", "iso", "day-mon-year", "month-day-slash", "day-month-dot"] as const).map(
      (id) => ({ id, example: dateLine({ date: id, weekday: "off", year: true }, partsIn(now, "Africa/Cairo")) }),
    ),
    datePresets: datePresets(partsIn(now, "Africa/Cairo")),
    timePresets: timePresets(partsIn(now, "Africa/Cairo")),
    clockFormats: ["24h", "12h"],
    temperatureUnits: ["c", "f"],
    zones: allZones(),
    depths: ["rgb", "rgb565", "gray", "bw", "three-colour"],
    dwell: DWELL,
    clockExamples: {
      "24h": fmt({ hour: "2-digit", minute: "2-digit", hourCycle: "h23" }),
      "12h": fmt({ hour: "numeric", minute: "2-digit", hour12: true }, "en-US"),
    },
    themes: ["auto", "day", "night", "deep"],
    maxTickers: 8,
    calendar: CALENDAR,
  };
}
