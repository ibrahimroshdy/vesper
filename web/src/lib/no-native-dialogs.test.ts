/**
 * Vesper draws its own dialogs.
 *
 * `window.confirm` / `alert` / `prompt` are the browser's, not this app's:
 * OS chrome, the origin printed above them, buttons that say "OK" instead of
 * what will happen, no way to mark the destructive choice, and they freeze
 * the tab while they sit there. They also turn up at exactly the wrong
 * moment — the instant something irreversible is about to happen, which is
 * when the interface should look most like itself.
 *
 * Same objection as the native `<select>`: a control that lines up with
 * nothing else on the page. Use `useConfirm()` from components/ui/confirm.
 *
 * A grep is a blunt guard and that is the point: it fails on the line that
 * introduces one, in CI, before anybody sees the dialog.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const ROOT = new URL("..", import.meta.url).pathname; // web/src

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) return sources(full);
    return /\.tsx?$/.test(name) && !name.endsWith(".test.ts") ? [full] : [];
  });
}

describe("no native browser dialogs", () => {
  it("nothing calls window.confirm, alert or prompt", () => {
    const offenders: string[] = [];
    for (const file of sources(ROOT)) {
      readFileSync(file, "utf8")
        .split("\n")
        .forEach((line, i) => {
          if (/\bwindow\.(confirm|alert|prompt)\s*\(/.test(line))
            offenders.push(`${file.replace(ROOT, "")}:${i + 1}  ${line.trim()}`);
        });
    }
    expect(
      offenders,
      `use useConfirm() from components/ui/confirm instead:\n${offenders.join("\n")}`,
    ).toEqual([]);
  });

  it("finds one when there is one", () => {
    // The guard above passes trivially if the pattern is wrong, so prove the
    // pattern matches the thing it is meant to catch.
    expect(/\bwindow\.(confirm|alert|prompt)\s*\(/.test('if (!window.confirm("x")) return;')).toBe(
      true,
    );
    expect(/\bwindow\.(confirm|alert|prompt)\s*\(/.test("const confirm = useConfirm();")).toBe(
      false,
    );
  });
});
