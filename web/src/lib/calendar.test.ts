/**
 * Your calendar in the panel, against the hub's own tables (`fixtures/hub/catalog.json`'s
 * `calendar`): the defaults, the place's country, what "Auto" picks there, the countries the
 * holidays are for, and the words a change is said in (the hub's store/summary.rs says the same).
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { CalendarCatalog, Catalog, Layout, Place } from "../api/types";
import { DEFAULT_CALENDAR } from "../api/types";
import { defaultLayout } from "../mock/seed";
import { validate } from "../mock/validate";
import {
  autoWords,
  calendarChanges,
  calendarOf,
  closureWords,
  closuresMissing,
  hijriOn,
  holidayCountries,
  placeCountry,
  standsFor,
  withCalendar,
} from "./calendar";

const cat = JSON.parse(readFileSync(new URL("../../../fixtures/hub/catalog.json", import.meta.url), "utf8")) as Catalog;
const cal = cat.calendar as CalendarCatalog;
const base = (): Layout => ({ ...defaultLayout(), screens: {}, custom: [] });
const london: Place = { name: "London", country: "United Kingdom", admin: "England", lat: 51.5, lon: -0.12, zone: "Europe/London" };

describe("your calendar", () => {
  it("a layout without a calendar reads the hub's defaults", () => {
    const l = base();
    delete (l as Partial<Layout>).calendar;
    expect(calendarOf(l)).toEqual(DEFAULT_CALENDAR);
    expect(calendarOf({ ...l, calendar: { rhythm: "sun" } as never }).prayer.school).toBe("standard");
  });

  it("the Hijri date follows the rhythm unless set", () => {
    expect(hijriOn(DEFAULT_CALENDAR)).toBe(true);
    expect(hijriOn({ ...DEFAULT_CALENDAR, rhythm: "sun" })).toBe(false);
    expect(hijriOn({ ...DEFAULT_CALENDAR, rhythm: "sun", hijri: true })).toBe(true);
  });

  it("a prayer widget says what it shows when the rhythm is not prayer times", () => {
    const l = base();
    const on = (rhythm: "prayer" | "sun" | "off") => withCalendar(l, (c) => ({ ...c, rhythm, instead: { now: "moon", sky: "countdown" } }));
    expect(standsFor(on("prayer"), cat, "now", "next-prayer")).toBeNull();
    expect(standsFor(on("sun"), cat, "now", "next-prayer")).toBe("Shows the next sun time");
    expect(standsFor(on("sun"), cat, "sky", "prayer-list")).toBe("Shows the day's sun times");
    expect(standsFor(on("off"), cat, "now", "next-prayer")).toBe("Shows Moon instead");
    expect(standsFor(on("off"), cat, "sky", "next-prayer")).toBe("Shows Countdown instead");
    expect(standsFor(on("off"), cat, "sky", "prayer-list")).toBe("Shows what is ahead");
    expect(standsFor(on("sun"), cat, "now", "moon")).toBeNull();
  });

  it("the place's country is its code, else its zone's", () => {
    const l = base();
    expect(placeCountry(l, cal)).toBe("EG");
    expect(placeCountry({ ...l, home: london }, cal)).toBe("GB");
    expect(placeCountry({ ...l, home: { ...london, countryCode: "GI", zone: "Europe/Gibraltar" } }, cal)).toBe("GI");
  });

  it("Auto names the method and the country, from the hub's map", () => {
    expect(autoWords(base(), cal)).toBe("Auto: Egyptian General Authority of Survey for Egypt");
    expect(autoWords({ ...base(), home: london }, cal)).toBe("Auto: Muslim World League for United Kingdom");
    const ny: Place = { name: "New York", country: "United States", admin: null, lat: 40.7, lon: -74, zone: "America/New_York", countryCode: "US" };
    expect(autoWords({ ...base(), home: ny }, cal)).toBe("Auto: Islamic Society of North America (ISNA) for United States");
  });

  it("holidays are for the place's country until the owner picks", () => {
    const l = base();
    expect(holidayCountries(l, cal)).toEqual(["EG"]);
    const two = withCalendar(l, (c) => ({ ...c, holidays: { ...c.holidays, countries: ["EG", "GB"] } }));
    expect(holidayCountries(two, cal)).toEqual(["EG", "GB"]);
  });

  it("the closures say what the hub has, EGX's missing year included", () => {
    expect(closureWords(cal)).toBe("NYSE 2026 and 2027, EGX 2026");
    expect(closuresMissing(cal, 2027)).toEqual(["EGX"]);
  });

  it("changes are said in the hub's words", () => {
    const a = base();
    const b = withCalendar(a, (c) => ({ ...c, rhythm: "sun", prayer: { ...c.prayer, school: "hanafi" } }));
    expect(calendarChanges(a, b)).toEqual(["Daily rhythm: sun times", "Asr Hanafi"]);
    const c = withCalendar(a, (x) => ({ ...x, holidays: { ...x.holidays, markets: false, countries: ["EG", "GB"] } }));
    expect(calendarChanges(a, c)).toEqual(["Holidays for EG, GB", "Market closures off"]);
  });

  it("the mock hub checks a calendar with the hub's dotted keys", () => {
    const bad = (f: (l: Layout) => Layout) => validate(f(base()))?.key;
    expect(bad((l) => withCalendar(l, (c) => ({ ...c, prayer: { ...c.prayer, method: 6 } })))).toBe("calendar.prayer.method");
    expect(bad((l) => withCalendar(l, (c) => ({ ...c, holidays: { ...c.holidays, countries: ["EG", "XX"] } })))).toBe(
      "calendar.holidays.countries[1]",
    );
    expect(bad((l) => withCalendar(l, (c) => ({ ...c, instead: { ...c.instead, now: "ticker" } })))).toBe("calendar.instead.now");
    expect(validate(withCalendar(base(), (c) => ({ ...c, rhythm: "off", instead: { now: "countdown", sky: "moon" } })))).toBeNull();
  });
});
