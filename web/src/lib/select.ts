/**
 * What a Select shows, as data. The
 * component draws rows; which rows, in what order and where an arrow lands is here.
 */
export interface SelectOption {
  id: string;
  label: string;
  /** A quiet word at the row's end. */
  hint?: string;
  /** A small square before the label: a poster's colour. */
  swatch?: string;
}

/** Search appears past seven options (D10). */
export const SEARCH_PAST = 7;
/** Beyond this a list asks for a search rather than drawing every row. */
export const ROW_CAP = 100;

export const wantsSearch = (count: number) => count > SEARCH_PAST;

export function fuzzyScore(query: string, text: string): number {
  const q = query.toLowerCase().trim();
  const t = text.toLowerCase();
  if (!q) return 1;
  const idx = t.indexOf(q);
  if (idx === 0) return 100;
  if (idx > 0) return /[\s/_-]/.test(t[idx - 1]!) ? 90 : 70;
  let ti = 0;
  let hits = 0;
  for (const ch of q) {
    const found = t.indexOf(ch, ti);
    if (found === -1) return 0;
    hits++;
    ti = found + 1;
  }
  return 30 + Math.min(hits, 20);
}

/** The options a query keeps, best first; the caller's order for an empty query. */
export function filterOptions(
  options: SelectOption[],
  query: string,
  cap = ROW_CAP,
): { shown: SelectOption[]; hidden: number } {
  const all = query.trim()
    ? options
        .map((o, i) => ({ o, i, s: fuzzyScore(query, `${o.label} ${o.hint ?? ""}`) }))
        .filter((x) => x.s > 0)
        .sort((a, b) => b.s - a.s || a.i - b.i)
        .map((x) => x.o)
    : options;
  return { shown: all.slice(0, cap), hidden: Math.max(0, all.length - cap) };
}

/** Where an arrow, Home or End moves the highlight. Stops at the ends. */
export function moveHighlight(from: number, key: string, count: number): number {
  if (count === 0) return 0;
  switch (key) {
    case "ArrowDown":
      return Math.min(from + 1, count - 1);
    case "ArrowUp":
      return Math.max(from - 1, 0);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    case "PageDown":
      return Math.min(from + 8, count - 1);
    case "PageUp":
      return Math.max(from - 8, 0);
    default:
      return from;
  }
}

/** Typeahead for a list with no search box: the next label starting with what was typed. */
export function typeaheadIndex(labels: string[], typed: string, from: number): number {
  const t = typed.toLowerCase();
  if (!t) return from;
  const start = t.length === 1 ? from + 1 : from;
  for (let i = 0; i < labels.length; i++) {
    const at = (start + i) % labels.length;
    if (labels[at]!.toLowerCase().startsWith(t)) return at;
  }
  return from;
}

export function noMatchText(query: string): string {
  const q = query.trim();
  return q ? `No match for “${q}”. Try fewer letters.` : "Nothing to choose from yet.";
}
