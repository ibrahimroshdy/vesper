import { describe, expect, it } from "vitest";
import { loginPath, safeNext } from "./next";

describe("where sign-in returns to", () => {
  it("keeps a same-origin path with its query, so a scanned claim link opens the sheet", () => {
    expect(safeNext("/walls?claim=ABCDEF")).toBe("/walls?claim=ABCDEF");
    expect(safeNext("/layouts/living-room")).toBe("/layouts/living-room");
    expect(safeNext("/walls?claim=AB%20C#top")).toBe("/walls?claim=AB%20C#top");
  });
  it("falls back to Walls for nothing, or for /login itself", () => {
    expect(safeNext(null)).toBe("/walls");
    expect(safeNext("")).toBe("/walls");
    expect(safeNext("/login?next=/walls")).toBe("/walls");
    expect(safeNext("/login")).toBe("/walls");
  });
  it("refuses anything that could leave the panel (no open redirect)", () => {
    for (const bad of [
      "https://evil.example/walls",
      "//evil.example/walls",
      "/\\evil.example",
      "\\\\evil.example",
      "/\t/evil.example",
      "/%5Cevil.example",
      "javascript:alert(1)",
      "walls?claim=ABCDEF",
      " /walls",
      "http:/evil.example",
    ])
      expect(safeNext(bad), bad).toBe("/walls");
  });
  it("the gate's link to sign-in carries the page, query and all", () => {
    expect(loginPath("/walls", "?claim=ABCDEF")).toBe("/login?next=%2Fwalls%3Fclaim%3DABCDEF");
    expect(safeNext(new URLSearchParams(loginPath("/walls", "?claim=ABCDEF").split("?")[1]).get("next"))).toBe(
      "/walls?claim=ABCDEF",
    );
  });
});
