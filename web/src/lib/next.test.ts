import { describe, expect, it } from "vitest";
import { loginPath, safeNext } from "./next";

describe("where sign-in returns to", () => {
  it("keeps a same-origin path with its query, so a scanned claim link opens the sheet", () => {
    expect(safeNext("/screens?claim=ABCDEF")).toBe("/screens?claim=ABCDEF");
    expect(safeNext("/layouts/living-room")).toBe("/layouts/living-room");
    expect(safeNext("/screens?claim=AB%20C#top")).toBe("/screens?claim=AB%20C#top");
  });
  it("falls back to Screens for nothing, or for /login itself", () => {
    expect(safeNext(null)).toBe("/screens");
    expect(safeNext("")).toBe("/screens");
    expect(safeNext("/login?next=/screens")).toBe("/screens");
    expect(safeNext("/login")).toBe("/screens");
  });
  it("refuses anything that could leave the panel (no open redirect)", () => {
    for (const bad of [
      "https://evil.example/screens",
      "//evil.example/screens",
      "/\\evil.example",
      "\\\\evil.example",
      "/\t/evil.example",
      "/%5Cevil.example",
      "javascript:alert(1)",
      "screens?claim=ABCDEF",
      " /screens",
      "http:/evil.example",
    ])
      expect(safeNext(bad), bad).toBe("/screens");
  });
  it("the gate's link to sign-in carries the page, query and all", () => {
    expect(loginPath("/screens", "?claim=ABCDEF")).toBe("/login?next=%2Fscreens%3Fclaim%3DABCDEF");
    expect(safeNext(new URLSearchParams(loginPath("/screens", "?claim=ABCDEF").split("?")[1]).get("next"))).toBe(
      "/screens?claim=ABCDEF",
    );
  });
});
