import { describe, expect, it } from "vitest";
import type { ScreenSummary } from "../api/types";
import { dayKey, dayLabel, profileLine, revLine, revMismatch, screenLine, when } from "./format";

// Tests run in Africa/Cairo (vitest.config.ts): UTC+2 in November.
const now = Date.parse("2026-11-11T12:00:00Z");

const screen = (over: Partial<ScreenSummary>): ScreenSummary => ({
  id: 1,
  slug: "kitchen",
  name: "Kitchen",
  layout: { slug: "living-room", name: "Living room" },
  online: true,
  lastSeenAt: "2026-11-11T11:59:40Z",
  page: "markets",
  rev: 3,
  layoutRev: 3,
  version: "v0.5.2",
  profile: { width: 1280, height: 800, depth: "rgb", refreshSecs: 1, animated: true },
  address: "192.168.1.44",
  display: null,
  displaySettings: { mode: null, rotate: 0, edges: { top: 0, right: 0, bottom: 0, left: 0 }, textScale: 100 },
  ...over,
});

describe("formats", () => {
  it("days come from the local zone, not UTC", () => {
    expect(dayKey("2026-11-11T22:30:00Z")).toBe("2026-11-12");
  });
  it("times are 24 h, with a date only when not today", () => {
    expect(when("2026-11-11T12:02:00Z", now)).toBe("14:02");
    expect(when("2026-11-04T12:02:00Z", now)).toBe("4 Nov, 14:02");
    expect(when("2025-11-04T12:02:00Z", now)).toBe("4 Nov 2025, 14:02");
  });
  it("day headings", () => {
    expect(dayLabel("2026-11-11", now)).toBe("Today");
    expect(dayLabel("2026-11-10", now)).toBe("Yesterday");
    expect(dayLabel("2026-11-04", now)).toBe("Wednesday 4 Nov");
  });
  it("a screen in one line of words", () => {
    // The page it last said is up to a minute old; the countdown on its picture says the one now.
    expect(screenLine(screen({}), now)).toBe("Online, v0.5.2");
    expect(screenLine(screen({ online: false, lastSeenAt: "2026-11-11T12:02:00Z" }), now)).toBe(
      "Offline since 14:02",
    );
    expect(screenLine(screen({ online: false, lastSeenAt: null }), now)).toBe("Not seen yet");
  });
  it("says a screen is behind only when the hub says so, in words", () => {
    expect(revMismatch(screen({}))).toBeNull();
    // Just changed: the screen catches up within a poll, so a different number alone is no warning.
    expect(revMismatch(screen({ rev: 41, layoutRev: 42, behind: false }))).toBeNull();
    expect(revMismatch(screen({ rev: 41, layoutRev: 42 }))).toBeNull();
    const said = revMismatch(screen({ rev: 41, layoutRev: 42, behind: true }));
    expect(said).toBe("Not showing the latest change yet");
    expect(said).not.toMatch(/rev/i);
  });
  it("the layout's state in words, never a revision number", () => {
    expect(revLine(screen({ rev: 3, layoutRev: 3 }))).toBe("Showing the latest change");
    expect(revLine(screen({ rev: null, layoutRev: 3 }))).toBe("Has not said what it shows yet");
    expect(revLine(screen({ rev: 2, layoutRev: 3, behind: false }))).toBe("Catching up with the latest change");
    expect(revLine(screen({ rev: 2, layoutRev: 3, behind: true }))).toBe("Not showing the latest change yet");
  });
  it("an offline screen shows nothing now, so its line says what it has, or takes later", () => {
    expect(revLine(screen({ online: false, rev: 3, layoutRev: 3 }))).toBe("It has the latest change");
    expect(revLine(screen({ online: false, rev: 2, layoutRev: 3 }))).toBe("It takes the latest change when it is back");
  });
  it("a display profile in words", () => {
    expect(profileLine(screen({}).profile)).toBe("1280 by 800, full colour, a frame a second");
    expect(
      profileLine({ width: 800, height: 480, depth: "bw", refreshSecs: 60, animated: false }),
    ).toBe("800 by 480, black and white, a frame every 60 s");
  });
  it("no middle dots", () => {
    expect(screenLine(screen({}), now)).not.toContain("\u00b7");
  });
});

import { hubVersion } from "./format";

describe("the hub's version, as the panel says it", () => {
  it("one line, with a v, as /api/v1/health serves it", () => {
    expect(hubVersion("v0.1.26")).toBe("v0.1.26");
    expect(hubVersion("0.1.26")).toBe("v0.1.26");
  });
  it("nothing to say is nothing, never a placeholder", () => {
    expect(hubVersion(undefined)).toBeNull();
    expect(hubVersion("")).toBeNull();
    expect(hubVersion("  ")).toBeNull();
  });
});
