/**
 * Activate on the touch, not on the click iOS may never send.
 *
 * On iOS, WebKit decides after `touchend` whether a touch was a tap or a
 * hover: it fires a synthetic hover on `touchstart`, watches the DOM for
 * ~200ms, and if content changed in that window it concludes the touch
 * REVEALED something and synthesises no click. It cannot tell a hover-
 * triggered change from an unrelated React commit — so on a page still
 * receiving its data, a tap on a row is read as a hover and dropped, and the
 * person taps again. The device log that found this on the tab bar showed
 * every dropped tap arriving at the right element, drift 0, nothing
 * prevented, and no click. Blink has no such heuristic; this is iOS-only.
 *
 * The tab bar fixed it by navigating on `touchend` itself. This is the same
 * move for anything else that opens on a tap — a ledger row, a statement —
 * packaged so a surface adopts it by spreading the returned props:
 *
 *   <TR onClick={() => setInspect(t.id)} {...tapActivate(() => setInspect(t.id))}>
 *
 * Keep the `onClick`: mouse and keyboard never emit touch events, so they
 * still go through it. On touch, this fires the same action at finger-lift
 * and calls `preventDefault()` so WebKit's later click — if it comes — does
 * not fire the action a second time.
 *
 * Not a hook, on purpose: rows are rendered inside `.map`, where a hook
 * cannot be called. The touch-start point is kept per element in a WeakMap,
 * so it survives a re-render between finger-down and finger-up (a query
 * refreshing mid-touch would otherwise lose the tap) and needs no component
 * state at all.
 *
 * It stays out of the way when the tap is not a tap on the surface itself:
 *   - the finger moved more than 12px (a scroll or a drag);
 *   - the touch is no longer cancelable (the browser is already scrolling);
 *   - the target is a control of its own — an input, a button, a link, a
 *     label, a select — which must keep its native tap. A row's checkbox
 *     stays a checkbox.
 */
import type { TouchEvent } from "react";

/** Elements whose own tap must not be hijacked by the surface they sit on. */
const OWN_CONTROL =
  "input,button,a,select,textarea,label,[role=button],[role=checkbox],[data-own-tap]";

const startAt = new WeakMap<Element, { x: number; y: number }>();

export function tapActivate(onActivate: () => void): {
  onTouchStart: (e: TouchEvent<Element>) => void;
  onTouchEnd: (e: TouchEvent<Element>) => void;
} {
  return {
    onTouchStart: (e) => {
      const t = e.touches[0];
      if (t) startAt.set(e.currentTarget, { x: t.clientX, y: t.clientY });
      else startAt.delete(e.currentTarget);
    },
    onTouchEnd: (e) => {
      const surface = e.currentTarget;
      const from = startAt.get(surface);
      startAt.delete(surface);
      const t = e.changedTouches[0];
      if (!from || !t) return;
      if (Math.hypot(t.clientX - from.x, t.clientY - from.y) > 12) return;
      if (!e.cancelable) return;
      // A control inside the surface keeps its own tap — unless the surface
      // itself is that control (a <button> row), which is the case we want.
      const own = e.target instanceof Element ? e.target.closest(OWN_CONTROL) : null;
      if (own && own !== surface) return;
      e.preventDefault();
      onActivate();
    },
  };
}
