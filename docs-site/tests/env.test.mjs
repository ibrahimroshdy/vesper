// The environment page lists every variable the vesper binary reads, and only those. The Rust
// sources are read for std::env::var("X"), var_os("X"), option_env!("X") and the env("X")
// closures; a variable missing from the page, or a row the code no longer reads, fails.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const crates = join(site, '../crates');
const page = join(site, 'src/content/docs/hub/environment.md');

function rust(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) rust(p, out);
    else if (name.endsWith('.rs')) out.push(p);
  }
  return out;
}

export function readByCode() {
  const names = new Set();
  const pattern = /(?:env::var(?:_os)?|option_env!|\benv)\(\s*"([A-Z][A-Z0-9_]*)"\s*\)/g;
  for (const file of rust(crates)) {
    for (const m of readFileSync(file, 'utf8').matchAll(pattern)) {
      if (m[1].startsWith('CARGO_') || m[1] === 'OUT_DIR') continue; // Cargo's own, at build time
      names.add(m[1]);
    }
  }
  return names;
}

export function listedOnPage() {
  const names = new Set();
  for (const line of readFileSync(page, 'utf8').split('\n')) {
    const m = line.match(/^\| `([A-Z][A-Z0-9_]*)` \|/);
    if (m) names.add(m[1]);
  }
  return names;
}

test('the code reads the variables we expect it to find at all', () => {
  const code = readByCode();
  for (const n of ['DATA_DIR', 'VESPER_PASSWORD_HASH', 'VESPER_WALL_URL', 'PORT']) assert.ok(code.has(n), `${n} not found in crates/`);
});

test('every variable the code reads is on the environment page', () => {
  const listed = listedOnPage();
  const missing = [...readByCode()].filter((n) => !listed.has(n)).sort();
  assert.deepEqual(missing, [], `add to src/content/docs/hub/environment.md: ${missing.join(', ')}`);
});

test('every variable on the environment page is read by the code', () => {
  const code = readByCode();
  const stale = [...listedOnPage()].filter((n) => !code.has(n)).sort();
  assert.deepEqual(stale, [], `the code no longer reads: ${stale.join(', ')}`);
});
