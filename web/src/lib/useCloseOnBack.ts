/**
 * Back closes the top sheet first, then goes back in history.
 *
 * While a sheet is open it holds one history entry of its own: the same address,
 * with its depth in `history.state`. Back pops that entry and this closes the
 * sheet, the topmost first when they are stacked. Closed any other way (Escape,
 * Done, a tap outside) the sheet takes its entry back off, unless the page has
 * navigated since, so Back never needs pressing twice.
 *
 * The entry keeps the router's own state (its idx and key), so the router reads
 * the pop as a move to the same location and changes nothing.
 *
 * A sheet whose open state IS the URL (`useUrlDetail`) must not use this: Back
 * already closes it, and a second entry would reopen it.
 *
 * Not while the page is leaving: a history traversal started during a full-page
 * load cancels that load.
 */
import { useEffect, useRef } from "react";

const KEY = "vesperSheet";
const ID_KEY = "vesperSheetId";
const LEAVING_MS = 2000;

let serial = 0;
let leavingAt = Number.NEGATIVE_INFINITY;
if (typeof window !== "undefined") {
  window.addEventListener("beforeunload", () => {
    leavingAt = performance.now();
  });
}

export const depthOf = (state: unknown): number => {
  const d = (state as Record<string, unknown> | null)?.[KEY];
  return typeof d === "number" ? d : 0;
};
const idOf = (state: unknown): unknown => (state as Record<string, unknown> | null)?.[ID_KEY];

/** Should a popped history state close the sheet that sits at `mine`? */
export const poppedBelow = (state: unknown, mine: number): boolean => depthOf(state) < mine;

interface Entry {
  id: string;
  mine: number;
  href: string;
  /** The deferred Back a closing sheet scheduled, not yet run. */
  timer?: ReturnType<typeof setTimeout>;
}

export function useCloseOnBack(open: boolean, onClose: () => void, enabled = true): void {
  const close = useRef(onClose);
  close.current = onClose;
  const active = open && enabled;
  // Kept across an effect's re-run: React's StrictMode mounts, cleans up and mounts again
  // at once, and pushing a second entry then left a stale one behind (Back had to be
  // pressed twice, and a URL-backed sheet underneath could not close itself).
  const entry = useRef<Entry | null>(null);

  useEffect(() => {
    if (!active) return;
    let e = entry.current;
    if (e?.timer !== undefined && idOf(window.history.state) === e.id && window.location.href === e.href) {
      clearTimeout(e.timer);
      e.timer = undefined;
    } else {
      const mine = depthOf(window.history.state) + 1;
      const id = `${++serial}:${Math.random().toString(36).slice(2, 8)}`;
      e = { id, mine, href: window.location.href };
      entry.current = e;
      window.history.pushState({ ...(window.history.state ?? {}), [KEY]: mine, [ID_KEY]: id }, "");
    }
    const here = e;
    let popped = false;
    const onPop = (ev: PopStateEvent) => {
      if (!poppedBelow(ev.state, here.mine)) return;
      popped = true;
      close.current();
    };
    window.addEventListener("popstate", onPop);
    return () => {
      window.removeEventListener("popstate", onPop);
      if (popped) {
        entry.current = null;
        return;
      }
      // After the router has written any navigation the closing started, and only
      // this sheet's own entry at the same address.
      here.timer = setTimeout(() => {
        here.timer = undefined;
        if (entry.current === here) entry.current = null;
        if (performance.now() - leavingAt < LEAVING_MS) return;
        if (idOf(window.history.state) === here.id && window.location.href === here.href)
          window.history.back();
      }, 0);
    };
  }, [active]);
}
