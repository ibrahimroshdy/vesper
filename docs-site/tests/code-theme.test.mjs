// The code blocks' colours are Vesper's own: every hex in lib/code-palette.mjs is a token of
// web/src/tokens.css in the same palette (day in :root, night in .dark), and every text colour
// clears 4.5:1 on the block's black.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { CODE_PALETTES } from '../lib/code-palette.mjs';
import { contrast } from '../scripts/generate.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const tokens = readFileSync(join(site, '../web/src/tokens.css'), 'utf8');

function block(selector) {
  const start = tokens.indexOf(`${selector} {`);
  const body = tokens.slice(start, tokens.indexOf('}', start));
  return new Set([...body.matchAll(/\/\* (#[0-9A-F]{6}) \*\//g)].map((m) => m[1]));
}

const BLOCKS = { day: block(':root'), night: block('.dark') };
const TEXT = ['fg', 'keyword', 'string', 'number', 'variable', 'comment', 'entity'];

test('every code colour is a palette token of its own theme', () => {
  for (const [name, p] of Object.entries(CODE_PALETTES)) {
    for (const [role, hex] of Object.entries(p)) {
      if (role === 'scheme') continue;
      assert.ok(BLOCKS[name].has(hex.toUpperCase()), `${name}.${role} ${hex} is not in web/src/tokens.css`);
    }
  }
});

test('every code text colour clears 4.5:1 on the black', () => {
  for (const [name, p] of Object.entries(CODE_PALETTES)) {
    for (const role of TEXT) {
      const c = contrast(p[role], p.bg);
      assert.ok(c >= 4.5, `${name}.${role} ${p[role]} on ${p.bg} is ${c.toFixed(2)}:1`);
    }
  }
});
