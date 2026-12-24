/**
 * What the mock hub's search routes (plan C6) search: a small list of real cities (names,
 * countries, regions, coordinates, IANA zones), the hub's own curated symbols (symbols.yaml) with
 * the screen's board readings (fixtures/live/markets.json, Yahoo Finance, captured 2026-10-28) as
 * the quote cache; and the homelab and cluster widgets of the live captures of 2026-10-22, which
 * `GET /api/v1/widgets` serves (the hub has no check or machine search yet).
 * Node only, like frame.ts: it reads the repo's fixtures from disk.
 */
import { readFileSync } from "node:fs";
import type { CountryHit, Place, SymbolGroup, SymbolHit, WidgetData } from "../api/types";
import { parse as parseYaml } from "yaml";
import { fold } from "../lib/places";

const P = (name: string, country: string, admin: string | null, lat: number, lon: number, zone: string): Place => ({
  name,
  country,
  admin,
  lat,
  lon,
  zone,
});

export const PLACES: Place[] = [
  P("Cairo", "Egypt", "Cairo Governorate", 30.0444, 31.2357, "Africa/Cairo"),
  P("Alexandria", "Egypt", "Alexandria Governorate", 31.2001, 29.9187, "Africa/Cairo"),
  P("Giza", "Egypt", "Giza Governorate", 30.0131, 31.2089, "Africa/Cairo"),
  P("London", "United Kingdom", "England", 51.5074, -0.1278, "Europe/London"),
  P("London", "Canada", "Ontario", 42.9849, -81.2453, "America/Toronto"),
  P("Londrina", "Brazil", "Paraná", -23.3045, -51.1696, "America/Sao_Paulo"),
  P("Londonderry", "United Kingdom", "Northern Ireland", 54.9966, -7.3086, "Europe/London"),
  P("New York", "United States", "New York", 40.7128, -74.006, "America/New_York"),
  P("Toronto", "Canada", "Ontario", 43.6532, -79.3832, "America/Toronto"),
  P("Edmonton", "Canada", "Alberta", 53.5461, -113.4938, "America/Edmonton"),
  P("Vancouver", "Canada", "British Columbia", 49.2827, -123.1207, "America/Vancouver"),
  P("Los Angeles", "United States", "California", 34.0522, -118.2437, "America/Los_Angeles"),
  P("San Francisco", "United States", "California", 37.7749, -122.4194, "America/Los_Angeles"),
  P("Chicago", "United States", "Illinois", 41.8781, -87.6298, "America/Chicago"),
  P("Mexico City", "Mexico", null, 19.4326, -99.1332, "America/Mexico_City"),
  P("São Paulo", "Brazil", "São Paulo", -23.5505, -46.6333, "America/Sao_Paulo"),
  P("Paris", "France", "Île-de-France", 48.8566, 2.3522, "Europe/Paris"),
  P("Berlin", "Germany", "Berlin", 52.52, 13.405, "Europe/Berlin"),
  P("Amsterdam", "Netherlands", "North Holland", 52.3676, 4.9041, "Europe/Amsterdam"),
  P("Madrid", "Spain", "Community of Madrid", 40.4168, -3.7038, "Europe/Madrid"),
  P("Lisbon", "Portugal", null, 38.7223, -9.1393, "Europe/Lisbon"),
  P("Rome", "Italy", "Lazio", 41.9028, 12.4964, "Europe/Rome"),
  P("Athens", "Greece", "Attica", 37.9838, 23.7275, "Europe/Athens"),
  P("Istanbul", "Türkiye", "Istanbul", 41.0082, 28.9784, "Europe/Istanbul"),
  P("Amman", "Jordan", "Amman Governorate", 31.9454, 35.9284, "Asia/Amman"),
  P("Riyadh", "Saudi Arabia", "Riyadh Province", 24.7136, 46.6753, "Asia/Riyadh"),
  P("Mecca", "Saudi Arabia", "Makkah Province", 21.3891, 39.8579, "Asia/Riyadh"),
  P("Doha", "Qatar", null, 25.2854, 51.531, "Asia/Qatar"),
  P("Dubai", "United Arab Emirates", "Dubai", 25.2048, 55.2708, "Asia/Dubai"),
  P("Casablanca", "Morocco", null, 33.5731, -7.5898, "Africa/Casablanca"),
  P("Lagos", "Nigeria", "Lagos State", 6.5244, 3.3792, "Africa/Lagos"),
  P("Nairobi", "Kenya", null, -1.2921, 36.8219, "Africa/Nairobi"),
  P("Johannesburg", "South Africa", "Gauteng", -26.2041, 28.0473, "Africa/Johannesburg"),
  P("Mumbai", "India", "Maharashtra", 19.076, 72.8777, "Asia/Kolkata"),
  P("Singapore", "Singapore", null, 1.3521, 103.8198, "Asia/Singapore"),
  P("Hong Kong", "Hong Kong", null, 22.3193, 114.1694, "Asia/Hong_Kong"),
  P("Seoul", "South Korea", null, 37.5665, 126.978, "Asia/Seoul"),
  P("Tokyo", "Japan", "Tokyo", 35.6762, 139.6503, "Asia/Tokyo"),
  P("Sydney", "Australia", "New South Wales", -33.8688, 151.2093, "Australia/Sydney"),
];

/** Names first, then the rest: a name that starts with the words, then one that holds them. */
export function searchPlaces(q: string): Place[] {
  const n = fold(q.trim());
  if (n.length < 2) return [];
  const starts = PLACES.filter((p) => fold(p.name).startsWith(n));
  const holds = PLACES.filter((p) => !starts.includes(p) && (fold(p.name).includes(n) || fold(p.country).startsWith(n)));
  // The hub answers at most 10 (feat/v2-server).
  return [...starts, ...holds].slice(0, 10);
}

/* ---------- symbols ---------- */

interface LiveQuote {
  symbol: string;
  market: string;
  label: string;
  last: number;
  changePct: number;
  asOf: number;
}

const recorded = (json: string) =>
  JSON.parse(json) as {
    source: string;
    updatedAt: string;
    payload: Record<string, unknown>;
  };

const markets = recorded(readFileSync(new URL("../../../fixtures/live/markets.json", import.meta.url), "utf8"));
const live = markets.payload.quotes as LiveQuote[];

/**
 * The curated catalogue: the hub's own (`crates/vesper-server/src/symbols.yaml`, every symbol
 * checked live), in its order, so the mock offers exactly the hub's names, kinds and groups.
 */
const CURATED = parseYaml(
  readFileSync(new URL("../../../crates/vesper-server/src/symbols.yaml", import.meta.url), "utf8"),
) as Omit<SymbolHit, "quote">[];

export const SYMBOLS: SymbolHit[] = CURATED.map((s) => {
  const q = live.find((x) => x.symbol === s.symbol);
  return {
    ...s,
    quote: q
      ? { price: q.last, changePct: q.changePct, at: new Date(q.asOf * 1000).toISOString(), source: markets.source }
      : null,
  };
});

/**
 * As the hub's `search_symbols`: no words, the whole catalogue or the group's; else a symbol
 * matching exactly first, then names and symbols that start with the words, then the rest that
 * hold them (or whose kind starts with them), catalogue order within each.
 */
export function searchSymbols(q: string, group: SymbolGroup | null): SymbolHit[] {
  const n = q.trim().toLowerCase();
  const inGroup = SYMBOLS.filter((s) => !group || s.group === group);
  if (!n) return inGroup;
  const rank = (s: SymbolHit): number | null => {
    const [sym, name, kind] = [s.symbol.toLowerCase(), s.name.toLowerCase(), s.kind.toLowerCase()];
    if (sym === n) return 0;
    if (name.startsWith(n) || sym.startsWith(n) || sym.replace(/^\^+/, "").startsWith(n)) return 1;
    if (name.includes(n) || sym.includes(n) || kind.startsWith(n)) return 2;
    return null;
  };
  return inGroup
    .map((s, i) => ({ s, i, r: rank(s) }))
    .filter((x): x is { s: SymbolHit; i: number; r: number } => x.r !== null)
    .sort((a, b) => a.r - b.r || a.i - b.i)
    .map((x) => x.s);
}

/* ---------- the screen's widgets (GET /api/v1/widgets), as captured live ---------- */

/**
 * The photos widget as the hub serves it (vesper-types `PhotosPayload`), written by hand: an
 * Immich source read fine and a folder whose last listing failed, kept and marked stale.
 */
export const PHOTOS_WIDGET = {
  id: "photos",
  ok: true,
  updatedAt: "2026-10-22T06:00:00.000Z",
  source: "Immich and a folder",
  stale: true,
  error: "cannot read the folder: not found",
  payload: {
    count: 352,
    sources: [
      { kind: "immich", count: 214, albums: 2, listedAt: "2026-10-22T06:00:00.000Z", stale: false, skipped: 0 },
      { kind: "folder", count: 138, listedAt: "2026-10-22T05:45:00.000Z", stale: true, error: "cannot read the folder: not found", skipped: 3 },
    ],
    cacheUsed: 48_234_496,
    cacheCap: 209_715_200,
  },
};

/**
 * The homelab and cluster widgets as the hub serves them, from the live captures, a calendar
 * of three feeds, written by hand (`fixtures/calendar/widget.json`: Family, School, Work), and
 * the photos' sources.
 */
export const WIDGET_DATA: WidgetData[] = [
  recorded(readFileSync(new URL("../../../fixtures/live/homelab-gatus.json", import.meta.url), "utf8")),
  recorded(readFileSync(new URL("../../../fixtures/live/cluster.json", import.meta.url), "utf8")),
  JSON.parse(readFileSync(new URL("../../../fixtures/calendar/widget.json", import.meta.url), "utf8")),
  PHOTOS_WIDGET,
] as unknown as WidgetData[];

/**
 * Countries for the holiday picker: the hub's own list (the tz database's names, in the committed
 * catalog) with Nager.Date's coverage as recorded 2026-11-12
 * (crates/vesper-server/fixtures/nager-countries-available.json): Saudi Arabia, for one, is not
 * covered.
 */
const CAL = JSON.parse(readFileSync(new URL("../../../fixtures/hub/catalog.json", import.meta.url), "utf8")).calendar as {
  countries: { code: string; name: string }[];
};
const COVERED = new Set(
  (
    JSON.parse(
      readFileSync(new URL("../../../crates/vesper-server/fixtures/nager-countries-available.json", import.meta.url), "utf8"),
    ) as { countryCode: string }[]
  ).map((c) => c.countryCode),
);

export function searchCountries(q: string): CountryHit[] {
  const w = q.trim().toLowerCase();
  return CAL.countries
    .filter(
      (c) =>
        !w ||
        c.code.toLowerCase() === w ||
        c.name.toLowerCase().startsWith(w) ||
        c.name
          .toLowerCase()
          .split(/[^a-z0-9]+/)
          .some((x) => x.startsWith(w)),
    )
    .map((c) => ({ code: c.code, name: c.name, publicHolidays: COVERED.has(c.code) }))
    .sort((a, b) => a.name.localeCompare(b.name));
}
