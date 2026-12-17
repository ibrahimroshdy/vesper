/**
 * Every date, time and status line the panel prints, in one module. Times are 24 h (`14:02`),
 * dates `11 Nov`, the year only when it is not this year. Calendar days come from the
 * viewer's own zone, never from `toISOString()`. No middle dots: commas.
 */
import { type Depth, type Profile, screenName, type WallSummary } from "../api/types";

const parts = (ms: number) => {
  const p = new Intl.DateTimeFormat("en-GB", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).formatToParts(ms);
  const get = (t: string) => p.find((x) => x.type === t)!.value;
  return { y: get("year"), m: get("month"), d: get("day") };
};

/** The calendar day an instant falls on, in the viewer's zone: `2026-11-11`. */
export function dayKey(iso: string | number): string {
  const { y, m, d } = parts(typeof iso === "number" ? iso : Date.parse(iso));
  return `${y}-${m}-${d}`;
}

const time = (ms: number) =>
  new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hour12: false }).format(ms);

const shortDate = (ms: number, withYear: boolean) =>
  new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    ...(withYear ? { year: "numeric" } : {}),
  }).format(ms);

/** `14:02` today, `4 Nov, 14:02` this year, `4 Nov 2025, 14:02` before. */
export function when(iso: string, now = Date.now()): string {
  const ms = Date.parse(iso);
  if (dayKey(ms) === dayKey(now)) return time(ms);
  const sameYear = parts(ms).y === parts(now).y;
  return `${shortDate(ms, !sameYear)}, ${time(ms)}`;
}

/** A day heading: Today, Yesterday, or `Tuesday 4 Nov`. */
export function dayLabel(key: string, now = Date.now()): string {
  if (key === dayKey(now)) return "Today";
  if (key === dayKey(now - 86_400_000)) return "Yesterday";
  const [y, m, d] = key.split("-").map(Number) as [number, number, number];
  const noon = new Date(y, m - 1, d, 12).getTime();
  const sameYear = String(y) === parts(now).y;
  return new Intl.DateTimeFormat("en-GB", {
    weekday: "long",
    day: "numeric",
    month: "short",
    ...(sameYear ? {} : { year: "numeric" }),
  }).format(noon);
}

/** One line in words about a wall: `Online, on MARKETS, v0.5.2` or `Offline since 14:02`. */
export function wallLine(w: WallSummary, now = Date.now()): string {
  if (w.online) {
    const bits = ["Online"];
    if (w.screen) bits.push(`on ${screenName(w.screen)}`);
    if (w.version) bits.push(w.version);
    return bits.join(", ");
  }
  if (!w.lastSeenAt) return "Not seen yet";
  return `Offline since ${when(w.lastSeenAt, now)}`;
}

/**
 * The truth check: the wall says which revision it draws, and the hub says it is `behind` only
 * when it is online and still on an older one a minute after the change (a wall takes a poll to
 * catch up; a browser wall never is, the hub draws it the live layout). Words, never a number.
 */
export function revMismatch(w: WallSummary): string | null {
  return w.behind ? "Not showing the latest change yet" : null;
}

/** Where the wall stands with its layout's latest change, in words. */
export function revLine(w: WallSummary): string {
  if (w.rev === null) return "Has not said what it shows yet";
  if (!w.online) return w.rev === w.layoutRev ? "It has the latest change" : "It takes the latest change when it is back";
  if (w.behind) return "Not showing the latest change yet";
  return w.rev === w.layoutRev ? "Showing the latest change" : "Catching up with the latest change";
}

const DEPTH_WORDS: Record<Depth, string> = {
  rgb: "full colour",
  rgb565: "16-bit colour",
  gray: "greyscale",
  bw: "black and white",
  "three-colour": "three colours",
};

export function profileLine(p: Profile): string {
  const rate =
    p.refreshSecs <= 1 ? "a frame a second" : `a frame every ${p.refreshSecs} s`;
  return `${p.width} by ${p.height}, ${DEPTH_WORDS[p.depth] ?? p.depth}, ${rate}`;
}

/** The hub's version as one line ("v0.1.26"), from /api/v1/health; null when there is nothing to say. */
export function hubVersion(v: string | undefined | null): string | null {
  const t = (v ?? "").trim();
  if (!t) return null;
  return /^\d/.test(t) ? `v${t}` : t;
}
