/**
 * The mock hub's stand-in for the wall's renderer: an SVG in the wall's v4 shape (a black top
 * bar with the clock, one poster field per screen, a black tab bar at the foot) with every
 * region of the screen's template drawn as a box holding its widget's name and values, so a
 * changed option changes the picture. The real hub renders a PNG with vesper-core; this is not
 * that, and says "Mock" in its corner so a screenshot can never pass for the wall.
 *
 * `changedRects` is the mock's pixel diff (C6): the regions whose drawing differs between two
 * layouts, or the whole screen when its colour or theme does.
 */
import { type Catalog, type Layout, type Poster, type Rect, screenName } from "../api/types";
import { scheduleAt } from "../lib/schedule";
import { resolveScreen, type ResolvedScreen, screenTitle, valueChips, valueOn } from "../lib/widgets";
import { BUILTIN_SCREENS, TEMPLATES, WIDGETS } from "./catalog";
import { DAY, NIGHT } from "./palette";
import { SYMBOLS } from "./search";

export { DAY, NIGHT } from "./palette";

const CAT = {
  templates: TEMPLATES,
  screens: BUILTIN_SCREENS,
  widgets: WIDGETS,
  posters: [],
  dateFormats: [
    { id: "weekday-day-month", example: "Thursday 12 November" },
    { id: "day-month-year", example: "12 November 2026" },
    { id: "month-day-year", example: "November 12, 2026" },
    { id: "iso", example: "2026-11-12" },
  ],
  clockFormats: [],
  temperatureUnits: [],
  zones: [],
  depths: [],
} as unknown as Catalog;

const W = 1280;
const H = 800;
const BAR_H = 72;
const TAB_Y = 744;

/** The field each screen wears when its slot names no colour. Invented for the mock. */
const OWN: Record<string, Poster | "status"> = {
  now: "paper",
  homelab: "status",
  world: "blue",
  sky: "sky",
  weather: "yellow",
  markets: "green",
  money: "amber",
  ahead: "pink",
};

const DARK_TEXT_ON = new Set(["blue", "red"]);

function esc(s: string) {
  return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
}

/** Which enabled slot shows at `ms`, as the wall's schedule works it out. */
export function screenAt(layout: Layout, ms: number): { screen: string; left: number } {
  const at = scheduleAt(layout.rotation, Math.floor(ms / 1000));
  return at ? { screen: at.screen, left: at.left } : { screen: "now", left: 0 };
}

function night(layout: Layout, ms: number, zone: string): boolean {
  if (layout.theme === "day") return false;
  if (layout.theme === "night" || layout.theme === "deep") return true;
  const hour = Number(new Intl.DateTimeFormat("en-GB", { hour: "2-digit", hour12: false, timeZone: zone }).format(ms));
  return hour < 6 || hour >= 18;
}

const fieldOf = (layout: Layout, screen: string): Poster => {
  const slot = layout.rotation.find((s) => s.screen === screen);
  const own = OWN[screen] ?? "paper";
  return slot?.colour ?? (own === "status" ? "green" : own);
};

const symbolName = (s: string) => SYMBOLS.find((x) => x.symbol === s)?.name ?? s;

/** What a region draws, in words: the same words make the same pixels. */
function regionWords(l: Layout, s: ResolvedScreen, i: number): { title: string; lines: string[] } {
  const r = s.regions[i]!;
  if (!r.def) return { title: "Empty", lines: [] };
  return { title: r.def.name, lines: valueChips(r.def, r.spec, { layout: l, catalog: CAT, screen: s.id, symbolName }) };
}

function regionSignature(l: Layout, s: ResolvedScreen, i: number): string {
  const r = s.regions[i]!;
  const opts = r.def ? r.def.options.map((o) => valueOn(l, s.id, o, r.spec)) : [];
  return JSON.stringify([r.spec.kind, opts]);
}

/** The mock's pixel diff: regions that draw differently, or the whole frame for a new field colour. */
export function changedRects(before: Layout, after: Layout, screen: string): Rect[] {
  const a = resolveScreen(before, CAT, screen);
  const b = resolveScreen(after, CAT, screen);
  const all = [{ x: 0, y: 0, w: W, h: H }];
  if (!a || !b || a.template.id !== b.template.id) return b || a ? all : [];
  if (fieldOf(before, screen) !== fieldOf(after, screen) || before.theme !== after.theme) return all;
  const out: Rect[] = [];
  b.regions.forEach((r, i) => {
    if (regionSignature(before, a, i) !== regionSignature(after, b, i)) out.push({ x: r.region.x, y: r.region.y, w: r.region.w, h: r.region.h });
  });
  return out;
}

/** A message up on the wall, for the mock's picture of it (W23). */
export interface FrameMessage {
  text: string;
  title?: string;
  /** How many others are up. */
  more: number;
}

/** Words in lines of at most `n` characters: the mock's stand-in for the wall's own fitting. */
function wrap(text: string, n: number): string[] {
  const out: string[] = [];
  let line = "";
  for (const w of text.split(" ")) {
    if (line && line.length + 1 + w.length > n) {
      out.push(line);
      line = w;
    } else line = line ? `${line} ${w}` : w;
  }
  if (line) out.push(line);
  return out;
}

export function renderFrame(
  layout: Layout,
  ms: number,
  opts: { screen?: string; width?: number; height?: number; label?: string; message?: FrameMessage } = {},
): string {
  const zone = layout.zones.home || "Africa/Cairo";
  const p = night(layout, ms, zone) ? NIGHT : DAY;
  const at = screenAt(layout, ms);
  const screen = opts.screen ?? at.screen;
  const field = fieldOf(layout, screen);
  const fill = p[field] ?? p.paper!;
  const text = DARK_TEXT_ON.has(field) ? p.white! : p.ink!;
  const clock = new Intl.DateTimeFormat("en-GB", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: layout.formats.clock === "12h",
    timeZone: zone,
  }).format(ms);
  const on = layout.rotation.filter((s) => s.enabled);
  const tabW = W / Math.max(1, on.length);
  const tabs = on
    .map((s, i) => {
      const cur = s.screen === screen;
      const name = s.screen.startsWith("custom-") ? screenTitle(layout, CAT, s.screen).toUpperCase() : screenName(s.screen);
      return `<rect x="${i * tabW}" y="${TAB_Y}" width="${tabW}" height="${H - TAB_Y}" fill="${cur ? p.accent : p.black}"/>
<text x="${i * tabW + tabW / 2}" y="${TAB_Y + 36}" font-size="22" font-weight="700" text-anchor="middle" fill="${cur ? p.black : p.white}">${esc(name)}</text>`;
    })
    .join("\n");
  const s = resolveScreen(layout, CAT, screen);
  const regions = s
    ? s.regions
        .map((r, i) => {
          const { title, lines } = regionWords(layout, s, i);
          const { x, y, w, h } = r.region;
          const big = r.spec.kind === "clock";
          const id = `r${i}`;
          const body = big
            ? `<text x="${x + 24}" y="${y + Math.min(h - 40, 260)}" font-size="${Math.min(180, h * 0.45)}" font-weight="900" fill="${text}" font-variant-numeric="tabular-nums">${esc(clock.slice(0, 5))}</text>`
            : lines
                .slice(0, Math.max(1, Math.floor((h - 70) / 34)))
                .map((t, k) => `<text x="${x + 24}" y="${y + 84 + k * 34}" font-size="26" font-weight="700" fill="${text}">${esc(t)}</text>`)
                .join("");
          return `<clipPath id="${id}"><rect x="${x}" y="${y}" width="${w}" height="${h}"/></clipPath>
<g clip-path="url(#${id})"><rect x="${x + 1.5}" y="${y + 1.5}" width="${w - 3}" height="${h - 3}" fill="none" stroke="${text}" stroke-width="3"/>
<text x="${x + 24}" y="${y + 44}" font-size="28" font-weight="900" fill="${text}">${esc(title.toUpperCase())}</text>${body}</g>`;
        })
        .join("\n")
    : `<text x="64" y="${H / 2 + 80}" font-size="200" font-weight="900" fill="${text}">${esc(screenName(screen))}</text>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${opts.width ?? W}" height="${opts.height ?? H}" font-family="Inter, system-ui, sans-serif">
<rect width="${W}" height="${H}" fill="${fill}"/>
<rect width="${W}" height="${BAR_H}" fill="${p.black}"/>
<text x="24" y="51" font-size="34" font-weight="900" letter-spacing="3" fill="${p.white}">VESPER</text>
<text x="${W - 24}" y="52" font-size="40" font-weight="800" text-anchor="end" fill="${p.white}" font-variant-numeric="tabular-nums">${esc(clock)}</text>
<text x="${W / 2}" y="49" font-size="24" font-weight="700" text-anchor="start" fill="${p.accent}">${esc(opts.label ?? "Mock")}</text>
${opts.message ? messageCard(opts.message, p) : `${regions}\n${tabs}`}
</svg>`;
}

/**
 * The message card as the mock draws it: the amber field under the black bar, the title in
 * capitals, the words big and wrapped, "+N MORE". The wall fits the words to the screen with
 * vesper-core; the mock picks one of three sizes by length.
 */
function messageCard(m: FrameMessage, p: Record<string, string | undefined>): string {
  const size = m.text.length <= 30 ? 150 : m.text.length <= 70 ? 96 : 64;
  const lines = wrap(m.text, Math.floor(1180 / (size * 0.55)));
  const lh = size * 1.08;
  const titleH = m.title ? 76 : 0;
  const top = BAR_H + (H - BAR_H - titleH - lines.length * lh) / 2 + titleH;
  const title = m.title
    ? `<text x="48" y="${top - 40}" font-size="48" font-weight="900" letter-spacing="2" fill="${p.ink}">${esc(m.title.toUpperCase())}</text>`
    : "";
  const body = lines
    .map((l, i) => `<text x="48" y="${top + (i + 0.8) * lh}" font-size="${size}" font-weight="900" fill="${p.ink}">${esc(l)}</text>`)
    .join("");
  const more = m.more
    ? `<text x="48" y="${H - 40}" font-size="30" font-weight="900" letter-spacing="1" fill="${p.ink}">+${m.more} MORE</text>`
    : "";
  return `<rect x="0" y="${BAR_H}" width="${W}" height="${H - BAR_H}" fill="${p.amber}"/>${title}${body}${more}`;
}

/**
 * The claim card the hub sends a wall that is waiting to be claimed. The real hub draws the code
 * and a QR to the panel's claim sheet with vesper-core; the mock draws the code and a plain
 * square where the QR goes, and says "Mock" so a screenshot can never pass for the wall.
 */
export function renderClaimFrame(code: string, ms: number, zone = "Africa/Cairo"): string {
  const p = DAY;
  const clock = new Intl.DateTimeFormat("en-GB", {
    hour: "2-digit",
    minute: "2-digit",
    timeZone: zone,
  }).format(ms);
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" font-family="Inter, system-ui, sans-serif">
<rect width="${W}" height="${H}" fill="${p.yellow}"/>
<rect width="${W}" height="72" fill="${p.black}"/>
<text x="40" y="52" font-size="36" font-weight="800" fill="${p.white}" font-variant-numeric="tabular-nums">${esc(clock)}</text>
<text x="${W - 40}" y="50" font-size="24" font-weight="700" text-anchor="end" fill="${p.accent}">Mock</text>
<text x="48" y="150" font-size="44" font-weight="900" letter-spacing="4" fill="${p.ink}">CLAIM THIS WALL</text>
<text x="48" y="318" font-size="200" font-weight="900" letter-spacing="12" fill="${p.ink}">${esc(code)}</text>
<text x="48" y="510" font-size="36" font-weight="700" fill="${p.ink}">Scan it with your phone,</text>
<text x="48" y="558" font-size="36" font-weight="700" fill="${p.ink}">or type the code at</text>
<text x="48" y="634" font-size="48" font-weight="900" fill="${p.ink}">vesper.example.com</text>
<rect x="830" y="380" width="410" height="410" fill="${p.paper}"/>
<text x="1035" y="600" font-size="32" font-weight="700" text-anchor="middle" fill="${p.ink}">QR (real hub)</text>
</svg>`;
}

/**
 * A wall's mirror in the mock: the frame drawn into the wall's safe area (its edges in, the
 * margin black) at its screen's shape, or, while the panel fits the screen, the calibration
 * card: the yellow field, a bracket in each corner of the safe area, the mode, the sample line
 * at the wall's text size. The real hub draws these with vesper-core; this one says "Mock".
 */
export function renderWallFrame(
  inner: string,
  o: {
    width: number;
    height: number;
    edges: { top: number; right: number; bottom: number; left: number };
    calibrate?: { mode: string; textScale: number };
  },
): string {
  const { width: w, height: h, edges: e } = o;
  const x = (w * e.left) / 100;
  const y = (h * e.top) / 100;
  const sw = w - x - (w * e.right) / 100;
  const sh = h - y - (h * e.bottom) / 100;
  const p = DAY;
  let body: string;
  if (o.calibrate) {
    const u = Math.min(sw / W, sh / H);
    const arm = 110 * u;
    const t = 14 * u;
    const corners = [
      [x, y, 1, 1],
      [x + sw, y, -1, 1],
      [x, y + sh, 1, -1],
      [x + sw, y + sh, -1, -1],
    ]
      .map(([cx, cy, sx, sy]) => {
        const ax = sx! > 0 ? cx! : cx! - arm;
        const ay = sy! > 0 ? cy! : cy! - t;
        const bx = sx! > 0 ? cx! : cx! - t;
        const by = sy! > 0 ? cy! : cy! - arm;
        return `<rect x="${ax}" y="${ay}" width="${arm}" height="${t}" fill="${p.ink}"/><rect x="${bx}" y="${by}" width="${t}" height="${arm}" fill="${p.ink}"/>`;
      })
      .join("");
    const mid = x + sw / 2;
    const top = y + sh / 2;
    body = `<rect x="${x}" y="${y}" width="${sw}" height="${sh}" fill="${p.yellow}"/>${corners}
<text x="${mid}" y="${top - 120 * u}" font-size="${72 * u}" font-weight="900" text-anchor="middle" fill="${p.ink}">Fit this screen</text>
<text x="${mid}" y="${top - 50 * u}" font-size="${40 * u}" font-weight="700" text-anchor="middle" fill="${p.ink}">${esc(o.calibrate.mode)}</text>
<text x="${mid}" y="${top + 30 * u}" font-size="${(34 * o.calibrate.textScale * u) / 100}" font-weight="700" text-anchor="middle" fill="${p.ink}">This is how big text is</text>
<text x="${mid}" y="${top + 150 * u}" font-size="${28 * u}" font-weight="700" text-anchor="middle" fill="${p.ink}">Mock</text>`;
  } else {
    // The frame nested as it is (its words stay readable in the SVG), fitted into the safe area.
    body = inner.replace(
      /^<svg [^>]*>/,
      `<svg x="${x}" y="${y}" width="${sw}" height="${sh}" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid meet" font-family="Inter, system-ui, sans-serif">`,
    );
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" font-family="Inter, system-ui, sans-serif">
<rect width="${w}" height="${h}" fill="#000"/>
${body}
</svg>`;
}
