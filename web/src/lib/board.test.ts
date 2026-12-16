import { describe, expect, it } from "vitest";
import { addToBoard, quoteWords } from "./board";

describe("a board of symbols", () => {
  it("adds to the end", () => {
    expect(addToBoard(["^GSPC"], "^DJI", 8)).toEqual({ list: ["^GSPC", "^DJI"] });
  });
  it("says why it will not, in three words or fewer", () => {
    expect(addToBoard(["^GSPC"], "^GSPC", 8)).toEqual({ error: "Already on board" });
    expect(addToBoard(["a", "b"], "c", 2)).toEqual({ error: "Board is full" });
  });
});

describe("a quote in words", () => {
  it("price, the day's move with its direction, and when", () => {
    const q = { price: 7738.99, changePct: 0.21223, at: "2026-10-28T15:26:21Z", source: "Yahoo Finance" };
    expect(quoteWords(q, Date.parse("2026-10-28T16:00:00Z"))).toBe("7,738.99, up 0.21% today, at 18:26");
  });
  it("falling, and a reading from an earlier day says which", () => {
    const q = { price: 17.26, changePct: -1.484, at: "2026-10-28T15:26:21Z", source: "Yahoo Finance" };
    expect(quoteWords(q, Date.parse("2026-11-12T10:00:00Z"))).toBe("17.26, down 1.48%, at 28 Oct, 18:26");
  });
  it("flat", () => {
    const q = { price: 5.028, changePct: 0, at: "2026-10-28T15:26:21Z", source: "Yahoo Finance" };
    expect(quoteWords(q, Date.parse("2026-10-28T16:00:00Z"))).toBe("5.03, flat today, at 18:26");
  });
  it("no reading says so instead of a number", () => {
    expect(quoteWords(null)).toBe("No price yet");
    expect(quoteWords(undefined)).toBe("No price yet");
  });
});
