// The README's first picture and the one a shared link shows: a screen on NOW with the panel on a
// phone in front of it, both photographed from the live demo (web/dist-demo, tools/demo.sh), just
// before 12:30 on the demo's example day, when it is NOW's turn. OUT is the folder for hero.png (1720 wide) and social.jpg (1200).
import { existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import http from 'node:http';
import { dirname, extname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const { chromium } = await import(pathToFileURL(join(root, 'web/node_modules/@playwright/test/index.mjs')).href);
const OUT = process.env.OUT;
if (!OUT) throw new Error('OUT is needed');
mkdirSync(OUT, { recursive: true });

const BASE = `${(process.env.VESPER_DOCS_BASE ?? '/vesper').replace(/\/+$/, '')}/demo/`;
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.wasm': 'application/wasm', '.woff2': 'font/woff2' };
const server = http.createServer((req, res) => {
  const path = new URL(req.url, 'http://x').pathname;
  let file = join(root, 'web/dist-demo', path.slice(BASE.length));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
  if (!path.startsWith(BASE) || !existsSync(file)) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file));
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
const at = `http://127.0.0.1:${server.address().port}${BASE}`;

const browser = await chromium.launch();
// The screen's loop of seven pages, 14 s each, starts over at every multiple of 98 s; three seconds
// in, NOW has slid all the way on.
const noon = Date.parse('2026-10-22T19:30:00Z') / 1000;
const now = (noon - (noon % 98) + 3) * 1000;
async function photograph(path, viewport, more = {}) {
  const ctx = await browser.newContext({ viewport, deviceScaleFactor: 2, colorScheme: 'light', timezoneId: 'America/Los_Angeles', locale: 'en-GB', ...more });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(now);
  await page.goto(at + path);
  await page.addStyleTag({ content: '[role="status"], [aria-label="Back"].absolute { display: none !important }' });
  await page.locator('img[src^="blob:"]').first().waitFor();
  await page.waitForTimeout(1500);
  const shot = path.endsWith('/mirror') ? page.locator('img[src^="blob:"]').first() : page;
  const png = (await shot.screenshot()).toString('base64');
  await ctx.close();
  return `data:image/png;base64,${png}`;
}
const screen = await photograph('screens/kitchen/mirror', { width: 1280, height: 800 });
const phone = await photograph('layouts/living-room/pages/weather', { width: 390, height: 844 }, { isMobile: true, hasTouch: true });

const html = `<style>
  body { margin: 0; width: 1720px; height: 968px; background: #E8E4D9; position: relative; overflow: hidden }
  img { display: block; box-sizing: border-box; position: absolute; background: #0B0B0C }
  .screen { left: 36px; top: 38px; width: 1407px; height: 892px; border: 15px solid #0B0B0C }
  .phone { left: 1316px; top: 201px; width: 347px; height: 727px; border: 11px solid #0B0B0C; box-shadow: 0 10px 28px rgb(0 0 0 / 0.45) }
</style><img class="screen" src="${screen}"><img class="phone" src="${phone}">`;
for (const [name, scale, options] of [
  ['hero.png', 1, {}],
  ['social.jpg', 1200 / 1720, { type: 'jpeg', quality: 88 }],
]) {
  const page = await browser.newPage({ viewport: { width: Math.round(1720 * scale), height: Math.round(968 * scale) } });
  await page.setContent(`<div style="zoom:${scale}">${html}</div>`);
  await page.waitForTimeout(300);
  await page.screenshot({ path: join(OUT, name), ...options });
  await page.close();
}
await browser.close();
server.close();
