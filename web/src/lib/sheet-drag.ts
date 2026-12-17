/**
 * Drag a phone sheet down to dismiss it (D8), by its grab strip or by its content
 * once that is scrolled to the top. The rules, taken from TREK's sheets:
 *
 * - a gesture is classified after 6 px, as vertical when it moves 1.2 times more
 *   up or down than sideways; a sideways one is left alone;
 * - only a downward pull moves the sheet; an upward one rubber-bands at 0.2, at most
 *   20 px;
 * - let go past 30% of the sheet's height, or with a flick of 0.5 px/ms, and it
 *   goes; otherwise it springs back;
 * - the transform is written straight to the element, never through React state;
 * - the click a drag would end on is swallowed;
 * - fields and anything marked `data-sheet-nodrag` keep their own gestures.
 */

export const CLASSIFY_PX = 6;
export const AXIS_BIAS = 1.2;
export const DISMISS_SHARE = 0.3;
export const FLICK_PX_PER_MS = 0.5;
export const RUBBER = 0.2;
export const RUBBER_MAX = 20;

export type Axis = "pending" | "vertical" | "sideways";

/** Which way a gesture is going, once it has moved far enough to say. */
export function classify(dx: number, dy: number): Axis {
  if (Math.hypot(dx, dy) < CLASSIFY_PX) return "pending";
  return Math.abs(dy) > Math.abs(dx) * AXIS_BIAS ? "vertical" : "sideways";
}

/** Where the sheet sits for a pull of `dy`: down as far as the finger, up only a little. */
export function offsetFor(dy: number): number {
  return dy >= 0 ? dy : -Math.min(RUBBER_MAX, -dy * RUBBER);
}

/** Let go: does the sheet leave? */
export function dismisses(dy: number, height: number, velocity: number): boolean {
  return dy > height * DISMISS_SHARE || (dy > 0 && velocity > FLICK_PX_PER_MS);
}

const NO_DRAG = "input, textarea, select, [contenteditable='true'], [data-sheet-nodrag]";

/**
 * Wire a sheet for dragging. `panel` moves; a touch that starts in `strip` always
 * drags; one that starts elsewhere drags only while the scroller it is in sits at the
 * top. Returns the detach function.
 */
export function attachSheetDrag(
  panel: HTMLElement,
  opts: {
    strip: HTMLElement | null;
    onDismiss: () => void;
    /** It does not go by itself: it springs back, and `onDismiss` asks. */
    stays?: boolean;
    leaveMs?: number;
  },
): () => void {
  let startX = 0;
  let startY = 0;
  let lastY = 0;
  let lastT = 0;
  let velocity = 0;
  let axis: Axis = "pending";
  let live = false;
  let dragged = false;
  let frame = 0;
  let dy = 0;

  const write = () => {
    frame = 0;
    panel.style.transform = dy ? `translateY(${offsetFor(dy)}px)` : "";
  };

  const scrollerAtTop = (target: Element) => {
    let el: Element | null = target;
    while (el && el !== panel) {
      if (el instanceof HTMLElement && el.scrollHeight > el.clientHeight + 1) {
        const style = getComputedStyle(el).overflowY;
        if (style === "auto" || style === "scroll") return el.scrollTop <= 0;
      }
      el = el.parentElement;
    }
    return true;
  };

  const onStart = (e: TouchEvent) => {
    const t = e.touches[0];
    if (e.touches.length !== 1 || !t) return;
    const target = e.target as Element;
    if (target.closest(NO_DRAG)) return;
    const fromStrip = !!opts.strip?.contains(target);
    if (!fromStrip && !scrollerAtTop(target)) return;
    live = true;
    dragged = false;
    axis = "pending";
    startX = t.clientX;
    startY = t.clientY;
    lastY = t.clientY;
    lastT = e.timeStamp;
    velocity = 0;
    dy = 0;
    panel.style.transition = "none";
  };

  const onMove = (e: TouchEvent) => {
    const t = e.touches[0];
    if (!live || !t) return;
    const ddx = t.clientX - startX;
    const ddy = t.clientY - startY;
    if (axis === "pending") {
      axis = classify(ddx, ddy);
      // A pull up from content is the content's own scroll, not a drag.
      if (axis === "vertical" && ddy < 0 && !opts.strip?.contains(e.target as Node)) {
        axis = "sideways";
      }
      if (axis === "sideways") {
        live = false;
        return;
      }
      if (axis === "pending") return;
    }
    if (e.cancelable) e.preventDefault();
    dragged = true;
    const dt = e.timeStamp - lastT;
    if (dt > 0) velocity = (t.clientY - lastY) / dt;
    lastY = t.clientY;
    lastT = e.timeStamp;
    dy = ddy;
    if (!frame) frame = requestAnimationFrame(write);
  };

  const settle = (leave: boolean) => {
    const ms = opts.leaveMs ?? 300;
    panel.style.transition = `transform ${leave ? ms : 300}ms var(--ease-drawer)`;
    panel.style.transform = leave ? "translateY(calc(100% + var(--bottom-nav-h)))" : "";
    if (leave) setTimeout(opts.onDismiss, ms);
  };

  const onEnd = () => {
    if (!live) return;
    live = false;
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    if (!dragged) {
      panel.style.transition = "";
      return;
    }
    const goes = dismisses(dy, panel.getBoundingClientRect().height, velocity);
    settle(goes && !opts.stays);
    if (goes && opts.stays) opts.onDismiss();
    // The swallowed click arrives at once if it comes at all.
    setTimeout(() => {
      dragged = false;
    }, 400);
  };

  // The click that ends a drag is not a tap on whatever it ended over.
  const onClick = (e: MouseEvent) => {
    if (!dragged) return;
    dragged = false;
    e.preventDefault();
    e.stopPropagation();
  };

  panel.addEventListener("touchstart", onStart, { passive: true });
  panel.addEventListener("touchmove", onMove, { passive: false });
  panel.addEventListener("touchend", onEnd);
  panel.addEventListener("touchcancel", onEnd);
  panel.addEventListener("click", onClick, true);
  return () => {
    if (frame) cancelAnimationFrame(frame);
    panel.removeEventListener("touchstart", onStart);
    panel.removeEventListener("touchmove", onMove);
    panel.removeEventListener("touchend", onEnd);
    panel.removeEventListener("touchcancel", onEnd);
    panel.removeEventListener("click", onClick, true);
  };
}
