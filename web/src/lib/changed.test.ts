import { describe, expect, it } from "vitest";
import { DESIGN_H, DESIGN_W, formatChanged, parseChanged, toPct } from "./changed";

describe("X-Vesper-Changed", () => {
  it("reads x,y,w,h groups split by semicolons, in design units", () => {
    expect(parseChanged("672,88,582,440;20,540,1240,184")).toEqual([
      { x: 672, y: 88, w: 582, h: 440 },
      { x: 20, y: 540, w: 1240, h: 184 },
    ]);
  });
  it("nothing changed is an empty header, or no header at all", () => {
    expect(parseChanged("")).toEqual([]);
    expect(parseChanged(null)).toEqual([]);
    expect(parseChanged(undefined)).toEqual([]);
  });
  it("skips a malformed group instead of failing the picture", () => {
    expect(parseChanged("1,2,3;4,5,6,7; ;a,b,c,d;8,9,10,0")).toEqual([{ x: 4, y: 5, w: 6, h: 7 }]);
  });
  it("tolerates spaces and decimals", () => {
    expect(parseChanged(" 10.5, 20 ,30,40 ")).toEqual([{ x: 10.5, y: 20, w: 30, h: 40 }]);
  });
  it("writes what it reads", () => {
    const r = [{ x: 1, y: 2, w: 3, h: 4 }, { x: 5, y: 6, w: 7, h: 8 }];
    expect(parseChanged(formatChanged(r))).toEqual(r);
  });
  it("places a rect on a picture of any size, as percentages of 1280 by 800", () => {
    expect(DESIGN_W).toBe(1280);
    expect(DESIGN_H).toBe(800);
    expect(toPct({ x: 640, y: 80, w: 320, h: 400 })).toEqual({ left: 50, top: 10, width: 25, height: 50 });
  });
});
