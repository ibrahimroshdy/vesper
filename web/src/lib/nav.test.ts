import { describe, expect, it } from "vitest";
import { NAV, pageMeta, tabFor } from "./nav";

describe("navigation", () => {
  it("has the four tabs in order", () => {
    expect(NAV.map((n) => n.label)).toEqual(["Walls", "Layouts", "History", "Settings"]);
  });
  it("titles sub-pages and says where back goes", () => {
    expect(pageMeta("/walls/kitchen")).toEqual({ title: "Wall", back: "/walls" });
    expect(pageMeta("/walls/kitchen/mirror")).toEqual({ title: "Mirror", back: "/walls/kitchen" });
    expect(pageMeta("/layouts/living-room")).toEqual({ title: "Layout", back: "/layouts" });
    expect(pageMeta("/layouts/living-room/screens/weather")).toEqual({ title: "Screen", back: "/layouts/living-room" });
    expect(pageMeta("/templates")).toEqual({ title: "Templates", back: "/layouts" });
    expect(pageMeta("/messages")).toEqual({ title: "Messages", back: "/walls" });
    expect(pageMeta("/nowhere")).toEqual({ title: "Vesper" });
  });
  it("Templates lights the Layouts tab, Messages the Walls tab", () => {
    expect(tabFor("/templates")).toBe("/layouts");
    expect(tabFor("/messages")).toBe("/walls");
    expect(tabFor("/walls/kitchen")).toBe("/walls");
    expect(tabFor("/login")).toBeNull();
  });
});
