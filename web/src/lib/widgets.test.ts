import { describe, expect, it } from "vitest";
import type { Layout, OptionSpec, WidgetSpec } from "../api/types";
import { catalog as mockCatalog, WIDGETS } from "../mock/catalog";
import { defaultLayout } from "../mock/seed";
import {
  addCustomScreen,
  checkOption,
  listFallback,
  optionValue,
  valueOn,
  removeCustomScreen,
  resolveScreen,
  screenPosters,
  screenTitle,
  valueChips,
  widgetsFitting,
  withOption,
  withWidget,
} from "./widgets";

const cat = mockCatalog(Date.parse("2026-11-12T10:00:00Z"));
const base = (): Layout => defaultLayout();
const opt = (kind: string, key: string): OptionSpec => WIDGETS.find((w) => w.kind === kind)!.options.find((o) => o.key === key)!;

describe("a screen is a template with a widget in each region", () => {
  it("a layout that says nothing about a screen gets the catalog's widgets", () => {
    const l = base();
    l.screens = {};
    const r = resolveScreen(l, cat, "weather")!;
    expect(r.template.id).toBe("weather");
    expect(r.regions.map((x) => [x.number, x.region.id, x.spec.kind])).toEqual([
      [1, "now", "weather-now"],
      [2, "tiles", "weather-tiles"],
      [3, "hours", "weather-24h"],
    ]);
  });
  it("the layout's own widget wins, region by region", () => {
    const l = base();
    l.screens = { weather: { regions: { tiles: { kind: "date", options: {} } } } };
    const r = resolveScreen(l, cat, "weather")!;
    expect(r.regions.map((x) => x.spec.kind)).toEqual(["weather-now", "date", "weather-24h"]);
  });
  it("a custom screen uses its own template", () => {
    const { layout, id } = addCustomScreen(base(), cat, "hero-3", "Kitchen");
    const r = resolveScreen(layout, cat, id)!;
    expect(r.custom).toBe(true);
    expect(r.template.id).toBe("hero-3");
    expect(r.regions).toHaveLength(4);
    expect(screenTitle(layout, cat, id)).toBe("Kitchen");
    expect(screenTitle(layout, cat, "weather")).toBe("WEATHER");
  });
  it("an unknown screen is none", () => {
    expect(resolveScreen(base(), cat, "nope")).toBeNull();
  });
});

describe("options", () => {
  const tiles: WidgetSpec = { kind: "weather-tiles", options: {} };
  it("a missing option is the widget's default", () => {
    expect(optionValue(opt("weather-tiles", "show"), tiles)).toEqual(["humidity", "wind", "rain", "hilo"]);
    expect(optionValue(opt("weather-tiles", "show"), { kind: "weather-tiles", options: { show: ["wind"] } })).toEqual(["wind"]);
  });
  it("setting one writes that region's widget and leaves the rest of the layout alone", () => {
    const l = base();
    const next = withOption(l, cat, "weather", "tiles", "show", ["humidity", "wind", "hilo"]);
    expect(next.screens.weather!.regions.tiles).toEqual({ kind: "weather-tiles", options: { show: ["humidity", "wind", "hilo"] } });
    expect(next.screens.weather!.regions.now).toBeUndefined();
    expect(l.screens.weather?.regions.tiles).toBeUndefined();
    expect(next.rotation).toBe(l.rotation);
  });
  it("an unset list option that falls back to the layout's own list (C1) writes that list", () => {
    const l = base();
    expect(listFallback(l, "markets", opt("ticker-board", "symbols"))).toEqual(l.markets);
    const next = withOption(l, cat, "markets", "board", "symbols", ["^GSPC"]);
    expect(next.markets).toEqual(["^GSPC"]);
    expect(next.screens.markets).toBeUndefined();
    expect(listFallback(l, "weather", opt("weather-tiles", "show"))).toBeUndefined();
  });
  it("an option that inherits reads the layout until it is set, and null sets it back", () => {
    const wind = opt("weather-tiles", "wind");
    expect(wind.inherit).toBe("units.wind");
    const l = base();
    l.units = { wind: "mph", rain: "mm" };
    expect(valueOn(l, "weather", wind, { kind: "weather-tiles", options: {} })).toBe("mph");
    const set = withOption(l, cat, "weather", "tiles", "wind", "kmh");
    expect(set.screens.weather!.regions.tiles!.options).toEqual({ wind: "kmh" });
    const back = withOption(set, cat, "weather", "tiles", "wind", null);
    expect(back.screens.weather!.regions.tiles!.options).toEqual({});
    expect(checkOption(wind, null)).toBeNull();
    expect(checkOption(opt("weather-tiles", "show"), null)).toBe("Pick one");
  });
  it("swapping a widget keeps only widgets that fit the region's size", () => {
    const l = base();
    const next = withWidget(l, cat, "weather", "tiles", "clock");
    expect(next.screens.weather!.regions.tiles).toEqual({ kind: "clock", options: {} });
    expect(() => withWidget(l, cat, "weather", "hours", "clock")).toThrow(/does not fit/);
    expect(widgetsFitting(cat, "strip").map((w) => w.kind)).toContain("sun-bar");
    expect(widgetsFitting(cat, "strip").map((w) => w.kind)).not.toContain("clock");
  });
  it("every option default passes its own check", () => {
    for (const w of WIDGETS) for (const o of w.options) expect(checkOption(o, o.default), `${w.kind}.${o.key}`).toBeNull();
  });
  it("a value that breaks a rule says so in three words or fewer", () => {
    expect(checkOption(opt("weather-tiles", "show"), [])).toBe("At least 1");
    expect(checkOption(opt("ticker-board", "symbols"), ["a", "b", "c", "d", "e", "f", "g", "h", "i"])).toBe("Up to 8");
    expect(checkOption(opt("weather-24h", "hours"), 48)).toBe("12 to 36");
    expect(checkOption(opt("ticker", "label"), "x".repeat(15))).toBe("Too long");
    expect(checkOption(opt("clock", "hours"), "13h")).toBe("Pick one");
    expect(checkOption(opt("city-clocks", "cities"), [])).toBe("At least 1");
    for (const m of ["At least 1", "Up to 8", "12 to 36", "Too long", "Pick one"]) expect(m.split(" ").length).toBeLessThanOrEqual(3);
  });
});

describe("colours", () => {
  it("a screen's swatches are the posters every widget on it clears", () => {
    const l = base();
    expect(screenPosters(cat, resolveScreen(l, cat, "weather")!)).toEqual(["yellow", "amber", "red", "blue", "sky", "pink", "green", "paper"]);
    // SKY has the sun arc, readable on yellow, sky and pink only; WORLD keeps its blue (vesper-types FITS).
    expect(screenPosters(cat, resolveScreen(l, cat, "sky")!)).toEqual(["yellow", "sky", "pink"]);
    expect(screenPosters(cat, resolveScreen(l, cat, "world")!)).toEqual(["blue"]);
    // HOMELAB wears its status colour: nothing fits.
    expect(screenPosters(cat, resolveScreen(l, cat, "homelab")!)).toEqual([]);
  });
});

describe("a region's values as chips", () => {
  it("the options that say something, in their own words", () => {
    const l = base();
    const r = resolveScreen(l, cat, "weather")!;
    const ctx = { layout: l, catalog: cat, screen: "weather" };
    expect(valueChips(r.regions[1]!.def!, r.regions[1]!.spec, ctx)).toEqual(["Humidity", "Wind", "Rain", "High, low"]);
    expect(valueChips(r.regions[2]!.def!, r.regions[2]!.spec, ctx)).toEqual(["Hours 24", "Label every 3"]);
    // No place chip: weather is read for the layout's place (W1), not the widget's.
    expect(valueChips(r.regions[0]!.def!, r.regions[0]!.spec, ctx)).toEqual(["Feels like", "Condition"]);
  });
  it("a place shows its name, a choice off its default its label", () => {
    const l = withOption(base(), cat, "weather", "tiles", "wind", "mph");
    const l2 = withOption(l, cat, "world", "map", "home", { name: "London", country: "United Kingdom", admin: "England", lat: 51.5, lon: -0.13, zone: "Europe/London" });
    const map = resolveScreen(l2, cat, "world")!;
    expect(valueChips(map.regions[0]!.def!, map.regions[0]!.spec, { layout: l2, catalog: cat, screen: "world" })[0]).toBe("London");
    const r = resolveScreen(l2, cat, "weather")!;
    const ctx = { layout: l2, catalog: cat, screen: "weather" };
    expect(valueChips(r.regions[1]!.def!, r.regions[1]!.spec, ctx)).toContain("mph");
  });
});

describe("custom screens", () => {
  it("get the next free id, a slot at the end of the rotation and a widget in every region", () => {
    const one = addCustomScreen(base(), cat, "grid-2x2", "Four");
    expect(one.id).toBe("custom-1");
    const two = addCustomScreen(one.layout, cat, "hero", "Big");
    expect(two.id).toBe("custom-2");
    expect(two.layout.custom.map((c) => c.id)).toEqual(["custom-1", "custom-2"]);
    expect(two.layout.rotation.at(-1)).toEqual({ screen: "custom-2", enabled: true, dwell: 14, colour: null });
    const regions = two.layout.screens["custom-1"]!.regions;
    expect(Object.keys(regions)).toEqual(["a", "b", "c", "d"]);
    for (const s of Object.values(regions)) expect(WIDGETS.find((w) => w.kind === s.kind)!.sizes).toContain("L");
  });
  it("removing one takes its slot and its widgets with it", () => {
    const { layout, id } = addCustomScreen(base(), cat, "hero", "Big");
    const gone = removeCustomScreen(layout, id);
    expect(gone.custom).toEqual([]);
    expect(gone.rotation.some((s) => s.screen === id)).toBe(false);
    expect(gone.screens[id]).toBeUndefined();
  });
});
