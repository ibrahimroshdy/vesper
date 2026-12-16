/**
 * The mock hub's copy of `Layout::validate` as the plans state it: known screens (built in or
 * the layout's own custom ones), no duplicates, at least one enabled, dwell 8 to 60 s, real IANA
 * zones, tickers without spaces; and for v2 (plan C1): units, the home place, every screen's
 * regions against its template, every widget against the region's size, every option against
 * its schema (C3), a poster only where every widget on the screen clears it. Keys are dotted:
 * `screens.weather.regions.tiles.options.show[2]`.
 *
 * `normalize` fills the v2 fields a v1 layout lacks, as serde's defaults do on the real hub.
 */
import { type Catalog, type Layout, MAX_SCREEN_NAME, type OptionSpec, type Place, POSTERS, SCREENS } from "../api/types";
import { calendarOf } from "../lib/calendar";
import { checkOption, resolveScreen, screenPosters } from "../lib/widgets";
import { BUILTIN_SCREENS, CALENDAR, TEMPLATES, TOP_BAR_DEF, WIDGETS } from "./catalog";
import { knownZone } from "./zones";

export { allZones, knownZone } from "./zones";

export interface LayoutError {
  key: string;
  message: string;
}

/** Enough of the catalog to resolve screens: what validate needs, without dates or zones. */
const CAT = {
  templates: TEMPLATES,
  screens: BUILTIN_SCREENS,
  widgets: WIDGETS,
  posters: [],
  dateFormats: [],
  clockFormats: [],
  temperatureUnits: [],
  zones: [],
  depths: [],
} as unknown as Catalog;

export function normalize(l: Layout): Layout {
  const x = l as Partial<Layout>;
  return {
    ...l,
    units: x.units ?? { wind: "kmh", rain: "mm" },
    home: x.home ?? null,
    screens: x.screens ?? {},
    custom: x.custom ?? [],
    calendar: calendarOf(l),
  };
}

function badPlace(p: unknown): boolean {
  const x = p as Place | null;
  return (
    !x ||
    typeof x !== "object" ||
    typeof x.name !== "string" ||
    typeof x.country !== "string" ||
    typeof x.lat !== "number" ||
    typeof x.lon !== "number" ||
    !knownZone(x.zone)
  );
}

/** The first bad thing in one option's value, with the key inside it. */
function optionError(o: OptionSpec, v: unknown, key: string): LayoutError | null {
  if (o.type === "multi" && Array.isArray(v)) {
    const at = v.findIndex((x) => !o.choices?.some((c) => c.id === x));
    if (at >= 0) return { key: `${key}[${at}]`, message: `${o.label}: there is no ${String(v[at])}` };
  }
  if (o.type === "places" && Array.isArray(v)) {
    const at = v.findIndex(badPlace);
    if (at >= 0) return { key: `${key}[${at}]`, message: `${o.label}: that is not a place` };
  }
  if (o.type === "place" && v != null && badPlace(v)) return { key, message: `${o.label}: that is not a place` };
  if ((o.type === "symbols" || o.type === "checks" || o.type === "machines") && Array.isArray(v)) {
    const at = v.findIndex((s) => typeof s !== "string" || !s.trim() || /\s/.test(s));
    if (at >= 0) return { key: `${key}[${at}]`, message: "A symbol is one word, no spaces" };
  }
  const msg = checkOption(o, v);
  return msg ? { key, message: `${o.label}: ${msg.toLowerCase()}` } : null;
}

export function validate(input: unknown): LayoutError | null {
  const raw = input as Partial<Layout> | null;
  if (!raw || typeof raw !== "object") return { key: "", message: "That is not a layout" };
  if (!Array.isArray(raw.rotation)) return { key: "rotation", message: "The rotation is missing" };
  const x = normalize(raw as Layout);

  // v2 first: the rotation may name a custom screen.
  if (!Array.isArray(x.custom)) return { key: "custom", message: "The custom screens are missing" };
  const customIds = new Set<string>();
  for (const [i, c] of x.custom.entries()) {
    if (!/^custom-\d+$/.test(c.id) || customIds.has(c.id))
      return { key: `custom[${i}].id`, message: "A custom screen is custom-1, custom-2 and so on" };
    customIds.add(c.id);
    if (!c.name?.trim()) return { key: `custom[${i}].name`, message: "Give the screen a name" };
    if ([...c.name].length > MAX_SCREEN_NAME) return { key: `custom[${i}].name`, message: `At most ${MAX_SCREEN_NAME} letters: it is the screen's tab` };
    if (!TEMPLATES.some((t) => t.id === c.template)) return { key: `custom[${i}].template`, message: `There is no template ${c.template}` };
  }

  const seen = new Set<string>();
  for (const [i, s] of x.rotation.entries()) {
    const k = `rotation[${i}]`;
    if (!(SCREENS as readonly string[]).includes(s.screen) && !customIds.has(s.screen))
      return { key: `${k}.screen`, message: `There is no screen called ${s.screen}` };
    if (seen.has(s.screen))
      return { key: `${k}.screen`, message: `${s.screen.toUpperCase()} is in the rotation twice` };
    seen.add(s.screen);
    if (!Number.isInteger(s.dwell) || s.dwell < 8 || s.dwell > 60)
      return { key: `${k}.dwell`, message: "A screen stays 8 to 60 seconds" };
    if (s.colour != null) {
      if (!(POSTERS as readonly string[]).includes(s.colour))
        return { key: `${k}.colour`, message: `There is no colour called ${s.colour}` };
      const r = resolveScreen(x, CAT, s.screen);
      if (r && !screenPosters(CAT, r).includes(s.colour))
        return {
          key: `${k}.colour`,
          message: s.screen === "homelab" ? "HOMELAB wears the status colour" : `${r.name} is not readable on ${s.colour}`,
        };
    }
  }
  if (!x.rotation.some((s) => s.enabled)) return { key: "rotation", message: "At least one screen has to be on" };
  if (!x.theme || !["auto", "day", "night", "deep"].includes(x.theme)) return { key: "theme", message: "Pick a theme" };
  if (!x.formats) return { key: "formats", message: "Formats are missing" };
  if (!["weekday-day-month", "day-month-year", "month-day-year", "iso", "day-mon-year", "month-day-slash", "day-month-dot"].includes(x.formats.date))
    return { key: "formats.date", message: "Pick a date format" };
  if (x.formats.weekday !== undefined && !["off", "short", "full"].includes(x.formats.weekday))
    return { key: "formats.weekday", message: "Off, short or full" };
  if (x.formats.meridiem !== undefined && !["upper", "lower"].includes(x.formats.meridiem))
    return { key: "formats.meridiem", message: "PM or pm" };
  for (const k of ["year", "seconds"] as const)
    if (x.formats[k] !== undefined && typeof x.formats[k] !== "boolean") return { key: `formats.${k}`, message: "On or off" };
  // The top bar's options, against the hub's own top-bar widget.
  for (const [k, v] of Object.entries(x.bar ?? {})) {
    const o = TOP_BAR_DEF.options.find((d) => d.key === k);
    if (!o) return { key: `bar.${k}`, message: `The top bar has no option ${k}` };
    const e = optionError(o, v, `bar.${k}`);
    if (e) return e;
  }
  if (!["24h", "12h"].includes(x.formats.clock)) return { key: "formats.clock", message: "Pick 24h or 12h" };
  if (!["c", "f"].includes(x.formats.temperature)) return { key: "formats.temperature", message: "Pick °C or °F" };
  if (!x.zones || !knownZone(x.zones.home)) return { key: "zones.home", message: "That is not a time zone" };
  for (const [i, z] of (x.zones.strip ?? []).entries())
    if (!knownZone(z)) return { key: `zones.strip[${i}]`, message: `${z} is not a time zone` };
  for (const list of ["markets", "money"] as const) {
    const t = x[list];
    if (!Array.isArray(t)) return { key: list, message: "The list is missing" };
    for (const [i, s] of t.entries())
      if (typeof s !== "string" || !s.trim() || /\s/.test(s)) return { key: `${list}[${i}]`, message: "A symbol is one word, no spaces" };
    if (t.length > 8) return { key: list, message: "Up to 8 symbols" };
  }

  if (!["kmh", "mph"].includes(x.units?.wind)) return { key: "units.wind", message: "Pick km/h or mph" };
  if (!["mm", "in"].includes(x.units?.rain)) return { key: "units.rain", message: "Pick mm or in" };
  if (x.home !== null && badPlace(x.home)) return { key: "home", message: "That is not a place" };

  // Your calendar, as vesper-types and vesper-core check it.
  const cal = x.calendar!;
  if (!["prayer", "sun", "off"].includes(cal.rhythm)) return { key: "calendar.rhythm", message: "Prayer times, sun times or off" };
  if (cal.prayer.method !== null && !CALENDAR.methods.some((m) => m.id === cal.prayer.method))
    return { key: "calendar.prayer.method", message: `${cal.prayer.method} is not a prayer-times method` };
  if (!["standard", "hanafi"].includes(cal.prayer.school)) return { key: "calendar.prayer.school", message: "Standard or Hanafi" };
  if (!["auto", "middle", "seventh", "angle"].includes(cal.prayer.highLatitude))
    return { key: "calendar.prayer.highLatitude", message: "Pick a rule" };
  for (const on of ["now", "sky"] as const)
    if (!CALENDAR.instead[on].includes(cal.instead[on]))
      return { key: `calendar.instead.${on}`, message: `${cal.instead[on]} cannot stand in for the prayer card there` };
  for (const [i, c] of (cal.holidays.countries ?? []).entries()) {
    const k = `calendar.holidays.countries[${i}]`;
    if (i >= CALENDAR.maxCountries) return { key: k, message: `At most ${CALENDAR.maxCountries} countries` };
    if (!CALENDAR.countries.some((x) => x.code === c)) return { key: k, message: `${c} is not a country` };
    if ((cal.holidays.countries ?? []).indexOf(c) !== i) return { key: k, message: `${c} is already there` };
  }

  for (const [sid, spec] of Object.entries(x.screens)) {
    const sk = `screens.${sid}`;
    const builtin = BUILTIN_SCREENS.find((b) => b.id === sid);
    const custom = x.custom.find((c) => c.id === sid);
    if (!builtin && !custom) return { key: sk, message: `There is no screen called ${sid}` };
    const template = TEMPLATES.find((t) => t.id === (custom?.template ?? builtin?.template))!;
    for (const [rid, w] of Object.entries(spec?.regions ?? {})) {
      const rk = `${sk}.regions.${rid}`;
      const region = template.regions.find((r) => r.id === rid);
      if (!region) return { key: rk, message: `${template.name} has no part called ${rid}` };
      const def = WIDGETS.find((d) => d.kind === w.kind);
      if (!def) return { key: `${rk}.kind`, message: `There is no widget called ${w.kind}` };
      if (!def.sizes.includes(region.size)) return { key: `${rk}.kind`, message: `${def.name} does not fit there` };
      for (const [ok, v] of Object.entries(w.options ?? {})) {
        const o = def.options.find((d) => d.key === ok);
        const k = `${rk}.options.${ok}`;
        if (!o) return { key: k, message: `${def.name} has no option ${ok}` };
        const e = optionError(o, v, k);
        if (e) return e;
      }
    }
  }
  return null;
}
