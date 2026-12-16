/**
 * The panel's one navigation list. The dock, the sidebar and the rail are drawn from it,
 * so a page added here is on the phone the same day.
 */
export interface NavItem {
  to: string;
  label: string;
}

/** Four tabs (spec, "The panel's design"). Templates sit inside Layouts. */
export const NAV: NavItem[] = [
  { to: "/walls", label: "Walls" },
  { to: "/layouts", label: "Layouts" },
  { to: "/history", label: "History" },
  { to: "/settings", label: "Settings" },
];

export interface PageMeta {
  title: string;
  /** A sub-page: where the back arrow goes. */
  back?: string;
}

/** What the top bar says. Longer paths first, or a sub-page takes its parent's title. */
export function pageMeta(pathname: string): PageMeta {
  if (/^\/walls\/[^/]+\/mirror$/.test(pathname))
    return { title: "Mirror", back: pathname.replace(/\/mirror$/, "") };
  if (/^\/walls\/[^/]+$/.test(pathname)) return { title: "Wall", back: "/walls" };
  if (pathname.startsWith("/walls")) return { title: "Walls" };
  if (pathname.startsWith("/messages")) return { title: "Messages", back: "/walls" };
  const screen = pathname.match(/^(\/layouts\/[^/]+)\/screens\/[^/]+$/);
  if (screen) return { title: "Screen", back: screen[1] };
  if (pathname.startsWith("/layouts/")) return { title: "Layout", back: "/layouts" };
  if (pathname.startsWith("/layouts")) return { title: "Layouts" };
  if (pathname.startsWith("/templates")) return { title: "Templates", back: "/layouts" };
  if (pathname.startsWith("/history")) return { title: "History" };
  if (pathname.startsWith("/settings")) return { title: "Settings" };
  return { title: "Vesper" };
}

/** Which tab lights for a path: Templates belongs to Layouts, Messages to Walls (D39). */
export function tabFor(pathname: string): string | null {
  if (pathname.startsWith("/templates")) return "/layouts";
  if (pathname.startsWith("/messages")) return "/walls";
  return NAV.find((n) => pathname === n.to || pathname.startsWith(`${n.to}/`))?.to ?? null;
}
