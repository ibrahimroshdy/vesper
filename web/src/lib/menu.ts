/**
 * A Menu's rows as data (D10): a destructive item sits after a separator, and
 * stray separators never survive. Keyboard movement skips what cannot be used.
 */
export interface MenuItemBase {
  id: string;
  label: string;
  hint?: string;
  danger?: boolean;
  disabled?: boolean;
}

export type MenuEntry<T extends MenuItemBase = MenuItemBase> = T | "separator";

/** Separators only between things: one before each destructive run, none at the ends or doubled. */
export function normalizeMenu<T extends MenuItemBase>(items: MenuEntry<T>[]): MenuEntry<T>[] {
  const out: MenuEntry<T>[] = [];
  for (const item of items) {
    const last = out[out.length - 1];
    if (item === "separator") {
      if (last && last !== "separator") out.push(item);
      continue;
    }
    if (item.danger && last && last !== "separator" && !last.danger) out.push("separator");
    out.push(item);
  }
  if (out[out.length - 1] === "separator") out.pop();
  return out;
}

/** The next usable index from `from`, wrapping, as menus do. Home and End go to the ends. */
export function nextItem(disabled: boolean[], from: number, key: string): number {
  const n = disabled.length;
  if (n === 0) return -1;
  const firstFrom = (start: number, step: 1 | -1): number => {
    for (let i = 0; i < n; i++) {
      const at = (start + step * i + n * n) % n;
      if (!disabled[at]) return at;
    }
    return -1;
  };
  switch (key) {
    case "ArrowDown":
      return firstFrom(from + 1, 1);
    case "ArrowUp":
      return firstFrom(from < 0 ? n - 1 : from - 1, -1);
    case "Home":
      return firstFrom(0, 1);
    case "End":
      return firstFrom(n - 1, -1);
    default:
      return from;
  }
}
