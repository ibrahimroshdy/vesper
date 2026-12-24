/**
 * An in-memory hub that answers the plan's HTTP contract, for development (`VITE_MOCK=1`
 * serves it from the Vite dev server) and for tests (`mockFetch`). It keeps the contract's
 * semantics: every change writes a version, restore writes a new one, the built-in template
 * stays, a stale baseRev is a 409, an invalid layout a 422 with its key, login is throttled.
 *
 * Pictures are SVG drawn by mock/frame.ts, not the screen's PNG; see that file.
 * Not part of the shipped panel: nothing under src/ outside mock/ imports it.
 */
import { parse as parseYaml, stringify as toYaml } from "yaml";
import type {
  CalendarFeed,
  ClaimBody,
  DisplayInfo,
  Hold,
  MessageInfo,
  DisplaySettings,
  EnrolBody,
  Heartbeat,
  Layout,
  LayoutRef,
  NewLayoutBody,
  NewTemplateBody,
  PendingScreen,
  Profile,
  SaveLayoutBody,
  SnapshotItem,
  TemplateItem,
  VersionItem,
  ScreenSummary,
  WidgetData,
} from "../api/types";
import {
  AGENT_KEYS_MAX,
  CALENDAR_NAME_MAX,
  CALENDARS_MAX,
  MARKER_COLOURS,
  PASSWORD_MIN,
  type MarkerColour,
  MESSAGE_ACTIVE_MAX,
  MESSAGE_SECS_MAX,
  MESSAGE_SECS_MIN,
  MESSAGE_TEXT_MAX,
  MESSAGE_TITLE_MAX,
  PAGE_SIZE,
  type SymbolGroup,
  SYMBOL_GROUPS,
} from "../api/types";
import { sameName } from "../lib/calendars";
import { CHANGED_HEADER, formatChanged } from "../lib/changed";
import { summary as diffSummary } from "../lib/diff";
import { catalog } from "./catalog";
import { changedRects, type FrameMessage, renderClaimFrame, renderFrame, renderScreenFrame, pageAt } from "./frame";
import { DEFAULT_SETTINGS, modeLabel, displaySize } from "../lib/display-fit";
import { searchCountries, searchPlaces, searchSymbols, WIDGET_DATA } from "./search";
import { defaultLayout, MOCK_CALDAV_PASSWORD, MOCK_PASSWORD } from "./seed";
import { normalize, validate } from "./validate";

export interface MockRequest {
  method: string;
  /** Path and query. */
  url: string;
  headers: Record<string, string | undefined>;
  body: string;
  ip?: string;
}

export interface MockResponse {
  status: number;
  headers: Record<string, string>;
  /** Bytes when `draw` drew it. */
  body: string | Uint8Array<ArrayBuffer> | null;
}

/** A picture a hub with `draw` asks for: what a screen shows, or one page of a layout. */
export interface Picture {
  layout: Layout;
  widgets: WidgetData[];
  /** Milliseconds. */
  at: number;
  width: number;
  height: number;
  page?: string;
  settings?: DisplaySettings;
  screen?: string;
  card?: { kind: "identify"; name: string } | { kind: "calibrate"; mode: string };
}

interface Screen {
  id: number;
  slug: string;
  name: string;
  key: string;
  layoutId: number;
  profile: Profile;
  claimedAt: number;
  lastSeenAt: number | null;
  heartbeat: Heartbeat | null;
  identifyUntil: number | null;
  address: string | null;
  /** What it last read about its display. */
  display: DisplayInfo | null;
  /** How the owner set it to drive the display, and until when it shows the calibration card. */
  settings: DisplaySettings;
  calibrateUntil: number | null;
  /** A pretend screen that is always online and on the current rev. */
  simulated?: boolean;
}
interface Pending {
  key: string;
  code: string;
  profile: Profile;
  version: string;
  firstSeenAt: number;
  display: DisplayInfo | null;
}

/** A TV on HDMI, as a Pi reads it: the demo screens' display. */
export const MOCK_TV: DisplayInfo = {
  kind: "drm",
  connector: "HDMI-A-1",
  mode: { width: 1920, height: 1080, refreshHz: 60 },
  preferred: { width: 1920, height: 1080, refreshHz: 60 },
  modes: [
    { width: 3840, height: 2160, refreshHz: 30 },
    { width: 1920, height: 1080, refreshHz: 60 },
    { width: 1920, height: 1080, refreshHz: 50 },
    { width: 1280, height: 720, refreshHz: 60 },
    { width: 1024, height: 768, refreshHz: 60 },
  ],
  sizeMm: { width: 1400, height: 790 },
};
interface LayoutRow {
  id: number;
  slug: string;
  name: string;
  rev: number;
  currentVersionId: number;
  updatedAt: number;
}
interface Version {
  id: number;
  layoutId: number;
  rev: number;
  layout: Layout;
  summary: string;
  createdAt: number;
  /** The agent key's name, when an agent made it. */
  agent?: string;
}
interface Snapshot {
  id: number;
  versionId: number;
  name: string;
  createdAt: number;
}
interface Template {
  id: number;
  slug: string;
  name: string;
  layout: Layout;
  builtin: boolean;
  createdAt: number;
}
/** A message as the mock keeps it (the hub's `messages` and `message_screens` rows). */
interface Message {
  id: number;
  text: string;
  title?: string;
  everyScreen: boolean;
  /** Screen ids, when it names screens. */
  screens: number[];
  sender: "panel" | "token";
  since: number;
  /** Ends here; ending early moves it to now. */
  until: number;
}
interface Agent {
  key: string;
  id: number;
  name: string;
  canChange: boolean;
  createdAt: number;
  lastUsedAt: number | null;
}

interface Session {
  id: number;
  token: string;
  createdAt: number;
  lastSeenAt: number;
  userAgent: string;
}

export type Seed = "demo" | "plain" | "empty";

export interface HubOptions {
  seed?: Seed;
  clock?: () => number;
  /** null: a new hub, before its first password (login answers 503). */
  password?: string | null;
  /** The documentation's demo: pictures by the screen's own renderer (a BMP), its data, its words. */
  draw?: (p: Picture) => Uint8Array<ArrayBuffer>;
  widgets?: () => WidgetData[];
  version?: string;
  hubUrl?: string;
}

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const ONLINE_MS = 90_000;

export function slugify(name: string): string {
  const s = name
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return s || "screen";
}

function uniqueSlug(name: string, taken: (s: string) => boolean): string {
  const base = slugify(name);
  if (!taken(base)) return base;
  for (let i = 2; ; i++) if (!taken(`${base}-${i}`)) return `${base}-${i}`;
}

/** A calendar added from the panel, as the mock keeps it (the hub keeps its link sealed). */
interface MockCalFeed {
  id: number;
  name: string;
  colour: MarkerColour;
  host: string;
  kind: "link" | "caldav";
  account: number | null;
  calendar: string | null;
  readAt: number;
}

interface MockCalAccount {
  id: number;
  provider: "icloud" | "caldav";
  server: string;
  username: string;
}

/** The calendars the mock's CalDAV server lists for any account: id, name, colour. */
const MOCK_FOUND: { id: string; name: string; colour: MarkerColour | null }[] = [
  { id: "a1b2c3d4e5f6a7b8c9d0e1f2", name: "Home", colour: "blue" },
  { id: "b2c3d4e5f6a7b8c9d0e1f2a3", name: "Shared with family", colour: "red" },
  { id: "c3d4e5f6a7b8c9d0e1f2a3b4", name: "Club", colour: null },
];

class Fail {
  constructor(
    readonly status: number,
    readonly error: string,
    readonly key?: string,
  ) {}
}

export function createHub(opts: HubOptions = {}) {
  const clock = opts.clock ?? (() => Date.now());
  let password = opts.password === undefined ? MOCK_PASSWORD : opts.password;
  let serial = 0;
  const id = () => ++serial;

  let screens: Screen[] = [];
  let pending: Pending[] = [];
  let layouts: LayoutRow[] = [];
  let versions: Version[] = [];
  let snapshots: Snapshot[] = [];
  let templates: Template[] = [];
  let sessions: Session[] = [];
  let agents: Agent[] = [];
  /** Whose request this is, when an agent's. */
  let acting: Agent | undefined;
  const widgets = opts.widgets ?? (() => WIDGET_DATA);
  let failures: { ip: string; at: number }[] = [];
  let messages: Message[] = [];
  /** Calendars added from the panel (D48), and the accounts they come from. */
  let calFeeds: MockCalFeed[] = [];
  let calAccounts: MockCalAccount[] = [];
  /** Per screen id: seconds its rotation stood still under ended messages, and up to when (W24). */
  let held = new Map<number, { secs: number; through: number }>();

  const iso = (ms: number | null) => (ms === null ? null : new Date(ms).toISOString());

  function seed(kind: Seed) {
    serial = 0;
    screens = [];
    pending = [];
    layouts = [];
    versions = [];
    snapshots = [];
    templates = [];
    failures = [];
    messages = [];
    calFeeds = [];
    calAccounts = [];
    held = new Map();
    agents = [];
    const t0 = clock();
    templates.push({
      id: id(),
      slug: "vesper-default",
      name: "Vesper default",
      layout: defaultLayout(),
      builtin: true,
      createdAt: t0,
    });
    if (kind === "empty") return;
    const living = addLayout("Living room", defaultLayout(), "Started from the screen's config", t0);
    screens.push({
      id: id(),
      slug: "living-room",
      name: "Living room",
      key: "mock-pi-key",
      layoutId: living.id,
      profile: { width: 1920, height: 1080, depth: "rgb", refreshSecs: 1, animated: true },
      claimedAt: t0,
      lastSeenAt: t0,
      heartbeat: null,
      identifyUntil: null,
      address: "192.168.1.31",
      display: structuredClone(MOCK_TV),
      settings: structuredClone(DEFAULT_SETTINGS),
      calibrateUntil: null,
      simulated: true,
    });
    if (kind !== "demo") return;
    const kitchenLayout = defaultLayout();
    kitchenLayout.rotation = kitchenLayout.rotation.filter((s) => s.page !== "homelab");
    kitchenLayout.theme = "day";
    const kitchen = addLayout("Kitchen", kitchenLayout, "Copied from Living room", t0 - 86_400_000);
    screens.push({
      id: id(),
      slug: "kitchen",
      name: "Kitchen",
      key: "mock-laptop-key",
      layoutId: kitchen.id,
      profile: { width: 1280, height: 800, depth: "rgb", refreshSecs: 1, animated: true },
      claimedAt: t0 - 86_400_000,
      lastSeenAt: t0 - 3 * 3_600_000,
      heartbeat: {
        version: "v0.5.2",
        page: "sky",
        rev: 1,
        width: 1280,
        height: 800,
        uptimeSecs: 7200,
      },
      identifyUntil: null,
      address: "192.168.1.44",
      display: null,
      settings: structuredClone(DEFAULT_SETTINGS),
      calibrateUntil: null,
    });
    pending.push({
      key: "mock-pending-key",
      code: "KQ7DXM",
      profile: { width: 800, height: 480, depth: "rgb565", refreshSecs: 1, animated: false },
      version: "v0.5.2",
      firstSeenAt: t0 - 60_000,
      display: null,
    });
  }

  function addLayout(name: string, layout: Layout, summary: string, at = clock()): LayoutRow {
    const row: LayoutRow = {
      id: id(),
      slug: uniqueSlug(name, (s) => layouts.some((l) => l.slug === s)),
      name,
      rev: 0,
      currentVersionId: 0,
      updatedAt: at,
    };
    layouts.push(row);
    writeVersion(row, layout, summary, at);
    return row;
  }

  function writeVersion(row: LayoutRow, layout: Layout, summary: string, at = clock()): Version {
    row.rev += 1;
    const v: Version = {
      id: id(),
      layoutId: row.id,
      rev: row.rev,
      layout: structuredClone(layout),
      summary,
      createdAt: at,
      ...(acting ? { agent: acting.name } : {}),
    };
    versions.push(v);
    row.currentVersionId = v.id;
    row.updatedAt = at;
    return v;
  }

  const current = (row: LayoutRow) => versions.find((v) => v.id === row.currentVersionId)!;
  const layoutBySlug = (slug: string) => {
    const l = layouts.find((x) => x.slug === slug);
    if (!l) throw new Fail(404, "There is no layout with that name");
    return l;
  };
  const layoutById = (lid: number) => layouts.find((l) => l.id === lid)!;
  const ref = (row: LayoutRow): LayoutRef => ({ slug: row.slug, name: row.name });
  const screensUsing = (row: LayoutRow) => screens.filter((w) => w.layoutId === row.id);

  function touchSimulated() {
    const now = clock();
    for (const w of screens)
      if (w.simulated) {
        const l = layoutById(w.layoutId);
        w.lastSeenAt = now;
        w.heartbeat = {
          version: opts.version ?? "v0.5.2",
          page: pageAt(current(l).layout, now).page,
          rev: l.rev,
          width: w.profile.width,
          height: w.profile.height,
          uptimeSecs: Math.round((now - w.claimedAt) / 1000),
        };
      }
  }

  /* ----- messages (W23 to W26), as store/messages.rs keeps them ----- */

  const covers = (m: Message, w: Screen) => m.everyScreen || m.screens.includes(w.id);
  const upFor = (w: Screen, now = clock()) =>
    messages.filter((m) => m.until > now && covers(m, w)).sort((a, b) => b.since - a.since || b.id - a.id);

  /**
   * A screen's hold: the times its messages were up, from when it last counted, merged into runs.
   * A run that has ended is counted in; the run up now is `since` to `until`.
   */
  function holdOf(w: Screen): Hold {
    const now = clock();
    const h = held.get(w.id) ?? { secs: 0, through: w.claimedAt };
    const spans = messages
      .filter((m) => covers(m, w) && m.until > h.through)
      .map((m) => [Math.max(m.since, h.through), m.until] as const)
      .sort((a, b) => a[0] - b[0]);
    const runs: [number, number][] = [];
    for (const [a, b] of spans) {
      const last = runs[runs.length - 1];
      if (last && a <= last[1]) last[1] = Math.max(last[1], b);
      else runs.push([a, b]);
    }
    let up: [number, number] | null = null;
    for (const [a, b] of runs) {
      if (b <= now) {
        h.secs += Math.round((b - a) / 1000);
        h.through = b;
      } else if (a <= now) up = [a, b];
    }
    held.set(w.id, h);
    return up ? { secs: h.secs, since: iso(up[0])!, until: iso(up[1])! } : { secs: h.secs };
  }

  /** What the screen draws over its screen: the newest message up and how many others. */
  function frameMessage(w: Screen): FrameMessage | undefined {
    const up = upFor(w);
    return up[0] ? { text: up[0].text, title: up[0].title, more: up.length - 1 } : undefined;
  }

  /** The messages widget as a claimed screen is sent it (W25). */
  function messagesWidget(w: Screen): WidgetData {
    const hold = holdOf(w);
    const up = upFor(w);
    const newest = Math.max(held.get(w.id)?.through ?? 0, ...up.map((x) => x.since));
    return {
      id: "messages",
      ok: true,
      updatedAt: iso(newest),
      source: "Vesper",
      stale: false,
      payload: {
        items: up.map((x) => ({ id: x.id, text: x.text, ...(x.title ? { title: x.title } : {}), since: iso(x.since), until: iso(x.until) })),
        heldSecs: hold.secs,
        ...(hold.since ? { heldSince: hold.since } : {}),
      },
    } as unknown as WidgetData;
  }

  const messageInfo = (m: Message): MessageInfo => ({
    id: m.id,
    text: m.text,
    ...(m.title ? { title: m.title } : {}),
    everyScreen: m.everyScreen,
    screens: m.screens.flatMap((id) => {
      const w = screens.find((x) => x.id === id);
      return w ? [{ slug: w.slug, name: w.name }] : [];
    }),
    sender: m.sender,
    since: iso(m.since)!,
    until: iso(m.until)!,
  });

  /**
   * What the mock lets through. The hub checks every character against the screen's fonts
   * (vesper-core `font::missing`); the mock knows no fonts, so it refuses what is plainly not
   * Latin text: pictographs, control and invisible characters, other scripts. The hub decides.
   */
  const undrawable = (s: string) => [
    ...new Set([...s].filter((c) => c !== " " && (/[\p{Extended_Pictographic}\p{C}\p{Z}]/u.test(c) || !/[\p{Script=Latin}\p{Script=Common}]/u.test(c)))),
  ];
  const named = (c: string) => (/[\p{C}\p{Z}]/u.test(c) ? `U+${c.codePointAt(0)!.toString(16).toUpperCase().padStart(4, "0")}` : c);
  function drawable(key: string, s: string, what: string) {
    const bad = undrawable(s).map(named);
    if (!bad.length) return;
    const list = bad.length === 1 ? bad[0] : `${bad.slice(0, -1).join(", ")} or ${bad[bad.length - 1]}`;
    throw new Fail(422, `the screen's font cannot draw ${list} in ${what}: it has Western European letters, digits and punctuation`, key);
  }
  const squeeze = (s: string) => s.split(/\s+/).filter(Boolean).join(" ");

  function sendMessage(b: Record<string, unknown>): MessageInfo {
    for (const k of Object.keys(b))
      if (!["text", "title", "screens", "seconds"].includes(k)) throw new Fail(422, `unknown field \`${k}\``, k);
    if (typeof b.text !== "string") throw new Fail(422, "write the message", "text");
    const text = squeeze(b.text);
    if (!text) throw new Fail(422, "write the message", "text");
    const n = [...text].length;
    if (n > MESSAGE_TEXT_MAX) throw new Fail(422, `at most ${MESSAGE_TEXT_MAX} characters; this is ${n}`, "text");
    drawable("text", text, "the text");
    if (b.title !== undefined && b.title !== null && typeof b.title !== "string") throw new Fail(422, "a title is text", "title");
    const title = typeof b.title === "string" ? squeeze(b.title) || undefined : undefined;
    if (title) {
      const t = [...title].length;
      if (t > MESSAGE_TITLE_MAX) throw new Fail(422, `at most ${MESSAGE_TITLE_MAX} characters; this is ${t}`, "title");
      drawable("title", title, "the title");
      drawable("title", title.toUpperCase(), "the title's capitals");
    }
    const secs = b.seconds === undefined ? 60 : b.seconds;
    if (typeof secs !== "number" || !Number.isInteger(secs) || secs < MESSAGE_SECS_MIN || secs > MESSAGE_SECS_MAX)
      throw new Fail(422, `from ${MESSAGE_SECS_MIN} seconds to 12 hours (${MESSAGE_SECS_MAX})`, "seconds");
    if (b.screens !== undefined && !Array.isArray(b.screens)) throw new Fail(422, "a list of screens", "screens");
    const named = ((b.screens as unknown[] | undefined) ?? []).map((t, i) => {
      const w =
        typeof t === "number"
          ? screens.find((x) => x.id === t)
          : typeof t === "string"
            ? (screens.find((x) => x.slug === t) ?? screens.find((x) => x.name.toLowerCase() === t.toLowerCase()))
            : undefined;
      if (typeof t !== "number" && typeof t !== "string") throw new Fail(422, "a screen's name or id", `screens[${i}]`);
      if (!w) throw new Fail(422, `no screen called ${typeof t === "string" ? JSON.stringify(t) : t}`, `screens[${i}]`);
      return w.id;
    });
    const now = clock();
    // Every screen counts its hold before the set changes.
    for (const w of screens) holdOf(w);
    const up = messages.filter((m) => m.until > now).sort((a, b) => a.since - b.since || a.id - b.id);
    const ended = up.slice(0, Math.max(0, up.length - (MESSAGE_ACTIVE_MAX - 1)));
    for (const m of ended) m.until = now;
    const m: Message = {
      id: id(),
      text,
      ...(title ? { title } : {}),
      everyScreen: named.length === 0,
      screens: [...new Set(named)],
      sender: "panel",
      since: now,
      until: now + secs * 1000,
    };
    messages.push(m);
    return { ...messageInfo(m), ...(ended.length ? { ended: ended.map((e) => e.id) } : {}) };
  }

  function summaryOf(w: Screen): ScreenSummary {
    const l = layoutById(w.layoutId);
    const online = w.lastSeenAt !== null && clock() - w.lastSeenAt <= ONLINE_MS;
    const rev = w.heartbeat?.rev ?? null;
    return {
      id: w.id,
      slug: w.slug,
      name: w.name,
      layout: ref(l),
      online,
      lastSeenAt: iso(w.lastSeenAt),
      page: w.heartbeat?.page || null,
      rev,
      layoutRev: l.rev,
      // As the hub: online, on another revision, a minute after the change.
      behind: online && rev !== null && rev !== l.rev && clock() - l.updatedAt >= 60_000,
      version: w.heartbeat?.version ?? null,
      profile: w.profile,
      address: w.address,
      display: w.display,
      displaySettings: structuredClone(w.settings),
      ...(w.calibrateUntil && w.calibrateUntil > clock() ? { calibrateUntil: iso(w.calibrateUntil)! } : {}),
      hold: holdOf(w),
    };
  }

  /** `display` from a PATCH over the screen's settings, checked as the hub checks it. */
  function mergeDisplay(w: Screen, d: unknown): DisplaySettings {
    if (!d || typeof d !== "object" || Array.isArray(d)) throw new Fail(422, "An object of settings", "display");
    const out = structuredClone(w.settings);
    for (const [k, v] of Object.entries(d as Record<string, unknown>)) {
      if (k === "mode") {
        if (v === null) out.mode = null;
        else {
          const m = v as DisplaySettings["mode"];
          const offered = w.display?.modes ?? [];
          if (!offered.length) throw new Fail(422, "This page reports no modes to choose from", "display.mode");
          if (!m || !offered.some((o) => o.width === m.width && o.height === m.height && o.refreshHz === m.refreshHz))
            throw new Fail(422, "Not a mode this screen offers", "display.mode");
          out.mode = { width: m.width, height: m.height, refreshHz: m.refreshHz };
        }
      } else if (k === "rotate") {
        if (v !== 0 && v !== 180) throw new Fail(422, "0 or 180", "display.rotate");
        out.rotate = v;
      } else if (k === "textScale") {
        if (v !== 100 && v !== 115 && v !== 130) throw new Fail(422, "100, 115 or 130", "display.textScale");
        out.textScale = v;
      } else if (k === "renderSize") {
        if (v !== "match" && v !== "half" && v !== "1280x720" && v !== "1920x1080")
          throw new Fail(422, "match, half, 1280x720 or 1920x1080", "display.renderSize");
        if (v !== "match" && w.display?.kind !== "browser")
          throw new Fail(422, "only a browser screen is drawn at a chosen size; this one draws its own pictures", "display.renderSize");
        // Off the wire at its default, as the hub writes it.
        if (v === "match") delete out.renderSize;
        else out.renderSize = v;
      } else if (k === "edges") {
        for (const [side, n] of Object.entries((v ?? {}) as Record<string, unknown>)) {
          if (!["top", "right", "bottom", "left"].includes(side)) throw new Fail(422, "Top, right, bottom or left", `display.edges.${side}`);
          if (typeof n !== "number" || n < 0 || n > 10 || Math.abs(n * 2 - Math.round(n * 2)) > 1e-6)
            throw new Fail(422, "0 to 10, in halves", `display.edges.${side}`);
          out.edges[side as keyof DisplaySettings["edges"]] = n;
        }
      } else throw new Fail(422, "Not a display setting", `display.${k}`);
    }
    return out;
  }

  function versionItem(v: Version): VersionItem {
    const snap = snapshots.find((s) => s.versionId === v.id);
    return {
      id: v.id,
      layout: ref(layoutById(v.layoutId)),
      rev: v.rev,
      summary: v.summary,
      createdAt: iso(v.createdAt)!,
      ...(snap ? { snapshot: snap.name } : {}),
      ...(v.agent ? { agent: v.agent } : {}),
    };
  }

  const snapshotItem = (s: Snapshot): SnapshotItem => {
    const v = versions.find((x) => x.id === s.versionId)!;
    return {
      id: s.id,
      name: s.name,
      versionId: v.id,
      layout: ref(layoutById(v.layoutId)),
      rev: v.rev,
      createdAt: iso(s.createdAt)!,
    };
  };

  const templateItem = (t: Template): TemplateItem => ({
    id: t.id,
    slug: t.slug,
    name: t.name,
    builtin: t.builtin,
    createdAt: iso(t.createdAt)!,
  });

  function page<T>(all: T[], q: URLSearchParams) {
    const p = Math.max(1, Number(q.get("page")) || 1);
    return { items: all.slice((p - 1) * PAGE_SIZE, p * PAGE_SIZE), total: all.length };
  }

  const matches = (q: string | null, ...fields: string[]) =>
    !q || fields.some((f) => f.toLowerCase().includes(q.toLowerCase()));

  function newCode(): string {
    for (;;) {
      let c = "";
      for (let i = 0; i < 6; i++)
        c += CODE_ALPHABET[Math.floor(Math.random() * CODE_ALPHABET.length)];
      if (!pending.some((p) => p.code === c)) return c;
    }
  }

  /** Validate, then fill the v2 fields a v1 layout lacks, as serde's defaults do on the hub. */
  function checkLayout(l: unknown): Layout {
    const e = validate(l);
    if (e) throw new Fail(422, e.message, e.key);
    return normalize(l as Layout);
  }

  function saveTo(row: LayoutRow, layout: Layout, summary?: string) {
    const before = current(row).layout;
    const v = writeVersion(row, layout, summary || diffSummary(before, layout, catalog(clock())));
    return { rev: row.rev, versionId: v.id, appliedTo: screensUsing(row).length };
  }

  function sourceLayout(from: { template?: number; layout?: string; version?: number } | undefined) {
    if (!from) return defaultLayout();
    if (from.template !== undefined) {
      const t = templates.find((x) => x.id === from.template);
      if (!t) throw new Fail(404, "There is no such template");
      return t.layout;
    }
    if (from.version !== undefined) {
      const v = versions.find((x) => x.id === from.version);
      if (!v) throw new Fail(404, "There is no such version");
      return v.layout;
    }
    if (from.layout !== undefined) return current(layoutBySlug(from.layout)).layout;
    return defaultLayout();
  }

  /* ---------- export / import ---------- */

  function exportDoc() {
    return {
      layouts: layouts.map((l) => ({ name: l.name, layout: current(l).layout })),
      snapshots: snapshots.map((s) => {
        const v = versions.find((x) => x.id === s.versionId)!;
        return { name: s.name, layout: layoutById(v.layoutId).name, rev: v.rev, content: v.layout };
      }),
      templates: templates
        .filter((t) => !t.builtin)
        .map((t) => ({ name: t.name, layout: t.layout })),
    };
  }

  function importDoc(text: string) {
    let doc: ReturnType<typeof exportDoc>;
    try {
      doc = (parseYaml(text) ?? {}) as ReturnType<typeof exportDoc>;
    } catch {
      throw new Fail(422, "That file is not YAML");
    }
    const ls = doc.layouts ?? [];
    const ss = doc.snapshots ?? [];
    const ts = doc.templates ?? [];
    // Validate everything before writing anything.
    ls.forEach((l, i) => {
      const e = validate(l.layout);
      if (e) throw new Fail(422, `${l.name}: ${e.message}`, `layouts[${i}].layout.${e.key}`);
    });
    ss.forEach((s, i) => {
      const e = validate(s.content);
      if (e) throw new Fail(422, `${s.name}: ${e.message}`, `snapshots[${i}].content.${e.key}`);
    });
    ts.forEach((t, i) => {
      const e = validate(t.layout);
      if (e) throw new Fail(422, `${t.name}: ${e.message}`, `templates[${i}].layout.${e.key}`);
    });
    // Counted as the hub counts (store/transfer.rs): a layout or template whose content is
    // already the same is left alone and not counted.
    const n = { layoutsCreated: 0, layoutsUpdated: 0, snapshotsAdded: 0, templatesCreated: 0, templatesUpdated: 0 };
    const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
    for (const l of ls) {
      l.layout = normalize(l.layout);
      const have = layouts.find((x) => x.name === l.name);
      if (have && !same(current(have).layout, l.layout)) {
        saveTo(have, l.layout, "Imported");
        n.layoutsUpdated++;
      } else if (!have) {
        addLayout(l.name, l.layout, "Imported");
        n.layoutsCreated++;
      }
    }
    for (const s of ss) {
      const row = layouts.find((x) => x.name === s.layout) ?? addLayout(s.layout, s.content, "Imported");
      const v = writeVersion(row, s.content, `Imported with snapshot ${s.name}`);
      const have = snapshots.find((x) => x.name === s.name);
      if (have) have.versionId = v.id;
      else snapshots.push({ id: id(), versionId: v.id, name: s.name, createdAt: clock() });
      n.snapshotsAdded++;
    }
    for (const t of ts) {
      const have = templates.find((x) => x.name === t.name && !x.builtin);
      if (have) {
        if (!same(have.layout, t.layout)) {
          have.layout = structuredClone(t.layout);
          n.templatesUpdated++;
        }
      } else {
        n.templatesCreated++;
        templates.push({
          id: id(),
          slug: uniqueSlug(t.name, (s) => templates.some((x) => x.slug === s)),
          name: t.name,
          layout: structuredClone(t.layout),
          builtin: false,
          createdAt: clock(),
        });
      }
    }
    return {
      layouts: n.layoutsCreated + n.layoutsUpdated,
      snapshots: n.snapshotsAdded,
      templates: n.templatesCreated + n.templatesUpdated,
      ...n,
    };
  }

  /* ---------- HTTP ---------- */

  const COOKIE = "vesper_session";

  function cookieToken(req: MockRequest): string | null {
    const raw = req.headers.cookie ?? "";
    for (const part of raw.split(";")) {
      const [k, ...v] = part.trim().split("=");
      if (k === COOKIE) return v.join("=");
    }
    return null;
  }

  function session(req: MockRequest): Session {
    const tok = cookieToken(req);
    const s = tok ? sessions.find((x) => x.token === tok) : undefined;
    if (!s) throw new Fail(401, "Sign in first");
    s.lastSeenAt = clock();
    return s;
  }

  function screenByKey(req: MockRequest): Screen | Pending {
    const auth = req.headers.authorization ?? "";
    const key = auth.startsWith("Bearer ") ? auth.slice(7) : "";
    const w = screens.find((x) => x.key === key);
    if (w) return w;
    const p = pending.find((x) => x.key === key);
    if (p) return p;
    throw new Fail(401, "This screen is not known here");
  }

  const ok = (body: unknown, status = 200): MockResponse => ({
    status,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const empty = (status = 204, headers: Record<string, string> = {}): MockResponse => ({
    status,
    headers,
    body: null,
  });
  const svg = (body: string, headers: Record<string, string> = {}): MockResponse => ({
    status: 200,
    headers: { "content-type": "image/svg+xml", "cache-control": "no-store", ...headers },
    body,
  });
  /** The picture `draw` makes, else the mock's stand-in. */
  const picture = (p: Omit<Picture, "widgets" | "at">, on: Screen | undefined, standIn: () => string, headers: Record<string, string> = {}) =>
    opts.draw
      ? {
          status: 200,
          headers: { "content-type": "image/bmp", "cache-control": "no-store", ...headers },
          body: opts.draw({ ...p, widgets: on ? [...widgets(), messagesWidget(on)] : widgets(), at: clock() }),
        }
      : svg(standIn(), headers);

  /* ----- calendars, as hub_routes/calendars.rs answers ----- */
  type FeedsWidget =
    | { payload: { feeds: { name: string; colour: MarkerColour; updatedAt?: string; events: number; upcoming: number; skipped: number; firstOnly: number; stale: boolean; error?: string | null }[] } }
    | undefined;
  const configFeeds = (): CalendarFeed[] =>
    ((widgets().find((w) => w.id === "calendar") as unknown as FeedsWidget)?.payload.feeds ?? []).map((f) => ({
      id: null,
      source: "config" as const,
      kind: "link" as const,
      name: f.name,
      colour: f.colour,
      host: "calendar.example.com",
      account: null,
      status: {
        updatedAt: f.updatedAt ?? null,
        events: f.events,
        upcoming: f.upcoming,
        skipped: f.skipped,
        firstOnly: f.firstOnly,
        stale: f.stale,
        error: f.error ?? null,
      },
    }));
  const panelFeed = (f: MockCalFeed): CalendarFeed => {
    const a = calAccounts.find((x) => x.id === f.account);
    return {
      id: f.id,
      source: "panel",
      kind: f.kind,
      name: f.name,
      colour: f.colour,
      host: f.host,
      account: a ? { id: a.id, provider: a.provider, username: a.username, server: new URL(a.server).hostname } : null,
      status: { updatedAt: iso(f.readAt), events: 12, upcoming: 3, skipped: 0, firstOnly: 0, stale: false, error: null },
    };
  };
  const allNames = (except?: number) => [
    ...configFeeds().map((f) => f.name),
    ...calFeeds.filter((f) => f.id !== except).map((f) => f.name),
  ];
  const calName = (raw: unknown, key: string, taken: string[]) => {
    const n = typeof raw === "string" ? raw.trim() : "";
    if (!n || [...n].length > CALENDAR_NAME_MAX) throw new Fail(422, `A name is 1 to ${CALENDAR_NAME_MAX} characters`, key);
    if (taken.some((t) => sameName(t, n))) throw new Fail(422, `Another calendar is called ${n}`, key);
    return n;
  };
  const calColour = (raw: unknown, key: string): MarkerColour | null => {
    if (raw === undefined || raw === null || raw === "") return null;
    if (!(MARKER_COLOURS as readonly unknown[]).includes(raw)) throw new Fail(422, "Pick one of the eight colours", key);
    return raw as MarkerColour;
  };
  const freeColour = (): MarkerColour => {
    const used = [...configFeeds().map((f) => f.colour), ...calFeeds.map((f) => f.colour)];
    return MARKER_COLOURS.find((c) => !used.includes(c)) ?? "blue";
  };
  const room = (n: number) => {
    const left = CALENDARS_MAX - configFeeds().length - calFeeds.length;
    if (n > left)
      throw new Fail(
        422,
        left <= 0 ? `The hub reads ${CALENDARS_MAX} calendars at most. Remove one first.` : `The hub reads ${CALENDARS_MAX} calendars at most: ${left} more fit.`,
        "calendars",
      );
  };
  /** The mock "reads" a link: `missing` is a 404, `page` a web page, anything else a calendar. */
  const readLink = (raw: unknown): { href: string; host: string } => {
    const s = typeof raw === "string" ? raw.trim() : "";
    const m2 = /^(https?|webcals?):\/\/([^\s/?#]+)/i.exec(s);
    if (!m2) throw new Fail(422, "Paste the calendar's link: it starts with https:// or webcal://", "url");
    if (s.includes("missing")) throw new Fail(422, "Can't read that link: calendar feed responded 404", "url");
    if (s.includes("page"))
      throw new Fail(422, "That link gives no calendar. Copy the calendar's own ICS or webcal link", "url");
    return { href: s.replace(/^webcals?:/i, "https:"), host: m2[2]!.replace(/:\d+$/, "") };
  };
  const signIn = (b: Record<string, unknown>) => {
    const provider = b.provider === "icloud" || b.provider === "caldav" ? b.provider : null;
    if (!provider) throw new Fail(422, "Choose iCloud or Other server", "provider");
    const server = provider === "icloud" ? "https://caldav.icloud.com/" : String(b.server ?? "").trim();
    if (provider === "caldav" && !/^https?:\/\/[^\s/?#]+/i.test(server))
      throw new Fail(422, "Enter the server's address, like https://caldav.example.com", "server");
    const username = String(b.username ?? "").trim();
    if (!username) throw new Fail(422, provider === "icloud" ? "Enter your Apple ID" : "Enter your username", "username");
    if (String(b.password ?? "").trim() !== MOCK_CALDAV_PASSWORD)
      throw new Fail(
        422,
        provider === "icloud"
          ? "Apple did not accept the Apple ID or app-specific password"
          : "the server did not accept the username or password",
        "password",
      );
    return { provider, server, username } as const;
  };
  const jsonOnly = (req: MockRequest) => {
    if (!(req.headers["content-type"] ?? "").startsWith("application/json"))
      throw new Fail(415, "send JSON with Content-Type: application/json");
  };

  function calendars(m: string, path: string, req: MockRequest, body: () => Record<string, unknown>): MockResponse | null {
    session(req);
    if (m === "GET" && path === "/api/v1/calendars")
      return ok({
        feeds: [...configFeeds(), ...calFeeds.map(panelFeed)],
        max: CALENDARS_MAX,
        homeZone: "Europe/London",
        horizonDays: 7,
        icloudHelp: "https://support.apple.com/en-us/102654",
      });
    if (m === "POST" && path === "/api/v1/calendars/link") {
      jsonOnly(req);
      const b = body();
      const colour = calColour(b.colour, "colour");
      const link = readLink(b.url);
      room(1);
      const name = calName(b.name, "name", allNames());
      const f: MockCalFeed = { id: id(), name, colour: colour ?? freeColour(), host: link.host, kind: "link", account: null, calendar: null, readAt: clock() };
      calFeeds.push(f);
      return ok({ ...panelFeed(f), test: { events: 12, upcoming: 3 } }, 201);
    }
    if (m === "POST" && path === "/api/v1/calendars/discover") {
      jsonOnly(req);
      const a = signIn(body());
      const acc = calAccounts.find((x) => x.provider === a.provider && x.server === a.server && x.username === a.username);
      return ok({
        account: { provider: a.provider, username: a.username, server: new URL(a.server).hostname },
        calendars: MOCK_FOUND.map((c) => ({
          ...c,
          host: new URL(a.server).hostname,
          added: !!acc && calFeeds.some((f) => f.account === acc.id && f.calendar === c.id),
        })),
      });
    }
    if (m === "POST" && path === "/api/v1/calendars/accounts") {
      jsonOnly(req);
      const b = body();
      const chosen = Array.isArray(b.calendars) ? (b.calendars as Record<string, unknown>[]) : [];
      if (!chosen.length) throw new Fail(422, "Choose at least one calendar", "calendars");
      const a = signIn(b);
      room(chosen.length);
      let acc = calAccounts.find((x) => x.provider === a.provider && x.server === a.server && x.username === a.username);
      const taken = allNames();
      const made: MockCalFeed[] = chosen.map((c, i) => {
        const found = MOCK_FOUND.find((x) => x.id === c.id);
        if (!found) throw new Fail(422, "That calendar is not on the account any more: find calendars again", `calendars[${i}]`);
        if (acc && calFeeds.some((f) => f.account === acc!.id && f.calendar === found.id))
          throw new Fail(422, `${String(c.name ?? found.name).trim()} is already on the hub`, `calendars[${i}]`);
        const name = calName(c.name, `calendars[${i}].name`, taken);
        taken.push(name);
        return {
          id: 0,
          name,
          colour: calColour(c.colour, `calendars[${i}].colour`) ?? found.colour ?? freeColour(),
          host: new URL(a.server).hostname,
          kind: "caldav",
          account: 0,
          calendar: found.id,
          readAt: clock(),
        };
      });
      if (!acc) {
        acc = { id: id(), ...a };
        calAccounts.push(acc);
      }
      for (const f of made) {
        f.id = id();
        f.account = acc.id;
        calFeeds.push(f);
      }
      return ok({ feeds: made.map(panelFeed) }, 201);
    }
    let g2: RegExpMatchArray | null;
    if (m === "POST" && (g2 = path.match(/^\/api\/v1\/calendars\/accounts\/([^/]+)\/sign-in$/))) {
      jsonOnly(req);
      const acc = calAccounts.find((x) => String(x.id) === g2![1]);
      if (!acc) throw new Fail(404, "No such account");
      signIn({ provider: acc.provider, server: acc.server, username: acc.username, password: body().password });
      return empty();
    }
    if ((g2 = path.match(/^\/api\/v1\/calendars\/([^/]+)$/))) {
      const f = calFeeds.find((x) => String(x.id) === g2![1]);
      if (!f) throw new Fail(404, "No such calendar. A calendar from the config file is changed in the file");
      if (m === "PATCH") {
        jsonOnly(req);
        const b = body();
        const colour = calColour(b.colour, "colour");
        let link: { href: string; host: string } | null = null;
        if (b.url !== undefined) {
          if (f.kind !== "link") throw new Fail(422, "This calendar comes from an account: sign in again instead", "url");
          link = readLink(b.url);
        }
        const name = b.name === undefined ? f.name : calName(b.name, "name", allNames(f.id));
        f.name = name;
        if (colour) f.colour = colour;
        if (link) {
          f.host = link.host;
          f.readAt = clock();
        }
        return ok(panelFeed(f));
      }
      if (m === "DELETE") {
        calFeeds = calFeeds.filter((x) => x !== f);
        const gone = f.account !== null && !calFeeds.some((x) => x.account === f.account);
        if (gone) calAccounts = calAccounts.filter((a) => a.id !== f.account);
        return ok({ accountRemoved: gone });
      }
    }
    return null;
  }

  function route(req: MockRequest): MockResponse {
    const u = new URL(req.url, "http://hub");
    const path = u.pathname;
    const q = u.searchParams;
    const m = req.method.toUpperCase();
    const body = () => {
      try {
        return req.body ? JSON.parse(req.body) : {};
      } catch {
        throw new Fail(400, "The request was not JSON");
      }
    };
    let g: RegExpMatchArray | null;
    const at = (re: RegExp) => (g = path.match(re));

    // Mock control, never part of the contract.
    if (m === "POST" && path === "/api/__mock/reset") {
      const s = (body().seed as Seed) ?? "demo";
      seed(s);
      sessions = [];
      password = body().password === null ? null : MOCK_PASSWORD;
      return empty();
    }

    /* ----- screen-facing ----- */
    if (m === "POST" && path === "/api/v1/enrol") {
      const b = body() as EnrolBody;
      const auth = req.headers.authorization ?? "";
      const key = auth.startsWith("Bearer ") ? auth.slice(7) : b.key;
      if (!key) throw new Fail(400, "A screen needs a key");
      // A claimed key enrolling again (a browser screen reloaded) is told so, as the real hub does.
      if (screens.some((w) => w.key === key)) return ok({ claimed: true });
      const have = pending.find((p) => p.key === key);
      if (have) return ok({ code: have.code });
      const code = newCode();
      pending.push({ key, code, profile: b.profile, version: b.version, firstSeenAt: clock(), display: b.display ?? null });
      return ok({ code });
    }
    if (m === "GET" && path === "/api/v1/screen") {
      const w = screenByKey(req);
      if (!("slug" in w)) return ok({ state: "pending", code: w.code }, 403);
      const l = layoutById(w.layoutId);
      return ok({
        screen: { id: w.id, slug: w.slug, name: w.name },
        layout: current(l).layout,
        rev: l.rev,
        ...(w.identifyUntil && w.identifyUntil > clock()
          ? { identifyUntil: iso(w.identifyUntil) }
          : {}),
        displaySettings: w.settings,
        ...(w.calibrateUntil && w.calibrateUntil > clock() ? { calibrateUntil: iso(w.calibrateUntil) } : {}),
      });
    }
    if (m === "POST" && path === "/api/v1/screen/heartbeat") {
      const w = screenByKey(req);
      if (!("slug" in w)) throw new Fail(403, "Claim this screen first");
      w.heartbeat = body() as Heartbeat;
      if (w.heartbeat.display) w.display = w.heartbeat.display;
      w.lastSeenAt = clock();
      w.address = req.ip ?? w.address;
      return empty();
    }
    if (m === "GET" && path === "/api/v1/screen/frame") {
      const w = screenByKey(req);
      if (!("slug" in w)) {
        // Waiting: its claim card, as the real hub sends a pending key (changes once a minute).
        const minute = Math.floor(clock() / 60_000);
        const etag = `"claim-${w.code}-${minute}"`;
        if (req.headers["if-none-match"] === etag) return empty(304, { etag });
        return svg(renderClaimFrame(w.code, clock()), { etag });
      }
      const l = layoutById(w.layoutId);
      const now = clock();
      const second = Math.floor(now / 1000);
      const ident = w.identifyUntil && w.identifyUntil > now;
      // A message coming, ending or running out changes the tag, as on the hub.
      const msg = frameMessage(w);
      const up = msg ? `-m${upFor(w)[0]!.id}-${msg.more}` : "";
      const etag = `"${l.rev}-${second}${ident ? "-id" : ""}${up}"`;
      if (req.headers["if-none-match"] === etag) return empty(304, { etag });
      return svg(renderFrame(current(l).layout, now, { label: ident ? w.name : "Mock", message: msg }), { etag });
    }

    // The hub's health: no sign-in. The mock is no release, so it says v0.0.0.
    if (m === "GET" && path === "/api/v1/health") return ok({ ok: true, version: opts.version ?? "v0.0.0", sha: "mock" });

    // The screen's data route: no sign-in, as on the real server. A claimed screen's key adds its
    // messages (W25), sent every time, empty too.
    if (m === "GET" && path === "/api/v1/widgets") {
      const auth = req.headers.authorization ?? "";
      const w = auth.startsWith("Bearer ") ? screens.find((x) => x.key === auth.slice(7)) : undefined;
      if (!w) return ok(widgets());
      return ok([...widgets(), messagesWidget(w)]);
    }

    /* ----- sign-in ----- */
    const signInHere = () => {
      const now = clock();
      const token = `${id()}-${Math.random().toString(36).slice(2)}`;
      sessions.push({
        id: id(),
        token,
        createdAt: now,
        lastSeenAt: now,
        userAgent: req.headers["user-agent"] ?? "Unknown browser",
      });
      return empty(204, {
        "set-cookie": `${COOKIE}=${token}; HttpOnly; SameSite=Strict; Path=/; Max-Age=2592000`,
      });
    };
    if (path === "/api/v1/auth/password") {
      if (m === "GET") return ok({ set: password !== null });
      if (password !== null) throw new Fail(409, "This hub has a password already");
      const chosen = (body() as { password: string }).password;
      if ([...chosen].length < PASSWORD_MIN) throw new Fail(422, `Use at least ${PASSWORD_MIN} characters`, "password");
      password = chosen;
      return signInHere();
    }
    if (m === "POST" && path === "/api/v1/auth/login") {
      if (password === null) throw new Fail(503, "This hub has no password yet; open the panel and choose one");
      const ip = req.ip ?? "local";
      const now = clock();
      failures = failures.filter((f) => now - f.at < 60_000);
      if (failures.filter((f) => f.ip === ip).length >= 5)
        throw new Fail(429, "Too many tries. Wait a minute and try again");
      if ((body() as { password?: string }).password !== password) {
        failures.push({ ip, at: now });
        throw new Fail(401, "That password is not right");
      }
      return signInHere();
    }
    if (m === "POST" && path === "/api/v1/auth/logout") {
      const tok = cookieToken(req);
      sessions = sessions.filter((s) => s.token !== tok);
      return empty(204, { "set-cookie": `${COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0` });
    }

    // An agent's key does the owner's work (the hub refuses it deletes, calendars and keys).
    const bearer = (req.headers.authorization ?? "").replace(/^Bearer /, "");
    acting = agents.find((a) => a.key === bearer);
    if (acting) acting.lastUsedAt = clock();
    // Everything below is the owner's.
    const me = acting ? sessions[0]! : session(req);

    /* ----- calendars (D48 to D50) ----- */
    if (path === "/api/v1/calendars" || path.startsWith("/api/v1/calendars/")) {
      const r = calendars(m, path, req, body);
      if (r) return r;
    }

    /* ----- messages (the mock takes no message token; the hub does) ----- */
    if (path === "/api/v1/messages") {
      if (m === "GET") return ok(messages.filter((x) => x.until > clock()).sort((a, b) => b.since - a.since || b.id - a.id).map(messageInfo));
      if (m === "POST") {
        if (!(req.headers["content-type"] ?? "").startsWith("application/json"))
          throw new Fail(415, "Send it as JSON (Content-Type: application/json)");
        return ok(sendMessage(body() as Record<string, unknown>), 201);
      }
      if (m === "DELETE") {
        const now = clock();
        for (const w of screens) holdOf(w);
        const up = messages.filter((x) => x.until > now);
        for (const x of up) x.until = now;
        return ok({ ended: up.length });
      }
    }
    if (m === "DELETE" && at(/^\/api\/v1\/messages\/([^/]+)$/)) {
      const now = clock();
      const msg = messages.find((x) => String(x.id) === decodeURIComponent(g![1]!) && x.until > now);
      if (!msg) throw new Fail(404, `no message ${decodeURIComponent(g![1]!)} is up`);
      for (const w of screens) holdOf(w);
      msg.until = now;
      return empty();
    }

    if (m === "GET" && path === "/api/v1/auth/me") return ok({ ok: true });
    if (m === "GET" && path === "/api/v1/auth/sessions")
      return ok(
        sessions.map((s) => ({
          id: s.id,
          createdAt: iso(s.createdAt),
          lastSeenAt: iso(s.lastSeenAt),
          userAgent: s.userAgent,
          current: s.id === me.id,
        })),
      );
    if (m === "DELETE" && at(/^\/api\/v1\/auth\/sessions\/(\d+)$/)) {
      sessions = sessions.filter((s) => s.id !== Number(g![1]));
      return empty();
    }

    /* ----- the keys agents sign in with ----- */
    const agentOf = (a: Agent) => ({
      id: a.id,
      name: a.name,
      canChange: a.canChange,
      createdAt: iso(a.createdAt),
      lastUsedAt: a.lastUsedAt === null ? null : iso(a.lastUsedAt),
    });
    if (m === "GET" && path === "/api/v1/keys") return ok(agents.map(agentOf));
    if (m === "POST" && path === "/api/v1/keys") {
      const b = body() as { name?: string; canChange?: boolean };
      const name = (b.name ?? "").trim();
      if (!name) throw new Fail(422, "a name is needed", "name");
      if (agents.length >= AGENT_KEYS_MAX) throw new Fail(429, `at most ${AGENT_KEYS_MAX} agent keys; remove one first`);
      const key = `vsp_${[...Array(43)].map(() => "abcdefghijklmnopqrstuvwxyz0123456789"[Math.floor(Math.random() * 36)]).join("")}`;
      const a: Agent = { key, id: id(), name, canChange: b.canChange === true, createdAt: clock(), lastUsedAt: null };
      agents = [a, ...agents];
      return ok({ ...agentOf(a), key }, 201);
    }
    if (m === "DELETE" && at(/^\/api\/v1\/keys\/(\d+)$/)) {
      agents = agents.filter((a) => a.id !== Number(g![1]));
      return empty();
    }

    /* ----- screens ----- */
    if (m === "GET" && path === "/api/v1/screens") {
      touchSimulated();
      const status = q.get("status");
      const all = screens
        .map(summaryOf)
        .filter((w) => matches(q.get("q"), w.name, w.slug, w.layout.name))
        .filter((w) => !status || (status === "online") === w.online)
        .sort((a, b) => a.name.localeCompare(b.name));
      const pend: PendingScreen[] = pending.map((p) => ({
        code: p.code,
        profile: p.profile,
        firstSeenAt: iso(p.firstSeenAt)!,
        display: p.display,
      }));
      return ok({ ...page(all, q), pending: pend });
    }
    if (m === "POST" && path === "/api/v1/screens/claim") {
      const b = body() as ClaimBody;
      const p = pending.find((x) => x.code === String(b.code ?? "").trim().toUpperCase());
      if (!p) throw new Fail(404, "No screen is showing that code", "code");
      if (!b.name?.trim()) throw new Fail(422, "Give the screen a name", "name");
      const l = layoutBySlug(b.layout);
      const w: Screen = {
        id: id(),
        slug: uniqueSlug(b.name, (s) => screens.some((x) => x.slug === s)),
        name: b.name.trim(),
        key: p.key,
        layoutId: l.id,
        profile: p.profile,
        claimedAt: clock(),
        lastSeenAt: null,
        heartbeat: null,
        identifyUntil: null,
        address: null,
        display: p.display,
        settings: structuredClone(DEFAULT_SETTINGS),
        calibrateUntil: null,
      };
      screens.push(w);
      pending = pending.filter((x) => x !== p);
      return ok(summaryOf(w), 201);
    }
    if (at(/^\/api\/v1\/screens\/([^/]+)(\/[a-z.]+)?$/)) {
      touchSimulated();
      const slug = decodeURIComponent(g![1]!);
      const w = screens.find((x) => x.slug === slug);
      if (!w) throw new Fail(404, "There is no screen with that name");
      const tail = g![2];
      if (!tail && m === "GET") return ok(summaryOf(w));
      if (!tail && m === "PATCH") {
        const b = body() as { name?: string; layout?: string; display?: unknown };
        // Settings first: a bad one changes nothing, as on the hub.
        const settings = b.display === undefined ? null : mergeDisplay(w, b.display);
        if (b.name !== undefined) {
          if (!b.name.trim()) throw new Fail(422, "Give the screen a name", "name");
          w.name = b.name.trim();
        }
        if (b.layout !== undefined) w.layoutId = layoutBySlug(b.layout).id;
        if (settings) {
          w.settings = settings;
          // A pretend screen takes a new mode at once, as a real one does within a poll.
          if (w.display && settings.mode !== undefined) w.display = { ...w.display, mode: settings.mode ?? w.display.preferred ?? w.display.mode };
        }
        return ok(summaryOf(w));
      }
      if (tail === "/calibrate" && m === "POST") {
        w.calibrateUntil = clock() + 300_000;
        return ok(summaryOf(w));
      }
      if (tail === "/calibrate" && m === "DELETE") {
        w.calibrateUntil = null;
        return ok(summaryOf(w));
      }
      if (!tail && m === "DELETE") {
        screens = screens.filter((x) => x !== w);
        // Its messages go with it; one that named only this screen goes altogether.
        for (const x of messages) x.screens = x.screens.filter((i) => i !== w.id);
        messages = messages.filter((x) => x.everyScreen || x.screens.length);
        held.delete(w.id);
        return empty();
      }
      if (tail === "/identify" && m === "POST") {
        w.identifyUntil = clock() + 10_000;
        return empty();
      }
      if (tail === "/mirror.png" && m === "GET") {
        const l = layoutById(w.layoutId);
        const inner = renderFrame(current(l).layout, clock(), {
          page: q.get("page") || undefined,
          label: w.identifyUntil && w.identifyUntil > clock() ? w.name : "Mock",
          // The mirror shows what the screen shows; a picture of one page shows the page.
          message: q.get("page") ? undefined : frameMessage(w),
        });
        const size = displaySize(summaryOf(w));
        const fitW = Math.min(1280, size.width);
        const fitH = Math.round((size.height * fitW) / size.width);
        const calibrate =
          w.calibrateUntil && w.calibrateUntil > clock()
            ? { mode: w.display?.mode ? modeLabel(w.display.mode) : `${size.width} x ${size.height}`, textScale: w.settings.textScale }
            : undefined;
        const card = calibrate
          ? { kind: "calibrate" as const, mode: calibrate.mode }
          : w.identifyUntil && w.identifyUntil > clock()
            ? { kind: "identify" as const, name: w.name }
            : undefined;
        return picture(
          { layout: current(l).layout, width: fitW, height: fitH, page: q.get("page") || undefined, settings: w.settings, screen: w.name, card },
          q.get("page") ? undefined : w,
          () => renderScreenFrame(inner, { width: fitW, height: fitH, edges: w.settings.edges, calibrate }),
        );
      }
    }

    /* ----- layouts ----- */
    if (m === "GET" && path === "/api/v1/layouts") {
      const all = layouts
        .filter((l) => matches(q.get("q"), l.name, l.slug))
        .sort((a, b) => b.updatedAt - a.updatedAt)
        .map((l) => ({
          slug: l.slug,
          name: l.name,
          rev: l.rev,
          screens: screensUsing(l).map((w) => w.name),
          updatedAt: iso(l.updatedAt),
        }));
      return ok(page(all, q));
    }
    if (m === "POST" && path === "/api/v1/layouts") {
      const b = body() as NewLayoutBody;
      if (!b.name?.trim()) throw new Fail(422, "Give the layout a name", "name");
      const src = sourceLayout(b.from);
      const row = addLayout(b.name.trim(), src, "Created");
      return ok(detail(row), 201);
    }
    // The mock's homelab is always well, so every page that is on comes round once.
    if (m === "GET" && at(/^\/api\/v1\/layouts\/([^/]+)\/turns$/)) {
      const row = layoutBySlug(decodeURIComponent(g![1]!));
      return ok({ turns: detail(row).layout.rotation.filter((s) => s.enabled).map((s) => s.page) });
    }
    if (at(/^\/api\/v1\/layouts\/([^/]+)(\/preview\.png)?$/)) {
      const row = layoutBySlug(decodeURIComponent(g![1]!));
      if (g![2]) {
        if (m !== "POST") throw new Fail(405, "Post the draft layout");
        const draft = checkLayout(body());
        const atMs = q.get("at") ? Date.parse(q.get("at")!) : clock();
        const page = q.get("page") || pageAt(draft, atMs).page;
        const headers: Record<string, string> = {};
        // C6: the changed rectangles against the layout's version `before`, in design units.
        const before = q.get("before");
        if (before) {
          const v = versions.find((x) => x.layoutId === row.id && x.rev === Number(before));
          if (!v) throw new Fail(404, `There is no rev ${before} of this layout`, "before");
          headers[CHANGED_HEADER] = formatChanged(changedRects(v.layout, draft, page));
        }
        const frame = renderFrame(draft, atMs, { page, label: "Preview" });
        // `?screen=`: drawn at that screen's shape, its edges in.
        const forScreen = q.get("screen") ? screens.find((x) => x.slug === q.get("screen")) : undefined;
        if (q.get("screen") && !forScreen) throw new Fail(404, "There is no screen with that name", "screen");
        if (forScreen) {
          const size = displaySize(summaryOf(forScreen));
          const fitW = Math.min(1280, size.width);
          const fitH = Math.round((size.height * fitW) / size.width);
          return picture(
            { layout: draft, page, width: fitW, height: fitH, settings: forScreen.settings, screen: forScreen.name },
            undefined,
            () => renderScreenFrame(frame, { width: fitW, height: fitH, edges: forScreen.settings.edges }),
            headers,
          );
        }
        return picture({ layout: draft, page, width: 1280, height: 800 }, undefined, () => frame, headers);
      }
      if (m === "GET") return ok(detail(row));
      if (m === "PUT") {
        const b = body() as SaveLayoutBody;
        // The hub names a key inside the body's layout as `layout.<key>`.
        const e = validate(b.layout);
        if (e) throw new Fail(422, e.message, `layout.${e.key}`);
        const layout = checkLayout(b.layout);
        if (b.baseRev !== row.rev)
          throw new Fail(409, `This layout changed since you opened it: it is on rev ${row.rev} now`);
        return ok(saveTo(row, layout, b.summary));
      }
      if (m === "PATCH") {
        const b = body() as { name?: string };
        if (!b.name?.trim()) throw new Fail(422, "Give the layout a name", "name");
        row.name = b.name.trim();
        return ok(detail(row));
      }
      if (m === "DELETE") {
        const using = screensUsing(row);
        if (using.length)
          throw new Fail(
            409,
            `${using.map((w) => w.name).join(", ")} ${using.length === 1 ? "uses" : "use"} this layout`,
          );
        layouts = layouts.filter((l) => l !== row);
        const gone = new Set(versions.filter((v) => v.layoutId === row.id).map((v) => v.id));
        versions = versions.filter((v) => !gone.has(v.id));
        snapshots = snapshots.filter((s) => !gone.has(s.versionId));
        return empty();
      }
    }

    /* ----- versions ----- */
    if (m === "GET" && path === "/api/v1/versions") {
      const layoutSlug = q.get("layout");
      const kind = q.get("kind");
      const all = versions
        .filter((v) => !layoutSlug || layoutById(v.layoutId).slug === layoutSlug)
        .map(versionItem)
        .filter((v) => (kind === "snapshot" ? !!v.snapshot : true))
        .filter((v) => matches(q.get("q"), v.summary, v.layout.name, v.snapshot ?? ""))
        .sort((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt) || b.id - a.id);
      return ok(page(all, q));
    }
    if (at(/^\/api\/v1\/versions\/(\d+)(\/[a-z.]+)?$/)) {
      const v = versions.find((x) => x.id === Number(g![1]));
      if (!v) throw new Fail(404, "There is no such version");
      const tail = g![2];
      if (!tail && m === "GET") return ok({ ...versionItem(v), content: v.layout });
      if (tail === "/preview.png" && m === "GET")
        return picture({ layout: v.layout, page: q.get("page") || undefined, width: 1280, height: 800 }, undefined, () =>
          renderFrame(v.layout, v.createdAt, { page: q.get("page") || undefined, label: `Rev ${v.rev}` }),
        );
      if (tail === "/changed" && m === "GET") {
        // C6, plus `page` and `before` (Not fixed by the plan, see api/types ChangedAnswer).
        const prev = versions.find((x) => x.layoutId === v.layoutId && x.rev === v.rev - 1) ?? null;
        const asked = q.get("page");
        let page = asked;
        if (!page && prev) {
          const ids = [...new Set([...prev.layout.rotation, ...v.layout.rotation].map((s) => s.page))];
          page = ids.find((id) => changedRects(prev.layout, v.layout, id).length > 0) ?? null;
          // A move in the rotation changes no picture: show the page that moved.
          page ??= v.layout.rotation.find((s, i) => prev.layout.rotation[i]?.page !== s.page)?.page ?? null;
        }
        page ??= v.layout.rotation.find((s) => s.enabled)?.page ?? "now";
        return ok({
          rects: prev ? changedRects(prev.layout, v.layout, page) : [],
          page,
          before: prev?.id ?? null,
        });
      }
      if (tail === "/restore" && m === "POST") {
        const row = layoutById(v.layoutId);
        const ans = saveTo(row, v.layout, `Restored rev ${v.rev}`);
        return ok(ans);
      }
      if (tail === "/snapshot" && m === "POST") {
        const name = String((body() as { name?: string }).name ?? "").trim();
        if (!name) throw new Fail(422, "Give the snapshot a name", "name");
        const s: Snapshot = { id: id(), versionId: v.id, name, createdAt: clock() };
        snapshots.push(s);
        return ok(snapshotItem(s), 201);
      }
    }
    if (m === "GET" && path === "/api/v1/snapshots")
      return ok([...snapshots].sort((a, b) => b.id - a.id).map(snapshotItem));
    if (at(/^\/api\/v1\/snapshots\/(\d+)$/)) {
      const s = snapshots.find((x) => x.id === Number(g![1]));
      if (!s) throw new Fail(404, "There is no such snapshot");
      if (m === "PATCH") {
        const name = String((body() as { name?: string }).name ?? "").trim();
        if (!name) throw new Fail(422, "Give the snapshot a name", "name");
        s.name = name;
        return ok(snapshotItem(s));
      }
      if (m === "DELETE") {
        snapshots = snapshots.filter((x) => x !== s);
        return empty();
      }
    }

    /* ----- templates ----- */
    if (m === "GET" && path === "/api/v1/templates")
      return ok(
        [...templates]
          .sort((a, b) => Number(b.builtin) - Number(a.builtin) || a.name.localeCompare(b.name))
          .map(templateItem),
      );
    if (m === "POST" && path === "/api/v1/templates") {
      const b = body() as NewTemplateBody;
      if (!b.name?.trim()) throw new Fail(422, "Give the template a name", "name");
      const t: Template = {
        id: id(),
        slug: uniqueSlug(b.name, (s) => templates.some((x) => x.slug === s)),
        name: b.name.trim(),
        layout: structuredClone(sourceLayout(b.from)),
        builtin: false,
        createdAt: clock(),
      };
      templates.push(t);
      return ok(templateItem(t), 201);
    }
    if (at(/^\/api\/v1\/templates\/(\d+)(\/apply|\/preview\.png)?$/)) {
      const t = templates.find((x) => x.id === Number(g![1]));
      if (!t) throw new Fail(404, "There is no such template");
      if (g![2] === "/preview.png" && m === "GET")
        return picture({ layout: t.layout, page: q.get("page") || undefined, width: 1280, height: 800 }, undefined, () =>
          renderFrame(t.layout, clock(), { page: q.get("page") || undefined, label: t.name }),
        );
      if (g![2] && m === "POST") {
        const row = layoutBySlug(String((body() as { layout?: string }).layout ?? ""));
        return ok(saveTo(row, t.layout, `Applied template ${t.name}`));
      }
      if (m === "PATCH" || m === "DELETE") {
        if (t.builtin)
          throw new Fail(403, "Vesper default is built in: it cannot be renamed or deleted");
        if (m === "DELETE") {
          templates = templates.filter((x) => x !== t);
          return empty();
        }
        const name = String((body() as { name?: string }).name ?? "").trim();
        if (!name) throw new Fail(422, "Give the template a name", "name");
        t.name = name;
        return ok(templateItem(t));
      }
    }

    /* ----- catalog, export, import ----- */
    if (m === "GET" && path === "/api/v1/catalog") return ok({ ...catalog(clock()), ...(opts.hubUrl ? { hub: { hubUrl: opts.hubUrl } } : {}) });

    /* ----- search (C6) ----- */
    if (m === "GET" && path === "/api/v1/search/place") return ok(searchPlaces(q.get("q") ?? ""));
    if (m === "GET" && path === "/api/v1/search/country") return ok(searchCountries(q.get("q") ?? ""));
    if (m === "GET" && path === "/api/v1/search/symbol") {
      const group = q.get("group");
      if (group && !(SYMBOL_GROUPS as readonly string[]).includes(group)) throw new Fail(422, `one of ${SYMBOL_GROUPS.join(", ")}`, "group");
      return ok(searchSymbols(q.get("q") ?? "", (group as SymbolGroup) || null));
    }

    if (m === "GET" && path === "/api/v1/export")
      return {
        status: 200,
        headers: {
          "content-type": "application/yaml",
          // As the hub: the date (UTC) in the name.
          "content-disposition": `attachment; filename="vesper-export-${new Intl.DateTimeFormat("en-CA", { timeZone: "UTC" }).format(clock())}.yaml"`,
        },
        body: toYaml(exportDoc()),
      };
    if (m === "POST" && path === "/api/v1/import") return ok(importDoc(req.body));

    throw new Fail(404, "Nothing here");
  }

  function detail(row: LayoutRow) {
    return {
      slug: row.slug,
      name: row.name,
      rev: row.rev,
      layout: current(row).layout,
      screens: screensUsing(row).map((w) => w.name),
      updatedAt: iso(row.updatedAt)!,
    };
  }

  function handle(req: MockRequest): MockResponse {
    try {
      return route(req);
    } catch (e) {
      if (e instanceof Fail)
        return ok(e.key !== undefined ? { error: e.error, key: e.key } : { error: e.error }, e.status);
      return ok({ error: "The mock hub failed" }, 500);
    }
  }

  seed(opts.seed ?? "demo");
  return { handle, reset: (s: Seed) => seed(s) };
}

export type Hub = ReturnType<typeof createHub>;

/** A `fetch` that answers from the mock hub, with its own cookie jar. For tests. */
export function mockFetch(hub: Hub, ip = "test"): typeof fetch {
  let cookie = "";
  return (async (input: RequestInfo | URL, init?: RequestInit) => {
    const headers: Record<string, string> = {};
    new Headers(init?.headers).forEach((v, k) => {
      headers[k] = v;
    });
    if (cookie) headers.cookie = cookie;
    const res = hub.handle({
      method: init?.method ?? "GET",
      url: String(input),
      headers,
      body: typeof init?.body === "string" ? init.body : "",
      ip,
    });
    const set = res.headers["set-cookie"];
    if (set) {
      const pair = set.split(";")[0]!;
      cookie = pair.endsWith("=") ? "" : pair;
    }
    const nobody = res.status === 204 || res.status === 304;
    return new Response(nobody ? null : res.body, { status: res.status, headers: res.headers });
  }) as typeof fetch;
}
