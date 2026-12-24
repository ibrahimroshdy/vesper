// What a search result and a shared link show (lib/head.mjs): a title that says what Vesper is, and,
// on a published copy only, a picture at the site's own address. The last test reads the built
// pages, so run it after `npm run build`, with the same variables the build had.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { docsBase, docsSite } from '../lib/base.mjs';
import { HOME_TITLE, pageHead, SOCIAL_IMAGE } from '../lib/head.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(site, 'dist');

/** The tags Starlight makes that this changes. */
const starlight = (title) => [
  { tag: 'title', attrs: {}, content: `${title} | Vesper` },
  { tag: 'meta', attrs: { property: 'og:title', content: title }, content: '' },
  { tag: 'meta', attrs: { property: 'og:type', content: 'article' }, content: '' },
  { tag: 'meta', attrs: { name: 'description', content: 'D' }, content: '' },
];
const title = (head) => head.find((t) => t.tag === 'title').content;
const meta = (head, key) => head.find((t) => t.tag === 'meta' && (t.attrs.property === key || t.attrs.name === key))?.attrs.content;

test('every page title names the page, then what Vesper is', () => {
  const head = pageHead(starlight('Raspberry Pi'), { title: 'Raspberry Pi', home: false });
  assert.equal(title(head), 'Raspberry Pi | Vesper screen dashboard');
  assert.equal(meta(head, 'og:title'), 'Raspberry Pi');
  assert.equal(meta(head, 'og:type'), 'article');
  assert.equal(meta(head, 'description'), 'D');
});

test('the landing page says what it is, not its name twice', () => {
  const head = pageHead(starlight('Vesper'), { title: 'Vesper', home: true });
  assert.equal(title(head), HOME_TITLE);
  assert.equal(meta(head, 'og:title'), HOME_TITLE);
  assert.equal(meta(head, 'og:type'), 'website');
  assert.ok(HOME_TITLE.length <= 60, 'a search result cuts a title at about 60 characters');
});

test('a hub names no picture; a published copy names one at its own address', () => {
  assert.equal(meta(pageHead(starlight('A'), { title: 'A', home: false }), 'og:image'), undefined);
  const head = pageHead(starlight('A'), { title: 'A', home: false, site: 'https://example.com', base: '/vesper' });
  const url = `https://example.com/vesper/${SOCIAL_IMAGE.file}`;
  assert.equal(meta(head, 'og:image'), url);
  assert.equal(meta(head, 'twitter:image'), url);
  assert.equal(meta(head, 'og:image:width'), '1200');
  assert.ok(meta(head, 'og:image:alt').length > 20);
  assert.equal(meta(pageHead([], { title: 'A', home: false, site: 'https://example.com', base: '/' }), 'og:image'), `https://example.com/${SOCIAL_IMAGE.file}`);
});

test('the picture is there, at the size the pages give', () => {
  const jpg = readFileSync(join(site, 'public', SOCIAL_IMAGE.file));
  // The frame header (SOF0 or SOF2) holds the height, then the width.
  let i = 2;
  while (![0xc0, 0xc2].includes(jpg[i + 1])) i += 2 + jpg.readUInt16BE(i + 2);
  assert.deepEqual([jpg.readUInt16BE(i + 7), jpg.readUInt16BE(i + 5)], [SOCIAL_IMAGE.width, SOCIAL_IMAGE.height]);
});

test('the built pages carry them', { skip: !existsSync(dist) }, () => {
  const home = readFileSync(join(dist, 'index.html'), 'utf8');
  assert.ok(home.includes(`<title>${HOME_TITLE}</title>`));
  assert.ok(readFileSync(join(dist, 'screens/raspberry-pi/index.html'), 'utf8').includes('<title>Raspberry Pi | Vesper screen dashboard</title>'));
  const at = docsSite();
  assert.equal(home.includes('og:image'), Boolean(at));
  if (!at) return;
  const root = `${at}${docsBase() === '/' ? '' : docsBase()}/`;
  assert.ok(home.includes(`<link rel="canonical" href="${root}"`), 'the canonical address is the site it is published at');
  assert.ok(readFileSync(join(dist, 'sitemap-0.xml'), 'utf8').includes(`<loc>${root}</loc>`));
});
