/**
 * The panel's glyphs, hand-drawn in one file: square caps and mitred joins, so they read as
 * the screen's signage rather than a rounded icon set. Each is `currentColor`, 24-unit grid.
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

export const ChevronLeft = (p: P) => (
  <svg {...base(p)}>
    <path d="M15 5 8 12l7 7" />
  </svg>
);
export const ChevronRight = (p: P) => (
  <svg {...base(p)}>
    <path d="m9 5 7 7-7 7" />
  </svg>
);
export const ChevronDown = (p: P) => (
  <svg {...base(p)}>
    <path d="m5 9 7 7 7-7" />
  </svg>
);
export const Close = (p: P) => (
  <svg {...base(p)}>
    <path d="M6 6l12 12M18 6 6 18" />
  </svg>
);
export const Check = (p: P) => (
  <svg {...base(p)}>
    <path d="m4 12 5 5L20 6" />
  </svg>
);
export const Search = (p: P) => (
  <svg {...base(p)}>
    <path d="M10.5 4a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13ZM15.5 15.5 20 20" />
  </svg>
);
export const More = (p: P) => (
  <svg {...base({ strokeWidth: 0, fill: "currentColor", ...p })}>
    <path d="M4 10.5h3v3H4zM10.5 10.5h3v3h-3zM17 10.5h3v3h-3z" />
  </svg>
);
export const Plus = (p: P) => (
  <svg {...base(p)}>
    <path d="M12 5v14M5 12h14" />
  </svg>
);
export const Minus = (p: P) => (
  <svg {...base(p)}>
    <path d="M5 12h14" />
  </svg>
);
export const Up = (p: P) => (
  <svg {...base(p)}>
    <path d="m6 14 6-6 6 6" />
  </svg>
);
export const Down = (p: P) => (
  <svg {...base(p)}>
    <path d="m6 10 6 6 6-6" />
  </svg>
);
export const Refresh = (p: P) => (
  <svg {...base(p)}>
    <path d="M19 12a7 7 0 1 1-2.05-4.95M19 4v4h-4" />
  </svg>
);
export const Alert = (p: P) => (
  <svg {...base(p)}>
    <path d="M12 3 2 21h20L12 3ZM12 10v5M12 18v.5" />
  </svg>
);
export const Rail = (p: P) => (
  <svg {...base(p)}>
    <path d="M4 4h16v16H4zM9 4v16" />
  </svg>
);

/** Tab glyphs: a screen, a stack of layouts, a clock face for history, a sliders mark. */
export function NavGlyph({ to, ...p }: P & { to: string }) {
  switch (to) {
    case "/screens":
      return (
        <svg {...base(p)}>
          <path d="M3 5h18v11H3zM8 20h8M12 16v4" />
        </svg>
      );
    case "/layouts":
      return (
        <svg {...base(p)}>
          <path d="M4 4h16v5H4zM4 13h7v7H4zM15 13h5v7h-5z" />
        </svg>
      );
    case "/history":
      return (
        <svg {...base(p)}>
          <path d="M12 3a9 9 0 1 1-9 9M12 7v5l3 3M3 4v5h5" />
        </svg>
      );
    default:
      return (
        <svg {...base(p)}>
          <path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M8 10v4M16 16v4" />
        </svg>
      );
  }
}
