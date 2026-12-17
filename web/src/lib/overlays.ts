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
import { useSyncExternalStore } from "react";

export interface OverlayStack {
  push(id: number): void;
  remove(id: number, now: number): void;
  isTop(id: number): boolean;
  /** True once nothing has been removed for `quietMs`. */
  settled(now: number, quietMs?: number): boolean;
  size(): number;
  /** Told after every change; returns how to stop. */
  watch(told: () => void): () => void;
}

export function createOverlayStack(): OverlayStack {
  const ids: number[] = [];
  let removedAt = Number.NEGATIVE_INFINITY;
  const watchers = new Set<() => void>();
  const tell = () => {
    for (const w of watchers) w();
  };
  return {
    push(id) {
      if (ids.includes(id)) return;
      ids.push(id);
      tell();
    },
    remove(id, now) {
      const at = ids.indexOf(id);
      if (at < 0) return;
      ids.splice(at, 1);
      removedAt = now;
      tell();
    },
    isTop: (id) => ids[ids.length - 1] === id,
    settled: (now, quietMs = 350) => now - removedAt >= quietMs,
    size: () => ids.length,
    watch(told) {
      watchers.add(told);
      return () => void watchers.delete(told);
    },
  };
}

/** The app's one stack. */
export const overlays = createOverlayStack();

/** Whether a sheet, a picker or a menu is open now. */
export const useOverlayOpen = () =>
  useSyncExternalStore(
    overlays.watch,
    () => overlays.size() > 0,
    () => false,
  );

let serial = 0;
export const nextOverlayId = () => ++serial;
