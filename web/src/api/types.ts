/**
 * The hub's HTTP contract, as TypeScript, as the API docs describe it
 * (docs-site/src/content/docs/api/). JSON is camelCase; errors are
 * `{ error, key? }`.
 *
 * Where the plan leaves a shape open, the choice made here is marked "Not fixed by the
 * plan" so the hub and the panel can be checked against each other in one place.
 */

/** Page ids on the wire: lowercase, in the screen's default order. */
export const PAGES = [
  "now",
  "homelab",
  "world",
  "sky",
  "weather",
  "markets",
  "money",
  "ahead",
] as const;

export const POSTERS = ["yellow", "amber", "red", "blue", "sky", "pink", "green", "paper"] as const;
export type Poster = (typeof POSTERS)[number];

export type ThemeChoice = "auto" | "day" | "night" | "deep";
export type DateFormat =
  | "weekday-day-month"
  | "day-month-year"
  | "month-day-year"
  | "iso"
  | "day-mon-year"
  | "month-day-slash"
  | "day-month-dot";
export type WeekdayStyle = "off" | "short" | "full";
export type MeridiemCase = "upper" | "lower";
export type ClockFormat = "24h" | "12h";
export type TempUnit = "c" | "f";
export type Depth = "rgb" | "rgb565" | "gray" | "bw" | "three-colour";

export interface Slot {
  /** Not fixed by the plan: the spelling. Lowercase ids, as the panel's URLs use (`?page=markets`). */
  page: string;
  enabled: boolean;
  /** 8..=60 seconds. */
  dwell: number;
  colour?: Poster | null;
}

export interface Formats {
  date: DateFormat;
  clock: ClockFormat;
  temperature: TempUnit;
  /** Date and time (2026-11-12): off the wire at their defaults (off, true, false, upper, null). */
  weekday?: WeekdayStyle;
  year?: boolean;
  seconds?: boolean;
  meridiem?: MeridiemCase;
  /** `null`: the clock's own (24-hour yes, 12-hour no). */
  leadingZero?: boolean | null;
}

/** A date the owner picks by example: a pattern, a weekday, a year, and today written so. */
export interface DatePreset {
  id: string;
  date: DateFormat;
  weekday: WeekdayStyle;
  year: boolean;
  example: string;
}

/** A time picked by example: a clock, seconds or not, the case of AM and PM. */
export interface TimePreset {
  id: string;
  clock: ClockFormat;
  seconds: boolean;
  meridiem: MeridiemCase;
  example: string;
}

export interface LayoutZones {
  home: string;
  strip: string[];
}

export interface Layout {
  rotation: Slot[];
  theme: ThemeChoice;
  formats: Formats;
  zones: LayoutZones;
  markets: string[];
  money: string[];
  /* ---------- v2 (plan 2026-11-12, C1): additive, every field has a default ---------- */
  units: Units;
  /**
   * The layout's place. Not fixed by the plan: `None` on the wire. The panel reads a missing
   * key and `null` the same (no place: the hub derives it from `zones.home`).
   */
  home: Place | null;
  /** Per built-in or custom page id; a missing page or region is the template's default. */
  pages: Record<string, PageSpec>;
  /** Pages made on the phone. */
  custom: CustomPage[];
  /**
   * Your calendar (spec 2026-11-12-vesper-your-calendar): the daily rhythm, prayer settings and
   * holidays. Every field has a default on the hub; a layout without it reads as the default.
   */
  calendar?: Calendar;
  /**
   * The top bar's options (the `top-bar` widget's); missing keys take its defaults: the date on
   * beside the clock, the short weekday, no year (decision W13). A saved `date: false` stays off.
   */
  bar?: Record<string, unknown>;
}

export type Rhythm = "prayer" | "sun" | "off";
export type AsrSchool = "standard" | "hanafi";
export type HighLatitude = "auto" | "middle" | "seventh" | "angle";

export interface Calendar {
  rhythm: Rhythm;
  /** The widget kind in the prayer card's place when the rhythm is off. */
  instead: { now: string; sky: string };
  /** `method`: an Aladhan id, `null` for the place's country's. */
  prayer: { method: number | null; school: AsrSchool; highLatitude: HighLatitude };
  /** `null`: on with prayer times, off otherwise. */
  hijri: boolean | null;
  /** `countries`: ISO codes, `null` for the place's country. */
  holidays: { countries: string[] | null; public: boolean; islamic: boolean; christian: boolean; markets: boolean };
}

export const DEFAULT_CALENDAR: Calendar = {
  rhythm: "prayer",
  instead: { now: "countdown", sky: "countdown" },
  prayer: { method: null, school: "standard", highLatitude: "auto" },
  hijri: null,
  holidays: { countries: null, public: true, islamic: true, christian: true, markets: true },
};

/** What the catalog says about your calendar (vesper-server `catalog::calendar_part`). */
export interface CalendarCatalog {
  methods: { id: number; label: string; name: string }[];
  methodByCountry: Record<string, number>;
  methodDefault: number;
  highLatitude: number;
  countries: { code: string; name: string }[];
  zoneCountries: Record<string, string>;
  maxCountries: number;
  instead: { now: string[]; sky: string[] };
  /** The years each exchange's closures are curated for. */
  closures: Record<string, number[]>;
}

/** One country from `GET /api/v1/search/country`. */
export interface CountryHit {
  code: string;
  name: string;
  /** Whether the hub has its public holidays; `null` when it could not tell. */
  publicHolidays: boolean | null;
}

/** C1: wind and rain units, default `kmh` and `mm`. */
export interface Units {
  wind: "kmh" | "mph";
  rain: "mm" | "in";
}

/** C1 and C6: a city, as place search answers it. `zone` is an IANA id the panel never shows. */
export interface Place {
  name: string;
  /** Not fixed by the plan: the country's name in English ("United Kingdom"), not a code. */
  country: string;
  admin: string | null;
  lat: number;
  lon: number;
  zone: string;
  /** ISO 3166-1 alpha-2, when the geocoder gave one (older places have none). */
  countryCode?: string;
}

/** C1: region id to the widget it holds. */
export interface PageSpec {
  regions: Record<string, WidgetSpec>;
}

/** C1: a widget kind and its options; a missing option is the widget's default (C3). */
export interface WidgetSpec {
  kind: string;
  options: Record<string, unknown>;
}

/** C1: a page made on the phone. `id` is `custom-<n>`, n from 1; `name` 1 to 12 characters. */
export interface CustomPage {
  id: string;
  name: string;
  template: string;
}

export interface Profile {
  width: number;
  height: number;
  depth: Depth;
  refreshSecs: number;
  animated: boolean;
}

/* ---------- screen-facing ---------- */

/** One mode a screen can show; `refreshHz` 0 when the display does not say. */
export interface DisplayMode {
  width: number;
  height: number;
  refreshHz: number;
}
export type DisplayKind = "drm" | "fbdev" | "png" | "browser" | "unknown";
/** What a screen read about its display (`vesper_types::DisplayInfo`). */
export interface DisplayInfo {
  kind: DisplayKind;
  /** `HDMI-A-1`, DRM only. */
  connector?: string;
  /** The mode on now; a browser's window in device pixels. */
  mode: DisplayMode | null;
  /** The mode the screen says suits it best. */
  preferred?: DisplayMode;
  /** Every mode it offers, most pixels first; empty when it cannot change mode. */
  modes: DisplayMode[];
  /** From the EDID, when the kernel gives it. */
  sizeMm?: { width: number; height: number };
  /** A browser's devicePixelRatio. */
  pixelRatio?: number;
  /** Set when the chosen mode would not set and the screen fell back to its best one. */
  fallback?: string;
  /** What a browser screen measured about itself (`vesper_types::BrowserInfo`). */
  browser?: BrowserInfo;
}

/** A size in pixels (a browser's are CSS pixels). */
export interface Pixels {
  width: number;
  height: number;
}
/** How a browser screen keeps its screen from sleeping. */
export type WakeMethod = "wake-lock" | "video" | "none";
/** What the browser screen's page (/display) measures and sends with every heartbeat; any may be missing. */
export interface BrowserInfo {
  /** "Chrome", "Safari", "Samsung Internet". */
  name?: string;
  /** "38.0.2125.102". */
  version?: string;
  /** "webOS TV", "Tizen", "Android 9", "iPadOS 17". */
  os?: string;
  userAgent?: string;
  /** The whole screen, CSS pixels. */
  screen?: Pixels;
  /** The window the screen fills, CSS pixels. */
  window?: Pixels;
  orientation?: "landscape" | "portrait";
  /** Measured with requestAnimationFrame. */
  refreshHz?: number;
  /** Pictures brought up to date per second, lately. */
  fps?: number;
  /** How long a new picture took to arrive, ms. */
  frameMs?: number;
  /** The last picture's own pixels. */
  frame?: Pixels;
  fullscreen?: boolean;
  /** False where a page cannot go full screen (an iPhone's Safari). */
  canFullscreen?: boolean;
  wake?: WakeMethod;
  /** Opened from the home screen. */
  installed?: boolean;
}

export interface EnrolBody {
  key: string;
  profile: Profile;
  version: string;
  display?: DisplayInfo;
}

/** How far in from each side the screen draws, percent (0 to 10, steps of 0.5): a TV's overscan. */
export interface Edges {
  top: number;
  right: number;
  bottom: number;
  left: number;
}
export type TextScale = 100 | 115 | 130;
/** How big the hub draws a browser screen's pictures, always at the screen's shape. */
export type RenderSize = "match" | "half" | "1280x720" | "1920x1080";
/** How a screen drives its display, per screen on the hub (`vesper_types::DisplaySettings`). */
export interface DisplaySettings {
  /** null: the display's own best mode. */
  mode: DisplayMode | null;
  /** 0, or 180 for a screen hung upside down. */
  rotate: 0 | 180;
  edges: Edges;
  textScale: TextScale;
  /** A browser screen's picture size; left out at its default, "match". */
  renderSize?: RenderSize;
}
/** `PATCH /api/v1/screens/{slug}`: any of these; `display` is merged key by key. */
export interface PatchScreenBody {
  name?: string;
  layout?: string;
  display?: Partial<Omit<DisplaySettings, "edges">> & { edges?: Partial<Edges> };
}
/** The code to show while waiting, or `claimed` (and no code) when the key is already a screen's. */
export type EnrolAnswer = { code: string; claimed?: false } | { claimed: true; code?: undefined };
export interface ScreenState {
  screen: { id: number; slug: string; name: string };
  layout: Layout;
  rev: number;
  identifyUntil?: string;
  displaySettings?: DisplaySettings;
  calibrateUntil?: string;
}
export interface Heartbeat {
  version: string;
  page: string;
  rev: number;
  width: number;
  height: number;
  uptimeSecs: number;
  display?: DisplayInfo;
}

/* ---------- owner-facing ---------- */

export interface SessionInfo {
  id: number;
  createdAt: string;
  lastSeenAt: string;
  userAgent: string;
  current: boolean;
}

/** A key an agent signs in with (`/api/v1/keys`). */
export interface AgentKey {
  id: number;
  name: string;
  /** False: it may look, not change. */
  canChange: boolean;
  createdAt: string;
  lastUsedAt: string | null;
}

/** The answer to making one: the only time the key itself is sent. */
export interface NewAgentKey extends AgentKey {
  key: string;
}

/** The hub's `MAX_AGENT_KEYS`. */
export const AGENT_KEYS_MAX = 20;
/** The fewest characters the hub takes for its password. */
export const PASSWORD_MIN = 12;

export interface LayoutRef {
  slug: string;
  name: string;
}

export interface ScreenSummary {
  id: number;
  slug: string;
  name: string;
  layout: LayoutRef;
  online: boolean;
  lastSeenAt: string | null;
  page: string | null;
  rev: number | null;
  layoutRev: number;
  /** Online and still on an older revision a minute after the change (hubs from 2026-12-06). */
  behind?: boolean;
  version: string | null;
  profile: Profile;
  address: string | null;
  /** What the screen last read about its display; null for a screen that never said. */
  display: DisplayInfo | null;
  /** How it is set to drive that page. */
  displaySettings: DisplaySettings;
  /** While the panel fits the display: until when the screen shows the calibration card. */
  calibrateUntil?: string;
  /**
   * How long its rotation has stood still under messages (W24), so the countdown follows the
   * screen: absent from a hub before messages.
   */
  hold?: Hold;
}

/** `ScreenSummary.hold`: seconds held under messages that have ended, and the run up now. */
export interface Hold {
  secs: number;
  /** When the messages up now began to cover the screen. */
  since?: string;
  /** When the last of them ends. */
  until?: string;
}

/* ---------- messages (W23 to W26, D39) ---------- */

/** The hub's limits, as `vesper_types::message` has them. */
export const MESSAGE_TEXT_MAX = 140;
export const MESSAGE_TITLE_MAX = 32;
export const MESSAGE_SECS_MIN = 5;
export const MESSAGE_SECS_MAX = 12 * 3600;
export const MESSAGE_ACTIVE_MAX = 20;

/** A message as `GET /api/v1/messages` lists it. */
export interface MessageInfo {
  id: number;
  text: string;
  title?: string;
  /** For every screen (one claimed while it is up too). */
  everyScreen: boolean;
  /** The screens it names; empty when it is for every screen. */
  screens: { slug: string; name: string }[];
  sender: "panel" | "token";
  since: string;
  until: string;
  /** In the answer to a send only: messages ended to make room (at most 20 are up). */
  ended?: number[];
}

/** `POST /api/v1/messages`. `screens` by slug, name or id; none is every screen. */
export interface SendMessageBody {
  text: string;
  title?: string;
  screens?: (string | number)[];
  /** 5 to 43200; 60 when left out. */
  seconds?: number;
}

export interface PendingScreen {
  code: string;
  profile: Profile;
  firstSeenAt: string;
  display?: DisplayInfo | null;
}

export interface ScreensPage {
  items: ScreenSummary[];
  total: number;
  pending: PendingScreen[];
}

export interface ClaimBody {
  code: string;
  name: string;
  /** The layout's slug. */
  layout: string;
}

export interface LayoutListItem {
  slug: string;
  name: string;
  rev: number;
  /** The names of the screens using it. */
  screens: string[];
  updatedAt: string;
}

export interface Page<T> {
  items: T[];
  total: number;
}

export interface LayoutDetail {
  slug: string;
  name: string;
  rev: number;
  layout: Layout;
  screens: string[];
  /** When its live version was written (the hub sends it, as on LayoutListItem). */
  updatedAt: string;
}

export interface NewLayoutBody {
  name: string;
  from?: { template?: number; layout?: string; version?: number };
}

export interface SaveLayoutBody {
  layout: Layout;
  baseRev: number;
  summary?: string;
}

export interface SaveAnswer {
  rev: number;
  versionId: number;
  appliedTo: number;
}

export interface VersionItem {
  id: number;
  /** Not fixed by the plan: `{ slug, name }`, as ScreenSummary carries its layout. */
  layout: LayoutRef;
  rev: number;
  summary: string;
  createdAt: string;
  /** The snapshot's name, when this version has been saved as one. */
  snapshot?: string;
  /** The agent that made it, by its key's name; absent for the owner's own. */
  agent?: string;
}

/** Not fixed by the plan ("full layout"): the item plus its content. */
export interface VersionDetail extends VersionItem {
  content: Layout;
}

export interface RestoreAnswer {
  rev: number;
  versionId: number;
  appliedTo?: number;
}

/** Not fixed by the plan: the shape of a snapshot in `GET /api/v1/snapshots`. */
export interface SnapshotItem {
  id: number;
  name: string;
  versionId: number;
  layout: LayoutRef;
  rev: number;
  createdAt: string;
}

/** Not fixed by the plan: the shape of a template in `GET /api/v1/templates`. */
export interface TemplateItem {
  id: number;
  slug: string;
  name: string;
  builtin: boolean;
  createdAt: string;
}

export interface NewTemplateBody {
  name: string;
  from: { layout?: string; version?: number };
}

/* ---------- v2 catalog (plan 2026-11-12, C2 to C4) ---------- */

/**
 * A region's size class. Not fixed by the plan: the spelling on the wire. The spec (A1) writes
 * `hero`, `L`, `M`, `S`, `strip` and C4's example writes `"M"`, `"L"`; the panel uses exactly those.
 * `full` is a photo's: edge to edge between the top bar and the tab bar (decision W29).
 */
export const SIZES = ["hero", "L", "M", "S", "strip", "full"] as const;
export type Size = (typeof SIZES)[number];

/** C2: a rectangle on the screen in design units (1280 by 800) and its size class. */
export interface RegionDef {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  size: Size;
}

/** C2 and C4: a fixed arrangement of regions. Not the same thing as a layout template (TemplateItem). */
export interface PageTemplate {
  id: string;
  name: string;
  regions: RegionDef[];
}

/** C4: a page the catalog knows: a built-in one, with its template and default widgets. */
export interface PageDef {
  id: string;
  name: string;
  template: string;
  custom: boolean;
  regions: Record<string, WidgetSpec>;
}

/** C3: the option types, the only inputs the panel ever shows. */
export const OPTION_TYPES = [
  "toggle",
  "choice",
  "multi",
  "count",
  "poster",
  "place",
  "places",
  "symbol",
  "symbols",
  "checks",
  "machines",
  "feeds",
  "prayers",
  "dateFormat",
  "text",
] as const;
export type OptionType = (typeof OPTION_TYPES)[number];

export interface OptionChoice {
  id: string;
  label: string;
  /** An icon id the panel maps to a glyph (components/widget-icons.tsx); unknown ids draw none. */
  icon?: string;
  /** What it looks like, written out ("14:05", "2:05 PM"). */
  example?: string;
}

/**
 * C3: one option of a widget, as the catalog serves it (vesper-types `OptionSpec`, commit
 * b04eed2). A value left unset, or `null`, is the default; an option with `inherit` has a `null`
 * default and then reads the layout key it names (`"home"`, `"markets"`, `"zones.strip"`,
 * `"units.wind"`, `"formats.date"`): the panel offers that as "Same as layout", first.
 */
export interface OptionSpec {
  key: string;
  type: OptionType;
  /** One or two words. */
  label: string;
  /** `null` for an option that inherits, and for checks, machines and feeds ("all" or "the first `max`"). */
  default: unknown;
  /** The regions the option changes on the picture, for highlighting. */
  affects: "self" | string[];
  choices?: OptionChoice[];
  min?: number;
  max?: number;
  step?: number;
  presets?: number[];
  maxLen?: number;
  /** The layout key an unset value comes from. */
  inherit?: string;
}

/** The five prayers by option id, in the day's order (vesper-types `PRAYERS`). */
export const PRAYERS = ["fajr", "dhuhr", "asr", "maghrib", "isha"] as const;

/** A custom page's name is its tab on the screen (vesper-types `MAX_PAGE_NAME`). */
export const MAX_PAGE_NAME = 12;

/** C4: a widget kind the screen can draw. */
export interface WidgetDef {
  kind: string;
  name: string;
  icon: string;
  sizes: Size[];
  options: OptionSpec[];
  /** Per size, the posters the widget clears its contrast floors on. */
  fits: Partial<Record<Size, Poster[]>>;
}

export interface Catalog {
  /** v2: page templates. */
  templates: PageTemplate[];
  /** v2 (C4): the built-in pages with their templates and default widgets. Was `string[]` in v1. */
  pages: PageDef[];
  widgets: WidgetDef[];
  posters: { id: Poster; day: string; night: string }[];
  /** The calendar feeds' marker colours, always drawn on black (W18; hubs with calendar feeds). */
  markerColours?: { id: MarkerColour; day: string; night: string }[];
  dateFormats: { id: DateFormat; example: string; short?: string }[];
  clockFormats: ClockFormat[];
  temperatureUnits: TempUnit[];
  zones: string[];
  depths: Depth[];
  /** v0.1.25 keys the panel reads when present. */
  pagePosters?: Record<string, Poster[]>;
  dwell?: { min: number; max: number; default: number };
  /** The hub also sends these: now's time in each clock format, the themes, the most tickers a board holds. */
  clockExamples?: Partial<Record<ClockFormat, string>>;
  themes?: ThemeChoice[];
  maxTickers?: number;
  /** Your calendar's choices (hubs from 2026-11-12). */
  calendar?: CalendarCatalog;
  /** The dates and times to pick by example, written for today (hubs from 2026-11-12). */
  datePresets?: DatePreset[];
  timePresets?: TimePreset[];
  /** What the hub knows about itself (hubs from 2026-12-06): the address screens reach it at, `VESPER_HUB_URL`, null when unset. */
  hub?: { hubUrl: string | null };
}

/* ---------- calendar feeds (W17, W18) ---------- */

/** The fixed set a feed's marker colour comes from (vesper-types `MarkerColour`). */
export const MARKER_COLOURS = ["blue", "orange", "green", "pink", "yellow", "purple", "teal", "red"] as const;
export type MarkerColour = (typeof MARKER_COLOURS)[number];

/**
 * One calendar feed as the calendar widget reports it (vesper-types `FeedStatus`): its name and
 * colour, never its address. `updatedAt` is its last good read, absent when it has never read.
 */
/**
 * The photos widget's payload (vesper-types `PhotosPayload`, decisions D41 to D47): how many
 * photos the hub can show, each source's last listing, and its disk cache. No address, key or
 * file name: a source is named by its kind.
 */
export interface PhotosStatus {
  count: number;
  sources: PhotoSourceStatus[];
  cacheUsed: number;
  cacheCap: number;
}

export interface PhotoSourceStatus {
  kind: "immich" | "folder";
  count: number;
  /** Albums asked for (Immich only). */
  albums?: number;
  /** The last full listing; absent before the first. */
  listedAt?: string;
  stale: boolean;
  error?: string | null;
  /** Pictures left out: too many pixels, unreadable, not a picture inside. */
  skipped: number;
}

export interface FeedStatus {
  name: string;
  colour: MarkerColour;
  updatedAt?: string;
  stale: boolean;
  error?: string | null;
  /** Events in the feed as last read, and how many of them fall in the horizon. */
  events: number;
  upcoming: number;
  /** Events left out: a time zone nothing knows, or a value the hub cannot read. */
  skipped: number;
  /** Repeating events shown on their first date only (a rule outside what the hub works out). */
  firstOnly: number;
}

/* ---------- calendars from the panel (D48 to D50, W34) ---------- */

/** The most calendar feeds a hub reads, the config's and the panel's together. */
export const CALENDARS_MAX = 8;
/** The longest calendar name, in characters. */
export const CALENDAR_NAME_MAX = 16;
/** The hub's bounds on what it is sent. */
export const CALENDAR_URL_MAX = 2048;
export const CALENDAR_USERNAME_MAX = 254;
export const CALENDAR_PASSWORD_MAX = 256;

/** iCloud (Apple's server) or another CalDAV server the owner names. */
export type CalendarProvider = "icloud" | "caldav";

/** How one feed's reads are going (the calendar widget's `FeedStatus`, without name and colour). */
export interface CalendarReadStatus {
  updatedAt?: string | null;
  events: number;
  upcoming: number;
  skipped: number;
  firstOnly: number;
  stale: boolean;
  error?: string | null;
}

/** A CalDAV account as the hub shows it: never its password. `server` is a host. */
export interface CalendarAccount {
  id: number;
  provider: CalendarProvider;
  username: string;
  server: string;
}

/**
 * One feed in `GET /api/v1/calendars`. A config feed has no id and is changed in the config
 * file; a panel feed is a pasted link or a calendar on an account. A link shows as its host only.
 */
export interface CalendarFeed {
  id: number | null;
  source: "config" | "panel";
  kind: "link" | "caldav";
  name: string;
  colour: MarkerColour;
  host: string;
  account: CalendarAccount | null;
  /** null until the hub has read it once. */
  status: CalendarReadStatus | null;
  /** On an added link: what the test read found. */
  test?: { events: number; upcoming: number };
}

export interface CalendarList {
  feeds: CalendarFeed[];
  max: number;
  homeZone: string;
  horizonDays: number;
  /** Apple's page on app-specific passwords. */
  icloudHelp: string;
}

export interface AddLinkBody {
  url: string;
  name: string;
  colour?: MarkerColour;
}

export interface CalendarSignIn {
  provider: CalendarProvider;
  /** Other server only. */
  server?: string;
  username: string;
  password: string;
}

/** A calendar found on an account. `id` is the hub's handle for it, not its address. */
export interface FoundCalendar {
  id: string;
  name: string;
  colour: MarkerColour | null;
  host: string;
  /** Already on the hub. */
  added: boolean;
}

export interface DiscoverAnswer {
  account: { provider: CalendarProvider; username: string; server: string };
  calendars: FoundCalendar[];
}

export interface AddAccountBody extends CalendarSignIn {
  calendars: { id: string; name: string; colour?: MarkerColour }[];
}

export interface EditCalendarBody {
  name?: string;
  colour?: MarkerColour;
  url?: string;
}

/* ---------- v2 search (C6) ---------- */

export const SYMBOL_GROUPS = ["us", "egypt", "currency", "metals", "energy"] as const;
export type SymbolGroup = (typeof SYMBOL_GROUPS)[number];

/** C6: one symbol from the hub's curated catalogue (vesper-server `symbols.yaml`). */
export interface SymbolHit {
  symbol: string;
  name: string;
  /** One word, as `symbols.yaml` has it: Index, Volatility, Yield, Fund, Stock, Currency, Crypto, Metal, Oil, Gas, Fuel. */
  kind: string;
  exchange: string;
  group: SymbolGroup;
  /** The quote cache's last reading, with its time and source (feat/v2-server); null when none. */
  quote: { price: number; changePct: number; at: string; source: string } | null;
}

/**
 * One widget's data as `GET /api/v1/widgets` serves it (the screen's own route; vesper-server
 * routes.rs): every number with its source and time. The panel reads the homelab checks and the
 * machines from it until the hub has search routes for them.
 */
export interface WidgetData {
  id: string;
  ok: boolean;
  updatedAt: string;
  source: string;
  stale: boolean;
  payload: unknown;
  /** Why the last read failed, on a failed or stale widget; absent when it is fresh. */
  error?: string | null;
}

/** A changed area in design units (1280 by 800): `X-Vesper-Changed: x,y,w,h;...` (C6). */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * C6: `GET /api/v1/versions/{id}/changed?page=` answers `{ rects, page, before }` (the hub
 * always sends all three): `page` is the one the rects are on (the one asked for, else the
 * first that changed, else the one that moved or the first switched on), `before` the previous
 * version's id, null for a layout's first, so History draws a before and after pair from one call.
 */
export interface ChangedAnswer {
  rects: Rect[];
  page: string;
  before: number | null;
}

export type VersionKind = "version" | "snapshot";
export type ScreenStatus = "online" | "offline";

/**
 * Not fixed by the plan: how many items a `page=` holds. The panel reads `total` and
 * counts pages with this. The mock hub uses the same number.
 */
export const PAGE_SIZE = 20;

export const PAGE_NAMES: Record<string, string> = {
  now: "NOW",
  homelab: "HOMELAB",
  world: "WORLD",
  sky: "SKY",
  weather: "WEATHER",
  markets: "MARKETS",
  money: "MONEY",
  ahead: "AHEAD",
};

export const pageName = (id: string): string => PAGE_NAMES[id] ?? id.toUpperCase();
