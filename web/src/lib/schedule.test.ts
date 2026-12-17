import { describe, expect, it } from "vitest";
import type { Slot } from "../api/types";
import { loopSeconds, loopWords, playing, rotationNow, scheduleAt, upNext } from "./schedule";

const s = (screen: string, dwell = 14, enabled = true): Slot => ({ screen, dwell, enabled, colour: null });

describe("which screen the wall shows, as scene::schedule works it out", () => {
  it("equal dwells: the plain division from the epoch", () => {
    const r = [s("now", 10), s("sky", 10), s("ahead", 10)];
    expect(scheduleAt(r, 25)).toEqual({ screen: "ahead", index: 2, left: 5, dwell: 10 });
    expect(scheduleAt(r, 30)).toEqual({ screen: "now", index: 0, left: 10, dwell: 10 });
  });
  it("each screen its own dwell; the loop repeats every sum of them", () => {
    const r = [s("now", 14), s("weather", 20), s("sky", 14)];
    // 40 s into a 48 s loop: past NOW (14) and WEATHER (34), 6 s into SKY.
    expect(scheduleAt(r, 40)).toEqual({ screen: "sky", index: 2, left: 8, dwell: 14 });
    expect(scheduleAt(r, 48 * 1000 + 15)).toMatchObject({ screen: "weather", left: 19 });
  });
  it("screens that are off are skipped, and none on is none", () => {
    expect(scheduleAt([s("now", 10, false), s("sky", 10)], 3)).toMatchObject({ screen: "sky" });
    expect(scheduleAt([s("now", 10, false)], 3)).toBeNull();
  });
  it("fractions of a second count down to the next whole second", () => {
    expect(scheduleAt([s("now", 10), s("sky", 10)], 3.4)).toMatchObject({ screen: "now", left: 7 });
  });
  it("up next: the screens after the current one, in order, wrapping", () => {
    const r = [s("now"), s("homelab"), s("world"), s("sky", 14, false), s("weather")];
    expect(upNext(r, 14 * 2 + 1, 3)).toEqual(["weather", "now", "homelab"]);
    expect(upNext(r, 0, 10)).toEqual(["homelab", "world", "weather"]);
  });
  it("plays the turns the hub says: without what has nothing to show, with HOMELAB between the others", () => {
    const r = [s("now", 10), s("homelab", 5), s("world", 10), s("sky", 10, false)];
    expect(playing(r).map((x) => x.screen)).toEqual(["now", "homelab", "world"]);
    expect(playing(r, ["now", "world"]).map((x) => x.screen)).toEqual(["now", "world"]);
    const bad = playing(r, ["now", "homelab", "world", "homelab"]);
    expect(scheduleAt(bad, 11)).toEqual({ screen: "homelab", index: 1, left: 4, dwell: 5 });
    expect(loopWords(bad)).toBe("3 screens, 30 s a loop");
    // Each other screen once, whatever comes round twice.
    expect(upNext(bad, 11, 7)).toEqual(["world", "now"]);
    // Asked before the last change here: what is off now does not play, and never nothing at all.
    expect(playing(r, ["now", "sky"]).map((x) => x.screen)).toEqual(["now"]);
    expect(playing(r, ["sky"]).map((x) => x.screen)).toEqual(["now", "homelab", "world"]);
  });
  it("a loop in words", () => {
    const r = [s("now"), s("homelab"), s("world"), s("sky"), s("weather", 20), s("markets"), s("ahead", 12), s("money", 14, false)];
    expect(loopSeconds(r)).toBe(14 * 5 + 20 + 12);
    expect(loopWords(r)).toBe("7 screens, 1 min 42 s a loop");
    expect(loopWords([s("now", 60)])).toBe("1 screen, 1 min a loop");
    expect(loopWords([s("now", 30)])).toBe("1 screen, 30 s a loop");
    expect(loopWords([])).toBe("No screen is on");
  });
});

describe("the rotation stands still under messages, as message::rotation_now works it out", () => {
  const t0 = Date.parse("2026-12-14T12:00:00Z") / 1000;
  const at = (secs: number) => new Date(secs * 1000).toISOString();
  it("no hold (a hub before messages) is the clock itself", () => {
    expect(rotationNow(undefined, t0)).toBe(t0);
    expect(rotationNow({ secs: 0 }, t0)).toBe(t0);
  });
  it("held seconds of ended messages put it behind the clock", () => {
    expect(rotationNow({ secs: 40 }, t0)).toBe(t0 - 40);
  });
  it("while a message is up it stands still; after the last ends it goes on from there", () => {
    const hold = { secs: 40, since: at(t0), until: at(t0 + 60) };
    expect(rotationNow(hold, t0 - 10)).toBe(t0 - 50);
    expect(rotationNow(hold, t0 + 30)).toBe(t0 - 40);
    expect(rotationNow(hold, t0 + 60)).toBe(t0 - 40);
    expect(rotationNow(hold, t0 + 75)).toBe(t0 - 25);
    // The hub folds the minute in: the same clock.
    expect(rotationNow({ secs: 100 }, t0 + 75)).toBe(t0 - 25);
  });
  it("so the screen under a message is the one it came on", () => {
    const r = [s("now", 10), s("sky", 10), s("ahead", 10)];
    const hold = { secs: 0, since: at(t0 + 3), until: at(t0 + 300) };
    const before = scheduleAt(r, rotationNow(hold, t0 + 3));
    expect(scheduleAt(r, rotationNow(hold, t0 + 200))).toEqual(before);
    expect(scheduleAt(r, rotationNow(hold, t0 + 301))).toMatchObject({ screen: before!.screen, left: before!.left - 1 });
  });
});
