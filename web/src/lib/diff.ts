/**
 * What changed between two layouts, in plain words: one line per change. The compare view
 * lists them; the mock hub writes the first as a version's summary, as the hub does.
 * No middle dots, no ellipsis; an arrow reads "from, to".
 */
import type { Catalog, Layout, OptionSpec, Place, Slot } from "../api/types";
import { screenName } from "../api/types";
import { calendarChanges } from "./calendar";
import { formatsOf } from "./datetime";
import { placeNames, resolveScreen, valueOn } from "./widgets";

const DATE_WORDS: Record<string, string> = {
  "weekday-day-month": "weekday, day, month",
  "day-month-year": "day, month, year",
  "month-day-year": "month, day, year",
  iso: "ISO",
  "day-mon-year": "day, short month, year",
  "month-day-slash": "month/day/year",
  "day-month-dot": "day.month.year",
};

function moved(before: string[], after: string[], screenName: (id: string) => string): string | null {
  if (before.length !== after.length || before.join() === after.join()) return null;
  for (const x of after) {
    const a = before.filter((s) => s !== x);
    const b = after.filter((s) => s !== x);
    if (a.join() === b.join()) {
      const at = after.indexOf(x);
      const next = after[at + 1];
      return next
        ? `${screenName(x)} moved before ${screenName(next)}`
        : `${screenName(x)} moved to the end`;
    }
  }
  return "Rotation order changed";
}

function list(name: string, before: string[], after: string[]): string[] {
  const out: string[] = [];
  const added = after.filter((t) => !before.includes(t));
  const removed = before.filter((t) => !after.includes(t));
  if (added.length) out.push(`${name}: added ${added.join(", ")}`);
  if (removed.length) out.push(`${name}: removed ${removed.join(", ")}`);
  if (!added.length && !removed.length && before.join() !== after.join())
    out.push(`${name}: order changed`);
  return out;
}

/** A screen's name in a line: a custom one's own name, a built-in one in capitals. */
function namer(a: Layout, b: Layout) {
  const custom = new Map([...(a.custom ?? []), ...(b.custom ?? [])].map((c) => [c.id, c.name]));
  return (id: string) => custom.get(id) ?? screenName(id);
}

export function changes(a: Layout, b: Layout, cat?: Catalog): string[] {
  const out: string[] = [];
  const screenName = namer(a, b);
  const added = new Set((b.custom ?? []).filter((c) => !(a.custom ?? []).some((x) => x.id === c.id)).map((c) => c.id));
  const removed = new Set((a.custom ?? []).filter((c) => !(b.custom ?? []).some((x) => x.id === c.id)).map((c) => c.id));
  for (const id of added) out.push(`New screen ${screenName(id)}`);
  for (const id of removed) out.push(`${screenName(id)} removed`);
  for (const c of b.custom ?? []) {
    const o = (a.custom ?? []).find((x) => x.id === c.id);
    if (o && o.name !== c.name) out.push(`${o.name} renamed ${c.name}`);
  }
  const order = moved(
    a.rotation.map((s) => s.screen).filter((s) => !removed.has(s)),
    b.rotation.map((s) => s.screen).filter((s) => !added.has(s)),
    screenName,
  );
  if (order) out.push(order);

  const old = new Map<string, Slot>(a.rotation.map((s) => [s.screen, s]));
  for (const s of b.rotation) {
    const o = old.get(s.screen);
    const n = screenName(s.screen);
    if (!o) {
      if (!added.has(s.screen)) out.push(`${n} added`);
      continue;
    }
    if (o.enabled !== s.enabled) out.push(`${n} ${s.enabled ? "on" : "off"}`);
    if (o.dwell !== s.dwell) out.push(`Dwell on ${n} ${o.dwell} → ${s.dwell} s`);
    if ((o.colour ?? null) !== (s.colour ?? null))
      out.push(s.colour ? `${n} wears ${s.colour}` : `${n} back to its own colour`);
  }
  for (const o of a.rotation)
    if (!b.rotation.some((s) => s.screen === o.screen) && !removed.has(o.screen)) out.push(`${screenName(o.screen)} removed`);

  if (a.theme !== b.theme)
    out.push(b.theme === "auto" ? "Theme follows the sun" : `Theme pinned to ${b.theme}`);
  if (a.formats.date !== b.formats.date)
    out.push(`Date as ${DATE_WORDS[b.formats.date] ?? b.formats.date}`);
  if (a.formats.clock !== b.formats.clock) out.push(`Clock ${b.formats.clock}`);
  // Date and time (the hub's store/summary.rs says the same).
  const [fa, fb] = [formatsOf(a), formatsOf(b)];
  if (fa.weekday !== fb.weekday)
    out.push(fb.weekday === "off" ? "Dates without the weekday" : fb.weekday === "short" ? "Dates with the short weekday" : "Dates with the weekday");
  if (fa.year !== fb.year) out.push(`Dates ${fb.year ? "with" : "without"} the year`);
  if (fa.seconds !== fb.seconds) out.push(`Clocks ${fb.seconds ? "with" : "without"} seconds`);
  if (fa.meridiem !== fb.meridiem) out.push(fb.meridiem === "lower" ? "am and pm in small letters" : "AM and PM in capitals");
  if (fa.leadingZero !== fb.leadingZero)
    out.push(fb.leadingZero === null ? "Hours as the clock writes them" : `Hours ${fb.leadingZero ? "with" : "without"} a leading zero`);
  const bar = barChange(a, b, cat);
  if (bar) out.push(bar);
  if (a.formats.temperature !== b.formats.temperature)
    out.push(`Temperature in °${b.formats.temperature.toUpperCase()}`);
  // A new home place says itself below; its zone comes with it and is never shown as an id.
  const homeMoved = !!b.home && b.home.zone === b.zones.home && (a.home?.name ?? null) !== b.home.name;
  if (a.zones.home !== b.zones.home && !homeMoved) out.push(`Home zone ${b.zones.home}`);
  out.push(...list("Zones", a.zones.strip, b.zones.strip));
  out.push(...list("Markets", a.markets, b.markets));
  out.push(...list("Money", a.money, b.money));
  if ((a.home?.name ?? null) !== (b.home?.name ?? null)) out.push(b.home ? `Home ${b.home.name}` : "Home from the zone");
  if (a.units && b.units && a.units.wind !== b.units.wind) out.push(`Wind in ${b.units.wind === "kmh" ? "km/h" : "mph"}`);
  if (a.units && b.units && a.units.rain !== b.units.rain) out.push(`Rain in ${b.units.rain === "in" ? "inches" : b.units.rain}`);
  out.push(...calendarChanges(a, b, cat));
  out.push(...widgetChanges(a, b, cat, screenName, added, removed));
  return out;
}


function optionLine(o: OptionSpec, x: unknown, y: unknown): string | null {
  const label = (id: unknown) => o.choices?.find((c) => c.id === id)?.label ?? String(id);
  const lists = (from: string[], to: string[]) => {
    const add = to.filter((t) => !from.includes(t));
    const rem = from.filter((t) => !to.includes(t));
    const bits = [];
    if (add.length) bits.push(`added ${add.join(", ")}`);
    if (rem.length) bits.push(`removed ${rem.join(", ")}`);
    if (!bits.length) bits.push("order changed");
    return `${o.label} ${bits.join(", ")}`;
  };
  switch (o.type) {
    case "toggle":
      return `${o.label} ${y ? "on" : "off"}`;
    case "multi": {
      const from = (x as string[]) ?? [];
      const to = (y as string[]) ?? [];
      const on = to.filter((t) => !from.includes(t)).map(label);
      const off = from.filter((t) => !to.includes(t)).map(label);
      const bits = [...(on.length ? [`${on.join(", ")} on`] : []), ...(off.length ? [`${off.join(", ")} off`] : [])];
      return bits.length ? bits.join(", ") : `${o.label} order changed`;
    }
    case "count":
      return `${o.label} ${x} → ${y}`;
    case "choice":
      return `${o.label} ${label(y)}`;
    case "place":
      return `${o.label} ${(y as Place | null)?.name ?? "same as layout"}`;
    case "places":
      return lists(placeNames(x), placeNames(y));
    case "symbols":
    case "checks":
    case "machines":
    case "feeds":
    case "prayers":
      return lists((x as string[]) ?? [], (y as string[]) ?? []);
    case "symbol":
    case "dateFormat":
      return `${o.label} ${String(y)}`;
    case "text":
      return y ? `${o.label} "${String(y)}"` : `${o.label} cleared`;
    case "poster":
      return y ? `${o.label} ${String(y)}` : `${o.label} its own`;
  }
}

function widgetChanges(a: Layout, b: Layout, cat: Catalog | undefined, screenName: (id: string) => string, added: Set<string>, removed: Set<string>): string[] {
  const out: string[] = [];
  const ids = [...new Set([...Object.keys(a.screens ?? {}), ...Object.keys(b.screens ?? {})])].filter((id) => !added.has(id) && !removed.has(id));
  for (const id of ids) {
    const n = screenName(id);
    if (!cat) {
      const ra = a.screens?.[id]?.regions ?? {};
      const rb = b.screens?.[id]?.regions ?? {};
      for (const r of new Set([...Object.keys(ra), ...Object.keys(rb)]))
        if (JSON.stringify(ra[r]) !== JSON.stringify(rb[r])) out.push(`${n}: ${r} changed`);
      continue;
    }
    const sa = resolveScreen(a, cat, id);
    const sb = resolveScreen(b, cat, id);
    if (!sa || !sb) continue;
    sb.regions.forEach((rb, i) => {
      const ra = sa.regions[i]!;
      if (ra.spec.kind !== rb.spec.kind) {
        out.push(`${n}: ${rb.def?.name ?? rb.spec.kind} in place of ${ra.def?.name ?? ra.spec.kind}`);
        return;
      }
      for (const o of rb.def?.options ?? []) {
        const x = valueOn(a, id, o, ra.spec);
        const y = valueOn(b, id, o, rb.spec);
        if (JSON.stringify(x) === JSON.stringify(y)) continue;
        // A list the screen reads from the layout (MARKETS) is already said by its own line.
        if (o.type === "symbols" && !Object.prototype.hasOwnProperty.call(rb.spec.options ?? {}, o.key)) continue;
        const line = optionLine(o, x, y);
        if (line) out.push(`${n}: ${line}`);
      }
    });
  }
  return out;
}

/** The top bar's change: the options that changed, by their labels ("Top bar: date, left side"). */
function barChange(a: Layout, b: Layout, cat?: Catalog): string | null {
  const x = a.bar ?? {};
  const y = b.bar ?? {};
  const keys = [...new Set([...Object.keys(x), ...Object.keys(y)])].filter((k) => JSON.stringify(x[k] ?? null) !== JSON.stringify(y[k] ?? null));
  if (!keys.length) return null;
  const def = cat?.widgets.find((w) => w.kind === "top-bar");
  const order = def ? def.options.map((o) => o.key) : keys;
  const labels = order.filter((k) => keys.includes(k)).map((k) => def?.options.find((o) => o.key === k)?.label.toLowerCase() ?? k);
  return `Top bar: ${labels.join(", ")}`;
}

/** One line for a version: the first change, and how many more. */
export function summary(a: Layout, b: Layout, cat?: Catalog): string {
  const all = changes(a, b, cat);
  if (all.length === 0) return "No change";
  if (all.length === 1) return all[0]!;
  const more = all.length - 1;
  return `${all[0]}, and ${more} more ${more === 1 ? "change" : "changes"}`;
}
