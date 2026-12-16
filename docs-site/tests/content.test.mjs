// The house rules for every page and the README: no middle dots, no emoji, no ellipsis
// character (words are never cut short). Generated pages included: run after `npm run gen`.
// An ellipsis in quotes names the rule itself (decisions.md D11: No "…" anywhere) and passes.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');

function files(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) files(p, out);
    else if (/\.(md|mdx|astro|mjs|css)$/.test(name)) out.push(p);
  }
  return out;
}

const all = [
  ...files(join(site, 'src')),
  join(site, 'astro.config.mjs'),
  join(repo, 'README.md'),
  join(repo, 'LICENSE'),
  ...files(join(repo, '.github')),
  join(repo, 'docs/runbooks/repo-settings.md'),
  join(repo, 'scripts/repo-settings.sh'),
];

const RULES = [
  ['a middle dot', /·/u],
  ['an ellipsis character', /…/u],
  ['an emoji', /[\u{1F000}-\u{1FAFF}\u{2600}-\u{27BF}\u{FE0F}]/u],
];

test('no middle dots, emoji or ellipsis characters in the docs and the repo face', () => {
  const found = [];
  for (const file of all) {
    let text;
    try {
      text = readFileSync(file, 'utf8');
    } catch {
      continue; // not written yet
    }
    text.split('\n').forEach((raw, i) => {
      const line = raw.replaceAll('"\u2026"', '');
      for (const [what, re] of RULES) if (re.test(line)) found.push(`${relative(repo, file)}:${i + 1}: ${what}`);
    });
  }
  assert.deepEqual(found, []);
});
