/**
 * The service worker caches the shell only: never /api, so never a mirror frame, a preview or
 * a list. Run public/sw.js against a fake worker scope and ask its fetch handler.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { stampWorker } from "./sw-build";

const src = readFileSync(new URL("../../public/sw.js", import.meta.url), "utf8");

function load() {
  const handlers: Record<string, (e: unknown) => void> = {};
  const self = {
    location: { origin: "https://vesper.test" },
    addEventListener: (t: string, h: (e: unknown) => void) => {
      handlers[t] = h;
    },
    skipWaiting: vi.fn(),
    clients: { claim: vi.fn() },
  };
  const caches = { open: vi.fn(() => Promise.resolve({ addAll: vi.fn(), put: vi.fn() })), match: vi.fn(() => Promise.resolve(undefined)), keys: vi.fn(() => Promise.resolve([])) };
  new Function("self", "caches", "fetch", src)(self, caches, vi.fn(() => Promise.resolve(new Response("x"))));
  const fetchEvent = (url: string, mode = "cors", method = "GET") => {
    const respondWith = vi.fn();
    handlers.fetch!({ request: { url, mode, method }, respondWith });
    return respondWith;
  };
  return { handlers, fetchEvent, self };
}

describe("a new release is a new worker", () => {
  const files = ["index.html", "assets/index-aaa111.js", "assets/screens-bbb222.js"];
  it("another build's files change sw.js, which is how a browser finds it", () => {
    const one = stampWorker(src, files);
    expect(one).not.toContain("@@");
    expect(stampWorker(src, ["index.html", "assets/index-aaa111.js", "assets/screens-ccc333.js"])).not.toBe(one);
  });
  it("the same files are the same worker, in whatever order they are listed", () => {
    expect(stampWorker(src, [...files].reverse())).toBe(stampWorker(src, files));
  });
  it("a worker without the mark fails the build", () => {
    expect(() => stampWorker("const VERSION = 1;", files)).toThrow(/@@BUILD@@/);
  });
});

describe("the service worker", () => {
  it("never answers /api, whatever it is", () => {
    const { fetchEvent } = load();
    for (const p of ["/api/v1/screens", "/api/v1/screens/kitchen/mirror.png", "/api/v1/screen/frame", "/api/v1/layouts/x/preview.png"])
      expect(fetchEvent(`https://vesper.test${p}`)).not.toHaveBeenCalled();
  });
  it("answers the shell and hashed files", () => {
    const { fetchEvent } = load();
    expect(fetchEvent("https://vesper.test/screens", "navigate")).toHaveBeenCalled();
    expect(fetchEvent("https://vesper.test/assets/index-abc.js")).toHaveBeenCalled();
  });
  it("leaves the hub's own pages alone: the docs, the browser screen, the browser mirror, the installer, the licence", () => {
    const { fetchEvent } = load();
    for (const p of [
      "/docs/",
      "/docs",
      "/docs/hub/deploy/",
      "/docs/_astro/x.css",
      "/display",
      "/display/",
      "/display/display.js",
      "/display/keep-awake.mp4",
      "/mirror",
      "/frame.png?t=1",
      "/install",
      "/kiosk/vesper?arch=aarch64",
      "/metrics",
      "/licence.txt",
      "/notices.txt",
    ]) {
      expect(fetchEvent(`https://vesper.test${p}`, "navigate"), p).not.toHaveBeenCalled();
      expect(fetchEvent(`https://vesper.test${p}`), p).not.toHaveBeenCalled();
    }
    // A panel route that merely starts with the same letters is still the panel's.
    expect(fetchEvent("https://vesper.test/docsy", "navigate")).toHaveBeenCalled();
  });
  it("leaves writes and other origins alone", () => {
    const { fetchEvent } = load();
    expect(fetchEvent("https://vesper.test/assets/x.js", "cors", "POST")).not.toHaveBeenCalled();
    expect(fetchEvent("https://elsewhere.test/x.js")).not.toHaveBeenCalled();
  });
  it("waits for the owner's Reload before taking over", () => {
    const { handlers, self } = load();
    handlers.message!({ data: { type: "SKIP_WAITING" } });
    expect(self.skipWaiting).toHaveBeenCalled();
    expect(src).not.toMatch(/install[\s\S]{0,200}skipWaiting/);
  });
});
