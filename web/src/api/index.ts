/**
 * The panel's one client and its queries. A 401 on an owner route tells the app, which goes
 * to /login and comes back afterwards.
 */
import { QueryClient, useQuery } from "@tanstack/react-query";
import { createClient } from "./client";
import { hubFetch } from "./hub-fetch";
import type { VersionKind, ScreenStatus } from "./types";

export const SIGNED_OUT = "vesper:signed-out";

export const api = createClient(
  hubFetch,
  { onSignedOut: () => window.dispatchEvent(new Event(SIGNED_OUT)) },
);

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5_000,
      retry: (n, e) => n < 2 && !((e as { status?: number }).status! >= 400 && (e as { status?: number }).status! < 500),
      refetchOnWindowFocus: true,
    },
  },
});

export const keys = {
  screens: ["screens"] as const,
  layouts: ["layouts"] as const,
  versions: ["versions"] as const,
  snapshots: ["snapshots"] as const,
  templates: ["templates"] as const,
  messages: ["messages"] as const,
  calendars: ["calendars"] as const,
  agents: ["agents"] as const,
};

export const useScreens = (q: { q?: string; status?: ScreenStatus | ""; page?: number }) =>
  useQuery({ queryKey: [...keys.screens, "list", q], queryFn: () => api.screens(q), refetchInterval: 15_000 });
export const useScreen = (slug: string) =>
  useQuery({ queryKey: [...keys.screens, "one", slug], queryFn: () => api.screen(slug), refetchInterval: 15_000 });
/** Every layout, newest change first: the hub answers 20 a page, and a picker shows them all. */
export const useLayouts = () =>
  useQuery({
    queryKey: [...keys.layouts, "list"],
    queryFn: async () => {
      const { items, total } = await api.layouts({ page: 1 });
      for (let page = 2; items.length < total; page++) {
        const next = await api.layouts({ page });
        if (!next.items.length) break;
        items.push(...next.items);
      }
      return items;
    },
  });
export const useLayout = (slug: string) =>
  useQuery({ queryKey: [...keys.layouts, "one", slug], queryFn: () => api.layout(slug), enabled: !!slug });
/** The pages that come round with the data there is now (`lib/schedule` `playing`). */
export const useTurns = (slug: string) =>
  useQuery({
    queryKey: [...keys.layouts, "turns", slug],
    queryFn: () => api.turns(slug),
    enabled: !!slug,
    refetchInterval: 15_000,
    select: (a) => a.turns,
  });
export const useVersions = (q: { layout?: string; q?: string; kind?: VersionKind | ""; page?: number }) =>
  useQuery({ queryKey: [...keys.versions, q], queryFn: () => api.versions(q) });
export const useVersion = (id: number | null) =>
  useQuery({ queryKey: [...keys.versions, "one", id], queryFn: () => api.version(id!), enabled: id !== null });
export const useSnapshots = () => useQuery({ queryKey: keys.snapshots, queryFn: () => api.snapshots() });
export const useTemplates = () => useQuery({ queryKey: keys.templates, queryFn: () => api.templates() });
export const useCatalog = () =>
  useQuery({ queryKey: ["catalog"], queryFn: () => api.catalog(), staleTime: 3_600_000 });
/** The messages up now; often, so the time left and a message ending on its own show soon. */
export const useMessages = () =>
  useQuery({ queryKey: keys.messages, queryFn: () => api.messages(), refetchInterval: 5_000 });
/** The calendar feeds and how their reads go; now and then, so a new feed's first read shows. */
export const useCalendars = () =>
  useQuery({ queryKey: keys.calendars, queryFn: () => api.calendars(), refetchInterval: 30_000 });
export const useAgentKeys = () => useQuery({ queryKey: keys.agents, queryFn: () => api.agentKeys() });
export const useSessions = () => useQuery({ queryKey: ["sessions"], queryFn: () => api.sessions() });
/** The hub's version, for the one quiet line that names it (D25). */
export const useHubVersion = () =>
  useQuery({ queryKey: ["health"], queryFn: () => api.health(), staleTime: 3_600_000, retry: 1, select: (h) => h.version });

/** After any layout write: everything that shows a layout, a screen's rev or the history. */
export function invalidateLayouts() {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: keys.layouts }),
    queryClient.invalidateQueries({ queryKey: keys.screens }),
    queryClient.invalidateQueries({ queryKey: keys.versions }),
    queryClient.invalidateQueries({ queryKey: keys.snapshots }),
    queryClient.invalidateQueries({ queryKey: keys.templates }),
  ]);
}
