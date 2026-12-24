/**
 * Checks, machines, calendar feeds and photo sources, from the data the panel already has: the
 * screen's own widgets route (`GET /api/v1/widgets`), the homelab widget's Gatus checks, the cluster
 * widget's nodes and Proxmox host, the calendar widget's feeds and the photos widget's sources. The hub has no search route for them yet; nothing
 * here is made up, and a widget that is missing or failed gives an empty list.
 */
import type { FeedStatus, MarkerColour, PhotosStatus, PhotoSourceStatus, WidgetData } from "../api/types";
import { MARKER_COLOURS } from "../api/types";

export interface LiveItem {
  id: string;
  name: string;
  /** The check's group (its key's prefix), or "" for a machine. */
  group: string;
  up: boolean;
  /** Said instead of "up" or "down" (a feed: "read", "stale"). */
  state?: string;
}

const payloadOf = (widgets: WidgetData[] | undefined, id: string) => {
  const w = widgets?.find((x) => x.id === id);
  return w && w.payload && typeof w.payload === "object" ? (w.payload as Record<string, unknown>) : null;
};

export function checksFrom(widgets: WidgetData[] | undefined): LiveItem[] {
  const checks = payloadOf(widgets, "homelab")?.checks;
  if (!Array.isArray(checks)) return [];
  return checks
    .filter((c): c is { key: string; label: string; status: string } => !!c && typeof c.key === "string" && typeof c.label === "string")
    .map((c) => ({ id: c.key, name: c.label, group: c.key.includes("_") ? c.key.split("_")[0]! : "", up: c.status === "UP" }));
}

export function machinesFrom(widgets: WidgetData[] | undefined): LiveItem[] {
  const p = payloadOf(widgets, "cluster");
  if (!p) return [];
  const out: LiveItem[] = [];
  const host = p.proxmox as { name?: unknown } | undefined;
  if (host && typeof host.name === "string") out.push({ id: host.name, name: host.name, group: "", up: true });
  for (const n of Array.isArray(p.nodes) ? (p.nodes as { name?: unknown }[]) : [])
    if (typeof n.name === "string") out.push({ id: n.name, name: n.name, group: "", up: true });
  return out;
}

/**
 * The calendar's feeds as the hub reports them (W17): name, colour, last good read and counts.
 * A feed is stale when it is, or when the whole calendar widget is.
 */
export function feedStatuses(widgets: WidgetData[] | undefined): FeedStatus[] {
  const w = widgets?.find((x) => x.id === "calendar");
  const p = w && w.payload && typeof w.payload === "object" ? (w.payload as Record<string, unknown>) : null;
  if (!w || !p || !Array.isArray(p.feeds)) return [];
  const num = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? v : 0);
  return (p.feeds as Record<string, unknown>[])
    .filter((f) => !!f && typeof f.name === "string")
    .map((f) => ({
      name: f.name as string,
      colour: (MARKER_COLOURS as readonly unknown[]).includes(f.colour) ? (f.colour as MarkerColour) : "blue",
      updatedAt: typeof f.updatedAt === "string" ? f.updatedAt : undefined,
      stale: f.stale === true || w.stale === true,
      error: typeof f.error === "string" ? f.error : null,
      events: num(f.events),
      upcoming: num(f.upcoming),
      skipped: num(f.skipped),
      firstOnly: num(f.firstOnly),
    }));
}

/** The feeds, to pick for an Agenda: picked by name, the hub's own key for them. */
export function feedsFrom(widgets: WidgetData[] | undefined): LiveItem[] {
  return feedStatuses(widgets).map((f) => ({ id: f.name, name: f.name, group: "", up: !f.stale, state: f.stale ? "stale" : "read" }));
}

/**
 * The photos' sources as the hub reports them (D41): each one's count, last listing and whether
 * it is stale, and the disk cache. `null` when the hub shows no photos (no photos widget).
 */
export function photoStatus(widgets: WidgetData[] | undefined): PhotosStatus | null {
  const p = payloadOf(widgets, "photos");
  if (!p) return null;
  const num = (v: unknown) => (typeof v === "number" && Number.isFinite(v) && v >= 0 ? v : 0);
  const sources: PhotoSourceStatus[] = (Array.isArray(p.sources) ? (p.sources as Record<string, unknown>[]) : [])
    .filter((s) => !!s && (s.kind === "immich" || s.kind === "folder"))
    .map((s) => ({
      kind: s.kind as PhotoSourceStatus["kind"],
      count: num(s.count),
      ...(typeof s.albums === "number" ? { albums: num(s.albums) } : {}),
      ...(typeof s.listedAt === "string" ? { listedAt: s.listedAt } : {}),
      stale: s.stale === true,
      error: typeof s.error === "string" ? s.error : null,
      skipped: num(s.skipped),
    }));
  return { count: num(p.count), sources, cacheUsed: num(p.cacheUsed), cacheCap: num(p.cacheCap) };
}
