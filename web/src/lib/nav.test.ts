import { describe, expect, it } from "vitest";
import { NAV, pageMeta, tabFor } from "./nav";

describe("navigation", () => {
  it("has the four tabs in order", () => {
    expect(NAV.map((n) => n.label)).toEqual(["Screens", "Layouts", "History", "Settings"]);
  });
  it("titles sub-pages and says where back goes", () => {
    expect(pageMeta("/screens/kitchen")).toEqual({ title: "Screen", back: "/screens" });
    expect(pageMeta("/screens/kitchen/mirror")).toEqual({ title: "Mirror", back: "/screens/kitchen" });
    expect(pageMeta("/layouts/living-room")).toEqual({ title: "Layout", back: "/layouts" });
    expect(pageMeta("/layouts/living-room/pages/weather")).toEqual({ title: "Page", back: "/layouts/living-room" });
    expect(pageMeta("/templates")).toEqual({ title: "Templates", back: "/layouts" });
    expect(pageMeta("/messages")).toEqual({ title: "Messages", back: "/screens" });
    expect(pageMeta("/nowhere")).toEqual({ title: "Vesper" });
  });
  it("Templates lights the Layouts tab, Messages the Screens tab", () => {
    expect(tabFor("/templates")).toBe("/layouts");
    expect(tabFor("/messages")).toBe("/screens");
    expect(tabFor("/screens/kitchen")).toBe("/screens");
    expect(tabFor("/login")).toBeNull();
  });
});
