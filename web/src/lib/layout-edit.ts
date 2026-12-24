/**
 * Edits to a layout as pure functions: each returns a new layout and leaves the old one as
 * it was, so a failed save can fall back and Undo has something to compare against.
 */
import type { Layout, Slot } from "../api/types";

export function moveSlot(l: Layout, from: number, to: number): Layout {
  if (from === to || from < 0 || to < 0 || from >= l.rotation.length || to >= l.rotation.length)
    return l;
  const rotation = [...l.rotation];
  const [it] = rotation.splice(from, 1);
  rotation.splice(to, 0, it!);
  return { ...l, rotation };
}

export function patchSlot(l: Layout, page: string, patch: Partial<Omit<Slot, "page">>): Layout {
  return {
    ...l,
    rotation: l.rotation.map((s) => (s.page === page ? { ...s, ...patch } : s)),
  };
}

export function moveIn<T>(list: T[], from: number, to: number): T[] {
  if (to < 0 || to >= list.length || from === to) return list;
  const out = [...list];
  const [it] = out.splice(from, 1);
  out.splice(to, 0, it!);
  return out;
}
