// What a search result and a shared link show (lib/head.mjs): a title that says what Vesper is, and,
// on a published copy only, a picture at the site's own address. The last test reads the built
// pages, so run it after `npm run build`, with the same variables the build had.
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { docsBase, docsSite } from '../lib/base.mjs';
import { DESCRIPTION, HOME_TITLE, pageHead, pageTitle, SOCIAL_IMAGE } from '../lib/head.mjs';
import { MOVED } from '../lib/moved.mjs';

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
  assert.equal(title(head), 'Raspberry Pi | Vesper, self-hosted dashboard');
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
  assert.ok(readFileSync(join(dist, 'screens/raspberry-pi/index.html'), 'utf8').includes('<title>Raspberry Pi | Vesper, self-hosted dashboard</title>'));
  const at = docsSite();
  assert.equal(home.includes('og:image'), Boolean(at));
  assert.equal(home.includes('application/ld+json'), Boolean(at));
  if (!at) return;
  const root = `${at}${docsBase() === '/' ? '' : docsBase()}/`;
  assert.ok(home.includes(`<link rel="canonical" href="${root}"`), 'the canonical address is the site it is published at');
  assert.ok(readFileSync(join(dist, 'sitemap-0.xml'), 'utf8').includes(`<loc>${root}</loc>`));
});

test('a long page title keeps its own words and Vesper, not the whole line', () => {
  const long = 'AI agents, MCP and the command line';
  assert.equal(pageTitle(long), `${long} | Vesper`);
  assert.ok(pageTitle('Raspberry Pi').length <= 60);
});

test('the published landing page says what Vesper is, for a search engine', () => {
  const head = pageHead([], { title: 'Vesper', home: true, site: 'https://example.com', base: '/vesper', version: 'v1.2.3' });
  const said = JSON.parse(head.find((t) => t.attrs.type === 'application/ld+json').content);
  assert.equal(said['@type'], 'SoftwareApplication');
  assert.equal(said.url, 'https://example.com/vesper/');
  assert.equal(said.softwareVersion, '1.2.3');
  assert.equal(said.description, DESCRIPTION);
  const page = pageHead([], { title: 'A', home: false, site: 'https://example.com', base: '/vesper' });
  assert.ok(!page.some((t) => t.tag === 'script'));
});

/** Every page's title and description, read as a search result shows them. */
test('every page has a title and a description of its own, no longer than a result shows', { skip: !existsSync(dist) }, () => {
  const seen = new Map();
  const wrong = [];
  for (const file of readdirSync(dist, { recursive: true })) {
    if (!file.endsWith('index.html') || file.startsWith('demo/')) continue;
    const html = readFileSync(join(dist, file), 'utf8');
    if (html.includes('http-equiv="refresh"')) continue;
    const desc = html.match(/<meta name="description" content="([^"]*)"/)?.[1].replaceAll('&#39;', "'").replaceAll('&amp;', '&') ?? '';
    if (desc.length < 50 || desc.length > 165) wrong.push(`${file}: ${desc.length} characters: ${desc}`);
    if (/\bwalls?\b/i.test(desc)) wrong.push(`${file}: wall`);
    if (seen.has(desc)) wrong.push(`${file}: the same description as ${seen.get(desc)}`);
    seen.set(desc, file);
  }
  assert.deepEqual(wrong, []);
});

test('an address from before still leads somewhere', { skip: !existsSync(dist) }, () => {
  const root = docsBase() === '/' ? '' : docsBase();
  for (const [from, to] of Object.entries(MOVED)) {
    const html = readFileSync(join(dist, from, 'index.html'), 'utf8');
    const at = to.startsWith('/') ? `${root}${to}` : to;
    assert.ok(html.includes(`url=${at}"`), `${from} does not lead to ${at}`);
    if (to.startsWith('/')) assert.ok(existsSync(join(dist, to, 'index.html')), `${to} is not a page`);
  }
});

test('llms.txt lists every page once', { skip: !existsSync(dist) || !docsSite() }, () => {
  const root = `${docsSite()}${docsBase() === '/' ? '' : docsBase()}/`;
  const listed = [...readFileSync(join(dist, 'llms.txt'), 'utf8').matchAll(/\]\((\S+)\): \S/g)].map((m) => m[1]);
  const pages = [...readFileSync(join(dist, 'sitemap-0.xml'), 'utf8').matchAll(/<loc>([^<]+)/g)].map((m) => m[1]);
  assert.deepEqual(listed.toSorted(), pages.filter((p) => p !== root).toSorted());
});
