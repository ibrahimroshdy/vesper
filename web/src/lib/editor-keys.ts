/**
 * The screen editor's keyboard on a desktop (spec B2b): arrows move between the parts of the
 * picture, Enter opens the part, Escape closes it, Cmd Z or Ctrl Z undoes the last apply. While
 * a field has the focus only Escape is the editor's.
 */
export type Dir = "left" | "right" | "up" | "down";
export type EditorAction = { kind: "move"; dir: Dir } | { kind: "open" } | { kind: "close" } | { kind: "undo" };

const ARROWS: Record<string, Dir> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

export function editorKey(e: { key: string; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; typing: boolean }): EditorAction | null {
  if (e.key === "Escape") return { kind: "close" };
  if (e.typing) return null;
  if ((e.metaKey || e.ctrlKey) && !e.shiftKey && e.key.toLowerCase() === "z") return { kind: "undo" };
  if (e.metaKey || e.ctrlKey) return null;
  const dir = ARROWS[e.key];
  if (dir) return { kind: "move", dir };
  if (e.key === "Enter") return { kind: "open" };
  return null;
}

/** True when a key press belongs to a field (typing), not to the page. */
export function isTyping(t: EventTarget | null): boolean {
  const el = t as HTMLElement | null;
  if (!el || !el.tagName) return false;
  return el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable;
}

interface Box {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * The nearest part that way, measured centre to centre, with the sideways distance counted
 * double so "right" prefers what is level with you. Nothing that way: stay.
 */
export function nextRegion(regions: Box[], from: string | null, dir: Dir): string | null {
  if (regions.length === 0) return null;
  const cur = regions.find((r) => r.id === from);
  if (!cur) return regions[0]!.id;
  const cx = cur.x + cur.w / 2;
  const cy = cur.y + cur.h / 2;
  let best: { id: string; d: number } | null = null;
  for (const r of regions) {
    if (r.id === cur.id) continue;
    const rx = r.x + r.w / 2;
    const ry = r.y + r.h / 2;
    const dx = rx - cx;
    const dy = ry - cy;
    const ahead = dir === "right" ? dx > 1 : dir === "left" ? dx < -1 : dir === "down" ? dy > 1 : dy < -1;
    // Overlapping spans also count as "that way" for a part under or beside a wide one.
    const along = dir === "left" || dir === "right" ? Math.abs(dx) : Math.abs(dy);
    const across = dir === "left" || dir === "right" ? Math.abs(dy) : Math.abs(dx);
    const edge =
      dir === "down" ? r.y >= cur.y + cur.h - 1 : dir === "up" ? r.y + r.h <= cur.y + 1 : dir === "right" ? r.x >= cur.x + cur.w - 1 : r.x + r.w <= cur.x + 1;
    if (!ahead && !edge) continue;
    if (!edge) continue;
    const d = along + across * 2;
    if (!best || d < best.d) best = { id: r.id, d };
  }
  return best ? best.id : cur.id;
}
