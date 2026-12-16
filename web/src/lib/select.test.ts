import { describe, expect, it } from "vitest";
import { filterOptions, moveHighlight, noMatchText, typeaheadIndex, wantsSearch } from "./select";
import { nextItem, normalizeMenu } from "./menu";

const zones = ["Africa/Cairo", "America/New_York", "Europe/London", "Asia/Tokyo"].map((z) => ({
  id: z,
  label: z,
}));

describe("select", () => {
  it("offers search past seven options", () => {
    expect(wantsSearch(7)).toBe(false);
    expect(wantsSearch(8)).toBe(true);
  });
  it("finds a zone by a word inside it, best first", () => {
    expect(filterOptions(zones, "york").shown.map((o) => o.id)).toEqual(["America/New_York"]);
    expect(filterOptions(zones, "a").shown[0]!.id).toBe("Africa/Cairo");
  });
  it("caps a long list and says how many more", () => {
    const many = Array.from({ length: 250 }, (_, i) => ({ id: `z${i}`, label: `Zone ${i}` }));
    const r = filterOptions(many, "");
    expect(r.shown).toHaveLength(100);
    expect(r.hidden).toBe(150);
  });
  it("keys move within the list and stop at the ends", () => {
    expect(moveHighlight(0, "ArrowUp", 4)).toBe(0);
    expect(moveHighlight(3, "ArrowDown", 4)).toBe(3);
    expect(moveHighlight(1, "End", 4)).toBe(3);
  });
  it("typeahead jumps to the next match", () => {
    expect(typeaheadIndex(["Day", "Night", "Deep"], "d", 0)).toBe(2);
  });
  it("an empty search says what to do", () => {
    expect(noMatchText("zz")).toBe("No match for “zz”. Try fewer letters.");
  });
});

describe("menu", () => {
  it("a destructive item comes last, after one separator", () => {
    const m = normalizeMenu([
      { id: "a", label: "Rename" },
      { id: "d", label: "Delete", danger: true },
      "separator",
    ]);
    expect(m).toEqual([{ id: "a", label: "Rename" }, "separator", { id: "d", label: "Delete", danger: true }]);
  });
  it("arrows skip what cannot be used and wrap", () => {
    expect(nextItem([false, true, false], 0, "ArrowDown")).toBe(2);
    expect(nextItem([false, true, false], 2, "ArrowDown")).toBe(0);
  });
});
