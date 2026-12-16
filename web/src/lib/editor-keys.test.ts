import { describe, expect, it } from "vitest";
import { editorKey, nextRegion } from "./editor-keys";

const ev = (key: string, o: Partial<{ metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; typing: boolean }> = {}) => ({
  key,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  typing: false,
  ...o,
});

describe("the screen editor's keys", () => {
  it("arrows move between parts", () => {
    expect(editorKey(ev("ArrowLeft"))).toEqual({ kind: "move", dir: "left" });
    expect(editorKey(ev("ArrowDown"))).toEqual({ kind: "move", dir: "down" });
  });
  it("Enter opens, Escape closes", () => {
    expect(editorKey(ev("Enter"))).toEqual({ kind: "open" });
    expect(editorKey(ev("Escape"))).toEqual({ kind: "close" });
  });
  it("Cmd Z and Ctrl Z undo; Shift Cmd Z does not", () => {
    expect(editorKey(ev("z", { metaKey: true }))).toEqual({ kind: "undo" });
    expect(editorKey(ev("Z", { ctrlKey: true }))).toEqual({ kind: "undo" });
    expect(editorKey(ev("z", { metaKey: true, shiftKey: true }))).toBeNull();
  });
  it("nothing while typing in a field, except Escape", () => {
    expect(editorKey(ev("ArrowLeft", { typing: true }))).toBeNull();
    expect(editorKey(ev("z", { metaKey: true, typing: true }))).toBeNull();
    expect(editorKey(ev("Escape", { typing: true }))).toEqual({ kind: "close" });
  });
  it("other keys are not the editor's", () => {
    expect(editorKey(ev("a"))).toBeNull();
  });
});

describe("moving between parts of the picture", () => {
  // WEATHER's shape: a big left part, a right part, a strip under both.
  const regions = [
    { id: "now", x: 20, y: 88, w: 640, h: 440 },
    { id: "tiles", x: 672, y: 88, w: 588, h: 440 },
    { id: "hours", x: 20, y: 540, w: 1240, h: 184 },
  ];
  it("goes to the nearest part that way", () => {
    expect(nextRegion(regions, "now", "right")).toBe("tiles");
    expect(nextRegion(regions, "tiles", "left")).toBe("now");
    expect(nextRegion(regions, "tiles", "down")).toBe("hours");
    expect(nextRegion(regions, "hours", "up")).toBe("now");
  });
  it("stays when nothing is that way", () => {
    expect(nextRegion(regions, "now", "left")).toBe("now");
    expect(nextRegion(regions, "now", "up")).toBe("now");
  });
  it("with nothing chosen, the first part", () => {
    expect(nextRegion(regions, null, "right")).toBe("now");
    expect(nextRegion([], null, "right")).toBeNull();
  });
});
