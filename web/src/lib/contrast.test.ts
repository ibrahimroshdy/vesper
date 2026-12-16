/**
 * Every text pairing the panel draws reaches 4.5:1 in both palettes. Read straight from
 * tokens.css, so the test and the page can never disagree about a value.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync(new URL("../tokens.css", import.meta.url), "utf8");
type Rgb = [number, number, number];

export function block(sel: string): Record<string, Rgb> {
  const at = css.indexOf(`${sel} {`);
  if (at < 0) throw new Error(`no ${sel} block in tokens.css`);
  const body = css.slice(at, css.indexOf("}", at));
  const out: Record<string, Rgb> = {};
  for (const m of body.matchAll(/--([a-z]+):\s*(\d+)\s+(\d+)\s+(\d+);/g))
    out[m[1]!] = [Number(m[2]), Number(m[3]), Number(m[4])];
  return out;
}

const lum = ([r, g, b]: Rgb) => {
  const ch = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b);
};
export const ratio = (a: Rgb, b: Rgb) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p) as [number, number];
  return (x + 0.05) / (y + 0.05);
};

/** [text, surface]: every pairing the panel's components use (see index.css and ui/). */
export const PAIRS: [string, string][] = [
  ["ink", "paper"], // body text
  ["mute", "paper"], // quiet lines
  ["hot", "paper"], // errors and danger words
  ["ok", "paper"], // "Online"
  ["ink", "yellow"], // the act colour: selected tab, primary buttons, toasts
  ["white", "black"], // the top bar and the dock
  ["accent", "black"], // the mark in the bars
  ["white", "red"], // a destructive confirm
  ["ink", "sky"], // poster swatches carry their name
  ["ink", "pink"],
  ["ink", "green"],
  ["ink", "amber"],
  ["white", "blue"],
];

const themes = { day: block(":root"), night: block(".dark") };

describe("text contrast, both palettes", () => {
  for (const [name, t] of Object.entries(themes))
    for (const [fg, bg] of PAIRS)
      it(`${name}: ${fg} on ${bg} ≥ 4.5`, () => {
        expect(t[fg], `--${fg}`).toBeDefined();
        expect(t[bg], `--${bg}`).toBeDefined();
        expect(ratio(t[fg]!, t[bg]!)).toBeGreaterThanOrEqual(4.5);
      });
});

describe("the status bar takes the top bar's black", () => {
  const hex = (c: Rgb) => `#${c.map((v) => v.toString(16).padStart(2, "0").toUpperCase()).join("")}`;
  it("index.html, theme.ts and the manifest agree with tokens.css", () => {
    const html = readFileSync(new URL("../../index.html", import.meta.url), "utf8");
    const theme = readFileSync(new URL("./theme.ts", import.meta.url), "utf8");
    const manifest = JSON.parse(
      readFileSync(new URL("../../public/manifest.webmanifest", import.meta.url), "utf8"),
    );
    const day = hex(themes.day.black!);
    const night = hex(themes.night.black!);
    expect(html.match(/<meta name="theme-color"/g)).toHaveLength(1);
    expect(html).toContain(`dark ? "${night}" : "${day}"`);
    expect(theme).toContain(`{ day: "${day}", night: "${night}" }`);
    expect(manifest.theme_color).toBe(day);
  });
});

/** A colour laid over another at `alpha`, as the browser blends `text-white/60` onto a bar. */
export const over = (fg: Rgb, bg: Rgb, alpha: number): Rgb =>
  [0, 1, 2].map((i) => Math.round(fg[i]! * alpha + bg[i]! * (1 - alpha))) as Rgb;

/** The quiet line on the black bars (the version at the foot of the rail): white at this alpha. */
export const BAR_QUIET_ALPHA = 0.6;

describe("the quiet line on the bars still clears 4.5:1", () => {
  for (const [name, t] of Object.entries(themes))
    it(`${name}: white at ${BAR_QUIET_ALPHA} on black ≥ 4.5`, () => {
      expect(ratio(over(t.white!, t.black!, BAR_QUIET_ALPHA), t.black!)).toBeGreaterThanOrEqual(4.5);
    });
});
