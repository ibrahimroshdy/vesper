/**
 * Escape and a tap outside mean the top overlay only, and Back closes sheets
 * one at a time. A Select inside a Sheet is the case that loses a form.
 */
import { describe, expect, it } from "vitest";
import { createOverlayStack } from "./overlays";
import { depthOf, poppedBelow } from "./useCloseOnBack";
import { boxOf } from "./visual-viewport";

describe("the overlay stack", () => {
  it("knows the top one, and the next one takes over when it leaves", () => {
    const s = createOverlayStack();
    s.push(1);
    s.push(2);
    expect(s.isTop(2)).toBe(true);
    expect(s.isTop(1)).toBe(false);
    s.remove(2, 1000);
    expect(s.isTop(1)).toBe(true);
    expect(s.size()).toBe(1);
  });

  it("does not register an overlay twice", () => {
    const s = createOverlayStack();
    s.push(1);
    s.push(1);
    expect(s.size()).toBe(1);
  });

  it("removes one from the middle without disturbing the top", () => {
    const s = createOverlayStack();
    s.push(1);
    s.push(2);
    s.remove(1, 0);
    expect(s.isTop(2)).toBe(true);
  });

  it("stays unsettled just after a removal, so one tap cannot close two", () => {
    const s = createOverlayStack();
    s.push(1);
    s.push(2);
    expect(s.settled(0)).toBe(true);
    s.remove(2, 1000);
    expect(s.settled(1100)).toBe(false);
    expect(s.settled(1400)).toBe(true);
  });

  it("tells whoever watches when something opens or closes, and only then", () => {
    const s = createOverlayStack();
    const sizes: number[] = [];
    const stop = s.watch(() => sizes.push(s.size()));
    s.push(1);
    s.push(1);
    s.remove(1, 0);
    s.remove(1, 0);
    expect(sizes).toEqual([1, 0]);
    stop();
    s.push(2);
    expect(sizes).toEqual([1, 0]);
  });

  it("removing something not on the stack changes nothing", () => {
    const s = createOverlayStack();
    s.remove(9, 1000);
    expect(s.settled(1001)).toBe(true);
  });
});

describe("Back and a sheet's history entry", () => {
  it("reads a depth only from the sheet's own key", () => {
    expect(depthOf({ vesperSheet: 2, key: "x", idx: 4 })).toBe(2);
    expect(depthOf({ key: "x", idx: 4 })).toBe(0);
    expect(depthOf(null)).toBe(0);
  });

  it("closes only the sheets above the entry Back landed on", () => {
    // Two sheets open: Back lands on the first sheet's entry, depth 1.
    expect(poppedBelow({ vesperSheet: 1 }, 2)).toBe(true);
    expect(poppedBelow({ vesperSheet: 1 }, 1)).toBe(false);
    // And on the page's own entry, which closes the last one.
    expect(poppedBelow({ idx: 3 }, 1)).toBe(true);
  });
});

describe("the visible box", () => {
  it("rounds what the visual viewport reports", () => {
    expect(boxOf({ offsetTop: 0.4, height: 411.6, scale: 1 })).toEqual({ top: 0, height: 412 });
  });
  it("gives up while pinch-zoomed or when there is no visual viewport", () => {
    expect(boxOf({ offsetTop: 0, height: 200, scale: 2 })).toBeNull();
    expect(boxOf(null)).toBeNull();
  });
});
