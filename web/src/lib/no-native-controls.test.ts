/**
 * The panel draws its own controls (D10). A native `<select>` or an OS date
 * picker lines up with nothing else on the page and is a different object on every phone.
 * And phones never cut text: nothing in the panel truncates with an ellipsis.
 * A grep is a blunt guard and that is the point: it fails on the line that introduces one.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const ROOT = new URL("..", import.meta.url).pathname; // web/src

function sources(dir: string, ext = /\.tsx$/): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) return sources(full, ext);
    return ext.test(name) && !/\.test\.tsx?$/.test(name) ? [full] : [];
  });
}

const NATIVE_SELECT = /<select\b/;
const OS_PICKER = /type=["'{]+(date|time|datetime-local|month|week|color)["'}]+/;
const TRUNCATION = /\b(truncate|text-ellipsis|line-clamp-\d+)\b|text-overflow:\s*ellipsis/;

/** Comments may name the thing they replaced. Newlines stay, so line numbers do too. */
export const withoutComments = (src: string) =>
  src.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " ")).replace(/^\s*\/\/.*$/gm, "");

export function offenders(pattern: RegExp, files: string[]): string[] {
  return files.flatMap((file) =>
    withoutComments(readFileSync(file, "utf8"))
      .split("\n")
      .flatMap((line, i) =>
        pattern.test(line) ? [`${file.replace(ROOT, "")}:${i + 1}  ${line.trim()}`] : [],
      ),
  );
}

describe("no native controls", () => {
  it("nothing renders a <select>", () => {
    expect(offenders(NATIVE_SELECT, sources(ROOT))).toEqual([]);
  });

  it("nothing opens an OS date, time or colour picker", () => {
    expect(offenders(OS_PICKER, sources(ROOT))).toEqual([]);
  });

  it("nothing trims text with an ellipsis (the phone rule)", () => {
    expect(offenders(TRUNCATION, [...sources(ROOT), ...sources(ROOT, /\.css$/)])).toEqual([]);
  });

  it("the patterns catch what they are meant to catch", () => {
    expect(NATIVE_SELECT.test("<select value={x}>")).toBe(true);
    expect(NATIVE_SELECT.test("<Select value={x}>")).toBe(false);
    expect(OS_PICKER.test('<input type="date" />')).toBe(true);
    expect(OS_PICKER.test('<input type="search" />')).toBe(false);
    expect(TRUNCATION.test('className="truncate"')).toBe(true);
    expect(TRUNCATION.test("text-overflow: ellipsis;")).toBe(true);
  });
});
