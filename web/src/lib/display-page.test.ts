/**
 * The browser screen's page (crates/vesper-server/src/display_page, spec "browser screens") must run on
 * TV browsers as old as Chromium 38 (2014). It is not built: what is in the repo is what a TV
 * runs. So: it parses as ES5 and nothing newer, it never touches an API those browsers lack,
 * and every newer API it does use (Wake Lock, full screen, blob URLs, a Promise an API hands
 * back) is feature-tested first.
 */
import { readFileSync } from "node:fs";
import * as acorn from "acorn";
import { describe, expect, it } from "vitest";

const dir = new URL("../../../crates/vesper-server/src/display_page/", import.meta.url);
const script = readFileSync(new URL("display.js", dir), "utf8");
const html = readFileSync(new URL("index.html", dir), "utf8");
const inline = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]!);

const es5 = (src: string) => acorn.parse(src, { ecmaVersion: 5, sourceType: "script" }) as unknown as Node;

type Node = acorn.Node & Record<string, unknown>;

/** Every node of a tree, with its ancestors (nearest last). */
function walk(node: Node, visit: (n: Node, up: Node[]) => void, up: Node[] = []) {
  visit(node, up);
  for (const v of Object.values(node)) {
    const kids = Array.isArray(v) ? v : [v];
    for (const k of kids) if (k && typeof k === "object" && typeof (k as Node).type === "string") walk(k as Node, visit, [...up, node]);
  }
}

/** The names a piece of code reads: identifiers and `.property` names, never strings or comments. */
function names(node: Node): string[] {
  const out: string[] = [];
  walk(node, (n) => {
    if (n.type === "Identifier") out.push(n.name as string);
  });
  return out;
}

/** `a.b.c` as text, for a member expression made of plain names. */
function path(n: Node | undefined): string | null {
  if (!n) return null;
  if (n.type === "Identifier") return n.name as string;
  if (n.type === "MemberExpression" && !n.computed) {
    const o = path(n.object as Node);
    return o ? `${o}.${(n.property as Node).name as string}` : null;
  }
  return null;
}

/** Names the script tests before use: in an if or ?: test, either side of && or ||, or typeof. */
function tested(ast: Node): Set<string> {
  const out = new Set<string>();
  walk(ast, (n) => {
    const tests: Node[] = [];
    if (n.type === "IfStatement" || n.type === "ConditionalExpression") tests.push(n.test as Node);
    if (n.type === "LogicalExpression") tests.push(n.left as Node, n.right as Node);
    if (n.type === "UnaryExpression" && (n.operator === "typeof" || n.operator === "!")) tests.push(n.argument as Node);
    for (const t of tests) for (const name of names(t)) out.add(name);
  });
  return out;
}

/** APIs no 2014 TV browser has: never used at all. */
const NEVER = [
  "fetch",
  "Promise",
  "Map",
  "Set",
  "WeakMap",
  "WeakSet",
  "Symbol",
  "Proxy",
  "Reflect",
  "URLSearchParams",
  "requestIdleCallback",
  "IntersectionObserver",
  "ResizeObserver",
  "structuredClone",
  "queueMicrotask",
  "assign",
  "includes",
  "startsWith",
  "endsWith",
  "find",
  "findIndex",
  "padStart",
  "padEnd",
  "closest",
  "append",
  "prepend",
  "replaceWith",
  "entries",
  "values",
  "classList",
];

/** Newer APIs the page may use, but only behind a feature test. */
const GUARDED = [
  "wakeLock",
  "requestFullscreen",
  "webkitRequestFullscreen",
  "webkitRequestFullScreen",
  "mozRequestFullScreen",
  "msRequestFullscreen",
  "requestAnimationFrame",
  "webkitRequestAnimationFrame",
  "createObjectURL",
  "revokeObjectURL",
  "getRandomValues",
  "matchMedia",
  "overrideMimeType",
  "Uint8Array",
  "ArrayBuffer",
  "Blob",
];

describe("the browser screen's page", () => {
  it("parses as ES5 and nothing newer, the inline scripts too", () => {
    expect(() => es5(script)).not.toThrow();
    expect(inline.length).toBeGreaterThan(0);
    for (const s of inline) expect(() => es5(s)).not.toThrow();
    expect(html).not.toMatch(/type="module"/);
  });

  it("the ES5 parser really refuses newer syntax", () => {
    for (const bad of ["let a = 1;", "const a = 1;", "var f = () => 1;", "var s = `x`;", "class A {}", "var {a} = b;", "async function f() {}", "var o = {a, b};", "for (var x of y) {}", "a ?? b;", "a?.b;", "f(...xs);"])
      expect(() => es5(bad), bad).toThrow();
  });

  it("never uses an API a 2014 TV browser lacks", () => {
    const used = new Set(names(es5(script)));
    expect(NEVER.filter((n) => used.has(n))).toEqual([]);
  });

  it("tests every newer API before it uses it", () => {
    const ast = es5(script);
    const used = new Set(names(ast));
    const checked = tested(ast);
    const unguarded = GUARDED.filter((n) => used.has(n) && !checked.has(n));
    expect(unguarded).toEqual([]);
    // The ones that make the page work at all are really there.
    for (const n of ["wakeLock", "requestFullscreen", "webkitRequestFullscreen", "createObjectURL", "requestAnimationFrame"]) expect(used, n).toContain(n);
  });

  it("calls .then only on what an API handed back, after checking it has one", () => {
    const ast = es5(script);
    const bare: string[] = [];
    walk(ast, (n, up) => {
      if (n.type !== "CallExpression") return;
      const callee = n.callee as Node;
      if (callee.type !== "MemberExpression" || (callee.property as Node).name !== "then") return;
      const thing = path(callee.object as Node);
      // An enclosing if (or &&) whose test reads `thing.then`.
      const guarded = up.some((a) => {
        const test = a.type === "IfStatement" ? (a.test as Node) : a.type === "LogicalExpression" ? (a.left as Node) : null;
        if (!test) return false;
        let found = false;
        walk(test, (t) => {
          if (t.type === "MemberExpression" && path(t) === `${thing}.then`) found = true;
        });
        return found;
      });
      if (!guarded) bare.push(`${thing}.then at ${n.start}`);
    });
    expect(bare).toEqual([]);
  });

  it("asks for full screen with every prefix, and keeps the screen awake", () => {
    for (const s of ["requestFullscreen", "webkitRequestFullscreen", "webkitRequestFullScreen", "mozRequestFullScreen", "msRequestFullscreen"])
      expect(script).toContain(`root.${s}`);
    expect(script).toContain('lock.request("screen")');
    expect(script).toContain("visibilitychange");
    expect(script).toContain("/display/keep-awake.mp4");
    expect(script).toContain("/display/keep-awake.webm");
    expect(html).toContain('name="apple-mobile-web-app-capable"');
    expect(html).toContain('name="mobile-web-app-capable"');
    expect(html).toContain('href="/display/manifest.webmanifest"');
  });
});
