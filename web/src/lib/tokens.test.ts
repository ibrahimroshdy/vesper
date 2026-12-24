/**
 * The panel's colours are the screen's: tokens.css is the output of the vesper-core example
 * that reads palette.rs. Regenerate it and fail on any difference, so the panel and the screen
 * can never disagree about a colour. Also: the Inter the panel loads is the repo's own file.
 */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const repo = new URL("../../../", import.meta.url).pathname;

describe("tokens.css is generated from palette.rs", () => {
  it("matches `cargo run -q -p vesper-core --example css_tokens` byte for byte", () => {
    const fresh = execFileSync(
      "cargo",
      ["run", "-q", "-p", "vesper-core", "--example", "css_tokens"],
      { cwd: repo, encoding: "utf8", maxBuffer: 1 << 20 },
    );
    const committed = readFileSync(new URL("../tokens.css", import.meta.url), "utf8");
    expect(committed, "regenerate: cargo run -q -p vesper-core --example css_tokens > web/src/tokens.css").toBe(fresh);
  }, 600_000);
});

describe("the font is the screen's", () => {
  it("web/src/assets/Inter-latin.woff2 is assets/fonts-src/Inter-latin.woff2", () => {
    const ours = readFileSync(new URL("../assets/Inter-latin.woff2", import.meta.url));
    const screen = readFileSync(`${repo}assets/fonts-src/Inter-latin.woff2`);
    expect(ours.equals(screen)).toBe(true);
  });
});
