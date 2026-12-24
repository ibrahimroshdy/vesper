import type { Config } from "tailwindcss";
import plugin from "tailwindcss/plugin";

/**
 * Vesper's look: the screen's colours (tokens.css, generated from palette.rs), Inter, flat
 * signage. The theme is replaced, not extended, where the rules are closed: colours, the type
 * scale, radius (none) and shadows (none), so an off-rule class does not exist to be used.
 */
const c = (v: string) => `rgb(var(--${v}) / <alpha-value>)`;
const roles = [
  "paper",
  "black",
  "ink",
  "white",
  "mute",
  "yellow",
  "amber",
  "red",
  "blue",
  "sky",
  "pink",
  "green",
  "land",
  "accent",
  "bar",
  "hot",
  "fill",
  "ok",
];

export default {
  darkMode: "class",
  // Hover only where a real hover exists: a tap's synthetic hover sticks on a phone.
  future: { hoverOnlyWhenSupported: true },
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    colors: {
      transparent: "transparent",
      current: "currentColor",
      ...Object.fromEntries(roles.map((r) => [r, c(r)])),
    },
    // The closed type scale (D4): display, title, body, small, label (12 caps).
    // `field` is the one exception: 16 px in inputs so iOS does not zoom on focus.
    fontSize: {
      display: ["28px", { lineHeight: "34px", letterSpacing: "-0.02em" }],
      title: ["20px", { lineHeight: "26px", letterSpacing: "-0.01em" }],
      body: ["15px", { lineHeight: "22px" }],
      small: ["13px", { lineHeight: "18px" }],
      label: ["12px", { lineHeight: "16px", letterSpacing: "0.06em" }],
      field: ["16px", { lineHeight: "22px" }],
    },
    fontFamily: {
      sans: ["Inter", "system-ui", "-apple-system", "Segoe UI", "sans-serif"],
    },
    borderRadius: { none: "0" },
    boxShadow: { none: "none" },
    extend: {
      // TREK's named layers (client/src/theme/README.md).
      zIndex: {
        bar: "var(--z-bar)",
        nav: "var(--z-nav)",
        modal: "var(--z-modal)",
        overlay: "var(--z-overlay)",
        notice: "var(--z-notice)",
        toast: "var(--z-toast)",
      },
      transitionTimingFunction: { drawer: "cubic-bezier(0.32, 0.72, 0, 1)" },
      transitionDuration: { small: "140ms", sheet: "240ms" },
      maxWidth: { content: "80rem" },
    },
  },
  plugins: [
    plugin(({ addUtilities, addVariant }) => {
      addUtilities({ ".text-label": { textTransform: "uppercase", fontWeight: "700" } });
      // While the desktop sidebar is the 64 px rail (pre-paint script sets the attribute).
      addVariant("rail", ':root[data-sidebar="rail"] &');
    }),
  ],
} satisfies Config;
