// Every widget and every template in the hub's catalog has its page, built: the reference is
// generated from fixtures/hub/catalog.json by scripts/generate.mjs, and this fails when a widget
// or a template has none, or a page misses one of its widget's options. Run after `npm run build`,
// with the same VESPER_DOCS_BASE the build had (lib/base.mjs; /docs when unset).
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { docsBase } from '../lib/base.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const catalog = JSON.parse(readFileSync(join(site, '../fixtures/hub/catalog.json'), 'utf8'));
const dist = join(site, 'dist');
// Links in the built pages carry the base: /docs on a hub, /<repo> on a published copy.
const base = docsBase();
const prefix = base === '/' ? '' : base;

const built = (path) => {
  const file = join(dist, path, 'index.html');
  assert.ok(existsSync(dist), 'docs-site/dist is missing: run `npm run build` first');
  assert.ok(existsSync(file), `no built page at ${prefix}/${path}/`);
  return readFileSync(file, 'utf8');
};

test('the catalog is not empty', () => {
  assert.ok(catalog.widgets.length > 0);
  assert.ok(catalog.templates.length > 0);
  assert.ok(catalog.screens.length > 0);
});

test('every catalog widget has a page that names every option', () => {
  for (const w of catalog.widgets) {
    const html = built(`widgets/${w.kind}`);
    assert.ok(html.includes(`<code dir="auto">${w.kind}</code>`) || html.includes(w.kind), `${w.kind}: kind not on its page`);
    for (const o of w.options) {
      assert.ok(html.includes(`>${o.key}</code>`), `${w.kind}: option ${o.key} not on its page`);
    }
  }
});

test('every catalog template has a page with its regions and a picture', () => {
  for (const t of catalog.templates) {
    const html = built(`templates/${t.id}`);
    assert.ok(html.includes('class="vd-template"'), `${t.id}: no picture`);
    for (const r of t.regions) assert.ok(html.includes(`>${r.id}</code>`), `${t.id}: region ${r.id} not in its table`);
  }
});

test('the index pages list every widget and template', () => {
  const widgets = built('widgets');
  for (const w of catalog.widgets) assert.ok(widgets.includes(`${prefix}/widgets/${w.kind}/`), `widgets index misses ${w.kind}`);
  const templates = built('templates');
  for (const t of catalog.templates) assert.ok(templates.includes(`${prefix}/templates/${t.id}/`), `templates index misses ${t.id}`);
});

test('every built-in screen is on the Screens page', () => {
  const html = built('screens');
  for (const s of catalog.screens) assert.ok(html.includes(`>${s.name}</h2>`), `Screens misses ${s.name}`);
});
