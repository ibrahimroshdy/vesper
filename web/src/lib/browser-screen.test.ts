import { describe, expect, it } from "vitest";
import type { BrowserInfo, DisplayInfo } from "../api/types";
import {
  awakeWords,
  browserFacts,
  browserLine,
  browserRows,
  isBrowserScreen,
  picturesWords,
  renderSizeOf,
  renderSizeOptions,
  sizeFor,
} from "./browser-screen";

const tv: BrowserInfo = {
  name: "Chrome",
  version: "38.0.2125.102",
  os: "webOS TV",
  userAgent: "Mozilla/5.0 (Web0S; Linux/SmartTV) AppleWebKit/537.36 Chrome/38.0.2125.102 Safari/537.36",
  screen: { width: 1920, height: 1080 },
  window: { width: 1920, height: 1080 },
  orientation: "landscape",
  refreshHz: 60,
  fps: 0.98,
  frameMs: 140,
  frame: { width: 1920, height: 1080 },
  fullscreen: true,
  canFullscreen: true,
  wake: "video",
  installed: false,
};
const display = (b?: BrowserInfo, mode = { width: 1920, height: 1080, refreshHz: 60 }, pixelRatio = 1): DisplayInfo => ({
  kind: "browser",
  mode,
  modes: [],
  pixelRatio,
  ...(b ? { browser: b } : {}),
});

describe("a browser screen in plain words", () => {
  it("names the browser by its major version and the system under it", () => {
    expect(browserLine(tv)).toBe("Chrome 38 on webOS TV");
    expect(browserLine({ name: "Safari", version: "17.4", os: "iPadOS 17" })).toBe("Safari 17 on iPadOS 17");
    expect(browserLine({ name: "Firefox", version: "128.0" })).toBe("Firefox 128");
    expect(browserLine({ name: "A browser", version: "", os: "Tizen" })).toBe("A browser on Tizen");
    expect(browserLine({})).toBe("A browser");
  });

  it("says the screen, its refresh, how often the picture comes, full screen and what keeps it awake in one line", () => {
    expect(browserFacts(display(tv))).toBe("1920 x 1080, 60 Hz, 1 picture a second, full screen, kept awake by video");
    expect(browserFacts(display({ ...tv, fps: 0.5, fullscreen: false, wake: "wake-lock", refreshHz: undefined }))).toBe(
      "1920 x 1080, a picture every 2 s, not full screen, kept awake by Wake Lock",
    );
    expect(browserFacts(display({ ...tv, wake: "none", installed: true, fullscreen: false, canFullscreen: false }))).toBe(
      "1920 x 1080, 60 Hz, 1 picture a second, from the home screen, nothing keeps it awake",
    );
    expect(browserFacts(display({ ...tv, fullscreen: false, canFullscreen: false, installed: false }))).toBe(
      "1920 x 1080, 60 Hz, 1 picture a second, cannot go full screen in this browser, kept awake by video",
    );
  });

  it("counts pictures as a person would say them", () => {
    expect(picturesWords(1)).toBe("1 picture a second");
    expect(picturesWords(0.96)).toBe("1 picture a second");
    expect(picturesWords(2)).toBe("2 pictures a second");
    expect(picturesWords(0.5)).toBe("a picture every 2 s");
    expect(picturesWords(0.3)).toBe("a picture every 3 s");
    expect(picturesWords(0.01)).toBe("a picture every 100 s");
    expect(picturesWords(0)).toBe("no pictures lately");
    expect(picturesWords(undefined)).toBeNull();
  });

  it("says what keeps it awake, or that nothing does", () => {
    expect(awakeWords("wake-lock")).toBe("kept awake by Wake Lock");
    expect(awakeWords("video")).toBe("kept awake by video");
    expect(awakeWords("none")).toBe("nothing keeps it awake");
    expect(awakeWords(undefined)).toBeNull();
  });

  it("lists every reading, and nothing it did not send", () => {
    const rows = browserRows(display(tv, { width: 2048, height: 1536, refreshHz: 60 }, 2));
    const by = Object.fromEntries(rows.map((r) => [r.label, r.value]));
    expect(by).toMatchObject({
      Browser: "Chrome 38.0.2125.102",
      System: "webOS TV",
      Display: "1920 x 1080",
      Window: "1920 x 1080, 2x pixels",
      "Drawn at": "2048 x 1536",
      Turned: "Landscape",
      Refresh: "60 Hz, measured",
      Pictures: "1 picture a second",
      "Each picture arrives in": "140 ms",
      "Pictures arrive at": "1920 x 1080",
      "Full screen": "Yes",
      "Kept awake by": "Video, a tiny muted one kept playing",
      Opened: "In the browser",
    });
    const bare = browserRows(display({ name: "Chrome", version: "120" }));
    expect(bare.map((r) => r.label)).toEqual(["Browser", "Drawn at"]);
    expect(browserRows(display({ ...tv, wake: "none", orientation: "portrait", installed: true })).find((r) => r.label === "Kept awake by")?.value).toBe(
      "Nothing: tap the screen once",
    );
  });

  it("knows a browser screen", () => {
    expect(isBrowserScreen(display(tv))).toBe(true);
    expect(isBrowserScreen({ kind: "drm", mode: null, modes: [] })).toBe(false);
    expect(isBrowserScreen(null)).toBe(false);
  });
});

describe("a browser screen's picture size", () => {
  it("keeps the screen's shape, as the hub does", () => {
    expect(sizeFor("match", { width: 1920, height: 1080 })).toEqual({ width: 1920, height: 1080 });
    expect(sizeFor("half", { width: 1920, height: 1080 })).toEqual({ width: 960, height: 540 });
    expect(sizeFor("1280x720", { width: 1024, height: 768 })).toEqual({ width: 960, height: 720 });
    expect(sizeFor("1280x720", { width: 1536, height: 2048 })).toEqual({ width: 720, height: 960 });
    expect(sizeFor("1920x1080", { width: 960, height: 540 })).toEqual({ width: 1920, height: 1080 });
    // Within the hub's cap: 1920 by 1200, turned for an upright screen.
    expect(sizeFor("match", { width: 3840, height: 2160 })).toEqual({ width: 1920, height: 1080 });
    expect(sizeFor("match", { width: 1536, height: 2048 })).toEqual({ width: 1200, height: 1600 });
  });

  it("offers Match the screen first, each with the size it gives", () => {
    const o = renderSizeOptions(display(tv));
    expect(o.map((x) => x.id)).toEqual(["match", "1920x1080", "1280x720", "half"]);
    expect(o.map((x) => x.label)).toEqual(["Match the screen", "1920 x 1080", "1280 x 720", "Half, for a slow TV"]);
    expect(o.map((x) => x.hint)).toEqual(["1920 x 1080", undefined, undefined, "960 x 540"]);
    const ipad = renderSizeOptions(display(tv, { width: 1536, height: 2048, refreshHz: 60 }));
    expect(ipad.map((x) => x.hint)).toEqual(["1200 x 1600", "1080 x 1440", "720 x 960", "768 x 1024"]);
    expect(renderSizeOf({ mode: null, rotate: 0, edges: { top: 0, right: 0, bottom: 0, left: 0 }, textScale: 100 })).toBe("match");
    expect(renderSizeOf({ mode: null, rotate: 0, edges: { top: 0, right: 0, bottom: 0, left: 0 }, textScale: 100, renderSize: "half" })).toBe("half");
  });
});
