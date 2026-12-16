import { describe, expect, it } from "vitest";
import { defaultLayout } from "../mock/seed";
import { moveIn, moveSlot, patchSlot } from "./layout-edit";

describe("layout edits are pure", () => {
  it("moves a slot and keeps the original", () => {
    const a = defaultLayout();
    const b = moveSlot(a, 6, 5);
    expect(b.rotation.map((s) => s.screen).slice(5, 7)).toEqual(["money", "markets"]);
    expect(a.rotation[5]!.screen).toBe("markets");
    expect(moveSlot(a, 0, 99)).toBe(a);
  });
  it("patches one slot", () => {
    const b = patchSlot(defaultLayout(), "sky", { dwell: 20, colour: "pink" });
    expect(b.rotation.find((s) => s.screen === "sky")).toMatchObject({ dwell: 20, colour: "pink" });
  });
  it("moves one entry of a list", () => {
    expect(moveIn(["A", "B", "C"], 2, 0)).toEqual(["C", "A", "B"]);
  });
});
