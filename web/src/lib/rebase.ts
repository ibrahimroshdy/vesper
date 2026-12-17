/**
 * An open editor sends the whole layout, so a draft started on an old one undid whatever someone
 * else had changed while it was open. `rebase` puts only what the draft changed on the newest
 * layout: option by option inside a widget and on the top bar, and whole for the rest. The same
 * option changed in both places is the one just chosen here.
 */
import type { Catalog, Layout, WidgetSpec } from "../api/types";
import { resolveScreen } from "./widgets";

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);

/** The same value, whatever order its keys are in; an undefined key is no key. */
export function same(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((x, i) => same(x, b[i]));
  if (!isObj(a) || !isObj(b)) return false;
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].every((k) => same(a[k], b[k]));
}

/** `theirs` with every key that `mine` changed since `base`. */
function keyed(base: Obj, mine: Obj, theirs: Obj): Obj {
  const out: Obj = { ...theirs };
  for (const k of new Set([...Object.keys(base), ...Object.keys(mine)])) {
    if (same(mine[k], base[k])) continue;
    if (mine[k] === undefined) delete out[k];
    else out[k] = mine[k];
  }
  return out;
}

export function rebase(cat: Catalog, base: Layout, mine: Layout, theirs: Layout): Layout {
  const out = keyed(base as unknown as Obj, mine as unknown as Obj, theirs as unknown as Obj) as unknown as Layout;
  if (!same(mine.bar, base.bar)) {
    const bar = keyed(base.bar ?? {}, mine.bar ?? {}, theirs.bar ?? {});
    if (Object.keys(bar).length) out.bar = bar;
    else delete out.bar;
  }
  if (same(mine.screens, base.screens)) return out;
  out.screens = { ...theirs.screens };
  for (const [id, screen] of Object.entries(mine.screens ?? {})) {
    const there = resolveScreen(theirs, cat, id);
    if (!there) continue; // Deleted meanwhile: it stays deleted.
    const before = resolveScreen(base, cat, id);
    const regions = { ...(theirs.screens?.[id]?.regions ?? {}) };
    let changed = false;
    for (const [region, spec] of Object.entries(screen.regions)) {
      const was = before?.regions.find((r) => r.region.id === region)?.spec;
      if (same(spec, was)) continue;
      const now = there.regions.find((r) => r.region.id === region)?.spec;
      // Another widget put here stands; an option of a widget that is gone does not.
      if (was && spec.kind === was.kind && now && now.kind !== spec.kind) continue;
      regions[region] = was && now && now.kind === was.kind && spec.kind === was.kind ? merged(was, spec, now) : spec;
      changed = true;
    }
    if (changed) out.screens[id] = { ...theirs.screens?.[id], regions };
  }
  return out;
}

const merged = (was: WidgetSpec, mine: WidgetSpec, now: WidgetSpec): WidgetSpec => ({
  kind: mine.kind,
  options: keyed(was.options ?? {}, mine.options ?? {}, now.options ?? {}),
});
