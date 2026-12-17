import { describe, expect, it } from "vitest";
import { defaultLayout } from "../mock/seed";
import { changes, summary } from "./diff";

const base = defaultLayout();
const clone = () => structuredClone(base);

describe("layout changes in words", () => {
  it("says nothing changed", () => {
    expect(changes(base, clone())).toEqual([]);
    expect(summary(base, clone())).toBe("No change");
  });

  it("names a screen moved before another", () => {
    const b = clone();
    const money = b.rotation.splice(6, 1)[0]!;
    b.rotation.splice(5, 0, money);
    expect(changes(base, b)).toEqual(["MONEY moved before MARKETS"]);
  });

  it("names a screen moved to the end", () => {
    const b = clone();
    b.rotation.push(b.rotation.shift()!);
    expect(changes(base, b)).toEqual(["NOW moved to the end"]);
  });

  it("dwell, toggle, colour, theme, formats, zones, tickers", () => {
    const b = clone();
    b.rotation[3]!.dwell = 20;
    b.rotation[2]!.enabled = false;
    b.rotation[1]!.colour = null;
    b.rotation[0]!.colour = "pink";
    b.theme = "night";
    b.formats.clock = "12h";
    b.formats.date = "iso";
    b.formats.temperature = "f";
    b.zones.home = "Europe/London";
    b.zones.strip = ["Asia/Tokyo"];
    b.markets = [...b.markets, "^FTSE"];
    b.money = b.money.filter((t) => t !== "GC=F");
    expect(changes(base, b)).toEqual([
      "NOW wears pink",
      "WORLD off",
      "Dwell on SKY 14 → 20 s",
      "Theme pinned to night",
      "Date as ISO",
      "Clock 12h",
      "Temperature in °F",
      "Home zone Europe/London",
      "Zones: added Asia/Tokyo",
      "Zones: removed America/Edmonton, America/Toronto, America/Los_Angeles, America/New_York",
      "Markets: added ^FTSE",
      "Money: removed GC=F",
    ]);
  });

  it("one line with a count of the rest", () => {
    const b = clone();
    b.theme = "auto";
    b.rotation[0]!.dwell = 8;
    b.rotation[1]!.dwell = 9;
    expect(summary(base, b)).toBe("Dwell on NOW 14 → 8 s, and 1 more change");
    b.theme = "deep";
    expect(summary(base, b)).toBe("Dwell on NOW 14 → 8 s, and 2 more changes");
  });

  it("never writes a middle dot or an ellipsis", () => {
    const b = clone();
    b.rotation.reverse();
    b.theme = "day";
    for (const line of changes(base, b)) expect(line).not.toMatch(/[\u00b7\u2026]/);
  });
});

import { catalog as mockCatalog } from "../mock/catalog";
import { addCustomScreen, withHome, withOption, withWidget } from "./widgets";

describe("v2: widgets, options and custom screens in words", () => {
  const cat = mockCatalog(Date.parse("2026-11-12T10:00:00Z"));
  it("a multi choice switched off, a toggle, a count, a choice, a place", () => {
    let b = withOption(base, cat, "weather", "tiles", "show", ["humidity", "wind", "hilo"]);
    expect(changes(base, b, cat)).toEqual(["WEATHER: Rain off"]);
    b = withOption(base, cat, "now", "slab", "seconds", false);
    expect(changes(base, b, cat)).toEqual(["NOW: Seconds off"]);
    b = withOption(base, cat, "weather", "hours", "hours", 36);
    expect(changes(base, b, cat)).toEqual(["WEATHER: Hours 24 → 36"]);
    // The layout's place, with its zone, in one line and never as a zone id.
    expect(changes(base, withHome(base, { name: "London", country: "United Kingdom", admin: "England", lat: 51.5, lon: -0.1, zone: "Europe/London" }), cat)).toEqual(["Home London"]);
    b = withOption(base, cat, "weather", "tiles", "wind", "mph");
    expect(changes(base, b, cat)).toEqual(["WEATHER: Wind mph"]);
    // The map's home is the widget's own place.
    b = withOption(base, cat, "world", "map", "home", { name: "London", country: "United Kingdom", admin: "England", lat: 51.5, lon: -0.1, zone: "Europe/London" });
    expect(changes(base, b, cat)).toEqual(["WORLD: Home London"]);
  });
  it("a widget swapped, cities added and removed", () => {
    let b = withWidget(base, cat, "weather", "tiles", "date");
    expect(changes(base, b, cat)).toEqual(["WEATHER: Date in place of Tiles"]);
    b = withOption(base, cat, "world", "clocks", "cities", [
      { name: "Tokyo", country: "Japan", admin: "Tokyo", lat: 35.7, lon: 139.7, zone: "Asia/Tokyo" },
    ]);
    expect(changes(base, b, cat)).toEqual(["WORLD: Cities added Tokyo, removed Edmonton, Toronto, Los Angeles, New York"]);
  });
  it("a new screen by its own name, and its rotation lines too", () => {
    const { layout } = addCustomScreen(base, cat, "hero-3", "Kitchen");
    expect(changes(base, layout, cat)).toEqual(["New screen Kitchen"]);
    const off = structuredClone(layout);
    off.rotation.at(-1)!.enabled = false;
    expect(changes(layout, off, cat)).toEqual(["Kitchen off"]);
  });
  it("the rain's unit in words", () => {
    const inches = { ...base, units: { ...base.units, rain: "in" as const } };
    expect(changes(base, inches, cat)).toEqual(["Rain in inches"]);
    expect(changes(inches, base, cat)).toEqual(["Rain in mm"]);
  });
  it("without the catalog it still says which screen", () => {
    const b = withOption(base, cat, "weather", "tiles", "show", ["wind"]);
    expect(changes(base, b)).toEqual(["WEATHER: tiles changed"]);
  });
});
