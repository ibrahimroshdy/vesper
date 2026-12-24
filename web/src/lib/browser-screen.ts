/**
 * A browser screen (the hub's page at /display, spec "browser screens") in plain words: what the
 * device is ("Chrome 38 on webOS TV"), how it is doing ("1920 x 1080, 60 Hz, 1 picture a second,
 * full screen, kept awake by video"), every reading it sent, and the picture sizes the owner can
 * pick. Pure, so the words and the arithmetic are tested without a page.
 */
import type { BrowserInfo, DisplayInfo, DisplaySettings, Pixels, RenderSize, WakeMethod } from "../api/types";

export const isBrowserScreen = (d: DisplayInfo | null | undefined) => d?.kind === "browser";

const px = (p: Pixels) => `${p.width} x ${p.height}`;
const major = (v: string | undefined) => (v ?? "").split(".")[0] ?? "";

/** "Chrome 38 on webOS TV". */
export function browserLine(b: BrowserInfo): string {
  const name = [b.name || "A browser", major(b.version)].filter(Boolean).join(" ");
  return b.os ? `${name} on ${b.os}` : name;
}

/** "1 picture a second", "2 pictures a second", "a picture every 3 s". */
export function picturesWords(fps: number | undefined): string | null {
  if (fps === undefined || fps === null || !Number.isFinite(fps)) return null;
  if (fps <= 0) return "no pictures lately";
  if (fps >= 0.95) {
    const n = Math.round(fps);
    return n === 1 ? "1 picture a second" : `${n} pictures a second`;
  }
  return `a picture every ${Math.round(1 / fps)} s`;
}

export function awakeWords(w: WakeMethod | undefined): string | null {
  switch (w) {
    case "wake-lock":
      return "kept awake by Wake Lock";
    case "video":
      return "kept awake by video";
    case "none":
      return "nothing keeps it awake";
    default:
      return null;
  }
}

function fullscreenWords(b: BrowserInfo): string | null {
  if (b.fullscreen) return "full screen";
  if (b.installed) return "from the home screen";
  if (b.canFullscreen === false) return "cannot go full screen in this browser";
  if (b.fullscreen === false) return "not full screen";
  return null;
}

/** The one line under the browser's name. */
export function browserFacts(d: DisplayInfo): string {
  const b = d.browser ?? {};
  const parts: (string | null)[] = [
    d.mode ? px(d.mode) : null,
    b.refreshHz ? `${b.refreshHz} Hz` : null,
    picturesWords(b.fps),
    fullscreenWords(b),
    awakeWords(b.wake),
  ];
  return parts.filter(Boolean).join(", ");
}

export interface Row {
  label: string;
  value: string;
}

const WAKE_ROW: Record<WakeMethod, string> = {
  "wake-lock": "Wake Lock, the browser's own",
  video: "Video, a tiny muted one kept playing",
  none: "Nothing: tap the screen once",
};

/** Every reading the screen sent, labelled; a reading it did not send is not listed. */
export function browserRows(d: DisplayInfo): Row[] {
  const b = d.browser ?? {};
  const rows: (Row | null)[] = [
    { label: "Browser", value: [b.name || "A browser", b.version].filter(Boolean).join(" ") },
    b.os ? { label: "System", value: b.os } : null,
    b.screen ? { label: "Display", value: px(b.screen) } : null,
    b.window ? { label: "Window", value: d.pixelRatio && d.pixelRatio !== 1 ? `${px(b.window)}, ${d.pixelRatio}x pixels` : px(b.window) } : null,
    d.mode ? { label: "Drawn at", value: px(d.mode) } : null,
    b.orientation ? { label: "Turned", value: b.orientation === "portrait" ? "Upright" : "Landscape" } : null,
    b.refreshHz ? { label: "Refresh", value: `${b.refreshHz} Hz, measured` } : null,
    picturesWords(b.fps) ? { label: "Pictures", value: picturesWords(b.fps)! } : null,
    b.frameMs !== undefined ? { label: "Each picture arrives in", value: `${b.frameMs} ms` } : null,
    b.frame ? { label: "Pictures arrive at", value: px(b.frame) } : null,
    b.fullscreen !== undefined
      ? { label: "Full screen", value: b.fullscreen ? "Yes" : b.canFullscreen === false ? "This browser cannot" : "No" }
      : null,
    b.wake ? { label: "Kept awake by", value: WAKE_ROW[b.wake] } : null,
    b.installed !== undefined ? { label: "Opened", value: b.installed ? "From the home screen" : "In the browser" } : null,
  ];
  return rows.filter((r): r is Row => r !== null);
}

/* ---------- the picture size the owner picks ---------- */

/** The hub's cap for a frame (`render::FRAME_MAX`), turned for an upright screen. */
const CAP = { width: 1920, height: 1200 };

function fitInside(w: number, h: number, bw: number, bh: number): Pixels {
  const k = Math.min(bw / w, bh / h);
  return { width: Math.max(1, Math.round(w * k)), height: Math.max(1, Math.round(h * k)) };
}

/** What the hub draws for a window of `screen` pixels at `size`: `RenderSize::apply`, then the cap. */
export function sizeFor(size: RenderSize, screen: Pixels): Pixels {
  const w = Math.max(1, screen.width);
  const h = Math.max(1, screen.height);
  const upright = h > w;
  const box = (long: number, short: number) => (upright ? fitInside(w, h, short, long) : fitInside(w, h, long, short));
  const want =
    size === "half"
      ? { width: Math.max(1, Math.floor(w / 2)), height: Math.max(1, Math.floor(h / 2)) }
      : size === "1280x720"
        ? box(1280, 720)
        : size === "1920x1080"
          ? box(1920, 1080)
          : { width: w, height: h };
  const cap = want.height > want.width ? { width: CAP.height, height: CAP.width } : CAP;
  if (want.width <= cap.width && want.height <= cap.height) return want;
  return fitInside(want.width, want.height, cap.width, cap.height);
}

export interface SizeOption {
  id: RenderSize;
  label: string;
  hint?: string;
}

/** Match the screen first, then the presets; each says the picture it gives when the label does not. */
export function renderSizeOptions(d: DisplayInfo | null | undefined): SizeOption[] {
  const screen = d?.mode ?? null;
  const base: SizeOption[] = [
    { id: "match", label: "Match the screen" },
    { id: "1920x1080", label: "1920 x 1080" },
    { id: "1280x720", label: "1280 x 720" },
    { id: "half", label: "Half, for a slow TV" },
  ];
  if (!screen) return base;
  return base.map((o) => {
    const words = px(sizeFor(o.id, screen));
    return words === o.label ? o : { ...o, hint: words };
  });
}

export const renderSizeOf = (s: DisplaySettings): RenderSize => s.renderSize ?? "match";

/** The toast's words for a picked size. */
export function renderSizeWords(id: RenderSize): string {
  return id === "match" ? "Pictures match the screen" : id === "half" ? "Pictures at half size" : `Pictures at ${id.replace("x", " x ")}`;
}
