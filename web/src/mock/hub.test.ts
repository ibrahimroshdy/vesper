/**
 * The mock hub keeps the contract's semantics, so the panel is built and tested against
 * the same rules the real hub enforces: restore writes a new version, the built-in template
 * stays, a stale baseRev is a 409, an invalid layout a 422 with its key.
 */
import { beforeEach, describe, expect, it } from "vitest";
import { createClient, HubError } from "../api/client";
import type { DisplayInfo, EnrolAnswer } from "../api/types";
import { createHub, type Hub, MOCK_TV, mockFetch } from "./hub";
import { defaultLayout, MOCK_PASSWORD } from "./seed";

/** What the browser screen's page reports: its window in device pixels and its pixel ratio. */
function browserDisplay(cssW: number, cssH: number, ratio: number): DisplayInfo {
  return { kind: "browser", mode: { width: cssW * ratio, height: cssH * ratio, refreshHz: 0 }, modes: [], pixelRatio: ratio };
}

let hub: Hub;
let c: ReturnType<typeof createClient>;
let now = Date.parse("2026-11-11T12:00:00Z");

beforeEach(async () => {
  now = Date.parse("2026-11-11T12:00:00Z");
  hub = createHub({ seed: "plain", clock: () => now });
  c = createClient(mockFetch(hub));
  await c.login(MOCK_PASSWORD);
});

const err = (p: Promise<unknown>) => p.then(() => null).catch((e: HubError) => e);

/** The claim code from an enrolment that must still be waiting. */
const codeOf = (a: EnrolAnswer): string => {
  if (a.claimed) throw new Error("expected a waiting screen, got a claimed one");
  return a.code;
};

describe("sign-in", () => {
  it("401 without a session, 204 with one, 401 again after logout", async () => {
    const fresh = createClient(mockFetch(hub));
    expect(await fresh.me()).toBe(false);
    expect((await err(fresh.screens({})))?.status).toBe(401);
    await fresh.login(MOCK_PASSWORD);
    expect(await fresh.me()).toBe(true);
    await fresh.logout();
    expect(await fresh.me()).toBe(false);
  });

  it("a wrong password is 401, and the sixth try in a minute is 429", async () => {
    const fresh = createClient(mockFetch(hub));
    for (let i = 0; i < 5; i++) expect((await err(fresh.login("nope")))?.status).toBe(401);
    expect((await err(fresh.login(MOCK_PASSWORD)))?.status).toBe(429);
    now += 61_000;
    expect(await err(fresh.login(MOCK_PASSWORD))).toBeNull();
  });

  it("503 when no password is configured", async () => {
    const bare = createClient(mockFetch(createHub({ seed: "plain", password: null })));
    expect((await err(bare.login("x")))?.status).toBe(503);
  });

  it("sessions list marks the current one and can be revoked", async () => {
    const other = createClient(mockFetch(hub));
    await other.login(MOCK_PASSWORD);
    const list = await c.sessions();
    expect(list).toHaveLength(2);
    const mine = list.find((s) => s.current)!;
    const theirs = list.find((s) => !s.current)!;
    expect(mine).toBeDefined();
    await c.revokeSession(theirs.id);
    expect(await other.me()).toBe(false);
  });
});

describe("screens: enrol, claim, heartbeat, forget", () => {
  const profile = { width: 1280, height: 800, depth: "rgb" as const, refreshSecs: 1, animated: false };

  it("enrol is idempotent per key, and codes avoid I, O, 0 and 1", async () => {
    const a = await c.enrol("key-a", { key: "key-a", profile, version: "browser" });
    const again = await c.enrol("key-a", { key: "key-a", profile, version: "browser" });
    const b = await c.enrol("key-b", { key: "key-b", profile, version: "browser" });
    expect(codeOf(again)).toBe(codeOf(a));
    expect(codeOf(b)).not.toBe(codeOf(a));
    expect(codeOf(a)).toMatch(/^[A-HJ-NP-Z2-9]{6}$/);
  });

  it("a claimed key enrolling again is told so, with no code", async () => {
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "browser" }));
    await c.claim({ code, name: "Kitchen", layout: "living-room" });
    expect(await c.enrol("k", { key: "k", profile, version: "browser" })).toEqual({ claimed: true });
  });

  it("pending until claimed, then the layout; forget revokes the key", async () => {
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "browser" }));
    expect(await c.screenState("k")).toEqual({ kind: "pending", code });
    expect((await c.screens({})).pending.map((p) => p.code)).toContain(code);

    const screen = await c.claim({ code, name: "Kitchen", layout: "living-room" });
    expect(screen).toMatchObject({ slug: "kitchen", name: "Kitchen", layout: { slug: "living-room" } });
    const st = await c.screenState("k");
    expect(st.kind).toBe("claimed");
    if (st.kind === "claimed") expect(st.state.screen.name).toBe("Kitchen");
    expect((await c.screens({})).pending).toEqual([]);

    await c.heartbeat("k", { version: "browser", page: "sky", rev: 1, width: 1280, height: 800, uptimeSecs: 5 });
    expect(await c.screen("kitchen")).toMatchObject({ online: true, page: "sky", rev: 1 });
    now += 91_000;
    expect((await c.screen("kitchen")).online).toBe(false);

    await c.forgetScreen("kitchen");
    expect(await c.screenState("k")).toEqual({ kind: "forgotten" });
  });

  it("what a screen reads about its display comes with it from enrolment and each heartbeat", async () => {
    const display = browserDisplay(1440, 900, 2);
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "browser", display }));
    expect((await c.screens({})).pending.find((p) => p.code === code)?.display).toEqual(display);
    const w = await c.claim({ code, name: "Kitchen", layout: "living-room" });
    expect(w.display).toEqual(display);
    const bigger = browserDisplay(1920, 1080, 2);
    await c.heartbeat("k", { version: "browser", page: "sky", rev: 1, width: 3840, height: 2160, uptimeSecs: 5, display: bigger });
    expect((await c.screen("kitchen")).display).toEqual(bigger);
    await c.heartbeat("k", { version: "browser", page: "sky", rev: 1, width: 3840, height: 2160, uptimeSecs: 6 });
    expect((await c.screen("kitchen")).display, "an older screen's beat keeps the last report").toEqual(bigger);
  });

  it("display settings merge key by key, are checked with dotted keys, and reach the screen", async () => {
    const tv = { ...MOCK_TV };
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "0.5.0", display: tv }));
    await c.claim({ code, name: "Kitchen", layout: "living-room" });
    expect((await c.screen("kitchen")).displaySettings).toEqual({ mode: null, rotate: 0, edges: { top: 0, right: 0, bottom: 0, left: 0 }, textScale: 100 });
    await c.patchScreen("kitchen", { display: { edges: { left: 2.5 }, textScale: 130 } });
    const w = await c.patchScreen("kitchen", { display: { rotate: 180, edges: { top: 1 } } });
    expect(w.displaySettings).toEqual({ mode: null, rotate: 180, edges: { top: 1, right: 0, bottom: 0, left: 2.5 }, textScale: 130 });
    for (const [display, key] of [
      [{ edges: { left: 10.5 } }, "display.edges.left"],
      [{ edges: { top: 1.25 } }, "display.edges.top"],
      [{ rotate: 90 }, "display.rotate"],
      [{ textScale: 120 }, "display.textScale"],
      [{ mode: { width: 2560, height: 1440, refreshHz: 60 } }, "display.mode"],
    ] as const) {
      const e = await err(c.patchScreen("kitchen", { name: "Renamed", display: display as never }));
      expect(e?.status).toBe(422);
      expect(e?.key, JSON.stringify(display)).toBe(key);
    }
    expect((await c.screen("kitchen")).name).toBe("Kitchen");
    const st = await c.screenState("k");
    if (st.kind === "claimed") expect(st.state.displaySettings?.textScale).toBe(130);
  });

  it("a browser screen's picture size is its own, off the wire at its default, as on the hub", async () => {
    const code = codeOf(await c.enrol("b", { key: "b", profile, version: "v0.1.0", display: browserDisplay(1920, 1080, 1) }));
    await c.claim({ code, name: "Hall", layout: "living-room" });
    expect((await c.patchScreen("hall", { display: { renderSize: "half" } })).displaySettings.renderSize).toBe("half");
    expect((await c.patchScreen("hall", { display: { renderSize: "match" } })).displaySettings).not.toHaveProperty("renderSize");
    expect((await err(c.patchScreen("hall", { display: { renderSize: "4k" as never } })))?.key).toBe("display.renderSize");
    // An installed screen draws its own pictures: "match" is all it takes.
    const tv = codeOf(await c.enrol("k", { key: "k", profile, version: "0.5.0", display: { ...MOCK_TV } }));
    await c.claim({ code: tv, name: "Kitchen", layout: "living-room" });
    expect((await err(c.patchScreen("kitchen", { display: { renderSize: "half" } })))?.key).toBe("display.renderSize");
    expect((await c.patchScreen("kitchen", { display: { renderSize: "match" } })).displaySettings).not.toHaveProperty("renderSize");
  });

  it("calibration lasts five minutes or until it is ended", async () => {
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "0.5.0", display: MOCK_TV }));
    await c.claim({ code, name: "Kitchen", layout: "living-room" });
    const w = await c.calibrate("kitchen");
    expect(Date.parse(w.calibrateUntil!) - now).toBe(300_000);
    const st = await c.screenState("k");
    if (st.kind === "claimed") expect(st.state.calibrateUntil).toBe(w.calibrateUntil);
    expect((await c.stopCalibrate("kitchen")).calibrateUntil).toBeUndefined();
    await c.calibrate("kitchen");
    now += 301_000;
    expect((await c.screen("kitchen")).calibrateUntil).toBeUndefined();
  });

  it("a wrong claim code is a 404 with plain words", async () => {
    const e = await err(c.claim({ code: "ZZZZZZ", name: "X", layout: "living-room" }));
    expect(e?.status).toBe(404);
    expect(e?.message).toMatch(/code/i);
  });

  it("identify lasts ten seconds", async () => {
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "browser" }));
    await c.claim({ code, name: "Desk", layout: "living-room" });
    await c.identify("desk");
    const st = await c.screenState("k");
    expect(st.kind === "claimed" && st.state.identifyUntil).toBe(new Date(now + 10_000).toISOString());
  });

  it("a waiting screen is sent its claim card as its frame, as the real hub does", async () => {
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "browser" }));
    const f = await c.frame("k", null);
    expect(f.changed).toBe(true);
    if (!f.changed) return;
    const svg = await f.blob.text();
    expect(svg).toContain(code);
    expect(svg).toContain("CLAIM THIS SCREEN");
    expect(svg).toContain("Mock");
    expect(await c.frame("k", f.etag)).toEqual({ changed: false });
  });

  it("frames carry an ETag and answer 304 when nothing moved", async () => {
    const code = codeOf(await c.enrol("k", { key: "k", profile, version: "browser" }));
    await c.claim({ code, name: "Desk", layout: "living-room" });
    const first = await c.frame("k", null);
    expect(first.changed).toBe(true);
    const etag = first.changed ? first.etag : null;
    expect(await c.frame("k", etag)).toEqual({ changed: false });
    now += 1_000;
    expect((await c.frame("k", etag)).changed).toBe(true);
  });

  it("search and status filter the list, in pages of the contract's size", async () => {
    for (const n of ["Kitchen", "Hall", "Desk"]) {
      const key = `k-${n}`;
      const code = codeOf(await c.enrol(key, { key, profile, version: "browser" }));
      await c.claim({ code, name: n, layout: "living-room" });
    }
    expect((await c.screens({ q: "kit" })).items.map((w) => w.name)).toEqual(["Kitchen"]);
    expect((await c.screens({ status: "offline" })).items.map((w) => w.name).sort()).toEqual([
      "Desk",
      "Hall",
      "Kitchen",
    ]);
    expect((await c.screens({ status: "online" })).items.map((w) => w.name)).toEqual(["Living room"]);
  });
});

describe("layouts and versions", () => {
  it("a save writes a version, bumps the rev and says how many screens took it", async () => {
    const d = await c.layout("living-room");
    expect(d.rev).toBe(1);
    const next = structuredClone(d.layout);
    next.theme = "night";
    const ans = await c.saveLayout("living-room", { layout: next, baseRev: 1 });
    expect(ans).toMatchObject({ rev: 2, appliedTo: 1 });
    const v = await c.versions({ layout: "living-room" });
    expect(v.items[0]).toMatchObject({ rev: 2, summary: "Theme pinned to night" });
    expect(v.total).toBe(2);
  });

  it("a stale baseRev is a 409", async () => {
    const d = await c.layout("living-room");
    await c.saveLayout("living-room", { layout: d.layout, baseRev: 1 });
    expect((await err(c.saveLayout("living-room", { layout: d.layout, baseRev: 1 })))?.status).toBe(409);
  });

  it("an invalid layout is a 422 that names the key inside the body, as the hub does (layout.<key>)", async () => {
    const d = await c.layout("living-room");
    const bad = structuredClone(d.layout);
    bad.rotation[3]!.dwell = 61;
    const e = await err(c.saveLayout("living-room", { layout: bad, baseRev: 1 }));
    expect(e).toMatchObject({ status: 422, key: "layout.rotation[3].dwell" });
    const none = structuredClone(d.layout);
    for (const s of none.rotation) s.enabled = false;
    expect(await err(c.saveLayout("living-room", { layout: none, baseRev: 1 }))).toMatchObject({
      key: "layout.rotation",
    });
    const homelab = structuredClone(d.layout);
    homelab.rotation[1]!.colour = "pink";
    expect(await err(c.saveLayout("living-room", { layout: homelab, baseRev: 1 }))).toMatchObject({
      key: "layout.rotation[1].colour",
    });
    const zone = structuredClone(d.layout);
    zone.zones.strip = ["Mars/Olympus"];
    expect(await err(c.saveLayout("living-room", { layout: zone, baseRev: 1 }))).toMatchObject({
      key: "layout.zones.strip[0]",
    });
    const ticker = structuredClone(d.layout);
    ticker.money = ["GC=F", "two words"];
    expect(await err(c.saveLayout("living-room", { layout: ticker, baseRev: 1 }))).toMatchObject({
      key: "layout.money[1]",
    });
  });

  it("restore writes the old content as a new version", async () => {
    const d = await c.layout("living-room");
    const next = structuredClone(d.layout);
    next.theme = "deep";
    await c.saveLayout("living-room", { layout: next, baseRev: 1 });
    const v1 = (await c.versions({ layout: "living-room" })).items.find((v) => v.rev === 1)!;
    const ans = await c.restore(v1.id);
    expect(ans.rev).toBe(3);
    expect((await c.layout("living-room")).layout.theme).toBe("auto");
    expect((await c.versions({ layout: "living-room" })).total).toBe(3);
  });

  it("names are free text, slugs stable on rename and unique", async () => {
    const a = await c.createLayout({ name: "Kitchen" });
    const b = await c.createLayout({ name: "Kitchen" });
    expect([a.slug, b.slug]).toEqual(["kitchen", "kitchen-2"]);
    const renamed = await c.renameLayout("kitchen", "Mum's screen");
    expect(renamed).toMatchObject({ slug: "kitchen", name: "Mum's screen" });
  });

  it("a layout a screen uses cannot be deleted", async () => {
    expect((await err(c.deleteLayout("living-room")))?.status).toBe(409);
    await c.createLayout({ name: "Spare" });
    await c.deleteLayout("spare");
    expect((await c.layouts({})).items.map((l) => l.slug)).toEqual(["living-room"]);
  });

  it("new layouts start from a template, a layout or a version", async () => {
    const t = (await c.templates())[0]!;
    const fromT = await c.createLayout({ name: "A", from: { template: t.id } });
    expect(fromT.layout).toEqual(defaultLayout());
    const fromL = await c.createLayout({ name: "B", from: { layout: "living-room" } });
    expect(fromL.rev).toBe(1);
  });
});

describe("snapshots and templates", () => {
  it("a snapshot names a version and shows in the history", async () => {
    const v = (await c.versions({ layout: "living-room" })).items[0]!;
    const s = await c.snapshot(v.id, "Ramadan");
    expect(s).toMatchObject({ name: "Ramadan", versionId: v.id });
    expect((await c.versions({ kind: "snapshot" })).items[0]).toMatchObject({ snapshot: "Ramadan" });
    await c.renameSnapshot(s.id, "Eid");
    expect((await c.snapshots())[0]!.name).toBe("Eid");
    await c.deleteSnapshot(s.id);
    expect(await c.snapshots()).toEqual([]);
  });

  it("the built-in template is listed first and cannot be renamed or deleted", async () => {
    await c.createTemplate({ name: "Calm", from: { layout: "living-room" } });
    const list = await c.templates();
    expect(list[0]).toMatchObject({ slug: "vesper-default", builtin: true });
    expect(list[1]).toMatchObject({ name: "Calm", builtin: false });
    expect((await err(c.renameTemplate(list[0]!.id, "Mine")))?.status).toBe(403);
    expect((await err(c.deleteTemplate(list[0]!.id)))?.status).toBe(403);
    await c.deleteTemplate(list[1]!.id);
    expect(await c.templates()).toHaveLength(1);
  });

  it("applying a template writes a new version of the layout", async () => {
    const d = await c.layout("living-room");
    const next = structuredClone(d.layout);
    next.theme = "day";
    await c.saveLayout("living-room", { layout: next, baseRev: 1 });
    const t = (await c.templates())[0]!;
    const ans = await c.applyTemplate(t.id, "living-room");
    expect(ans.rev).toBe(3);
    expect((await c.layout("living-room")).layout.theme).toBe("auto");
  });
});

describe("catalog, export and import", () => {
  it("the catalog lists real IANA zones and every poster", async () => {
    const cat = await c.catalog();
    expect(cat.zones).toContain("Africa/Cairo");
    expect(cat.posters.map((p) => p.id)).toEqual([
      "yellow",
      "amber",
      "red",
      "blue",
      "sky",
      "pink",
      "green",
      "paper",
    ]);
    expect(cat.posters[0]).toEqual({ id: "yellow", day: "#FFD400", night: "#7A4F00" });
  });

  it("the export downloads under the hub's name, not the nightly backup's", async () => {
    const f = await c.exportFile();
    expect(f.name).toMatch(/^vesper-export-\d{4}-\d{2}-\d{2}\.yaml$/);
    expect(f.text).toContain("Living room");
  });

  it("export then import merges by name", async () => {
    const yaml = await c.exportYaml();
    expect(yaml).toContain("Living room");
    const fresh = createHub({ seed: "empty" });
    const f = createClient(mockFetch(fresh));
    await f.login(MOCK_PASSWORD);
    expect(await f.importYaml(yaml)).toEqual({
      layouts: 1,
      snapshots: 0,
      templates: 0,
      layoutsCreated: 1,
      layoutsUpdated: 0,
      snapshotsAdded: 0,
      templatesCreated: 0,
      templatesUpdated: 0,
    });
    expect((await f.layouts({})).items.map((l) => l.name)).toEqual(["Living room"]);
    // The same file again changes nothing, as on the hub.
    expect(await f.importYaml(yaml)).toMatchObject({ layouts: 0, layoutsUpdated: 0 });
  });

  it("an import with one bad layout changes nothing", async () => {
    const e = await err(c.importYaml("layouts:\n  - name: X\n    layout: { rotation: [] }\n"));
    expect(e?.status).toBe(422);
    expect((await c.layouts({})).total).toBe(1);
  });
});

/* ---------- v2: catalog, search, changed areas, widget validation (plan C1 to C6) ---------- */

import { OPTION_TYPES, SIZES } from "../api/types";
import { parseChanged } from "../lib/changed";
import { checkOption, withOption, withWidget } from "../lib/widgets";

describe("v2 catalog", () => {
  it("has today's eight pages on templates, and the three new templates", async () => {
    const cat = await c.catalog();
    expect(cat.pages.map((s) => s.id)).toEqual(["now", "homelab", "world", "sky", "weather", "markets", "money", "ahead"]);
    for (const t of ["hero", "hero-3", "grid-2x2"]) expect(cat.templates.some((x) => x.id === t), t).toBe(true);
  });
  it("every region sits on the 1280 by 800 canvas, and every page's default widget fits its region", async () => {
    const cat = await c.catalog();
    for (const t of cat.templates)
      for (const r of t.regions) {
        expect(SIZES).toContain(r.size);
        expect(r.x >= 0 && r.y >= 72 && r.x + r.w <= 1280 && r.y + r.h <= 744, `${t.id}.${r.id}`).toBe(true);
      }
    for (const s of cat.pages) {
      const t = cat.templates.find((x) => x.id === s.template)!;
      for (const r of t.regions) {
        const w = cat.widgets.find((x) => x.kind === s.regions[r.id]!.kind)!;
        expect(w.sizes, `${s.id}.${r.id}`).toContain(r.size);
      }
    }
  });
  it("every widget of the spec's A3 table, the photo and the top bar, every option typed, every default valid", async () => {
    const cat = await c.catalog();
    expect(cat.widgets.map((w) => w.kind).sort()).toEqual(
      ["clock", "date", "sun-bar", "weather-now", "weather-tiles", "weather-24h", "next-prayer", "prayer-list", "sun-arc", "moon", "world-map", "city-clocks", "homelab-status", "machines", "needs-a-look", "service-checks", "ticker", "ticker-board", "events", "countdown", "agenda", "photo", "top-bar"].sort(),
    );
    for (const w of cat.widgets)
      for (const o of w.options) {
        expect(OPTION_TYPES, `${w.kind}.${o.key}`).toContain(o.type);
        expect(o.label.split(" ").length, o.label).toBeLessThanOrEqual(2);
        expect(checkOption(o, o.default), `${w.kind}.${o.key}`).toBeNull();
      }
  });
});

describe("v2 search", () => {
  it("places: from two letters, names that start with it first, real zones", async () => {
    expect(await c.searchPlace("l")).toEqual([]);
    const hits = await c.searchPlace("lon");
    expect(hits.slice(0, 3).map((p) => `${p.name}, ${p.country}`)).toEqual(["London, United Kingdom", "London, Canada", "Londrina, Brazil"]);
    expect(hits[0]!.zone).toBe("Europe/London");
    expect((await c.searchPlace("sao"))[0]!.name).toBe("São Paulo");
  });
  it("symbols: by group, by words, with the quote cache's reading and its time and source", async () => {
    const us = await c.searchSymbol("", "us");
    expect(us.map((s) => s.name)).toContain("S&P 500");
    expect(us.every((s) => s.group === "us")).toBe(true);
    const gold = await c.searchSymbol("gold");
    expect(gold[0]).toMatchObject({ symbol: "GC=F", group: "metals" });
    expect(gold[0]!.quote).toMatchObject({ source: "Yahoo Finance" });
    expect(Date.parse(gold[0]!.quote!.at)).toBeGreaterThan(0);
  });
  it("symbols are the hub's own catalogue, ranked as the hub ranks them", async () => {
    // symbols.yaml has 38; an exact symbol first, then names and symbols that start with the words.
    expect((await c.searchSymbol("")).length).toBe(38);
    expect((await c.searchSymbol("^GSPC"))[0]).toMatchObject({ symbol: "^GSPC", name: "S&P 500", kind: "Index", exchange: "New York" });
    expect((await c.searchSymbol("nasdaq")).map((s) => s.symbol).slice(0, 2)).toEqual(["^IXIC", "^NDX"]);
    expect((await c.searchSymbol("AAPL"))[0]).toMatchObject({ name: "Apple", quote: null });
    expect(await err(c.searchSymbol("", "bogus" as never))).toMatchObject({ status: 422, key: "group" });
  });
  it("the screen's widgets route serves the homelab and cluster captures, a calendar and the photos, with no sign-in", async () => {
    const fresh = createClient(mockFetch(hub));
    const w = await fresh.widgets();
    expect(w.map((x) => x.id)).toEqual(["homelab", "cluster", "calendar", "photos"]);
    expect(w[0]).toMatchObject({ ok: true, source: "Gatus" });
  });
  it("place search answers at most 10", async () => {
    expect((await c.searchPlace("an")).length).toBeLessThanOrEqual(10);
  });
});

describe("v2 changed areas", () => {
  it("a preview against `before` names the region that changed, in design units", async () => {
    const cat = await c.catalog();
    const d = await c.layout("living-room");
    const next = withOption(d.layout, cat, "weather", "tiles", "show", ["humidity", "wind", "hilo"]);
    const r = await c.previewChanged("living-room", next, { page: "weather", before: d.rev });
    expect(r.changed).toEqual([{ x: 672, y: 88, w: 588, h: 440 }]);
    const same = await c.previewChanged("living-room", d.layout, { page: "weather", before: d.rev });
    expect(same.changed).toEqual([]);
  });
  it("a new colour changes the whole picture", async () => {
    const d = await c.layout("living-room");
    const next = structuredClone(d.layout);
    next.rotation.find((s) => s.page === "weather")!.colour = "pink";
    const r = await c.previewChanged("living-room", next, { page: "weather", before: d.rev });
    expect(r.changed).toEqual([{ x: 0, y: 0, w: 1280, h: 800 }]);
  });
  it("a version's changes against the one before it, with the page and the previous id", async () => {
    const cat = await c.catalog();
    const d = await c.layout("living-room");
    await c.saveLayout("living-room", { layout: withWidget(d.layout, cat, "weather", "tiles", "date"), baseRev: d.rev });
    const list = await c.versions({ layout: "living-room" });
    const ans = await c.versionChanged(list.items[0]!.id);
    expect(ans).toEqual({ rects: [{ x: 672, y: 88, w: 588, h: 440 }], page: "weather", before: list.items[1]!.id });
    expect(list.items[0]!.summary).toBe("WEATHER: Date in place of Tiles");
    const first = await c.versionChanged(list.items[1]!.id);
    expect(first).toMatchObject({ rects: [], before: null });
  });
  it("parses what it sends", () => {
    expect(parseChanged("672,88,588,440")).toEqual([{ x: 672, y: 88, w: 588, h: 440 }]);
  });
});

describe("v2 validation", () => {
  it("a v1 layout is still accepted, and reads back with the v2 defaults", async () => {
    const d = await c.layout("living-room");
    const v1 = structuredClone(d.layout) as unknown as Record<string, unknown>;
    for (const k of ["units", "home", "pages", "custom"]) delete v1[k];
    await c.saveLayout("living-room", { layout: v1 as never, baseRev: d.rev });
    const back = await c.layout("living-room");
    expect(back.layout).toMatchObject({ units: { wind: "kmh", rain: "mm" }, home: null, pages: {}, custom: [] });
  });
  it("a bad option names its dotted key", async () => {
    const d = await c.layout("living-room");
    const bad = structuredClone(d.layout);
    bad.pages = { weather: { regions: { tiles: { kind: "weather-tiles", options: { show: ["humidity", "wind", "snow"] } } } } };
    expect(await err(c.saveLayout("living-room", { layout: bad, baseRev: d.rev }))).toMatchObject({
      status: 422,
      key: "layout.pages.weather.regions.tiles.options.show[2]",
    });
  });
  it("a widget that does not fit its region is refused at its kind", async () => {
    const d = await c.layout("living-room");
    const bad = structuredClone(d.layout);
    bad.pages = { weather: { regions: { hours: { kind: "clock", options: {} } } } };
    expect(await err(c.saveLayout("living-room", { layout: bad, baseRev: d.rev }))).toMatchObject({
      key: "layout.pages.weather.regions.hours.kind",
    });
  });
  it("a weather widget has no place of its own: the layout's place is the screen's (W1)", async () => {
    const d = await c.layout("living-room");
    const bad = structuredClone(d.layout);
    const london = { name: "London", country: "United Kingdom", admin: "England", lat: 51.5, lon: -0.1, zone: "Europe/London" };
    bad.pages = { weather: { regions: { now: { kind: "weather-now", options: { place: london } } } } };
    expect(await err(c.saveLayout("living-room", { layout: bad, baseRev: d.rev }))).toMatchObject({
      status: 422,
      key: "layout.pages.weather.regions.now.options.place",
    });
    const good = { ...structuredClone(d.layout), home: london, zones: { ...d.layout.zones, home: london.zone } };
    expect(await err(c.saveLayout("living-room", { layout: good, baseRev: d.rev }))).toBeNull();
  });
  it("a custom page in the rotation must be one of the layout's own", async () => {
    const d = await c.layout("living-room");
    const bad = structuredClone(d.layout);
    bad.rotation.push({ page: "custom-1", enabled: true, dwell: 14, colour: null });
    expect(await err(c.saveLayout("living-room", { layout: bad, baseRev: d.rev }))).toMatchObject({ key: "layout.rotation[8].page" });
    bad.custom = [{ id: "custom-1", name: "Kitchen", template: "hero-3" }];
    expect(await err(c.saveLayout("living-room", { layout: bad, baseRev: d.rev }))).toBeNull();
  });
});

describe("health", () => {
  it("says the version with no session", async () => {
    expect(await createClient(mockFetch(hub)).health()).toEqual({ ok: true, version: "v0.0.0", sha: "mock" });
  });
});

describe("messages (D39), as the hub keeps them", () => {
  const profile = { width: 1280, height: 800, depth: "rgb" as const, refreshSecs: 1, animated: false };
  async function screen(key: string, name: string) {
    const code = codeOf(await c.enrol(key, { key, profile, version: "browser" }));
    return c.claim({ code, name, layout: "living-room" });
  }
  const widgetsOf = async (key: string) => {
    const r = await mockFetch(hub)("/api/v1/widgets", { headers: { authorization: `Bearer ${key}` } });
    const all = (await r.json()) as { id: string; payload: { items: { text: string }[]; heldSecs: number } }[];
    return all.find((w) => w.id === "messages");
  };

  it("send, list newest first, end one, end all", async () => {
    const a = await c.sendMessage({ text: "  Dinner's\nready ", title: "Kitchen" });
    expect(a).toMatchObject({ text: "Dinner's ready", title: "Kitchen", everyScreen: true, sender: "panel" });
    expect(Date.parse(a.until) - Date.parse(a.since)).toBe(60_000);
    now += 1_000;
    const b = await c.sendMessage({ text: "Bins out", seconds: 300 });
    expect((await c.messages()).map((m) => m.text)).toEqual(["Bins out", "Dinner's ready"]);
    await c.endMessage(a.id);
    expect((await c.messages()).map((m) => m.id)).toEqual([b.id]);
    expect((await err(c.endMessage(a.id)))?.status).toBe(404);
    await c.sendMessage({ text: "One more" });
    expect(await c.endMessages()).toEqual({ ended: 2 });
    expect(await c.messages()).toEqual([]);
  });

  it("every limit is a 422 naming the field, as on the hub", async () => {
    await screen("k", "Kitchen");
    const cases: [Parameters<typeof c.sendMessage>[0], string][] = [
      [{ text: "  " }, "text"],
      [{ text: "a".repeat(141) }, "text"],
      [{ text: "Door open \u{1F6AA}" }, "text"],
      [{ text: "zero​width" }, "text"],
      [{ text: "Hi", title: "T".repeat(33) }, "title"],
      [{ text: "Hi", seconds: 4 }, "seconds"],
      [{ text: "Hi", seconds: 43_201 }, "seconds"],
      [{ text: "Hi", screens: ["kitchen", "garage"] }, "screens[1]"],
    ];
    for (const [body, key] of cases) {
      const e = await err(c.sendMessage(body));
      expect(e?.status, JSON.stringify(body)).toBe(422);
      expect(e?.key, JSON.stringify(body)).toBe(key);
    }
    expect((await err(c.sendMessage({ text: "Hi", screens: ["garage"] })))?.message).toContain('"garage"');
    expect((await err(c.sendMessage({ text: "Door \u{1F6AA}" })))?.message).toContain("\u{1F6AA}");
    // At the limits it goes; a screen by name, slug or id.
    await c.sendMessage({ text: "a".repeat(140), title: "T".repeat(32), seconds: 5 });
    const w = (await c.screens({})).items.find((x) => x.slug === "kitchen")!;
    for (const t of ["Kitchen", "kitchen", w.id]) expect((await c.sendMessage({ text: "Hi", screens: [t] })).screens).toEqual([{ slug: "kitchen", name: "Kitchen" }]);
  });

  it("past twenty, the oldest ends and the answer says which", async () => {
    const first = await c.sendMessage({ text: "n0", seconds: 3600 });
    for (let i = 1; i < 20; i++) {
      now += 1_000;
      await c.sendMessage({ text: `n${i}`, seconds: 3600 });
    }
    now += 1_000;
    const last = await c.sendMessage({ text: "newest", seconds: 3600 });
    expect(last.ended).toEqual([first.id]);
    expect(await c.messages()).toHaveLength(20);
  });

  it("a screen gets only its messages, ends them on time, and counts the time held", async () => {
    await screen("k1", "Kitchen");
    await screen("k2", "Hall");
    await c.sendMessage({ text: "Hall only", screens: ["hall"], seconds: 30 });
    expect((await widgetsOf("k2"))?.payload.items.map((i) => i.text)).toEqual(["Hall only"]);
    expect((await widgetsOf("k1"))?.payload.items).toEqual([]);
    const hall = await c.screen("hall");
    expect(hall.hold?.since).toBeTruthy();
    expect(hall.hold?.until).toBeTruthy();
    now += 30_000;
    expect(await c.messages()).toEqual([]);
    expect((await widgetsOf("k2"))?.payload).toMatchObject({ items: [], heldSecs: 30 });
    expect((await c.screen("hall")).hold).toEqual({ secs: 30 });
    expect((await c.screen("kitchen")).hold).toEqual({ secs: 0 });
  });

  it("the frame and the mirror show the newest with +N more, and the tag changes", async () => {
    await screen("k", "Desk");
    const before = await c.frame("k", null);
    const tag = before.changed ? before.etag : null;
    await c.sendMessage({ text: "First" });
    await c.sendMessage({ text: "Second", title: "Hello" });
    const f = await c.frame("k", tag);
    expect(f.changed).toBe(true);
    const svg = f.changed ? await f.blob.text() : "";
    expect(svg).toContain("Second");
    expect(svg).toContain("HELLO");
    expect(svg).toContain("+1 MORE");
    expect(svg).not.toContain(">First<");
    const mirror = await (await c.mirror("desk")).text();
    expect(mirror).toContain("Second");
    // One page's picture is that page, never the message.
    expect(await (await c.mirror("desk", "now")).text()).not.toContain("Second");
    await c.endMessages();
    const after = await c.frame("k", f.changed ? f.etag : null);
    expect(after.changed).toBe(true);
    expect(after.changed ? await after.blob.text() : "").not.toContain("Second");
  });

  it("forgetting a screen takes the messages that named only it", async () => {
    await screen("k1", "Kitchen");
    await screen("k2", "Hall");
    await c.sendMessage({ text: "Kitchen only", screens: ["kitchen"] });
    await c.sendMessage({ text: "Both", screens: ["kitchen", "hall"] });
    await c.forgetScreen("kitchen");
    const left = await c.messages();
    expect(left.map((m) => m.text)).toEqual(["Both"]);
    expect(left[0]!.screens).toEqual([{ slug: "hall", name: "Hall" }]);
  });

  it("without a session, nothing", async () => {
    const anon = createClient(mockFetch(hub));
    expect((await err(anon.messages()))?.status).toBe(401);
  });
});
