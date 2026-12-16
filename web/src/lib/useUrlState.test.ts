import { describe, expect, it } from "vitest";
import { readList, writeList } from "./useUrlState";

const spec = {
  defaults: { q: "", status: "", group: "layout" },
  allowed: { status: ["online", "offline"], group: ["layout", "none"] },
};

describe("a list's place in the URL", () => {
  it("reads defaults from an empty URL", () => {
    expect(readList(new URLSearchParams(), spec)).toEqual({
      q: "",
      status: "",
      group: "layout",
      page: "1",
    });
  });

  it("ignores values it does not allow and pages below 2", () => {
    const s = readList(new URLSearchParams("status=gone&group=none&page=0"), spec);
    expect(s).toMatchObject({ status: "", group: "none", page: "1" });
  });

  it("keeps defaults out of the URL", () => {
    const p = writeList(new URLSearchParams("q=kit"), spec, { q: "", group: "layout" });
    expect(p.toString()).toBe("");
  });

  it("a new search or filter goes back to page 1", () => {
    const p = writeList(new URLSearchParams("q=a&page=3"), spec, { q: "ab" });
    expect(p.toString()).toBe("q=ab");
  });

  it("a page change keeps the search", () => {
    const p = writeList(new URLSearchParams("q=a"), spec, { page: 2 });
    expect(p.toString()).toBe("q=a&page=2");
    expect(writeList(p, spec, { page: 1 }).toString()).toBe("q=a");
  });

  it("leaves other params alone (an open sheet stays open)", () => {
    const p = writeList(new URLSearchParams("screen=markets"), spec, { status: "online" });
    expect(p.toString()).toBe("screen=markets&status=online");
  });
});
