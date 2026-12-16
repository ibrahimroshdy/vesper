/**
 * "On your walls" (spec B2 pickers): every place the walls' layouts already use, their homes and
 * every place and city option, once each.
 */
import { useQueries } from "@tanstack/react-query";
import { api, keys, useWalls } from "../../api";
import type { Layout, Place } from "../../api/types";
import { placeKey } from "../../lib/places";

const isPlace = (v: unknown): v is Place =>
  !!v && typeof v === "object" && typeof (v as Place).name === "string" && typeof (v as Place).zone === "string";

/** Every place a layout holds, in the order it holds them. */
export function placesIn(l: Layout): Place[] {
  const out: Place[] = [];
  if (l.home) out.push(l.home);
  for (const s of Object.values(l.screens ?? {}))
    for (const w of Object.values(s.regions ?? {}))
      for (const v of Object.values(w.options ?? {})) {
        if (isPlace(v)) out.push(v);
        else if (Array.isArray(v)) out.push(...v.filter(isPlace));
      }
  return out;
}

export function useWallPlaces(enabled: boolean): Place[] {
  const walls = useWalls({});
  const slugs = [...new Set((walls.data?.items ?? []).map((w) => w.layout.slug))];
  const layouts = useQueries({
    queries: slugs.map((slug) => ({
      queryKey: [...keys.layouts, "one", slug],
      queryFn: () => api.layout(slug),
      enabled,
    })),
  });
  const seen = new Set<string>();
  const out: Place[] = [];
  for (const q of layouts)
    for (const p of q.data ? placesIn(q.data.layout) : [])
      if (!seen.has(placeKey(p))) {
        seen.add(placeKey(p));
        out.push(p);
      }
  return out;
}
