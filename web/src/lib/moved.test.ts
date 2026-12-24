import { describe, expect, it } from "vitest";
import { movedPath } from "./moved";

describe("movedPath", () => {
  it("takes an address from before 0.7 to the same thing now", () => {
    expect(movedPath("/walls")).toBe("/screens");
    expect(movedPath("/walls/kitchen")).toBe("/screens/kitchen");
    expect(movedPath("/walls/kitchen/mirror")).toBe("/screens/kitchen/mirror");
    expect(movedPath("/layouts/home/screens/markets")).toBe("/layouts/home/pages/markets");
  });

  it("leaves today's addresses alone", () => {
    for (const p of ["/screens/walls", "/layouts/walls", "/layouts/screens/pages/now"]) expect(movedPath(p)).toBe(p);
  });
});
