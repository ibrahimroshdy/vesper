import { describe, expect, it } from "vitest";
import type { Place } from "../api/types";
import { fold, localTime, mapDot, matchParts, offsetWords, placeKey, placeLine, pushRecent, placePrompt } from "./places";

// 12 November 2026, 12:00 UTC: Cairo is UTC+2, London UTC+0, New York UTC-5 (no summer time).
const AT = Date.parse("2026-11-12T12:00:00Z");

const p = (name: string, zone: string, country = "X"): Place => ({ name, country, admin: null, lat: 0, lon: 0, zone });

describe("a city's time against home", () => {
  it("hours behind and ahead, in words", () => {
    expect(offsetWords("Europe/London", "Africa/Cairo", AT)).toBe("2 h behind");
    expect(offsetWords("America/New_York", "Africa/Cairo", AT)).toBe("7 h behind");
    expect(offsetWords("Asia/Tokyo", "Africa/Cairo", AT)).toBe("7 h ahead");
    expect(offsetWords("Asia/Kolkata", "Africa/Cairo", AT)).toBe("3 h 30 min ahead");
    expect(offsetWords("Africa/Johannesburg", "Africa/Cairo", AT)).toBe("Same time");
  });
  it("the local time there, 24 h", () => {
    expect(localTime("Europe/London", AT)).toBe("12:00");
    expect(localTime("Asia/Kolkata", AT)).toBe("17:30");
  });
});

describe("search words", () => {
  it("folds accents and case", () => {
    expect(fold("São Paulo")).toBe("sao paulo");
    expect(fold("Türkiye")).toBe("turkiye");
  });
  it("marks the part of a name that matched, accent-blind", () => {
    expect(matchParts("London", "lon")).toEqual([
      { text: "Lon", hit: true },
      { text: "don", hit: false },
    ]);
    expect(matchParts("São Paulo", "pau")).toEqual([
      { text: "São ", hit: false },
      { text: "Pau", hit: true },
      { text: "lo", hit: false },
    ]);
    expect(matchParts("Cairo", "x")).toEqual([{ text: "Cairo", hit: false }]);
    expect(matchParts("Cairo", "")).toEqual([{ text: "Cairo", hit: false }]);
  });
});

describe("recent places", () => {
  it("newest first, no repeats, at most six", () => {
    let list: Place[] = [];
    for (const n of ["A", "B", "C", "D", "E", "F", "G"]) list = pushRecent(list, p(n, "UTC"));
    expect(list.map((x) => x.name)).toEqual(["G", "F", "E", "D", "C", "B"]);
    list = pushRecent(list, p("D", "UTC"));
    expect(list.map((x) => x.name)).toEqual(["D", "G", "F", "E", "C", "B"]);
  });
  it("two Londons are two places", () => {
    expect(placeKey(p("London", "Europe/London", "United Kingdom"))).not.toBe(
      placeKey(p("London", "America/Toronto", "Canada")),
    );
  });
});

describe("the tiny map dot", () => {
  it("puts a place on an equirectangular map, in percentages", () => {
    expect(mapDot(0, 0)).toEqual({ x: 50, y: 50 });
    expect(mapDot(90, -180)).toEqual({ x: 0, y: 0 });
    expect(mapDot(-90, 180)).toEqual({ x: 100, y: 100 });
  });
});

describe("a place's second line", () => {
  it("region and country, either left out when the geocoder has none", () => {
    expect(placeLine({ ...p("London", "Europe/London", "United Kingdom"), admin: "England" })).toBe("England, United Kingdom");
    expect(placeLine({ ...p("Lo", "Pacific/Noumea", ""), admin: "Loyalty Islands" })).toBe("Loyalty Islands");
    expect(placeLine(p("Singapore", "Asia/Singapore", "Singapore"))).toBe("Singapore");
    expect(placeLine({ ...p("Berlin", "Europe/Berlin", "Germany"), admin: "Berlin" })).toBe("Germany");
  });
});

describe("a layout without a place", () => {
  it("asks for one", () => {
    expect(placePrompt(null)).toBe("Set this layout's place. Its sun, weather and prayers follow it, and this layout has none yet.");
    expect(placePrompt(undefined)).not.toBeNull();
  });
  it("says nothing once it has one", () => {
    expect(placePrompt(p("Lisbon", "Europe/Lisbon", "Portugal"))).toBeNull();
  });
});
