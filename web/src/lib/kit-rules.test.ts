/**
 * The kit's rules, held by grep (D7 in docs/design/decisions.md):
 * - one of each: no raw <button> outside components/ui/;
 * - the closed type scale: no arbitrary or off-scale font size, nothing under 12 px;
 * - flat signage: no rounded corners, shadows, blur or gradients;
 * - copy: no middle dots, no ellipsis characters, no emoji.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import tailwind from "../../tailwind.config";
import { offenders, withoutComments } from "./no-native-controls.test";

const ROOT = new URL("..", import.meta.url).pathname;

function files(dir: string, ext: RegExp): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) return files(full, ext);
    return ext.test(name) && !/\.test\.tsx?$/.test(name) ? [full] : [];
  });
}

const tsx = files(ROOT, /\.tsx$/);
const code = files(ROOT, /\.tsx?$/).filter((f) => !f.includes("/mock/"));
const css = files(ROOT, /\.css$/);

describe("one of each", () => {
  it("no raw <button> outside components/ui/", () => {
    const outside = tsx.filter((f) => !f.includes("/components/ui/"));
    expect(offenders(/<button\b/, outside)).toEqual([]);
  });
});

describe("the closed type scale", () => {
  const scale = (tailwind.theme as unknown as { fontSize: Record<string, [string, unknown]> }).fontSize;

  it("is the five sizes, plus 16 px for fields so iOS does not zoom", () => {
    expect(Object.fromEntries(Object.entries(scale).map(([k, v]) => [k, v[0]]))).toEqual({
      display: "28px",
      title: "20px",
      body: "15px",
      small: "13px",
      label: "12px",
      field: "16px",
    });
  });

  it("nothing is under 12 px", () => {
    for (const [k, [size]] of Object.entries(scale)) expect(parseFloat(size), k).toBeGreaterThanOrEqual(12);
  });

  it("no arbitrary sizes in code, no inline fontSize, no font-size in CSS but the scale", () => {
    expect(offenders(/\btext-\[\d/, tsx)).toEqual([]);
    expect(offenders(/fontSize\s*:/, tsx)).toEqual([]);
    const allowed = new Set(Object.values(scale).map(([s]) => s));
    const bad = css.flatMap((f) =>
      [...withoutComments(readFileSync(f, "utf8")).matchAll(/font-size:\s*([^;]+);/g)]
        .map((m) => m[1]!.trim())
        .filter((s) => !allowed.has(s))
        .map((s) => `${f.replace(ROOT, "")}: ${s}`),
    );
    expect(bad).toEqual([]);
  });

  it("text-field only on fields", () => {
    const lines = offenders(/\btext-field\b/, tsx);
    expect(lines.every((l) => l.startsWith("components/ui/"))).toBe(true);
  });
});

describe("flat signage", () => {
  it("no rounded corners, shadows, blur or gradients in classes", () => {
    expect(offenders(/\b(rounded(?!-none)(-[a-z0-9[\]]+)?|shadow(-[a-z0-9[\]]+)?|blur(-[a-z0-9]+)?|backdrop-blur|bg-gradient-[a-z-]+)\b/, tsx)).toEqual([]);
  });
  it("no box-shadow, blur, gradient or radius in CSS", () => {
    expect(
      offenders(/box-shadow:\s*(?!none)|filter:\s*blur|gradient\(|border-radius:\s*(?!0)/, css),
    ).toEqual([]);
  });
  it("the theme has no radius or shadow to reach for", () => {
    const t = tailwind.theme as unknown as Record<string, Record<string, string>>;
    expect(t.borderRadius).toEqual({ none: "0" });
    expect(t.boxShadow).toEqual({ none: "none" });
  });
});

describe("copy", () => {
  it("no middle dots, no ellipsis characters, no emoji", () => {
    expect(offenders(/\u00b7|\u2026|\.\.\.(?![a-zA-Z_{([])/, code)).toEqual([]);
    expect(offenders(/\p{Extended_Pictographic}/u, code)).toEqual([]);
  });
});

describe("the guards catch what they are meant to catch", () => {
  it("each pattern matches its offence and not its cure", () => {
    expect(/<button\b/.test('<button type="button">')).toBe(true);
    expect(/<button\b/.test("<Button>")).toBe(false);
    expect(/\btext-\[\d/.test('className="text-[11px]"')).toBe(true);
    const flat = /\b(rounded(?!-none)(-[a-z0-9[\]]+)?|shadow(-[a-z0-9[\]]+)?|blur(-[a-z0-9]+)?|backdrop-blur|bg-gradient-[a-z-]+)\b/;
    for (const bad of ["rounded-lg", "rounded", "shadow-xl", "backdrop-blur", "bg-gradient-to-r"]) expect(flat.test(bad), bad).toBe(true);
    expect(flat.test("rounded-none")).toBe(false);
    expect(/\u00b7|\u2026/.test("Online \u00b7 v1")).toBe(true);
  });
});
