import { describe, expect, it } from "vitest";
import { shouldPoll } from "./live-image";

describe("the mirror polls only while it can be seen", () => {
  it("pauses when the tab is hidden or the picture is off screen", () => {
    expect(shouldPoll(true, true, true)).toBe(true);
    expect(shouldPoll(false, true, true)).toBe(false);
    expect(shouldPoll(true, false, true)).toBe(false);
    expect(shouldPoll(true, true, false)).toBe(false);
  });
});
