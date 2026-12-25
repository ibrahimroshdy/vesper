import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { createClient } from "../api/client";
import type { Picture } from "../mock/hub";
import { exampleWidgets } from "./data";
import { drawWith } from "./draw";
import { demoHub } from "./hub";

// The whole of the hub's catalog, as the demo is built with (mock/catalog.ts).
vi.hoisted(() => vi.stubEnv("VITE_DEMO", "1"));

// 12:30 in Los Angeles, the example's place.
const NOON = Date.parse("2026-10-22T19:30:00Z");
const start = async () => {
  const asked: Picture[] = [];
  const to = await demoHub(
    (p) => {
      asked.push(p);
      return new Uint8Array([0x42, 0x4d]);
    },
    () => NOON,
  );
  return { api: createClient(to), asked };
};

describe("the demo's hub", () => {
  it("opens signed in, on two screens and one waiting", async () => {
    const { api } = await start();
    expect(await api.me()).toBe(true);
    expect((await api.screens({})).items.map((s) => s.name).sort()).toEqual(["Kitchen", "Living room"]);
    expect((await api.screens({})).pending.map((p) => p.code)).toEqual(["KQ7DXM"]);
  });

  it("has a history, and one change is an agent's", async () => {
    const { items } = await (await start()).api.versions({});
    expect(items[0]).toMatchObject({ agent: "Desk agent" });
    expect(items.some((v) => v.summary.includes("AGENDA"))).toBe(true);
  });

  it("asks the renderer for its pictures, at the hour it is", async () => {
    const { api, asked } = await start();
    await api.preview("living-room", (await api.layout("living-room")).layout, { page: "now" });
    expect(asked[0]).toMatchObject({ page: "now", at: NOON });
    expect(asked[0]!.layout.home?.name).toBe("Los Angeles");
  });
});

describe("the demo's data", () => {
  it("is signed as example data and read this minute", () => {
    for (const w of exampleWidgets(NOON)) {
      if (w.id !== "calendar") expect(w.source).toBe("Example data");
      expect(NOON - Date.parse(w.updatedAt!)).toBeLessThan(30_000);
    }
  });

  it("moves with the day: the weather's hours start now, the calendar's days today", () => {
    const by = (id: string, ms: number) => exampleWidgets(ms).find((w) => w.id === id)!.payload as Record<string, unknown>;
    expect((by("weather", NOON).hourly as { time: string }[])[0]!.time).toBe("2026-10-22T12:00");
    expect(by("weather", NOON).isDay).toBe(true);
    expect(by("weather", NOON + 12 * 3_600_000).isDay).toBe(false);
    expect(by("calendar", NOON + 86_400_000).today).toBe("2026-10-23");
  });
});

/** As the page draws: `tools/demo.sh` puts the renderer there. */
const WASM = new URL("./vesper_demo.wasm", import.meta.url);
describe.skipIf(!existsSync(WASM))("the demo's pictures", () => {
  it("every page of every layout, a screen's own frame and a template are drawn", async () => {
    const { instance } = await WebAssembly.instantiate(readFileSync(WASM), {});
    const drawn = new Set<string>();
    const draw = drawWith(instance.exports);
    const api = createClient(
      await demoHub((p) => {
        drawn.add(p.page ?? "its turn");
        return draw(p);
      }),
    );
    for (const l of (await api.layouts({})).items) {
      const { layout } = await api.layout(l.slug);
      for (const s of layout.rotation) {
        const pic = await api.preview(l.slug, layout, { page: s.page });
        expect(pic.size).toBe(54 + 1280 * 800 * 4);
      }
    }
    for (const s of (await api.screens({})).items) expect((await api.mirror(s.slug)).size).toBeGreaterThan(54);
    expect(drawn.size).toBe(10);
  }, 30_000);
});
