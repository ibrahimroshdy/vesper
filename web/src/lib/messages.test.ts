import { describe, expect, it } from "vitest";
import type { MessageInfo } from "../api/types";
import { DURATIONS, leftWords, length, messageLine, sentWords, squeeze, textProblem, titleProblem, screensWords } from "./messages";

const at = Date.parse("2026-12-14T12:00:00Z");
const msg = (over: Partial<MessageInfo> = {}): MessageInfo => ({
  id: 1,
  text: "Dinner's ready",
  everyScreen: true,
  screens: [],
  sender: "panel",
  since: new Date(at).toISOString(),
  until: new Date(at + 60_000).toISOString(),
  ...over,
});

describe("messages in words", () => {
  it("the chips are a minute, five, fifteen and an hour", () => {
    expect(DURATIONS.map((d) => d.secs)).toEqual([60, 300, 900, 3600]);
    expect(DURATIONS.map((d) => d.label)).toEqual(["1 min", "5 min", "15 min", "1 h"]);
  });
  it("counts as the hub counts: squeezed, by character", () => {
    expect(squeeze("  Dinner's\n\n ready  ")).toBe("Dinner's ready");
    expect(length("  a  b ")).toBe(3);
    expect(length("Café")).toBe(4);
    expect(textProblem("a".repeat(140))).toBeNull();
    expect(textProblem(`${"a".repeat(140)}   `)).toBeNull();
    expect(textProblem("a".repeat(141))).toBe("At most 140 characters; this is 141");
    expect(titleProblem("T".repeat(32))).toBeNull();
    expect(titleProblem("T".repeat(33))).toBe("At most 32 characters; this is 33");
  });
  it("time left: seconds under a minute, then minutes rounded up, then hours", () => {
    const until = new Date(at + 45_000).toISOString();
    expect(leftWords(until, at)).toBe("45 s left");
    expect(leftWords(new Date(at + 61_000).toISOString(), at)).toBe("2 min left");
    expect(leftWords(new Date(at + 3_600_000).toISOString(), at)).toBe("1 h left");
    expect(leftWords(new Date(at + 3_900_000).toISOString(), at)).toBe("1 h 5 min left");
    expect(leftWords(new Date(at - 5_000).toISOString(), at)).toBe("0 s left");
  });
  it("which screens, in words", () => {
    expect(screensWords(msg())).toBe("Every screen");
    const screens = [
      { slug: "kitchen", name: "Kitchen" },
      { slug: "office", name: "Office" },
      { slug: "hall", name: "Hall" },
    ];
    expect(screensWords(msg({ everyScreen: false, screens: screens.slice(0, 1) }))).toBe("Kitchen");
    expect(screensWords(msg({ everyScreen: false, screens: screens.slice(0, 2) }))).toBe("Kitchen and Office");
    expect(screensWords(msg({ everyScreen: false, screens }))).toBe("Kitchen, Office and Hall");
  });
  it("a row's line and the toast after a send", () => {
    expect(messageLine(msg(), at)).toBe("Every screen, sent here, 1 min left");
    expect(messageLine(msg({ sender: "token" }), at)).toBe("Every screen, sent with the token, 1 min left");
    expect(sentWords(msg())).toBe("Sent to every screen");
    expect(sentWords(msg({ everyScreen: false, screens: [{ slug: "hall", name: "Hall" }], ended: [3] }))).toBe(
      "Sent to Hall. The oldest message ended to make room",
    );
  });
  it("no middle dots, no ellipsis in what it says", () => {
    const all = [messageLine(msg(), at), sentWords(msg({ ended: [1] })), leftWords(msg().until, at)].join(" ");
    expect(all).not.toMatch(/·|…/);
  });
});
