/**
 * The panel's editor against the hub's own catalog, not the mock's: `fixtures/hub/catalog.json`
 * is the vesper-core registry's templates, screens and widgets (a Rust test fails when it
 * drifts). Every built-in screen resolves, every option is a type the panel has a control for,
 * every default passes the panel's check, and the rules the hub keeps (one place per wall, MONEY
 * reads `money`, checks and machines from the widgets route) hold in the panel's reading of it.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { Catalog, Layout, ScreenDef, ScreenTemplate, WidgetDef } from "../api/types";
import { OPTION_TYPES, SCREENS, SIZES } from "../api/types";
import { catalog as mockCatalog } from "../mock/catalog";
import { defaultLayout } from "../mock/seed";
import { checksFrom, machinesFrom } from "./live-lists";
import { addCustomScreen, checkOption, inheritedValue, optionValue, resolveScreen, screenPosters, valueChips, widgetsFitting, withOption } from "./widgets";

const hub = JSON.parse(readFileSync(new URL("../../../fixtures/hub/catalog.json", import.meta.url), "utf8")) as {
  templates: ScreenTemplate[];
  screens: ScreenDef[];
  widgets: WidgetDef[];
};
// The clock-bound parts (posters, formats, zones) the mock builds the same way the hub does.
const cat: Catalog = { ...mockCatalog(Date.parse("2026-11-12T10:00:00Z")), ...hub };
const base = (): Layout => ({ ...defaultLayout(), screens: {}, custom: [] });

const fixture = (name: string) => JSON.parse(readFileSync(new URL(`../../../fixtures/live/${name}`, import.meta.url), "utf8"));

describe("the hub's catalog, read by the panel", () => {
  it("every built-in screen resolves to its template with a known widget in every region", () => {
    expect(hub.screens.map((s) => s.id)).toEqual([...SCREENS]);
    for (const id of SCREENS) {
      const s = resolveScreen(base(), cat, id)!;
      expect(s, id).not.toBeNull();
      for (const r of s.regions) expect(r.def, `${id}.${r.region.id}`).toBeDefined();
    }
  });

  it("every option is a type the panel draws, and every default passes its check", () => {
    const sizes = new Set<string>(SIZES);
    for (const w of hub.widgets) {
      for (const s of w.sizes) expect(sizes.has(s), `${w.kind} ${s}`).toBe(true);
      for (const o of w.options) {
        expect(OPTION_TYPES as readonly string[], `${w.kind}.${o.key}`).toContain(o.type);
        expect(checkOption(o, o.default), `${w.kind}.${o.key}`).toBeNull();
      }
    }
  });

  it("every region's values read as words, with no ellipsis and no middle dot", () => {
    for (const id of SCREENS) {
      const l = base();
      const s = resolveScreen(l, cat, id)!;
      for (const r of s.regions) {
        const chips = valueChips(r.def!, r.spec, { layout: l, catalog: cat, screen: id });
        for (const c of chips) expect(c, `${id}.${r.region.id}`).not.toMatch(/\u2026|\u00b7|\.\.\./);
      }
      screenPosters(cat, s);
    }
  });

  it("one place per wall: no weather or prayer widget has a place; the map's home is its own", () => {
    for (const kind of ["weather-now", "weather-tiles", "weather-24h", "next-prayer", "prayer-list"])
      expect(hub.widgets.find((w) => w.kind === kind)!.options.some((o) => o.type === "place"), kind).toBe(false);
    const london = { name: "London", country: "United Kingdom", admin: "England", lat: 51.5, lon: -0.13, zone: "Europe/London" };
    const l = withOption(base(), cat, "world", "map", "home", london);
    expect(l.home).toBeNull();
    expect(l.screens.world!.regions.map!.options.home).toEqual(london);
  });

  it("MARKETS reads `markets` and MONEY reads `money` while their boards are unset", () => {
    const l = { ...base(), markets: ["^GSPC"], money: ["GC=F"] };
    const symbols = hub.widgets.find((w) => w.kind === "ticker-board")!.options.find((o) => o.key === "symbols")!;
    expect(inheritedValue(l, "markets", symbols)).toEqual(["^GSPC"]);
    expect(inheritedValue(l, "money", symbols)).toEqual(["GC=F"]);
    // Adding to MONEY's unset board writes the layout's own list, which the hub's wall reads.
    const next = withOption(l, cat, "money", "hero", "symbols", ["GC=F", "SI=F"]);
    expect(next.money).toEqual(["GC=F", "SI=F"]);
    expect(next.screens.money).toBeUndefined();
  });

  it("checks and machines are listed by the ids the wall's widgets filter on", () => {
    const widgets = [fixture("homelab-gatus.json"), fixture("cluster.json")];
    expect(checksFrom(widgets).map((c) => c.id)).toContain("tools_photos");
    // Node names and the Proxmox host's name, as the cluster payload has them; the wall matches
    // these as well as the shorter words it draws (crates/vesper-core/tests/options.rs).
    expect(machinesFrom(widgets).map((m) => m.id)).toEqual(["pve", "k3s-node-01", "k3s-node-02"]);
  });

  it("the top bar's date is on by default: the short weekday, no year, the layout's date format (W13)", () => {
    const bar = hub.widgets.find((w) => w.kind === "top-bar")!;
    const at = (l: Layout, key: string) => {
      const o = bar.options.find((x) => x.key === key)!;
      return optionValue(o, { kind: "top-bar", options: (l.bar ?? {}) as Record<string, unknown> }, inheritedValue(l, "now", o));
    };
    const plain = base();
    expect(plain.bar).toBeUndefined();
    expect([at(plain, "date"), at(plain, "weekday"), at(plain, "year")]).toEqual([true, "short", false]);
    // The weekday and the year are the bar's own; the date's pattern is still the layout's.
    expect(bar.options.find((o) => o.key === "weekday")!.inherit).toBeUndefined();
    expect(bar.options.find((o) => o.key === "year")!.inherit).toBeUndefined();
    expect(bar.options.find((o) => o.key === "dateFormat")!.inherit).toBe("formats.date");
    expect(at({ ...plain, formats: { ...plain.formats, date: "day-month-dot" } }, "dateFormat")).toBe("day-month-dot");
    // A layout that saved the date off keeps it off.
    expect(at({ ...plain, bar: { date: false } }, "date")).toBe(false);
  });

  it("a new screen from every template fills each region with a widget that fits it", () => {
    for (const t of hub.templates) {
      const { layout, id } = addCustomScreen(base(), cat, t.id, "Test");
      const s = resolveScreen(layout, cat, id)!;
      for (const r of s.regions) {
        expect(widgetsFitting(cat, r.region.size).length, `${t.id}.${r.region.id}`).toBeGreaterThan(0);
        expect(r.def!.sizes, `${t.id}.${r.region.id}`).toContain(r.region.size);
      }
    }
  });
});
