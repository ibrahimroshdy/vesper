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
 * A sheet with an edit in it holds an entry even then (`holds`): Back puts the entry
 * back and asks, and the sheet goes only when the answer is yes.
 *
 * Going back is not done when it is asked for, and two sheets closing one after the
 * other used to take each other's step: "Throw away" closed the question and left the
 * sheet. Whoever closes the next one waits for `historySettled`, and every step back the
 * panel takes itself goes through `goBack`.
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

/** Steps back the panel asked for, not arrived yet. */
let going = 0;
/** The depth the last of them lands on: lower, and the Back button was pressed as well. */
let aim = 0;
/** Entries of sheets that have closed and not taken theirs off yet. */
const leaving = new Set<unknown>();
const waiting: (() => void)[] = [];
const settled = () => going === 0 && leaving.size === 0;
const tell = () => {
  while (settled() && waiting.length) waiting.shift()!();
};

/** Runs `next` once no closing sheet is still taking its history entry off: at once when none is. */
export function afterHistory(next: () => void): void {
  if (settled()) next();
  else waiting.push(next);
}
export const historySettled = () => new Promise<void>((done) => afterHistory(done));

/** How many sheets' entries lie over the page's own. */
export const sheetsOver = () => depthOf(window.history.state);

/** `n` entries back, and there. No sheet takes it for the Back button. */
export function goBack(n: number): Promise<void> {
  if (n < 1) return Promise.resolve();
  return new Promise((done) => {
    going += 1;
    aim = sheetsOver() - n;
    const there = () => {
      window.removeEventListener("popstate", there);
      clearTimeout(late);
      going -= 1;
      done();
      tell();
    };
    // Nothing to go back to never arrives.
    const late = setTimeout(there, 500);
    window.addEventListener("popstate", there);
    window.history.go(-n);
  });
}

interface Entry {
  id: string;
  mine: number;
  href: string;
  /** The deferred Back a closing sheet scheduled, not yet run. */
  timer?: ReturnType<typeof setTimeout>;
}

/**
 * `onClose` runs when Back is pressed. With `holds` the entry is put back first, so the sheet
 * stays open until `onClose` closes it.
 */
export function useCloseOnBack(open: boolean, onClose: () => void, enabled = true, holds = false): void {
  const close = useRef(onClose);
  close.current = onClose;
  const hold = useRef(holds);
  hold.current = holds;
  const active = open && enabled;
  // Kept across an effect's re-run: React's StrictMode mounts, cleans up and mounts again
  // at once, and pushing a second entry then left a stale one behind (Back had to be
  // pressed twice, and a URL-backed sheet underneath could not close itself).
  const entry = useRef<Entry | null>(null);

  useEffect(() => {
    if (!active) return;
    let e = entry.current;
    const top = window.history.state as Record<string, unknown> | null;
    if (e?.timer !== undefined && idOf(top) === e.id && window.location.href === e.href) {
      clearTimeout(e.timer);
      e.timer = undefined;
      leaving.delete(e.id);
    } else {
      // Over the entry of a sheet that is closing (a menu's, for the sheet it opened): take its
      // place, or it would be left behind as a press of Back that does nothing.
      const over = leaving.has(idOf(top));
      const mine = over ? depthOf(top) : depthOf(top) + 1;
      const id = `${++serial}:${Math.random().toString(36).slice(2, 8)}`;
      e = { id, mine, href: window.location.href };
      entry.current = e;
      const state = { ...(top ?? {}), [KEY]: mine, [ID_KEY]: id };
      if (over) window.history.replaceState(state, "");
      else window.history.pushState(state, "");
    }
    const here = e;
    let popped = false;
    const onPop = (ev: PopStateEvent) => {
      if (popped || !poppedBelow(ev.state, here.mine)) return;
      const same = window.location.href === here.href;
      if (hold.current && same && (!going || depthOf(ev.state) < aim)) {
        window.history.pushState({ ...(ev.state ?? {}), [KEY]: here.mine, [ID_KEY]: here.id }, "");
        close.current();
        return;
      }
      popped = true;
      // Held, it goes with the address that opened it, or by the panel's own hand.
      if (!hold.current) close.current();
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
      leaving.add(here.id);
      const off = () => {
        if (going) {
          window.addEventListener("popstate", () => setTimeout(off, 0), { once: true });
          return;
        }
        leaving.delete(here.id);
        if (entry.current === here) entry.current = null;
        const mineOnTop = idOf(window.history.state) === here.id && window.location.href === here.href;
        if (mineOnTop && performance.now() - leavingAt >= LEAVING_MS) void goBack(1);
        else tell();
      };
      here.timer = setTimeout(() => {
        here.timer = undefined;
        off();
      }, 0);
    };
  }, [active]);
}
