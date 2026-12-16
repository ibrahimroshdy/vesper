/**
 * The changed areas of a picture (C6): the hub diffs two renders and names the rectangles that
 * differ, in design units (1280 by 800), as `X-Vesper-Changed: x,y,w,h;x,y,w,h`. The panel
 * outlines them, scaled to the picture it draws.
 */
import type { Rect } from "../api/types";

export const DESIGN_W = 1280;
export const DESIGN_H = 800;
export const CHANGED_HEADER = "X-Vesper-Changed";

/** A malformed group is skipped: a bad header must never cost the picture. */
export function parseChanged(header: string | null | undefined): Rect[] {
  if (!header) return [];
  const out: Rect[] = [];
  for (const part of header.split(";")) {
    const n = part.split(",").map((v) => Number(v.trim()));
    if (n.length !== 4 || n.some((v) => !Number.isFinite(v)) || part.trim() === "") continue;
    const [x, y, w, h] = n as [number, number, number, number];
    if (w <= 0 || h <= 0) continue;
    out.push({ x, y, w, h });
  }
  return out;
}

export const formatChanged = (rects: Rect[]) => rects.map((r) => `${r.x},${r.y},${r.w},${r.h}`).join(";");

/** Where a rect sits on a picture of any size, in percentages of the design canvas. */
export function toPct(r: { x: number; y: number; w: number; h: number }) {
  return {
    left: (r.x / DESIGN_W) * 100,
    top: (r.y / DESIGN_H) * 100,
    width: (r.w / DESIGN_W) * 100,
    height: (r.h / DESIGN_H) * 100,
  };
}
