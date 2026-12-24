/**
 * Where the panel is. A hub serves it at `/` with the documentation at `/docs`; the
 * documentation's demo (`vite.demo.config.ts`) is the same panel one folder down on the
 * documentation's own site, with a made-up hub, so it names that hub's address, never the site's.
 */
const base = import.meta.env.BASE_URL.replace(/\/+$/, "");

/** An address bar's path as the panel's router knows it. */
export const inPanel = (pathname: string, at = base): string =>
  at && (pathname === at || pathname.startsWith(`${at}/`)) ? pathname.slice(at.length) || "/" : pathname;

/** A page of the documentation: `docs("hub/environment/")`. */
export const docs = (page: string): string => `${import.meta.env.VITE_DOCS ?? "/docs"}/${page}`;

/** A file the hub serves beside the panel. */
export const file = (name: string): string => `${base}/${name}`;

/** The panel's own address, for the lines an owner copies. */
export const panelOrigin = (): string => import.meta.env.VITE_PANEL_ORIGIN ?? window.location.origin;
