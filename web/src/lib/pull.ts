/**
 * The pull gesture: pull down at the top of the page and let go, on a phone.
 * Apart from the component so a test can drive it with synthetic touches.
 *
 * It must never cost a tap. `preventDefault` on `touchmove` cancels the click, so
 * an earlier version with an 8 px threshold swallowed taps on the tab bar and on
 * list rows: a thumb pressing down drifts more than that.
 *
 * - it arms only for one finger starting inside the page, with the page at the top,
 *   never on a field or anything modal;
 * - it claims the gesture only after 16 px of mostly vertical movement down, and
 *   calls preventDefault only from then on, so a tap's wobble still clicks;
 * - a mostly sideways move, or one up, lets go of it for good.
 */
export const ARM_PX = 16;
/** The indicator stops following the finger here. */
export const MAX_PULL = 96;

/** Where a touch never arms. */
const NEVER =
  '[role="dialog"], [role="alertdialog"], [aria-modal="true"], [data-surface], input, textarea, select, [contenteditable="true"], [data-no-pull]';

export interface PullOptions {
  /** May a touch arm now? A touch screen, nothing open over the page. */
  canArm: () => boolean;
  scrollTop: () => number;
  /** Something else owns the touch now: a row lifted by a long press. Lets go for good. */
  paused?: () => boolean;
  onPull: (distance: number) => void;
  /** Let go: `refresh` when it was pulled far enough. */
  onRelease: (refresh: boolean) => void;
}

type Touchish = Event & { touches?: ArrayLike<{ clientX: number; clientY: number }> };
type Closest = { closest?: (selector: string) => unknown };

export function attachPull(el: EventTarget, o: PullOptions): () => void {
  let start: { x: number; y: number } | null = null;
  let claimed = false;
  let dyNow = 0;
  const reset = () => {
    start = null;
    claimed = false;
    dyNow = 0;
  };
  const point = (e: Touchish) => {
    const t = e.touches?.[0];
    return t ? { x: t.clientX, y: t.clientY } : null;
  };
  const onStart = (e: Touchish) => {
    reset();
    if ((e.touches?.length ?? 0) !== 1 || !o.canArm() || o.scrollTop() > 0) return;
    const target = e.target as unknown as Closest | null;
    if (target?.closest?.(NEVER)) return;
    start = point(e);
  };
  const onMove = (e: Touchish) => {
    if (!start) return;
    if (o.paused?.()) {
      if (claimed) o.onRelease(false);
      reset();
      return;
    }
    const p = point(e);
    if (!p) return;
    const dx = p.x - start.x;
    const dy = p.y - start.y;
    if (!claimed) {
      if (dy < -4 || (Math.abs(dx) > 8 && Math.abs(dx) >= Math.abs(dy))) {
        reset();
        return;
      }
      // A tap's wobble: nothing claimed, nothing prevented, the click still comes.
      if (dy < ARM_PX || dy < Math.abs(dx) * 2 || o.scrollTop() > 0) return;
      claimed = true;
    }
    if (e.cancelable) e.preventDefault();
    dyNow = dy;
    o.onPull(Math.min(MAX_PULL, Math.max(0, (dy - ARM_PX) * 0.6)));
  };
  const onEnd = () => {
    if (claimed) o.onRelease(dyNow >= ARM_PX);
    reset();
  };
  const onCancel = () => {
    if (claimed) o.onRelease(false);
    reset();
  };
  el.addEventListener("touchstart", onStart as EventListener, { passive: true });
  // Not passive: once claimed, the move is the pull's, not the page's.
  el.addEventListener("touchmove", onMove as EventListener, { passive: false });
  el.addEventListener("touchend", onEnd, { passive: true });
  el.addEventListener("touchcancel", onCancel, { passive: true });
  return () => {
    el.removeEventListener("touchstart", onStart as EventListener);
    el.removeEventListener("touchmove", onMove as EventListener);
    el.removeEventListener("touchend", onEnd);
    el.removeEventListener("touchcancel", onCancel);
  };
}

/** Something is open over the page: a sheet, a menu, a picker's list. */
export function overlayOpen(doc: { querySelector: (s: string) => unknown }): boolean {
  return !!doc.querySelector(
    '[data-surface], [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]',
  );
}

export type PullResult = "updated" | "offline" | "failed";

/** What the pill says afterwards: never "Updated" over a refresh that did not happen. */
export function pullResult(online: boolean, anyFailed: boolean): PullResult {
  if (!online) return "offline";
  return anyFailed ? "failed" : "updated";
}
