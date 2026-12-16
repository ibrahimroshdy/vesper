import { describe, expect, it } from "vitest";
import { classify, dismisses, offsetFor } from "./sheet-drag";

describe("dragging a sheet", () => {
  it("waits 6 px before deciding, then needs a 1.2 lean to be vertical", () => {
    expect(classify(2, 3)).toBe("pending");
    expect(classify(0, 10)).toBe("vertical");
    expect(classify(5, 5.9)).toBe("sideways");
    expect(classify(5, 6.1)).toBe("vertical");
    expect(classify(10, 2)).toBe("sideways");
  });

  it("follows a pull down, and gives only a little to a pull up", () => {
    expect(offsetFor(80)).toBe(80);
    expect(offsetFor(-50)).toBe(-10);
    expect(offsetFor(-500)).toBe(-20);
  });

  it("leaves past 30% of its height or on a flick, and springs back otherwise", () => {
    expect(dismisses(121, 400, 0)).toBe(true);
    expect(dismisses(119, 400, 0.1)).toBe(false);
    expect(dismisses(40, 400, 0.6)).toBe(true);
    expect(dismisses(-40, 400, 0.9)).toBe(false);
  });
});
