/**
 * Everything the panel knows about widgets, read from the catalog (plan C2 to C4) and never
 * written per screen: which widget sits in which region, an option's value or its default, a
 * change to one option as a new layout, which widgets fit a region, which posters a screen can
 * wear, a region's values as chips, the inline check of a value, and custom screens.
 */
import { calendarOf, hijriOn } from "./calendar";
import { formatsOf } from "./datetime";
import type {
  Catalog,
  Layout,
  OptionSpec,
  Place,
  Poster,
  RegionDef,
  ScreenTemplate,
  Size,
  WidgetDef,
  WidgetSpec,
} from "../api/types";
import { MAX_SCREEN_NAME, POSTERS, PRAYERS } from "../api/types";

export interface ResolvedRegion {
  region: RegionDef;
  /** 1-based, in the template's order: the number on the picture and in the list. */
  number: number;
  spec: WidgetSpec;
  def: WidgetDef | undefined;
}

export interface ResolvedScreen {
  id: string;
  name: string;
  custom: boolean;
  /** The layout chose a widget for at least one region (then the widgets alone decide the posters). */
  own: boolean;
  template: ScreenTemplate;
  regions: ResolvedRegion[];
}

const screensOf = (l: Layout) => l.screens ?? {};
const customOf = (l: Layout) => l.custom ?? [];

/** A screen's name: a custom one's own name, a built-in one's from the catalog. */
export function screenTitle(l: Layout, cat: Catalog | undefined, id: string): string {
  const c = customOf(l).find((x) => x.id === id);
  if (c) return c.name;
  return cat?.screens.find((s) => s.id === id)?.name ?? id.toUpperCase();
}

export function resolveScreen(l: Layout, cat: Catalog, id: string): ResolvedScreen | null {
  const custom = customOf(l).find((x) => x.id === id);
  const builtin = cat.screens.find((s) => s.id === id);
  const templateId = custom?.template ?? builtin?.template;
  const template = cat.templates.find((t) => t.id === templateId);
  if (!template) return null;
  const own = screensOf(l)[id]?.regions ?? {};
  const regions = template.regions.map((region, i) => {
    const spec = own[region.id] ?? builtin?.regions[region.id] ?? { kind: "", options: {} };
    return { region, number: i + 1, spec, def: cat.widgets.find((w) => w.kind === spec.kind) };
  });
  return { id, name: screenTitle(l, cat, id), custom: !!custom, own: Object.keys(own).length > 0, template, regions };
}

/**
 * A symbols option left unset reads the layout's list named after the screen (C1: MARKETS reads
 * `markets`, MONEY reads `money`), whatever key the option's `inherit` names.
 */
export function listFallback(l: Layout, screen: string, o: OptionSpec): string[] | undefined {
  if (o.type !== "symbols") return undefined;
  const v = (l as unknown as Record<string, unknown>)[screen];
  return Array.isArray(v) && v.every((x) => typeof x === "string") ? (v as string[]) : undefined;
}

/** The value at a dotted layout key (`"units.wind"`), or undefined. */
export function layoutAt(l: Layout, path: string): unknown {
  // Your calendar's keys read with the hub's defaults: the Hijri date follows the rhythm, the
  // method is the layout's own or none (the place's country's, which needs the catalog).
  if (path === "calendar.hijri") return hijriOn(calendarOf(l));
  // The formats' newer fields are off the wire at their defaults: read them with the defaults.
  if (path.startsWith("formats.")) return (formatsOf(l) as unknown as Record<string, unknown>)[path.slice(8)];
  if (path === "calendar.prayer.method") {
    const m = calendarOf(l).prayer.method;
    return m === null ? null : String(m);
  }
  let cur: unknown = l;
  for (const k of path.split(".")) {
    if (cur === null || typeof cur !== "object") return undefined;
    cur = (cur as Record<string, unknown>)[k];
  }
  return cur;
}

/** What an option reads from the layout while it is unset ("Same as layout"). */
export function inheritedValue(l: Layout, screen: string, o: OptionSpec): unknown {
  const list = listFallback(l, screen, o);
  if (list) return list;
  return o.inherit ? (layoutAt(l, o.inherit) ?? null) : undefined;
}

/** Set by the owner: a key that is there and not null. */
export const isSet = (o: OptionSpec, spec: WidgetSpec) => (spec.options ?? {})[o.key] != null;

/** Following the layout: an option that inherits and is not set. */
export const isInherited = (o: OptionSpec, spec: WidgetSpec) => !!o.inherit && !isSet(o, spec);

export function optionValue(o: OptionSpec, spec: WidgetSpec, inherited?: unknown): unknown {
  if (isSet(o, spec)) return spec.options[o.key];
  if (o.default != null) return o.default;
  return inherited !== undefined ? inherited : null;
}

/** The value an option has on a screen: its own, else its default, else the layout's. */
export function valueOn(l: Layout, screen: string, o: OptionSpec, spec: WidgetSpec): unknown {
  return optionValue(o, spec, inheritedValue(l, screen, o));
}

/** The city part of a zone id, for showing an inherited zone in words ("America/New_York" to "New York"). */
export const zoneCity = (zone: string) => (zone.split("/").pop() ?? zone).replace(/_/g, " ");

function regionOf(l: Layout, cat: Catalog, screen: string, region: string): ResolvedRegion {
  const r = resolveScreen(l, cat, screen)?.regions.find((x) => x.region.id === region);
  if (!r) throw new Error(`There is no region ${region} on ${screen}`);
  return r;
}

function writeRegion(l: Layout, screen: string, region: string, spec: WidgetSpec): Layout {
  const screens = screensOf(l);
  const cur = screens[screen]?.regions ?? {};
  return { ...l, screens: { ...screens, [screen]: { regions: { ...cur, [region]: spec } } } };
}

/**
 * One option changed: a new layout, the old one untouched. `null` unsets it (back to its default,
 * or "Same as layout"). An unset board that reads the layout's own list writes that list.
 */
export function withOption(l: Layout, cat: Catalog, screen: string, region: string, key: string, value: unknown): Layout {
  const r = regionOf(l, cat, screen, region);
  const o = r.def?.options.find((x) => x.key === key);
  if (o && value !== null && !isSet(o, r.spec) && listFallback(l, screen, o)) return { ...l, [screen]: value } as Layout;
  const { [key]: _old, ...rest } = r.spec.options ?? {};
  return writeRegion(l, screen, region, { kind: r.spec.kind, options: value === null ? rest : { ...rest, [key]: value } });
}

export const widgetsFitting = (cat: Catalog, size: Size) => cat.widgets.filter((w) => w.sizes.includes(size));

/** Another widget in a region: only one that fits the region's size, with its defaults. */
export function withWidget(l: Layout, cat: Catalog, screen: string, region: string, kind: string): Layout {
  const r = regionOf(l, cat, screen, region);
  const def = cat.widgets.find((w) => w.kind === kind);
  if (!def || !def.sizes.includes(r.region.size)) throw new Error(`${kind} does not fit ${region}`);
  return writeRegion(l, screen, region, { kind, options: {} });
}

/** The posters every widget on the screen clears at its region's size (and today's screen list, when sent). */
export function screenPosters(cat: Catalog, s: ResolvedScreen): Poster[] {
  let out: Poster[] = [...POSTERS];
  for (const r of s.regions) {
    if (!r.def) continue;
    const ok = r.def.fits[r.region.size] ?? [];
    out = out.filter((p) => ok.includes(p));
  }
  // v0.1.25's per-screen list holds while the layout keeps the screen's own widgets.
  const legacy = s.own ? undefined : cat.screenPosters?.[s.id];
  if (legacy) out = out.filter((p) => legacy.includes(p));
  return out;
}

/* ---------- checks ---------- */

const isList = (v: unknown): v is unknown[] => Array.isArray(v);

/**
 * Null when the value is fine; otherwise three words or fewer, said at the field (spec B3). The
 * rules are vesper-types `OptionSpec::check`: `null` only where the default is `null`.
 */
export function checkOption(o: OptionSpec, v: unknown): string | null {
  if (v === null || v === undefined) return o.default == null ? null : "Pick one";
  switch (o.type) {
    case "toggle":
      return typeof v === "boolean" ? null : "Pick one";
    case "choice":
      return o.choices?.some((c) => c.id === v) ? null : "Pick one";
    case "multi":
    case "prayers":
    case "places":
    case "symbols":
    case "checks":
    case "machines":
    case "feeds": {
      if (!isList(v)) return "Pick one";
      if (o.min !== undefined && v.length < o.min) return `At least ${o.min}`;
      if (o.max !== undefined && v.length > o.max) return `Up to ${o.max}`;
      if (o.type === "multi" && v.some((x) => !o.choices?.some((c) => c.id === x))) return "Pick one";
      if (o.type === "prayers" && v.some((x) => !(PRAYERS as readonly unknown[]).includes(x))) return "Pick one";
      if (new Set(v.map((x) => JSON.stringify(x))).size !== v.length) return "Already chosen";
      if (o.type === "places" && v.some((x) => !x || typeof (x as Place).zone !== "string")) return "Pick one";
      if (o.type === "feeds" && v.some((x) => typeof x !== "string" || !x.trim())) return "Pick one";
      return null;
    }
    case "count": {
      const n = Number(v);
      const lo = o.min ?? Number.NEGATIVE_INFINITY;
      const hi = o.max ?? Number.POSITIVE_INFINITY;
      if (!Number.isInteger(n) || n < lo || n > hi) return `${o.min} to ${o.max}`;
      return o.step && o.step > 0 && (n - (o.min ?? 0)) % o.step !== 0 ? `Steps of ${o.step}` : null;
    }
    case "text":
      return typeof v === "string" && (o.maxLen === undefined || v.length <= o.maxLen) ? null : "Too long";
    case "poster":
      return (POSTERS as readonly unknown[]).includes(v) ? null : "Pick one";
    case "place":
      return typeof v === "object" && typeof (v as Place).zone === "string" ? null : "Pick one";
    case "symbol":
      return typeof v === "string" && v.length > 0 && !/\s/.test(v) ? null : "Pick one";
    case "dateFormat":
      return typeof v === "string" ? null : "Pick one";
  }
}

/* ---------- chips ---------- */

export interface ChipContext {
  layout: Layout;
  catalog: Catalog;
  screen: string;
  /** Symbol to its plain name ("^GSPC" to "S&P 500"), when known. */
  symbolName?: (s: string) => string;
}

const PRAYER_COUNT = 5;

function some(names: string[], none: string): string[] {
  if (names.length === 0) return [none];
  if (names.length <= 3) return names;
  return [...names.slice(0, 2), `${names.length - 2} more`];
}

/**
 * The layout's place (feat/v2-server: weather and prayers take their place from the layout, set
 * once): `home`, and the home zone with it, so the clock, the sun and the prayers agree. A zone
 * is derived from a city, never picked as an id (spec A2).
 */
export function withHome(l: Layout, p: Place): Layout {
  return { ...l, home: p, zones: { ...l.zones, home: p.zone } };
}

/** A place, or an inherited home or zone, in words. */
export function placeName(v: unknown, l: Layout): string {
  if (v && typeof v === "object" && typeof (v as Place).name === "string") return (v as Place).name;
  return l.home?.name ?? zoneCity(l.zones.home);
}

/** Places, or the zone ids they inherit, in words. */
export const placeNames = (v: unknown): string[] =>
  ((v as unknown[] | null) ?? []).map((p) => (typeof p === "string" ? zoneCity(p) : (p as Place).name));

/** A region's values, in their own words, for its row and its hotspot. */
export function valueChips(def: WidgetDef, spec: WidgetSpec, ctx: ChipContext): string[] {
  const out: string[] = [];
  for (const o of def.options) {
    const v = valueOn(ctx.layout, ctx.screen, o, spec);
    switch (o.type) {
      case "toggle":
        if (v === true) out.push(o.label);
        break;
      case "choice":
        if (isSet(o, spec) && v !== o.default) out.push(o.choices?.find((c) => c.id === v)?.label ?? String(v));
        break;
      case "multi":
        out.push(...((v as string[]) ?? []).map((id) => o.choices?.find((c) => c.id === id)?.label ?? id));
        break;
      case "count":
        out.push(`${o.label} ${v}`);
        break;
      case "place":
        out.push(placeName(v, ctx.layout));
        break;
      case "places":
        out.push(...some(placeNames(v), "No cities"));
        break;
      case "symbol":
        out.push(ctx.symbolName?.(v as string) ?? String(v));
        break;
      case "symbols":
        out.push(...some(((v as string[]) ?? []).map((s) => ctx.symbolName?.(s) ?? s), "No symbols"));
        break;
      case "checks": {
        const n = ((v as string[] | null) ?? []).length;
        out.push(v == null ? "All checks" : `${n} ${n === 1 ? "check" : "checks"}`);
        break;
      }
      case "machines": {
        const n = ((v as string[] | null) ?? []).length;
        out.push(v == null ? `First ${o.max ?? 3}` : `${n} ${n === 1 ? "machine" : "machines"}`);
        break;
      }
      case "feeds": {
        const l = (v as string[] | null) ?? [];
        out.push(v == null ? "All feeds" : l.length === 1 ? l[0]! : `${l.length} feeds`);
        break;
      }
      case "prayers": {
        const n = ((v as string[]) ?? []).length;
        out.push(n === PRAYER_COUNT ? "All five" : `${n} of five`);
        break;
      }
      case "dateFormat":
        out.push(ctx.catalog.dateFormats.find((f) => f.id === v)?.example ?? String(v ?? ""));
        break;
      case "text":
        if (typeof v === "string" && v) out.push(`"${v}"`);
        break;
      case "poster":
        if (v) out.push(String(v));
        break;
    }
  }
  return out.filter(Boolean);
}

/* ---------- custom screens ---------- */

export const DEFAULT_DWELL = 14;

/** A new screen from a template: the next `custom-<n>`, at the end of the rotation, a widget in every region. */
export function addCustomScreen(l: Layout, cat: Catalog, template: string, name: string): { layout: Layout; id: string } {
  if (!name.trim() || [...name].length > MAX_SCREEN_NAME) throw new Error(`A screen's name is 1 to ${MAX_SCREEN_NAME} letters`);
  const t = cat.templates.find((x) => x.id === template);
  if (!t) throw new Error(`There is no template ${template}`);
  const n = Math.max(0, ...customOf(l).map((c) => Number(c.id.replace(/^custom-/, "")) || 0)) + 1;
  const id = `custom-${n}`;
  const used = new Set<string>();
  const regions: Record<string, WidgetSpec> = {};
  for (const r of t.regions) {
    const fit = widgetsFitting(cat, r.size);
    const pick = fit.find((w) => !used.has(w.kind)) ?? fit[0];
    if (!pick) continue;
    used.add(pick.kind);
    regions[r.id] = { kind: pick.kind, options: {} };
  }
  return {
    id,
    layout: {
      ...l,
      custom: [...customOf(l), { id, name, template }],
      rotation: [...l.rotation, { screen: id, enabled: true, dwell: cat.dwell?.default ?? DEFAULT_DWELL, colour: null }],
      screens: { ...screensOf(l), [id]: { regions } },
    },
  };
}

export function removeCustomScreen(l: Layout, id: string): Layout {
  const { [id]: _gone, ...screens } = screensOf(l);
  return {
    ...l,
    custom: customOf(l).filter((c) => c.id !== id),
    rotation: l.rotation.filter((s) => s.screen !== id),
    screens,
  };
}

/** Rename a custom screen (built-in names come from the catalog). */
export function renameCustomScreen(l: Layout, id: string, name: string): Layout {
  return { ...l, custom: customOf(l).map((c) => (c.id === id ? { ...c, name } : c)) };
}
