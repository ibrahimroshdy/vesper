/**
 * Which screen a wall shows now, the panel's copy of `scene::schedule`: each enabled screen stays
 * for its own dwell and the rotation repeats every sum of them, counted from the epoch, so any
 * clock can work it out. Which screens come round is the hub's answer (`playing`): a wall skips
 * one with nothing to show, and while the homelab has a problem HOMELAB comes after every other.
 */
import type { Hold, Slot } from "../api/types";
import { plural } from "./utils";

export interface Now {
  screen: string;
  index: number;
  /** Whole seconds left on this screen, counting the current one. */
  left: number;
  dwell: number;
}

const on = (r: Slot[]) => r.filter((s) => s.enabled);

/**
 * The rotation as it plays: `turns` from the hub (`GET /layouts/{slug}/turns`) with each screen's
 * dwell, or every screen that is on until the hub has answered.
 */
export function playing(rotation: Slot[], turns?: string[]): Slot[] {
  const list = (turns ?? []).flatMap((id) => rotation.find((s) => s.screen === id && s.enabled) ?? []);
  return list.length ? list : on(rotation);
}

/** At `nowSecs` (unix seconds), or null when no screen is on. */
export function scheduleAt(rotation: Slot[], nowSecs: number): Now | null {
  const list = on(rotation);
  if (list.length === 0) return null;
  const total = list.reduce((t, s) => t + s.dwell, 0);
  let t = nowSecs - Math.floor(nowSecs / total) * total;
  let i = 0;
  while (i + 1 < list.length && t >= list[i]!.dwell) {
    t -= list[i]!.dwell;
    i += 1;
  }
  const s = list[i]!;
  return { screen: s.screen, index: i, left: Math.ceil(s.dwell - t - 1e-9), dwell: s.dwell };
}

/**
 * The clock the wall's rotation runs on (W24, the wall's `message::rotation_now`): its own, less
 * the seconds it stood still under messages, standing still while some are up and going on from
 * where it stopped when the last one ends. Without a hold (a hub before messages) it is `nowSecs`.
 */
export function rotationNow(hold: Hold | undefined, nowSecs: number): number {
  if (!hold) return nowSecs;
  const held = Math.max(0, hold.secs);
  const since = hold.since ? Date.parse(hold.since) / 1000 : NaN;
  if (Number.isNaN(since) || nowSecs < since) return nowSecs - held;
  const until = hold.until ? Date.parse(hold.until) / 1000 : since;
  return nowSecs < until ? since - held : nowSecs - held - (until - since);
}

/** The next `n` screens after the one on now, every other screen once. */
export function upNext(rotation: Slot[], nowSecs: number, n: number): string[] {
  const list = on(rotation);
  const at = scheduleAt(rotation, nowSecs);
  if (!at) return [];
  const out: string[] = [];
  for (let k = 1; k < list.length && out.length < n; k++) {
    const id = list[(at.index + k) % list.length]!.screen;
    if (id !== at.screen && !out.includes(id)) out.push(id);
  }
  return out;
}

export const loopSeconds = (rotation: Slot[]) => on(rotation).reduce((t, s) => t + s.dwell, 0);

/** "7 screens, 1 min 44 s a loop". */
export function loopWords(rotation: Slot[]): string {
  const n = new Set(on(rotation).map((s) => s.screen)).size;
  if (n === 0) return "No screen is on";
  const secs = loopSeconds(rotation);
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  const len = m && s ? `${m} min ${s} s` : m ? `${m} min` : `${s} s`;
  return `${plural(n, "screen")}, ${len} a loop`;
}
