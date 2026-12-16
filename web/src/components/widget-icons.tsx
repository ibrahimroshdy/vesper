/**
 * The glyphs the catalog names by id (a widget's `icon`, a choice's `icon`), in the panel's own
 * square-capped hand. An id the panel does not know draws nothing rather than a wrong picture.
 */
import type { SVGProps } from "react";

type P = SVGProps<SVGSVGElement>;

const base = (p: P) => ({
  viewBox: "0 0 24 24",
  width: 20,
  height: 20,
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 2.25,
  strokeLinecap: "square" as const,
  strokeLinejoin: "miter" as const,
  "aria-hidden": true,
  ...p,
});

const PATHS: Record<string, string> = {
  clock: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18ZM12 7v5l3 2",
  calendar: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
  holiday: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4M12 12.5l1.2 2.4 2.6.4-1.9 1.8.5 2.6-2.4-1.3-2.4 1.3.5-2.6-1.9-1.8 2.6-.4z",
  sun: "M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8ZM12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2",
  sunrise: "M5 17a7 7 0 0 1 14 0M2 20h20M12 4v5M9 7l3-3 3 3",
  sunset: "M5 17a7 7 0 0 1 14 0M2 20h20M12 4v5M9 6l3 3 3-3",
  cloud: "M7 18h10a4 4 0 0 0 0-8 6 6 0 0 0-11.5 1.5A3.5 3.5 0 0 0 7 18Z",
  tiles: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  hours: "M3 17l4-5 4 3 4-6 6 7M3 21h18",
  crescent: "M15 4a8 8 0 1 0 5 13A7 7 0 0 1 15 4Z",
  list: "M4 6h16M4 12h16M4 18h16",
  arc: "M3 18a9 9 0 0 1 18 0M2 21h20M12 9v1",
  moon: "M12 3a9 9 0 1 0 9 9 7 7 0 0 1-9-9Z",
  globe: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18ZM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
  pulse: "M3 12h4l3-8 4 16 3-8h4",
  server: "M4 4h16v6H4zM4 14h16v6H4zM8 7h1M8 17h1",
  alert: "M12 3 2 21h20L12 3ZM12 10v5M12 18v.5",
  check: "m4 12 5 5L20 6",
  chart: "M3 20h18M6 16v-4M11 16V8M16 16v-6M21 16V5",
  star: "m12 3 2.7 6 6.3.6-4.8 4.2 1.4 6.2L12 17l-5.6 3 1.4-6.2L3 9.6 9.3 9z",
  timer: "M12 7a7 7 0 1 1 0 14 7 7 0 0 1 0-14ZM12 11v3M9 3h6",
  drop: "M12 3s6 7 6 11a6 6 0 0 1-12 0c0-4 6-11 6-11Z",
  wind: "M3 8h12a3 3 0 1 0-3-3M3 16h16a3 3 0 1 1-3 3M3 12h9",
  rain: "M7 15l-2 4M12 15l-2 4M17 15l-2 4M6 12a5 5 0 1 1 9-4 4 4 0 0 1 3 7H7",
  hilo: "M8 4v16M8 4 5 7M8 4l3 3M16 20V4M16 20l-3-3M16 20l3-3",
  box: "M4 7l8-4 8 4v10l-8 4-8-4zM4 7l8 4 8-4M12 11v10",
  bar: "M3 4h18v5H3zM3 13h18M3 17h18M3 21h12",
  photo: "M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15.5 8a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3Z",
};

export function WidgetIcon({ id, ...p }: P & { id: string | undefined }) {
  const d = id ? PATHS[id] : undefined;
  if (!d) return null;
  return (
    <svg {...base(p)}>
      <path d={d} />
    </svg>
  );
}
