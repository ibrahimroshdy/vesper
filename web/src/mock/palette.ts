/**
 * The screen's day and night colours as the mock draws them, read from tokens.css (generated from
 * palette.rs), so a mock picture and the panel never disagree about a colour. Node only.
 */
import { readFileSync } from "node:fs";
import type { MarkerColour } from "../api/types";

export type Swatches = Record<string, string>;

function parseBlock(css: string, sel: string): Swatches {
  const at = css.indexOf(`${sel} {`);
  const body = css.slice(at, css.indexOf("}", at));
  const out: Swatches = {};
  for (const m of body.matchAll(/--([a-z]+):\s*(\d+)\s+(\d+)\s+(\d+);/g))
    out[m[1]!] = `#${[m[2], m[3], m[4]]
      .map((v) => Number(v).toString(16).padStart(2, "0").toUpperCase())
      .join("")}`;
  return out;
}

const tokensCss = readFileSync(new URL("../tokens.css", import.meta.url), "utf8");

export const DAY = parseBlock(tokensCss, ":root");
export const NIGHT = parseBlock(tokensCss, ".dark");

/**
 * The calendar feeds' marker colours, day and night, as palette.rs `markers` has them (W18); the
 * hub's catalog serves them as `markerColours`. They are not panel roles, so tokens.css leaves
 * them out.
 */
export const MARKERS: { id: MarkerColour; day: string; night: string }[] = [
  { id: "blue", day: "#4C8DFF", night: "#7393D2" },
  { id: "orange", day: "#FF8A1F", night: "#DA8A3A" },
  { id: "green", day: "#1FC46A", night: "#5FAD6E" },
  { id: "pink", day: "#FF6FB0", night: "#D57D9E" },
  { id: "yellow", day: "#FFD81A", night: "#D9B440" },
  { id: "purple", day: "#A97BFF", night: "#9F86C8" },
  { id: "teal", day: "#1FC9C0", night: "#59B0A7" },
  { id: "red", day: "#FF4A4A", night: "#DC6159" },
];
