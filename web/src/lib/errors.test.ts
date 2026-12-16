import { describe, expect, it } from "vitest";
import { HubError } from "../api/client";
import { errorMessage } from "./errors";

describe("one error mapping", () => {
  it("keeps the hub's sentence for a refusal", () => {
    expect(errorMessage(new HubError(409, "Kitchen uses this layout"))).toBe("Kitchen uses this layout");
    expect(errorMessage(new HubError(422, "A screen stays 8 to 60 seconds", "rotation[1].dwell"))).toBe(
      "A screen stays 8 to 60 seconds",
    );
  });
  it("never shows a status code", () => {
    expect(errorMessage(new HubError(500, "The hub answered 500"))).toBe(
      "The hub had a problem. Try again in a moment.",
    );
    expect(errorMessage(new TypeError("Failed to fetch"))).toMatch(/Can't reach the hub/);
  });
});
