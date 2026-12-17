/**
 * Your calendar in the panel (spec 2026-11-12-vesper-your-calendar): the layout's calendar with
 * the hub's defaults filled in, the country of its place, the method "Auto" picks there, and
 * what each part says in words. The hub decides the same from vesper-core; the catalog carries
 * the tables (`calendar`), so the two never disagree.
 */
import type { Calendar, CalendarCatalog, Catalog, Layout } from "../api/types";
import { DEFAULT_CALENDAR } from "../api/types";

/** The layout's calendar, every missing field its default (as serde's defaults on the hub). */
export function calendarOf(l: Layout): Calendar {
  const c = (l.calendar ?? {}) as Partial<Calendar>;
  return {
    rhythm: c.rhythm ?? DEFAULT_CALENDAR.rhythm,
    instead: { ...DEFAULT_CALENDAR.instead, ...(c.instead ?? {}) },
    prayer: { ...DEFAULT_CALENDAR.prayer, ...(c.prayer ?? {}) },
    hijri: c.hijri ?? null,
    holidays: { ...DEFAULT_CALENDAR.holidays, ...(c.holidays ?? {}) },
  };
}

/** The same layout with its calendar changed. */
export function withCalendar(l: Layout, f: (c: Calendar) => Calendar): Layout {
  return { ...l, calendar: f(calendarOf(l)) };
}

/** Whether the date shows the Hijri date: its own setting, else on with prayer times. */
export const hijriOn = (c: Calendar) => c.hijri ?? c.rhythm === "prayer";

/**
 * The country of the layout's place: its code, else its zone's country, else the home zone's; none
 * for a zone that is no country's (UTC), as vesper-core's `place_country`.
 */
export function placeCountry(l: Layout, cal: CalendarCatalog | undefined): string | null {
  if (!cal) return l.home?.countryCode ?? null;
  if (l.home) return l.home.countryCode ?? cal.zoneCountries[l.home.zone] ?? null;
  return cal.zoneCountries[l.zones.home] ?? null;
}

export const countryName = (cal: CalendarCatalog | undefined, code: string) =>
  cal?.countries.find((c) => c.code === code)?.name ?? code;

/** The method "Auto" picks for a country. */
export const autoMethod = (cal: CalendarCatalog, country: string | null) =>
  (country ? cal.methodByCountry[country] : undefined) ?? cal.methodDefault;

export const methodName = (cal: CalendarCatalog, id: number) => cal.methods.find((m) => m.id === id)?.name ?? `Method ${id}`;

/** "Auto: Egyptian General Authority of Survey for Egypt". */
export function autoWords(l: Layout, cal: CalendarCatalog): string {
  const country = placeCountry(l, cal);
  const name = methodName(cal, autoMethod(cal, country));
  return country ? `Auto: ${name} for ${countryName(cal, country)}` : `Auto: ${name}`;
}

/** The countries the layout shows holidays for, the place's first when it is among them. */
export function holidayCountries(l: Layout, cal: CalendarCatalog | undefined): string[] {
  const c = calendarOf(l);
  const own = placeCountry(l, cal);
  if (c.holidays.countries) return c.holidays.countries;
  return own ? [own] : [];
}

/** Whether the place is far enough north or south for the high-latitude rule to matter. */
export function highLatitude(l: Layout, cal: CalendarCatalog | undefined): boolean {
  const lat = l.home?.lat;
  return lat !== undefined && Math.abs(lat) >= (cal?.highLatitude ?? 48);
}

/** The market closures the hub has, in words: "NYSE 2026 and 2027, EGX 2026". */
export function closureWords(cal: CalendarCatalog): string {
  return Object.entries(cal.closures)
    .sort(([a], [b]) => b.localeCompare(a))
    .map(([ex, years]) => `${ex} ${years.length > 1 ? `${years.slice(0, -1).join(", ")} and ${years.at(-1)}` : years[0]}`)
    .join(", ");
}

/** The exchanges whose closures stop before `year` (EGX has not published 2027). */
export function closuresMissing(cal: CalendarCatalog, year: number): string[] {
  return Object.entries(cal.closures)
    .filter(([, years]) => !years.includes(year))
    .map(([ex]) => ex);
}

/** A widget kind's name from the catalog ("weather-now" to "Weather"). */
export const widgetName = (cat: Catalog, kind: string) => cat.widgets.find((w) => w.kind === kind)?.name ?? kind;

/**
 * What a prayer widget shows when the layout's daily rhythm is not prayer times, as the wall draws
 * it (W8); null when it shows what its name says.
 */
export function standsFor(l: Layout, cat: Catalog, screen: string, kind: string): string | null {
  const { rhythm, instead } = calendarOf(l);
  if (rhythm === "prayer") return null;
  if (kind === "next-prayer")
    return rhythm === "sun" ? "Shows the next sun time" : `Shows ${widgetName(cat, screen === "sky" ? instead.sky : instead.now)} instead`;
  if (kind === "prayer-list") return rhythm === "sun" ? "Shows the day's sun times" : "Shows what is ahead";
  return null;
}

/** What the calendar changed, one line each, as the hub says it (store/summary.rs). */
export function calendarChanges(a: Layout, b: Layout, cat?: Catalog): string[] {
  const named = (kind: string) => (cat ? widgetName(cat, kind) : kind);
  const x = calendarOf(a);
  const y = calendarOf(b);
  const out: string[] = [];
  if (x.rhythm !== y.rhythm)
    out.push(y.rhythm === "prayer" ? "Daily rhythm: prayer times" : y.rhythm === "sun" ? "Daily rhythm: sun times" : "Daily rhythm off");
  if (x.instead.now !== y.instead.now) out.push(`On NOW, ${named(y.instead.now)} instead`);
  if (x.instead.sky !== y.instead.sky) out.push(`On SKY, ${named(y.instead.sky)} instead`);
  if (x.prayer.method !== y.prayer.method)
    out.push(y.prayer.method === null ? "Prayer method from the place's country" : `Prayer method ${y.prayer.method}`);
  if (x.prayer.school !== y.prayer.school) out.push(y.prayer.school === "hanafi" ? "Asr Hanafi" : "Asr standard");
  if (x.prayer.highLatitude !== y.prayer.highLatitude)
    out.push(
      {
        auto: "High latitude rule auto",
        middle: "High latitude rule: middle of the night",
        seventh: "High latitude rule: one seventh",
        angle: "High latitude rule: angle based",
      }[y.prayer.highLatitude],
    );
  if (x.hijri !== y.hijri) out.push(y.hijri === null ? "Hijri date follows the rhythm" : `Hijri date ${y.hijri ? "on" : "off"}`);
  const xc = x.holidays.countries;
  const yc = y.holidays.countries;
  if (JSON.stringify(xc) !== JSON.stringify(yc)) {
    if (yc === null) out.push("Holidays for the place's country");
    else if (xc === null) out.push(`Holidays for ${yc.join(", ")}`);
    else {
      for (const c of yc.filter((c) => !xc.includes(c))) out.push(`${c} added to holiday countries`);
      for (const c of xc.filter((c) => !yc.includes(c))) out.push(`${c} removed from holiday countries`);
    }
  }
  const kinds = [
    ["public", "Public holidays"],
    ["islamic", "Islamic holidays"],
    ["christian", "Christian holidays"],
    ["markets", "Market closures"],
  ] as const;
  for (const [k, words] of kinds) if (x.holidays[k] !== y.holidays[k]) out.push(`${words} ${y.holidays[k] ? "on" : "off"}`);
  return out;
}
