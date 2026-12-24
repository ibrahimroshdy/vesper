/**
 * A poster's colour in the panel's palette now (day or night), from the catalog's pairs, so a
 * swatch is the colour the screen wears at this hour.
 */
import { useEffect, useState } from "react";
import type { Catalog, Poster } from "../api/types";
import { useTheme } from "./theme";

export function usePanelNight() {
  const [pref] = useTheme();
  const [night, setNight] = useState(() => typeof document !== "undefined" && document.documentElement.classList.contains("dark"));
  useEffect(() => setNight(document.documentElement.classList.contains("dark")), [pref]);
  return night;
}

export function posterHex(cat: Catalog | undefined, p: Poster | null, night: boolean): string {
  if (!p || !cat) return "transparent";
  const hit = cat.posters.find((x) => x.id === p);
  return hit ? (night ? hit.night : hit.day) : "transparent";
}

export function usePosterColour(cat: Catalog | undefined) {
  const night = usePanelNight();
  return (p: Poster) => posterHex(cat, p, night);
}
