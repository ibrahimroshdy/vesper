/**
 * Which floating thing is on top.
 *
 * A Select inside a Sheet is two overlays, and Escape or a tap outside means
 * the top one only: closing both at once loses the half-filled form underneath.
 * Every overlay (Sheet, Drawer, Select, Menu, Popover) registers here while it
 * is open and asks before it closes itself.
 *
 * `settled` answers a narrower question: a tap on a Sheet's scrim while a Select
 * is open arrives twice, as the pointerdown that closes the Select and the click
 * that would then close the Sheet as well. For a moment after one overlay leaves,
 * the next one down does not accept a tap as a reason to close.
 */
export interface OverlayStack {
  push(id: number): void;
  remove(id: number, now: number): void;
  isTop(id: number): boolean;
  /** True once nothing has been removed for `quietMs`. */
  settled(now: number, quietMs?: number): boolean;
  size(): number;
}

export function createOverlayStack(): OverlayStack {
  const ids: number[] = [];
  let removedAt = Number.NEGATIVE_INFINITY;
  return {
    push(id) {
      if (!ids.includes(id)) ids.push(id);
    },
    remove(id, now) {
      const at = ids.indexOf(id);
      if (at < 0) return;
      ids.splice(at, 1);
      removedAt = now;
    },
    isTop: (id) => ids[ids.length - 1] === id,
    settled: (now, quietMs = 350) => now - removedAt >= quietMs,
    size: () => ids.length,
  };
}

/** The app's one stack. */
export const overlays = createOverlayStack();

let serial = 0;
export const nextOverlayId = () => ++serial;
