import { describe, expect, it } from "vitest";
import { pictureView } from "./picture-view";

describe("what a hub picture shows", () => {
  it("the picture once it has one, even when a later fetch failed", () => {
    expect(pictureView({ url: "blob:a", failed: false })).toBe("image");
    expect(pictureView({ url: "blob:a", failed: true })).toBe("image");
  });
  it("a failed picture says so instead of pulsing as a skeleton forever", () => {
    expect(pictureView({ url: null, failed: true })).toBe("failed");
  });
  it("the skeleton only while it is coming", () => {
    expect(pictureView({ url: null, failed: false })).toBe("loading");
  });
});
