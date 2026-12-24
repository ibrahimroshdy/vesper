/**
 * Display fit in the panel (spec "display fit"): what a screen says about its display, in plain
 * words, the modes it offers as a list with "Best for this display" first, and the edges the
 * owner brings in to beat a TV's overscan. Pure, so the words and the arithmetic are tested
 * without a page.
 */
import type { DisplayInfo, DisplayMode, DisplaySettings, Edges, TextScale, ScreenSummary } from "../api/types";

export const TEXT_SCALES: TextScale[] = [100, 115, 130];
export const EDGE_MAX = 10;
export const EDGE_STEP = 0.5;
export const SIDES = ["top", "right", "bottom", "left"] as const;
export type Side = (typeof SIDES)[number];

export const DEFAULT_SETTINGS: DisplaySettings = {
  mode: null,
  rotate: 0,
  edges: { top: 0, right: 0, bottom: 0, left: 0 },
  textScale: 100,
};

/** "1920 x 1080, 60 Hz", or "1920 x 1080" when the refresh is not known. */
export function modeLabel(m: DisplayMode): string {
  return m.refreshHz > 0 ? `${m.width} x ${m.height}, ${m.refreshHz} Hz` : `${m.width} x ${m.height}`;
}

/** A mode's id in a list: "1920x1080@60". */
export const modeId = (m: DisplayMode) => `${m.width}x${m.height}@${m.refreshHz}`;

/** The pixels the screen draws: its mode, else its last heartbeat's size, else its profile. */
export function displaySize(w: Pick<ScreenSummary, "display" | "profile">): { width: number; height: number } {
  const m = w.display?.mode;
  return m ? { width: m.width, height: m.height } : { width: w.profile.width, height: w.profile.height };
}

/** The screen's width in whole centimetres, when the kernel said how big it is. */
export function widthCm(d: DisplayInfo | null | undefined): number | null {
  const mm = d?.sizeMm?.width;
  return mm && mm > 0 ? Math.round(mm / 10) : null;
}

/**
 * What was detected, in one line: "1920 x 1080, 60 Hz, 140 cm wide" when the screen said its
 * size; without it the mode alone; a screen that never said is its profile's size.
 */
export function detectedLine(w: Pick<ScreenSummary, "display" | "profile">): string {
  const d = w.display;
  if (!d?.mode) return `${w.profile.width} x ${w.profile.height}`;
  const cm = widthCm(d);
  return cm ? `${modeLabel(d.mode)}, ${cm} cm wide` : modeLabel(d.mode);
}

/** What drives the display, in words: "HDMI-A-1", "A browser", "The framebuffer". */
export function sourceLine(d: DisplayInfo | null | undefined): string | null {
  if (!d) return null;
  switch (d.kind) {
    case "drm":
      return d.connector ?? "A connected screen";
    case "browser":
      return d.pixelRatio && d.pixelRatio !== 1 ? `A browser window, ${d.pixelRatio}x pixels` : "A browser window";
    case "fbdev":
      return "The framebuffer";
    case "png":
      return "Pictures in a folder";
    default:
      return null;
  }
}

export interface ModeOption {
  id: string;
  label: string;
  hint?: string;
}

/**
 * The modes to choose from: "Best for this display" first (null, the display's preferred mode),
 * then every mode the screen offered, most pixels first, as it sent them.
 */
export function modeOptions(d: DisplayInfo | null | undefined): ModeOption[] {
  const best: ModeOption = { id: "auto", label: "Best for this display", hint: d?.preferred ? modeLabel(d.preferred) : undefined };
  return [best, ...(d?.modes ?? []).map((m) => ({ id: modeId(m), label: modeLabel(m) }))];
}

/** The mode a list id names (null for "auto"). */
export function modeOf(d: DisplayInfo | null | undefined, id: string): DisplayMode | null {
  if (id === "auto") return null;
  return d?.modes.find((m) => modeId(m) === id) ?? null;
}

/** Whether this screen can be given a mode: it offered some. */
export const canChooseMode = (d: DisplayInfo | null | undefined) => (d?.modes.length ?? 0) > 0;

/** An edge kept in range and on the half-percent steps. */
export function clampEdge(v: number): number {
  const stepped = Math.round(v / EDGE_STEP) * EDGE_STEP;
  return Math.min(EDGE_MAX, Math.max(0, stepped));
}

/** Edges with one side moved; with `same`, every side moved to that value. */
export function withEdge(e: Edges, side: Side, value: number, same: boolean): Edges {
  const v = clampEdge(value);
  return same ? { top: v, right: v, bottom: v, left: v } : { ...e, [side]: v };
}

/** Whether all four edges are the same. */
export const allSame = (e: Edges) => e.top === e.right && e.right === e.bottom && e.bottom === e.left;

/** The safe area on the mirror as CSS percents of the picture (the edges are percents too). */
export function safeAreaStyle(e: Edges): { left: string; top: string; right: string; bottom: string } {
  return { left: `${e.left}%`, top: `${e.top}%`, right: `${e.right}%`, bottom: `${e.bottom}%` };
}

/** "100%" for a chip. */
export const scaleWords = (s: TextScale) => `${s}%`;
