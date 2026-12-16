/**
 * Where a floating panel goes, and what it should do when the page moves
 * underneath it.
 *
 * This lives apart from the component because it is the part that was wrong
 * and the part worth testing. The combobox used to close itself whenever
 * anything scrolled that was not its own option list — which is invisible on
 * a desktop and fatal on a phone, where tapping the search box opens the
 * keyboard, the keyboard scrolls the page, and the dropdown you just tapped
 * into disappears. Following the trigger is both kinder and simpler than
 * deciding when a scroll was "real".
 */

export interface TriggerRect {
  top: number;
  bottom: number;
  left: number;
  width: number;
}

export interface Anchor {
  top?: number;
  bottom?: number;
  left: number;
  width: number;
  maxH: number;
}

export interface PlaceOptions {
  /** A fixed width instead of the trigger's. Never wider than the viewport allows. */
  width?: number;
  /** Which edge lines up with the trigger's. */
  align?: "start" | "end";
  /** Height the panel would like, past which it flips above when above is roomier. */
  wants?: number;
}

/** Height the panel would like: the search box plus a usable run of options. */
export const WANTS = 260;
/** Never clamp below this — a two-row list still beats an invisible one. */
export const FLOOR = 140;
/** Narrower than this and the options wrap into unreadable ribbons. */
export const MIN_WIDTH = 208;

const GAP = 4;
const EDGE = 8;

/**
 * Pin a panel to its trigger, inside the viewport.
 *
 * Opens downward by default, flips up when below cannot hold the panel and
 * above is roomier, and clamps both the height and the left edge so the list
 * scrolls rather than running off the screen.
 */
export function placePanel(
  r: TriggerRect,
  viewportWidth: number,
  viewportHeight: number,
  opts: PlaceOptions = {},
): Anchor {
  const asked = opts.width ?? Math.max(r.width, MIN_WIDTH);
  const width = Math.min(asked, viewportWidth - EDGE * 2);
  const below = viewportHeight - r.bottom - GAP - EDGE;
  const above = r.top - GAP - EDGE;
  const flip = below < (opts.wants ?? WANTS) && above > below;
  const wantedLeft = opts.align === "end" ? r.left + r.width - width : r.left;
  return {
    left: Math.max(EDGE, Math.min(wantedLeft, viewportWidth - width - EDGE)),
    width,
    maxH: Math.max(FLOOR, flip ? above : below),
    ...(flip ? { bottom: viewportHeight - r.top + GAP } : { top: r.bottom + GAP }),
  };
}

/**
 * What to do when something scrolls or the viewport resizes.
 *
 * `ignore` — the movement was inside the panel itself; scrolling a long list
 *   of options is not a reason to take it away.
 * `follow` — the trigger is still on screen, so re-pin to it. This is what a
 *   phone keyboard opening should produce.
 * `close` — the trigger has scrolled out of sight, and a panel pinned to
 *   something nobody can see any more is litter.
 */
export function viewportChange(
  insidePanel: boolean,
  r: TriggerRect | null,
  viewportHeight: number,
): "ignore" | "follow" | "close" {
  if (insidePanel) return "ignore";
  if (!r) return "close";
  if (r.bottom < 0 || r.top > viewportHeight) return "close";
  return "follow";
}

/**
 * Is this event target something `Node.contains` can be asked about?
 *
 * A `resize` event's target is `window`, and passing that to `contains` throws
 * `parameter 1 is not of type 'Node'`, which took the whole handler down
 * silently every time the window changed size.
 */
export function isNode(t: EventTarget | null): t is Node {
  return !!t && typeof (t as Node).nodeType === "number";
}
