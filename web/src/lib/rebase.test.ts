import { describe, expect, it } from "vitest";
import type { Layout } from "../api/types";
import { catalog as mockCatalog } from "../mock/catalog";
import { defaultLayout } from "../mock/seed";
import { patchSlot } from "./layout-edit";
import { rebase, same } from "./rebase";
import { addCustomScreen, removeCustomScreen, withOption, withWidget } from "./widgets";

const cat = mockCatalog(Date.parse("2026-11-12T10:00:00Z"));
const base = (): Layout => defaultLayout();
const tiles = (l: Layout) => l.screens?.weather?.regions.tiles;

describe("an open edit, put on the newest layout", () => {
  it("an untouched draft is the newest layout, whatever changed meanwhile", () => {
    const b = base();
    const theirs = patchSlot({ ...b, theme: "night" }, "sky", { dwell: 30 });
    expect(same(rebase(cat, b, b, theirs), theirs)).toBe(true);
  });

  it("keeps what someone else changed elsewhere", () => {
    const b = base();
    const mine = withOption(b, cat, "weather", "tiles", "show", ["wind"]);
    const theirs = withOption(patchSlot({ ...b, theme: "night" }, "sky", { dwell: 30 }), cat, "weather", "now", "feels", false);
    const out = rebase(cat, b, mine, theirs);
    expect(out.theme).toBe("night");
    expect(out.rotation.find((s) => s.screen === "sky")!.dwell).toBe(30);
    expect(tiles(out)).toEqual({ kind: "weather-tiles", options: { show: ["wind"] } });
  });

  it("two options of one widget both land; the same option is the one just chosen", () => {
    const b = base();
    const mine = withOption(b, cat, "weather", "tiles", "show", ["wind"]);
    const theirs = withOption(withOption(b, cat, "weather", "tiles", "show", ["rain"]), cat, "weather", "tiles", "wind", "mph");
    expect(tiles(rebase(cat, b, mine, theirs))).toEqual({ kind: "weather-tiles", options: { show: ["wind"], wind: "mph" } });
  });

  it("an option set back to the layout's is unset there too", () => {
    const b = withOption(base(), cat, "weather", "tiles", "wind", "mph");
    const mine = withOption(b, cat, "weather", "tiles", "wind", null);
    const theirs = withOption(b, cat, "weather", "tiles", "show", ["rain"]);
    expect(tiles(rebase(cat, b, mine, theirs))).toEqual({ kind: "weather-tiles", options: { show: ["rain"] } });
  });

  it("the widget being set was replaced: its options are not forced on the new one", () => {
    const b = base();
    const mine = withOption(b, cat, "weather", "tiles", "show", ["wind"]);
    const theirs = withWidget(b, cat, "weather", "tiles", "date");
    expect(tiles(rebase(cat, b, mine, theirs))).toEqual({ kind: "date", options: {} });
    // Another widget put here is a choice of its own, and it stands.
    const put = withWidget(b, cat, "weather", "tiles", "date");
    expect(tiles(rebase(cat, b, put, withOption(b, cat, "weather", "tiles", "show", ["rain"])))).toEqual({ kind: "date", options: {} });
  });

  it("a screen deleted meanwhile stays deleted", () => {
    const { layout: b, id } = addCustomScreen(base(), cat, "hero-3", "Kitchen");
    const region = Object.keys(b.screens[id]!.regions)[0]!;
    const kind = b.screens[id]!.regions[region]!.kind;
    const mine = { ...b, screens: { ...b.screens, [id]: { regions: { ...b.screens[id]!.regions, [region]: { kind, options: { x: 1 } } } } } };
    const theirs = removeCustomScreen(b, id);
    expect(rebase(cat, b, mine, theirs).screens[id]).toBeUndefined();
  });

  it("the top bar's options merge one by one, and a board's list is one choice", () => {
    const b = { ...base(), bar: { date: true } };
    const mine = { ...b, bar: { date: true, seconds: true }, markets: ["^GSPC"] };
    const theirs = { ...b, bar: { date: false }, money: ["EURUSD=X"] };
    const out = rebase(cat, b, mine, theirs);
    expect(out.bar).toEqual({ date: false, seconds: true });
    expect(out.markets).toEqual(["^GSPC"]);
    expect(out.money).toEqual(["EURUSD=X"]);
  });
});

describe("same", () => {
  it("does not mind the order of keys, and does mind the order of a list", () => {
    expect(same({ a: 1, b: { c: [1, 2], d: null } }, { b: { d: null, c: [1, 2] }, a: 1 })).toBe(true);
    expect(same([1, 2], [2, 1])).toBe(false);
    expect(same({ a: undefined }, {})).toBe(true);
    expect(same({ a: 1 }, { a: 1, b: 2 })).toBe(false);
  });
});
