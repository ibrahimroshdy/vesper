// The docs build at two bases from one source (lib/base.mjs): /docs on every hub, /<repo> on a
// published copy. The pages are written with `/docs/` and rewritten at build time; these check the
// rewrite, the variables, and that a built copy at another base links nowhere under /docs/.
// Run after `npm run build`, with the same VESPER_DOCS_BASE the build had.
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { docsBase, docsSite, docsVersion, withBase } from '../lib/base.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(site, 'dist');

test('a leading /docs/ follows the base, and nothing else moves', () => {
  assert.equal(withBase('/docs/hub/deploy/', '/docs'), '/docs/hub/deploy/');
  assert.equal(withBase('/docs/hub/deploy/', '/vesper'), '/vesper/hub/deploy/');
  assert.equal(withBase('/docs/hub/deploy/#the-image', '/vesper'), '/vesper/hub/deploy/#the-image');
  assert.equal(withBase('/docs/', '/vesper'), '/vesper/');
  assert.equal(withBase('/docs', '/vesper'), '/vesper/');
  assert.equal(withBase('/docs/widgets/', '/'), '/widgets/');
  assert.equal(withBase('/docs/', '/'), '/');
  for (const href of ['/', '/screens/', '/display/', '/docsy/', 'https://example.com/docs/', '#top', './x/']) {
    assert.equal(withBase(href, '/vesper'), href);
  }
});

test('the variables: /docs and no site by default, a plain path and an http(s) site when set', () => {
  assert.equal(docsBase({}), '/docs');
  assert.equal(docsBase({ VESPER_DOCS_BASE: '/vesper/' }), '/vesper');
  assert.equal(docsBase({ VESPER_DOCS_BASE: '/' }), '/');
  assert.throws(() => docsBase({ VESPER_DOCS_BASE: 'vesper' }));
  assert.equal(docsSite({}), undefined);
  assert.equal(docsSite({ VESPER_DOCS_SITE: 'https://owner.github.io/' }), 'https://owner.github.io');
  assert.throws(() => docsSite({ VESPER_DOCS_SITE: 'ftp://owner.github.io' }));
  assert.equal(docsVersion({}), undefined);
  assert.equal(docsVersion({ APP_VERSION: 'dev' }), undefined);
  assert.equal(docsVersion({ APP_VERSION: 'v1.2.3' }), 'v1.2.3');
});

function html(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) html(p, out);
    else if (name.endsWith('.html')) out.push(p);
  }
  return out;
}

test('a copy built at another base has no link left under /docs/', { skip: docsBase() === '/docs' }, () => {
  assert.ok(existsSync(dist), 'docs-site/dist is missing: run `npm run build` first');
  const found = [];
  for (const file of html(dist)) {
    const text = readFileSync(file, 'utf8');
    for (const m of text.matchAll(/(?:href|src)="(\/docs(?:\/|#|")[^"]*)/g)) found.push(`${relative(dist, file)}: ${m[1]}`);
  }
  assert.deepEqual(found.slice(0, 20), []);
});
