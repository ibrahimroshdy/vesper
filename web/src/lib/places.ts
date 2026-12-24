/**
 * Places in words: a city's time against home ("2 h behind"), the local time there, the part
 * of a name a search matched, the recent list, and a dot on a tiny world map. A zone is never
 * shown as an IANA id (spec A2: pick a city, never `America/New_York`).
 */
import type { Place } from "../api/types";

/** Minutes east of UTC that `zone` is at the instant `at`. */
function offsetMinutes(zone: string, at: number): number {
  const parts = new Intl.DateTimeFormat("en-GB", {
    timeZone: zone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).formatToParts(at);
  const n = (t: string) => Number(parts.find((p) => p.type === t)!.value);
  const screen = Date.UTC(n("year"), n("month") - 1, n("day"), n("hour"), n("minute"));
  return Math.round((screen - Math.floor(at / 60_000) * 60_000) / 60_000);
}

export function offsetWords(zone: string, home: string, at = Date.now()): string {
  const d = offsetMinutes(zone, at) - offsetMinutes(home, at);
  if (d === 0) return "Same time";
  const a = Math.abs(d);
  const h = Math.floor(a / 60);
  const m = a % 60;
  const len = h && m ? `${h} h ${m} min` : h ? `${h} h` : `${m} min`;
  return `${len} ${d < 0 ? "behind" : "ahead"}`;
}

export const localTime = (zone: string, at = Date.now()) =>
  new Intl.DateTimeFormat("en-GB", { timeZone: zone, hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).format(at);

/** Lower case, accents off: "São Paulo" is found by "sao". */
export const fold = (s: string) =>
  s
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase();

/** The name split around the first match of `q`, accent-blind, for a highlight. */
export function matchParts(name: string, q: string): { text: string; hit: boolean }[] {
  const needle = fold(q.trim());
  if (!needle) return [{ text: name, hit: false }];
  // Fold letter by letter so the indexes still point into the name as written.
  const letters = [...name];
  const folded = letters.map((c) => fold(c));
  const flat = folded.join("");
  const at = flat.indexOf(needle);
  if (at < 0) return [{ text: name, hit: false }];
  let pos = 0;
  let start = -1;
  let end = -1;
  for (let i = 0; i < letters.length; i++) {
    if (start < 0 && pos >= at) start = i;
    pos += folded[i]!.length;
    if (start >= 0 && pos >= at + needle.length) {
      end = i + 1;
      break;
    }
  }
  const out: { text: string; hit: boolean }[] = [];
  const before = letters.slice(0, start).join("");
  const hit = letters.slice(start, end).join("");
  const after = letters.slice(end).join("");
  if (before) out.push({ text: before, hit: false });
  out.push({ text: hit, hit: true });
  if (after) out.push({ text: after, hit: false });
  return out;
}

/** Two Londons are two places. */
export const placeKey = (p: Place) => `${p.name}|${p.admin ?? ""}|${p.country}|${p.zone}`;

export const RECENT_MAX = 6;

export function pushRecent(list: Place[], p: Place, max = RECENT_MAX): Place[] {
  return [p, ...list.filter((x) => placeKey(x) !== placeKey(p))].slice(0, max);
}

/** "Ontario, Canada" or "United Kingdom". */
/** Region and country, as far as the geocoder gave them ("England, United Kingdom"; the country can be empty). */
export const placeLine = (p: Place) =>
  [p.admin && p.admin !== p.name ? p.admin : "", p.country].filter((x) => x.trim() !== "").join(", ");

/** A dot on an equirectangular world map, in percentages from the top left. */
export function mapDot(lat: number, lon: number): { x: number; y: number } {
  return { x: ((lon + 180) / 360) * 100, y: ((90 - lat) / 180) * 100 };
}

const RECENT_KEY = "vesper:recent-places";

/** The recent list lives in this browser only; a blocked storage just means no recents. */
export function readRecent(): Place[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    const v = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(v) ? (v as Place[]).filter((p) => p && typeof p.name === "string") : [];
  } catch {
    return [];
  }
}

export function rememberPlace(p: Place) {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(pushRecent(readRecent(), p)));
  } catch {
    /* private window: no recents */
  }
}

/** The line the layout's Place section shows while the layout has no place of its own; null once it has one. */
export function placePrompt(home: Place | null | undefined): string | null {
  if (home) return null;
  return "Set this layout's place. Its sun, weather and prayers follow it, and this layout has none yet.";
}
