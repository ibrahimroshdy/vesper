/**
 * The panel's copy of the wall's date and time writing reads exactly as vesper-core's tests and
 * the hub's catalog say (the owner's list of examples), and the formats write back as the hub
 * writes them: defaults off the wire.
 */
import { describe, expect, it } from "vitest";
import type { Layout } from "../api/types";
import { defaultLayout } from "../mock/seed";
import { datePresets, formatsOf, isDatePreset, leadingZeroOn, partsIn, timePresets, timeText, withFormats } from "./datetime";

// 2026-11-12 10:00 UTC: Thursday, 12:00 in Cairo.
const p = partsIn(Date.parse("2026-11-12T10:00:00Z"), "Africa/Cairo");

describe("date and time", () => {
  it("writes the owner's examples", () => {
    expect(datePresets(p).map((x) => x.example)).toEqual([
      "Thursday 12 November 2026",
      "Thu 12 Nov 2026",
      "12 November 2026",
      "12 November",
      "12 Nov",
      "12/11/2026",
      "11/12/2026",
      "2026-11-12",
      "12.11.2026",
      "Thursday, November 12",
    ]);
    const q = partsIn(Date.parse("2026-11-12T12:09:05Z"), "Africa/Cairo");
    expect(timePresets(q).map((x) => x.example)).toEqual(["14:09", "14:09:05", "2:09 PM", "2:09:05 PM", "2:09 pm"]);
    expect(timeText({ clock: "12h", meridiem: "upper", leadingZero: true }, q, false)).toBe("02:09 PM");
    expect(timeText({ clock: "24h", meridiem: "upper", leadingZero: false }, partsIn(Date.parse("2026-11-12T07:05:00Z"), "Africa/Cairo"), false)).toBe("9:05");
  });

  it("reads old formats with the defaults and writes the defaults off", () => {
    const l: Layout = { ...defaultLayout(), screens: {}, custom: [] };
    const f = formatsOf(l);
    expect(f).toMatchObject({ weekday: "off", year: true, seconds: false, meridiem: "upper", leadingZero: null });
    expect(leadingZeroOn(f)).toBe(true);
    expect(isDatePreset(f, datePresets(p)[2]!)).toBe(true);
    const next = withFormats(l, { weekday: "short", date: "day-mon-year" });
    expect(next.formats).toEqual({ date: "day-mon-year", clock: "24h", temperature: "c", weekday: "short" });
    expect(withFormats(next, { weekday: "off" }).formats).toEqual({ date: "day-mon-year", clock: "24h", temperature: "c" });
  });
});
