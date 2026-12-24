import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { WidgetData } from "../api/types";
import type { OptionSpec } from "../api/types";
import { markerHex } from "../components/calendar-feeds";
import { cacheLine, sourceLine, sourceName } from "../components/photo-sources";
import { PHOTOS_WIDGET } from "../mock/search";
import { catalog as mockCatalog } from "../mock/catalog";
import { defaultLayout } from "../mock/seed";
import { checksFrom, feedStatuses, feedsFrom, machinesFrom, photoStatus } from "./live-lists";
import { checkOption, valueChips } from "./widgets";

const fixture = (n: string) => JSON.parse(readFileSync(new URL(`../../../fixtures/live/${n}`, import.meta.url), "utf8")) as WidgetData;

describe("checks and machines from the widgets the screen already gets", () => {
  const widgets = [fixture("homelab-gatus.json"), fixture("cluster.json")];
  it("every Gatus check with its group and whether it is up", () => {
    const c = checksFrom(widgets);
    expect(c.length).toBeGreaterThan(10);
    expect(c.find((x) => x.name === "photos")).toEqual({ id: "tools_photos", name: "photos", group: "tools", up: true });
  });
  it("the Proxmox host, then the nodes", () => {
    expect(machinesFrom(widgets).map((m) => m.name)).toEqual(["pve", "k3s-node-01", "k3s-node-02"]);
  });
  it("nothing when the widget is missing or failed: never a made-up list", () => {
    expect(checksFrom([])).toEqual([]);
    expect(checksFrom(undefined)).toEqual([]);
    expect(machinesFrom([{ id: "cluster", ok: false, updatedAt: "", source: "Prometheus", stale: true, payload: null }])).toEqual([]);
  });
});

describe("calendar feeds from the calendar widget (W17)", () => {
  const cal = JSON.parse(readFileSync(new URL("../../../fixtures/calendar/widget.json", import.meta.url), "utf8")) as WidgetData;
  it("each feed by name and colour, never an address", () => {
    const f = feedStatuses([cal]);
    expect(f.map((x) => [x.name, x.colour, x.stale])).toEqual([
      ["Family", "blue", false],
      ["School", "green", false],
      ["Work", "orange", true],
    ]);
    expect(JSON.stringify(f)).not.toMatch(/https?:|url/i);
    expect(f[2]).toMatchObject({ error: "calendar feed responded 503", skipped: 1, firstOnly: 1 });
  });
  it("a stale calendar makes every feed stale", () => {
    expect(feedStatuses([{ ...cal, stale: true }]).every((f) => f.stale)).toBe(true);
  });
  it("the Agenda's picker lists them, read or stale", () => {
    expect(feedsFrom([cal])).toEqual([
      { id: "Family", name: "Family", group: "", up: true, state: "read" },
      { id: "School", name: "School", group: "", up: true, state: "read" },
      { id: "Work", name: "Work", group: "", up: false, state: "stale" },
    ]);
    expect(feedsFrom([])).toEqual([]);
    expect(feedsFrom([{ ...cal, payload: { items: [] } }])).toEqual([]);
  });
  it("marker swatches are the catalog's, day or night", () => {
    const cat = mockCatalog(Date.parse("2026-10-22T10:00:00Z"));
    expect(cat.markerColours?.length).toBe(8);
    expect(markerHex(cat, "blue", false)).toBe("#4C8DFF");
    expect(markerHex(cat, "blue", true)).toBe("#7393D2");
    expect(markerHex(undefined, "blue", true)).toBe("transparent");
  });
  it("the feeds option: every feed, or some by name, never twice", () => {
    const o: OptionSpec = { key: "feeds", type: "feeds", label: "Feeds", default: null, affects: "self" };
    expect(checkOption(o, null)).toBeNull();
    expect(checkOption(o, ["Work", "Family"])).toBeNull();
    expect(checkOption(o, ["Work", "Work"])).toBe("Already chosen");
    expect(checkOption(o, [""])).toBe("Pick one");
    expect(checkOption(o, "Work")).toBe("Pick one");
  });
  it("the Agenda's options read as words", () => {
    const cat = mockCatalog(Date.parse("2026-10-22T10:00:00Z"));
    const def = cat.widgets.find((w) => w.kind === "agenda")!;
    const ctx = { layout: defaultLayout(), catalog: cat, page: "ahead" };
    expect(valueChips(def, { kind: "agenda", options: {} }, ctx)).toContain("All feeds");
    expect(valueChips(def, { kind: "agenda", options: { feeds: ["Work"] } }, ctx)).toContain("Work");
    expect(valueChips(def, { kind: "agenda", options: { feeds: ["Work", "School"] } }, ctx)).toContain("2 feeds");
  });
});

describe("photo sources from the photos widget (D41)", () => {
  const w = PHOTOS_WIDGET as unknown as WidgetData;
  it("each source by its kind, never an address, a key or a path", () => {
    const p = photoStatus([w])!;
    expect(p.count).toBe(352);
    expect(p.sources.map((s) => [s.kind, s.count, s.stale])).toEqual([
      ["immich", 214, false],
      ["folder", 138, true],
    ]);
    expect(p.sources.map(sourceName)).toEqual(["Immich, 2 albums", "Folder"]);
    expect(JSON.stringify(p)).not.toMatch(/https?:|\/[a-z]+\//i);
  });
  it("a source's line says how many, when it was listed and what it left out", () => {
    const [, folder] = photoStatus([w])!.sources;
    const now = Date.parse("2026-10-22T10:00:00Z");
    expect(sourceLine(folder!, now)).toMatch(/^138 photos, listed /);
    expect(sourceLine(folder!, now)).toContain("3 left out: too big or not readable");
    expect(sourceLine({ ...folder!, listedAt: undefined, skipped: 0 }, now)).toBe("Not listed yet");
  });
  it("the cache in megabytes, of its cap", () => {
    expect(cacheLine(photoStatus([w])!)).toBe("Prepared pictures take 46 MB of 200 MB on the hub. The least recently shown go first.");
  });
  it("no photos widget: no photos, never a made-up source", () => {
    expect(photoStatus([])).toBeNull();
    expect(photoStatus(undefined)).toBeNull();
    expect(photoStatus([{ ...w, payload: { count: 1, sources: [{ kind: "dropbox", count: 1 }] } }])!.sources).toEqual([]);
  });
});
