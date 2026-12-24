/**
 * Which page a screen shows now, the panel's copy of `scene::schedule`: each enabled page stays
 * for its own dwell and the rotation repeats every sum of them, counted from the epoch, so any
 * clock can work it out. Which pages come round is the hub's answer (`playing`): a screen skips
 * one with nothing to show, and while the homelab has a problem HOMELAB comes after every other.
 */
import type { Hold, Slot } from "../api/types";
import { plural } from "./utils";

export interface Now {
  page: string;
  index: number;
  /** Whole seconds left on this page, counting the current one. */
  left: number;
  dwell: number;
}

const on = (r: Slot[]) => r.filter((s) => s.enabled);

/**
 * The rotation as it plays: `turns` from the hub (`GET /layouts/{slug}/turns`) with each page's
 * dwell, or every page that is on until the hub has answered.
 */
export function playing(rotation: Slot[], turns?: string[]): Slot[] {
  const list = (turns ?? []).flatMap((id) => rotation.find((s) => s.page === id && s.enabled) ?? []);
  return list.length ? list : on(rotation);
}

/** At `nowSecs` (unix seconds), or null when no page is on. */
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
  return { page: s.page, index: i, left: Math.ceil(s.dwell - t - 1e-9), dwell: s.dwell };
}

/**
 * The clock the screen's rotation runs on (W24, the screen's `message::rotation_now`): its own, less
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

/** The next `n` pages after the one on now, every other page once. */
export function upNext(rotation: Slot[], nowSecs: number, n: number): string[] {
  const list = on(rotation);
  const at = scheduleAt(rotation, nowSecs);
  if (!at) return [];
  const out: string[] = [];
  for (let k = 1; k < list.length && out.length < n; k++) {
    const id = list[(at.index + k) % list.length]!.page;
    if (id !== at.page && !out.includes(id)) out.push(id);
  }
  return out;
}

export const loopSeconds = (rotation: Slot[]) => on(rotation).reduce((t, s) => t + s.dwell, 0);

/** "7 pages, 1 min 44 s a loop". */
export function loopWords(rotation: Slot[]): string {
  const n = new Set(on(rotation).map((s) => s.page)).size;
  if (n === 0) return "No page is on";
  const secs = loopSeconds(rotation);
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  const len = m && s ? `${m} min ${s} s` : m ? `${m} min` : `${s} s`;
  return `${plural(n, "page")}, ${len} a loop`;
}
