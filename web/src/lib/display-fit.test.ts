import { describe, expect, it } from "vitest";
import type { DisplayInfo, ScreenSummary } from "../api/types";
import {
  allSame,
  canChooseMode,
  clampEdge,
  detectedLine,
  modeId,
  modeLabel,
  modeOf,
  modeOptions,
  safeAreaStyle,
  displaySize,
  sourceLine,
  widthCm,
  withEdge,
} from "./display-fit";

const tv: DisplayInfo = {
  kind: "drm",
  connector: "HDMI-A-1",
  mode: { width: 1920, height: 1080, refreshHz: 60 },
  preferred: { width: 3840, height: 2160, refreshHz: 30 },
  modes: [
    { width: 3840, height: 2160, refreshHz: 30 },
    { width: 1920, height: 1080, refreshHz: 60 },
    { width: 1920, height: 1080, refreshHz: 50 },
  ],
  sizeMm: { width: 1400, height: 790 },
};
const profile = { width: 1280, height: 800, depth: "rgb" as const, refreshSecs: 1, animated: true };
const screen = (display: DisplayInfo | null): Pick<ScreenSummary, "display" | "profile"> => ({ display, profile });

describe("what was detected, in plain words", () => {
  it("names the mode and how wide the screen is when it said", () => {
    expect(detectedLine(screen(tv))).toBe("1920 x 1080, 60 Hz, 140 cm wide");
    expect(widthCm(tv)).toBe(140);
    expect(sourceLine(tv)).toBe("HDMI-A-1");
  });
  it("says the mode alone without a size, and the profile for a screen that never said", () => {
    expect(detectedLine(screen({ ...tv, sizeMm: undefined }))).toBe("1920 x 1080, 60 Hz");
    expect(detectedLine(screen({ kind: "browser", mode: { width: 2880, height: 1800, refreshHz: 0 }, modes: [], pixelRatio: 2 }))).toBe("2880 x 1800");
    expect(detectedLine(screen(null))).toBe("1280 x 800");
    expect(sourceLine({ kind: "browser", mode: null, modes: [], pixelRatio: 2 })).toBe("A browser window, 2x pixels");
    expect(sourceLine(null)).toBeNull();
  });
  it("the screen's size is its mode, else the profile's", () => {
    expect(displaySize(screen(tv))).toEqual({ width: 1920, height: 1080 });
    expect(displaySize(screen(null))).toEqual({ width: 1280, height: 800 });
  });
});

describe("modes", () => {
  it("offers Best for this display first, then the screen's own list", () => {
    const o = modeOptions(tv);
    expect(o[0]).toEqual({ id: "auto", label: "Best for this display", hint: "3840 x 2160, 30 Hz" });
    expect(o.slice(1).map((x) => x.label)).toEqual(["3840 x 2160, 30 Hz", "1920 x 1080, 60 Hz", "1920 x 1080, 50 Hz"]);
    expect(modeOf(tv, "auto")).toBeNull();
    expect(modeOf(tv, modeId(tv.modes[2]!))).toEqual({ width: 1920, height: 1080, refreshHz: 50 });
    expect(modeLabel({ width: 800, height: 480, refreshHz: 0 })).toBe("800 x 480");
  });
  it("a screen that offered none cannot be given one", () => {
    expect(canChooseMode(tv)).toBe(true);
    expect(canChooseMode({ kind: "fbdev", mode: { width: 1920, height: 1080, refreshHz: 0 }, modes: [] })).toBe(false);
    expect(canChooseMode(null)).toBe(false);
    expect(modeOptions(null)).toEqual([{ id: "auto", label: "Best for this display", hint: undefined }]);
  });
});

describe("edges", () => {
  const e = { top: 0, right: 0, bottom: 0, left: 0 };
  it("move in half-percent steps between 0 and 10", () => {
    expect(clampEdge(2.3)).toBe(2.5);
    expect(clampEdge(-1)).toBe(0);
    expect(clampEdge(12)).toBe(10);
    expect(withEdge(e, "left", 1.5, false)).toEqual({ ...e, left: 1.5 });
  });
  it("same on all sides moves every edge together", () => {
    expect(withEdge({ ...e, left: 2 }, "top", 3, true)).toEqual({ top: 3, right: 3, bottom: 3, left: 3 });
    expect(allSame({ top: 3, right: 3, bottom: 3, left: 3 })).toBe(true);
    expect(allSame({ ...e, left: 1 })).toBe(false);
  });
  it("outlines the safe area in percents of the picture", () => {
    expect(safeAreaStyle({ top: 2.5, right: 1, bottom: 0, left: 10 })).toEqual({ left: "10%", top: "2.5%", right: "1%", bottom: "0%" });
  });
});
