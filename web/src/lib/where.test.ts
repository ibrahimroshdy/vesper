import { describe, expect, it } from "vitest";
import { docs, file, inPanel } from "./where";

describe("where the panel is", () => {
  it("on a hub, paths are the router's own and the documentation is at /docs", () => {
    expect(inPanel("/screens/kitchen")).toBe("/screens/kitchen");
    expect(docs("hub/environment/")).toBe("/docs/hub/environment/");
    expect(file("licence.txt")).toBe("/licence.txt");
  });
  it("one folder down, the folder comes off", () => {
    expect(inPanel("/vesper/demo/screens/kitchen", "/vesper/demo")).toBe("/screens/kitchen");
    expect(inPanel("/vesper/demo", "/vesper/demo")).toBe("/");
    expect(inPanel("/vesper/demonstration", "/vesper/demo")).toBe("/vesper/demonstration");
  });
});
