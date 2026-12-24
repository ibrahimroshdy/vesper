/**
 * The panel's palette: the screen's day palette or its night ember palette, following the
 * system unless the owner pins one (Settings). The pre-paint script in index.html applies
 * the same rule before the first frame. The status bar takes the top bar's black.
 */
import { useCallback, useSyncExternalStore } from "react";

export type ThemePref = "system" | "day" | "night";
const KEY = "vesper-theme";
/** The top bar's black in each palette (tokens.css `--black`); index.html says the same. */
export const THEME_COLOR = { day: "#0B0B0C", night: "#070402" } as const;

const listeners = new Set<() => void>();

function read(): ThemePref {
  try {
    const v = localStorage.getItem(KEY);
    return v === "day" || v === "night" ? v : "system";
  } catch {
    return "system";
  }
}

export function apply(pref: ThemePref): void {
  const dark =
    pref === "night" ||
    (pref === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
  document
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute("content", dark ? THEME_COLOR.night : THEME_COLOR.day);
}

export function watchSystemTheme(): void {
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (read() === "system") apply("system");
  });
}

export function useTheme(): [ThemePref, (p: ThemePref) => void] {
  const pref = useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    read,
    () => "system" as ThemePref,
  );
  const set = useCallback((p: ThemePref) => {
    try {
      if (p === "system") localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, p);
    } catch {
      /* private mode: it applies for this visit only */
    }
    apply(p);
    for (const l of listeners) l();
  }, []);
  return [pref, set];
}
