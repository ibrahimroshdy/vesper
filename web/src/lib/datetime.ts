/**
 * Date and time (spec "Date and time and the top bar"): the layout's formats with the hub's
 * defaults filled in, which preset card is the current one, and the mock hub's copy of the
 * screen's writing of a date and a time (vesper-core `format::date_line`, `hm`, `hms`), so the
 * mock's examples read as the hub's.
 */
import type { ClockFormat, DateFormat, DatePreset, Formats, Layout, MeridiemCase, TimePreset, WeekdayStyle } from "../api/types";

export const BAR = "bar";
export const TOP_BAR = "top-bar";

/** The formats with every missing field its default. */
export function formatsOf(l: Layout): Required<Formats> {
  const f = l.formats;
  return {
    date: f.date,
    clock: f.clock,
    temperature: f.temperature,
    weekday: f.weekday ?? "off",
    year: f.year ?? true,
    seconds: f.seconds ?? false,
    meridiem: f.meridiem ?? "upper",
    leadingZero: f.leadingZero ?? null,
  };
}

/** The same formats, written back with the defaults left off (as the hub writes them). */
export function withFormats(l: Layout, change: Partial<Formats>): Layout {
  const next: Formats = { ...formatsOf(l), ...change };
  const out: Formats = { date: next.date, clock: next.clock, temperature: next.temperature };
  if (next.weekday && next.weekday !== "off") out.weekday = next.weekday;
  if (next.year === false) out.year = false;
  if (next.seconds) out.seconds = true;
  if (next.meridiem === "lower") out.meridiem = "lower";
  if (next.leadingZero !== null && next.leadingZero !== undefined) out.leadingZero = next.leadingZero;
  return { ...l, formats: out };
}

export const isDatePreset = (f: Required<Formats>, p: DatePreset) => f.date === p.date && f.weekday === p.weekday && f.year === p.year;
export const isTimePreset = (f: Required<Formats>, p: TimePreset) => f.clock === p.clock && f.seconds === p.seconds && f.meridiem === p.meridiem;

/** Whether the hours have their leading zero now. */
export const leadingZeroOn = (f: Required<Formats>) => f.leadingZero ?? f.clock === "24h";

/* ---------- the screen's writing, for the mock hub ---------- */

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

export interface Parts {
  year: number;
  month: number;
  day: number;
  weekday: number;
  h: number;
  m: number;
  s: number;
}

/** A unix time's parts in a zone. */
export function partsIn(unixMs: number, zone: string): Parts {
  const f = new Intl.DateTimeFormat("en-GB", {
    timeZone: zone,
    year: "numeric",
    month: "numeric",
    day: "numeric",
    weekday: "short",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
    hourCycle: "h23",
  }).formatToParts(unixMs);
  const get = (t: string) => f.find((p) => p.type === t)?.value ?? "0";
  const wd = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].indexOf(get("weekday"));
  return { year: +get("year"), month: +get("month"), day: +get("day"), weekday: wd, h: +get("hour"), m: +get("minute"), s: +get("second") };
}

const two = (n: number) => String(n).padStart(2, "0");

function longDate(f: DateFormat, p: Parts): string {
  const mon = MONTHS[p.month - 1]!;
  switch (f) {
    case "weekday-day-month":
      return `${p.day} ${mon} ${p.year}`;
    case "day-month-year":
      return `${two(p.day)}/${two(p.month)}/${p.year}`;
    case "month-day-year":
      return `${mon} ${p.day}, ${p.year}`;
    case "iso":
      return `${p.year}-${two(p.month)}-${two(p.day)}`;
    case "day-mon-year":
      return `${p.day} ${mon.slice(0, 3)} ${p.year}`;
    case "month-day-slash":
      return `${two(p.month)}/${two(p.day)}/${p.year}`;
    case "day-month-dot":
      return `${two(p.day)}.${two(p.month)}.${p.year}`;
  }
}

function shortDate(f: DateFormat, p: Parts): string {
  const mon = MONTHS[p.month - 1]!.slice(0, 3);
  switch (f) {
    case "weekday-day-month":
    case "day-mon-year":
      return `${p.day} ${mon}`;
    case "day-month-year":
      return `${two(p.day)}/${two(p.month)}`;
    case "month-day-year":
      return `${mon} ${p.day}`;
    case "iso":
      return `${two(p.month)}-${two(p.day)}`;
    case "month-day-slash":
      return `${two(p.month)}/${two(p.day)}`;
    case "day-month-dot":
      return `${two(p.day)}.${two(p.month)}.`;
  }
}

/** A date on one line, as the screen writes it. */
export function dateLine(s: { date: DateFormat; weekday: WeekdayStyle; year: boolean }, p: Parts): string {
  const mon = MONTHS[p.month - 1]!;
  const date =
    s.year || s.date === "iso"
      ? longDate(s.date, p)
      : s.date === "weekday-day-month"
        ? `${p.day} ${mon}`
        : s.date === "month-day-year"
          ? `${mon} ${p.day}`
          : shortDate(s.date, p);
  if (s.weekday === "off") return date;
  const day = WEEKDAYS[p.weekday]!;
  const w = s.weekday === "short" ? day.slice(0, 3) : day;
  return s.date === "month-day-year" ? `${w}, ${date}` : `${w} ${date}`;
}

/** A time as the screen writes it. */
export function timeText(c: { clock: ClockFormat; meridiem: MeridiemCase; leadingZero: boolean | null }, p: Parts, seconds: boolean): string {
  const zero = c.leadingZero ?? c.clock === "24h";
  const h = c.clock === "24h" ? p.h : p.h % 12 === 0 ? 12 : p.h % 12;
  const hh = zero ? two(h) : String(h);
  const tail = seconds ? `:${two(p.m)}:${two(p.s)}` : `:${two(p.m)}`;
  if (c.clock === "24h") return `${hh}${tail}`;
  const mer = p.h < 12 ? "AM" : "PM";
  return `${hh}${tail} ${c.meridiem === "lower" ? mer.toLowerCase() : mer}`;
}

/** The hub's presets (vesper-server `catalog::date_presets`, `time_presets`), written for `p`. */
export function datePresets(p: Parts): DatePreset[] {
  const rows: [string, DateFormat, WeekdayStyle, boolean][] = [
    ["long-weekday", "weekday-day-month", "full", true],
    ["short-weekday", "day-mon-year", "short", true],
    ["long", "weekday-day-month", "off", true],
    ["long-no-year", "weekday-day-month", "off", false],
    ["short-no-year", "day-mon-year", "off", false],
    ["day-month-year", "day-month-year", "off", true],
    ["month-day-year", "month-day-slash", "off", true],
    ["iso", "iso", "off", true],
    ["dots", "day-month-dot", "off", true],
    ["us-weekday", "month-day-year", "full", false],
  ];
  return rows.map(([id, date, weekday, year]) => ({ id, date, weekday, year, example: dateLine({ date, weekday, year }, p) }));
}

export function timePresets(p: Parts): TimePreset[] {
  const rows: [string, ClockFormat, boolean, MeridiemCase][] = [
    ["24h", "24h", false, "upper"],
    ["24h-seconds", "24h", true, "upper"],
    ["12h", "12h", false, "upper"],
    ["12h-seconds", "12h", true, "upper"],
    ["12h-lower", "12h", false, "lower"],
  ];
  return rows.map(([id, clock, seconds, meridiem]) => ({ id, clock, seconds, meridiem, example: timeText({ clock, meridiem, leadingZero: null }, p, seconds) }));
}
