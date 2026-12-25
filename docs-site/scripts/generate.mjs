// Writes the generated parts of the docs site before `astro build`, from the repo's own sources:
//
//   src/styles/tokens.gen.css      web/src/tokens.css (generated from palette.rs), with the night
//                                  block keyed on Starlight's data-theme="dark" instead of .dark
//   src/content/docs/widgets/      one page per widget in fixtures/hub/catalog.json, and an index
//   src/content/docs/templates/    one page per template (its regions and a picture), and an index
//   src/content/docs/pages.md    the eight built-in pages, day and night, with their widgets
//   src/content/docs/design/palette.md     the palette page, from web/src/tokens.css, with the
//                                  contrast of each text pair worked out from the hex values
//   public/favicon.svg             assets/brand/vesper-icon.svg
//
// Every output is git-ignored and rewritten on each run, so a catalog change reaches the docs on
// the next build. tests/widgets.test.mjs fails when a catalog widget or template has no page.
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');
const docs = join(site, 'src/content/docs');

export const catalog = JSON.parse(readFileSync(join(repo, 'fixtures/hub/catalog.json'), 'utf8'));

/** Built-in pages whose screen renders are in src/assets/screen/ (tools/docs-shots.sh). */
const RENDERED = new Set(['now', 'homelab', 'world', 'sky', 'weather', 'markets', 'money', 'ahead']);

const SIZE_WORDS = {
  hero: 'Hero: the whole page, inside its margins',
  L: 'L: a large block',
  M: 'M: a card',
  S: 'S: a small tile',
  strip: 'Strip: a full-width band',
  full: 'Full: edge to edge between the top bar and the tab bar',
};

/** What each widget shows, in a line: the start of its page, and of its description in a search. */
const WIDGET_WORDS = {
  clock: 'A large clock, 24-hour or 12-hour, with or without seconds.',
  date: "Today's date in the format you pick, with the weekday and the Hijri date if you want them.",
  'sun-bar': 'The day as a bar from sunrise to sunset.',
  'weather-now': 'The temperature now, what it feels like, and the weather in words.',
  'weather-tiles': "Humidity, wind, rain and the day's high and low.",
  'weather-24h': 'The weather of the next 24 hours as a row of bars.',
  'next-prayer': "The next prayer, its time and how long until it, or the sun's next moment.",
  'prayer-list': "The day's five prayer times, or its sun times, with the next one lit.",
  'sun-arc': "The sun's path across the sky today, with the prayers or the hours marked on it.",
  moon: 'The moon as it is now, and its next phase.',
  'world-map': 'A world map with the real line between day and night, and the cities you pick.',
  'city-clocks': 'A clock for each city you pick, with how far its time is from yours.',
  'homelab-status': 'How your homelab is doing, in one line: its services and its pods.',
  machines: 'CPU, memory and disk for your machines, from Prometheus.',
  'needs-a-look': 'What is wrong in your homelab now, the worst first.',
  'service-checks': 'Your service checks from Gatus, up or down, in groups.',
  ticker: 'One market in a small tile, with its price and its move.',
  'ticker-board': 'A board of the markets you pick, each with its price and its move.',
  events: 'What is coming up: your calendar, holidays and economic releases.',
  countdown: 'How long until your next event or holiday.',
  agenda: 'Your calendar events, today and the next days, day by day.',
  photo: 'A photo from Immich or from a folder, a different one each time.',
  'top-bar': 'The black bar at the top of every page: the clock, the date, a second clock and alerts.',
};

/**
 * A few words of its own for a widget or a template the catalog cannot say: where its data comes
 * from and how it behaves. Keyed by widget kind or template id.
 */
const WIDGET_NOTES = {
  photo: `The photos come from the sources in the hub's config, Immich or a folder ([photos](/docs/feeds/photos/)).
None comes twice until all have been shown. Screens on the same layout show the same photo at the
same turn.

When the photo's shape is close to the region's, it fills the region and is cropped at the edges.
Otherwise it is shown whole, centred on black. The top bar and the tab bar stay. **Date taken** puts
the day the photo was taken in a black band at the bottom, when the photo says it. At night the photo
is dimmed with the rest of the screen, never switched off.

With no photo to show (no sources, or none listed yet), the page leaves the rotation. It comes back
when there is one. Until then the panel's picture of it says **No photos to show**.`,
};

const TEMPLATE_NOTES = {
  photos: `It has one region, \`full\`, for the [Photo](/docs/widgets/photo/) widget. No built-in page
uses it. Once the hub has a photo source ([photos](/docs/feeds/photos/)), make a page from it with
**New page**.`,
};

const TYPE_WORDS = {
  toggle: 'Switch',
  choice: 'One of',
  multi: 'Several of',
  count: 'Count',
  text: 'Text',
  place: 'Place',
  places: 'Places',
  symbol: 'Market',
  symbols: 'Markets',
  checks: 'Service checks',
  machines: 'Machines',
  feeds: 'Calendar feeds',
  prayers: 'Prayers',
  dateFormat: 'Date format',
  poster: 'Poster colour',
};

const INHERIT_WORDS = {
  'formats.clock': "the layout's clock format",
  'formats.date': "the layout's date format",
  home: "the layout's place",
  'zones.strip': "the layout's cities",
  'calendar.hijri': "the layout's Hijri date, on with prayer times",
  'formats.weekday': "the layout's weekday",
  'formats.year': "the layout's year",
  'calendar.prayer.method': "the layout's prayer method",
};

/** Markdown table cell: no pipes, no newlines. */
const cell = (s) => String(s).replaceAll('|', '\\|').replaceAll('\n', ' ');

function show(v) {
  if (v === null || v === undefined) return 'none';
  if (Array.isArray(v)) return v.length ? v.map((x) => `\`${x}\``).join(', ') : 'none';
  if (typeof v === 'boolean') return v ? 'on' : 'off';
  if (v === '') return 'empty';
  return `\`${v}\``;
}

function limits(o) {
  const parts = [];
  if (o.choices) {
    parts.push(o.choices.map((c) => `\`${c.id}\` ${c.label}${c.example ? ` (${c.example})` : ''}`).join(', '));
  }
  if (o.min !== undefined && o.max !== undefined) parts.push(`${o.min} to ${o.max}`);
  else if (o.min !== undefined) parts.push(`at least ${o.min}`);
  else if (o.max !== undefined) parts.push(`at most ${o.max}`);
  if (o.step !== undefined) parts.push(`steps of ${o.step}`);
  if (o.presets) parts.push(`presets ${o.presets.join(', ')}`);
  if (o.maxLen !== undefined) parts.push(`${o.maxLen} letters at most`);
  return parts.length ? parts.join('; ') : '';
}

function defaultCell(o) {
  if (o.inherit) return `Same as layout (${INHERIT_WORDS[o.inherit] ?? `\`${o.inherit}\``})`;
  if (o.type === 'feeds' && o.default == null) return 'every feed';
  return show(o.default);
}

/** Which built-in pages use a widget, and in which region. */
function usedBy(kind) {
  const out = [];
  for (const s of catalog.pages) {
    for (const [region, w] of Object.entries(s.regions)) {
      if (w.kind === kind) out.push({ page: s, region });
    }
  }
  return out;
}

const write = (rel, text) => {
  const p = join(docs, rel);
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, text);
};

const frontmatter = (fields) =>
  `---\n${Object.entries(fields)
    .map(([k, v]) => (typeof v === 'object' ? `${k}:\n${Object.entries(v).map(([a, b]) => `  ${a}: ${JSON.stringify(b)}`).join('\n')}` : `${k}: ${JSON.stringify(v)}`))
    .join('\n')}\n---\n`;

const plural = (n, word) => `${n} ${word}${n === 1 ? '' : 's'}`;

const GENERATED = '<!-- Generated by scripts/generate.mjs from fixtures/hub/catalog.json. Do not edit. -->';

// ---------------------------------------------------------------- tokens

function tokens() {
  const src = readFileSync(join(repo, 'web/src/tokens.css'), 'utf8');
  if (!/^\.dark \{$/m.test(src)) throw new Error('web/src/tokens.css has no `.dark {` block; update scripts/generate.mjs');
  const out = src
    .replace(/^\/\* Generated by .*\*\/$/m, '/* Generated by docs-site/scripts/generate.mjs from web/src/tokens.css. Do not edit. */')
    .replace(/^\.dark \{$/m, ':root[data-theme="dark"] {');
  writeFileSync(join(site, 'src/styles/tokens.gen.css'), out);
  mkdirSync(join(site, 'public'), { recursive: true });
  copyFileSync(join(repo, 'assets/brand/vesper-icon.svg'), join(site, 'public/favicon.svg'));
}

// ---------------------------------------------------------------- templates

/** The template's regions on the 1280 by 800 design canvas, as an inline SVG. */
export function templateSvg(t) {
  const rects = t.regions
    .map((r) => {
      const cx = r.x + r.w / 2;
      const cy = r.y + r.h / 2;
      const big = Math.min(r.w, r.h) >= 140;
      return [
        `<rect class="region" x="${r.x}" y="${r.y}" width="${r.w}" height="${r.h}"/>`,
        `<text x="${cx}" y="${cy - (big ? 14 : 0)}" class="rid${big ? '' : ' small'}">${r.id}</text>`,
        big ? `<text x="${cx}" y="${cy + 30}" class="rsize">${r.size}</text>` : '',
      ].join('');
    })
    .join('');
  return `<svg class="vd-template" viewBox="0 0 1280 800" role="img" aria-label="${t.name}: ${plural(t.regions.length, 'region')} on the 1280 by 800 design canvas"><rect class="canvas" x="0" y="0" width="1280" height="800"/>${rects}</svg>`;
}

function templates() {
  rmSync(join(docs, 'templates'), { recursive: true, force: true });
  const rows = [];
  catalog.templates.forEach((t, i) => {
    const pages = catalog.pages.filter((s) => s.template === t.id);
    const table = [
      '| Region | Size | x | y | Width | Height |',
      '|---|---|---|---|---|---|',
      ...t.regions.map((r) => `| \`${r.id}\` | ${r.size} | ${r.x} | ${r.y} | ${r.w} | ${r.h} |`),
    ].join('\n');
    const used = pages.length
      ? pages.map((s) => s.name).join(', ')
      : 'none; a page you make can use it';
    const renders = pages
      .filter((s) => RENDERED.has(s.id))
      .map((s) => `![${s.name} on the screen, by day](../../../assets/screen/day-${s.id}.webp)`)
      .join('\n\n');
    write(
      `templates/${t.id}.md`,
      `${frontmatter({
        title: `${t.name} template`,
        description: `The ${t.name} template for a dashboard page, with ${plural(t.regions.length, 'region')}. Where each region is, its size, and the built-in pages that use it.`,
        sidebar: { order: i + 1, label: t.name },
      })}${GENERATED}

| | |
|---|---|
| Id | \`${t.id}\` |
| Regions | ${t.regions.length} |
| Built-in pages | ${used} |
${TEMPLATE_NOTES[t.id] ? `\n${TEMPLATE_NOTES[t.id]}\n` : ''}
${templateSvg(t)}

The numbers are design units, on a canvas of 1280 by 800 that each screen scales to its display. Each
region takes one widget that fits its size ([sizes](/docs/widgets/)).

${table}
${renders ? `\n## On the screen\n\n${renders}\n` : ''}`,
    );
    rows.push(`| [${t.name}](/docs/templates/${t.id}/) | \`${t.id}\` | ${t.regions.length} | ${cell(pages.map((s) => s.name).join(', ') || 'none')} |`);
  });
  write(
    'templates/index.md',
    `${frontmatter({ title: 'Page templates', description: 'The shapes a dashboard page can have in Vesper, from one large region to a board of eight small tiles, and the pages that use each.', sidebar: { order: 0, label: 'All templates' } })}${GENERATED}

A template is the shape of a page: named regions on a canvas of 1280 by 800 design units. A page is a
template with a widget in each region. The eight built-in pages use six of the templates. A page of your
own ([make a new page](/docs/panel/new-page/)) can start from **Hero and 3**, **Grid**, **Board**,
**Hero** or **Photos**.

| Template | Id | Regions | Built-in pages |
|---|---|---|---|
${rows.join('\n')}
`,
  );
}

// ---------------------------------------------------------------- widgets

function widgets() {
  rmSync(join(docs, 'widgets'), { recursive: true, force: true });
  const rows = [];
  catalog.widgets.forEach((w, i) => {
    const used = usedBy(w.kind);
    const opts = w.options.length
      ? [
          '| Option | Key | Type | Default | Choices and limits |',
          '|---|---|---|---|---|',
          ...w.options.map(
            (o) => `| ${cell(o.label)} | \`${o.key}\` | ${TYPE_WORDS[o.type] ?? o.type} | ${cell(defaultCell(o))} | ${cell(limits(o))} |`,
          ),
        ].join('\n')
      : 'No options.';
    const fits = Object.entries(w.fits)
      .map(([size, posters]) => `| ${size} | ${posters.join(', ')} |`)
      .join('\n');
    const usedList = used.length
      ? used.map(({ page, region }) => `- **${page.name}**, region \`${region}\` ([${templateName(page.template)}](/docs/templates/${page.template}/))`).join('\n')
      : w.sizes.length
        ? '- None. Add it to a page of your own ([make a new page](/docs/panel/new-page/)).'
        : '- Every page, above the regions.';
    const about = WIDGET_WORDS[w.kind] ?? 'A widget for a page.';
    const posters = fits
      ? `## Page colours it works on

The page colours this widget's text can be read on, for each size. The panel offers only these.

| Size | Colours |
|---|---|
${fits}

`
      : '';
    write(
      `widgets/${w.kind}.md`,
      `${frontmatter({
        title: `${w.name} widget`,
        description: `${about} The ${w.name} widget in Vesper: options, sizes and where it is used.`,
        sidebar: { order: i + 1, label: w.name },
      })}${GENERATED}

${about}

| | |
|---|---|
| Kind | \`${w.kind}\` |
| Sizes | ${w.sizes.length ? w.sizes.map((s) => SIZE_WORDS[s] ?? s).join('; ') : "None. It is on every page, above the regions, and its options belong to the layout ([the top bar](/docs/panel/date-and-time/#the-top-bar))"} |
${WIDGET_NOTES[w.kind] ? `\n${WIDGET_NOTES[w.kind]}\n` : ''}
## Options

${opts}

${w.options.some((o) => o.inherit) ? `"Same as layout" means the option follows a setting of the layout until you set it on the widget. To
clear it again, pick "Same as layout".

` : ''}${posters}## Built-in pages

${usedList}
`,
    );
    const where = w.sizes.length ? cell(used.map((u) => u.page.name).join(', ') || 'none') : 'every page';
    rows.push(`| [${w.name}](/docs/widgets/${w.kind}/) | \`${w.kind}\` | ${w.sizes.join(', ') || 'the bar'} | ${w.options.length} | ${where} |`);
  });
  write(
    'widgets/index.md',
    `${frontmatter({ title: 'Widgets', description: 'Every widget a Vesper page can have: clocks, weather, calendars, prayer times, markets, photos and homelab status, with sizes and options.', sidebar: { order: 0, label: 'All widgets' } })}${GENERATED}

A widget is one thing in one region of a page: the clock, the next prayer, a board of markets. Each
fits some sizes of region and has its own options, which you change in the panel's [widget
sheet](/docs/panel/widget-sheet/). These pages are made from the hub's catalog
(\`GET /api/v1/catalog\`).

| Size | What it is |
|---|---|
${Object.entries(SIZE_WORDS)
  .map(([k, v]) => `| ${k} | ${v.split(': ')[1]} |`)
  .join('\n')}

| Widget | Kind | Sizes | Options | Built-in pages |
|---|---|---|---|---|
${rows.join('\n')}
`,
  );
}

function templateName(id) {
  return catalog.templates.find((t) => t.id === id)?.name ?? id;
}

// ---------------------------------------------------------------- pages

const PAGE_WORDS = {
  now: 'The date, the clock with seconds, the day as a bar from sunrise to sunset, the weather, the next prayer or the sun\'s next moment, and the moon.',
  homelab: 'One line that says how things are, CPU, memory and disk for your machines, and a tile for every service check, those that fail first. The colour of the page is its status: green, amber or red. It joins the rotation once Prometheus or Gatus is connected ([homelab](/docs/feeds/homelab/)).',
  world: 'A map with the real line between day and night, and a card for each city with its time.',
  sky: "The sun's path today, its times or the five prayers, the next one of them, and the moon.",
  weather: 'The weather now, then humidity, wind, rain, and the high and low, and the next 24 hours as a row of bars.',
  markets: 'A board: S&P 500, Dow, Nasdaq, Russell 2000, VIX, the 10-year yield, the dollar index. The prices are from Yahoo Finance, read every minute ([markets](/docs/feeds/markets/)). It starts in **Off**: drag it out to show it.',
  money: 'A board: EGX30, USD/EGP, gold, silver, Brent, WTI. It starts in **Off** too.',
  ahead: 'What is coming up: your calendar, the holidays and, if you pick them, US economic releases.',
};

function pages() {
  const parts = catalog.pages.map((s) => {
    const regions = Object.entries(s.regions)
      .map(([region, w]) => `| \`${region}\` | [${widgetName(w.kind)}](/docs/widgets/${w.kind}/) |`)
      .join('\n');
    const pics = RENDERED.has(s.id)
      ? `<div class="vd-two">

![${s.name} by day](../../assets/screen/day-${s.id}.webp)

![${s.name} by night](../../assets/screen/night-${s.id}.webp)

</div>
`
      : '';
    return `## ${s.name}

${PAGE_WORDS[s.id] ?? ''}

${pics}
Template [${templateName(s.template)}](/docs/templates/${s.template}/).

| Region | Widget |
|---|---|
${regions}
`;
  });
  write(
    'pages.md',
    `${frontmatter({ title: 'The built-in pages', description: 'Pictures of the eight pages Vesper comes with, by day and by night: clock, homelab, world map, sky, weather, markets and what is ahead.' })}<!-- Generated by scripts/generate.mjs from fixtures/hub/catalog.json. Do not edit. -->

These are the eight pages Vesper comes with, in their default order. Each stays for 14 seconds. Every
page is a [template](/docs/templates/) with a [widget](/docs/widgets/) in each region. In the panel you
can change any of them ([page editor](/docs/panel/page-editor/)) and add pages of your own ([make a new
page](/docs/panel/new-page/)).

The pictures are drawn by \`vesper-core\`, the code a screen runs, from data recorded from a real hub,
with an example home and homelab (\`fixtures/demo\`). By day it is 12:30 in Los Angeles, when New York's
market is open. By night it is 21:30, and it has closed. Other shapes and text sizes: [display
shapes](/docs/see/shapes/).

${parts.join('\n')}`,
  );
}

function widgetName(kind) {
  return catalog.widgets.find((w) => w.kind === kind)?.name ?? kind;
}

// ---------------------------------------------------------------- palette

const ROLES = {
  paper: 'The background and the plain fields',
  black: 'The top bar and the tab bar',
  ink: 'Text and line work on fields',
  white: 'Text on black, blue and red',
  mute: 'Less important text',
  yellow: "NOW's colour, and in the panel what is selected, the main button and short notes",
  amber: 'A page colour; HOMELAB when something needs a look',
  red: 'A page colour; HOMELAB when something is down; a price that fell',
  blue: "WORLD's colour",
  sky: "WEATHER's colour",
  pink: "AHEAD's colour",
  green: 'A page colour; HOMELAB when all is well',
  land: 'Land on the map',
  accent: 'Text and marks on black',
  bar: 'Chart bars on paper',
  hot: 'A mark that must stand out on a field: red by day, warm amber at night',
  fill: 'Filled meters',
  ok: 'A mark for a good status, seen on any field',
};

/** The roles and hex values of one block of tokens.css. */
function block(src, selector) {
  const start = src.indexOf(`${selector} {`);
  const body = src.slice(start, src.indexOf('}', start));
  const out = {};
  for (const m of body.matchAll(/--([a-z]+): \d+ \d+ \d+; \/\* (#[0-9A-F]{6}) \*\//g)) out[m[1]] = m[2];
  return out;
}

function luminance(hex) {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = c.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

const PAIRS = [
  ['ink', 'paper'],
  ['mute', 'paper'],
  ['ink', 'yellow'],
  ['ink', 'amber'],
  ['ink', 'sky'],
  ['ink', 'pink'],
  ['ink', 'green'],
  ['white', 'black'],
  ['accent', 'black'],
  ['white', 'blue'],
  ['white', 'red'],
];

function palette() {
  const src = readFileSync(join(repo, 'web/src/tokens.css'), 'utf8');
  const day = block(src, ':root');
  const night = block(src, '.dark');
  const swatch = (hex) => `<span class="vd-swatch" style="background:${hex}"></span> \`${hex}\``;
  const roles = Object.keys(day)
    .map((k) => `| \`--${k}\` | ${swatch(day[k])} | ${swatch(night[k])} | ${ROLES[k] ?? ''} |`)
    .join('\n');
  const pairs = PAIRS.map(([fg, bg]) => {
    const d = contrast(day[fg], day[bg]);
    const n = contrast(night[fg], night[bg]);
    return `| ${fg} on ${bg} | ${d.toFixed(1)}:1 | ${n.toFixed(1)}:1 |`;
  }).join('\n');
  write(
    'design/palette.md',
    `${frontmatter({ title: 'Colour palette', description: "Every colour Vesper uses, by day and by night, as hex values, with the contrast ratio of each pair of text and background.", sidebar: { order: 2 } })}<!-- Generated by scripts/generate.mjs from web/src/tokens.css. Do not edit. -->

There is one palette, in \`crates/vesper-core/src/palette.rs\`. The screens, the panel and this
documentation use the same values. The panel's \`web/src/tokens.css\` is generated from it
(\`cargo run -q -p vesper-core --example css_tokens\`), a test fails when the two differ, and this page
is generated from that file.

A screen's colours follow the sun at its place:

| Palette | When | Look |
|---|---|---|
| **Day** | By daylight | Strong colours, black text |
| **Night** | After dusk | Warm browns, cream text, no blue light |
| **Deep** | Night turns into it while the sun goes from 8 to 14 degrees below the horizon | Nearly black, dim amber |

A layout can also stay on one of them (**Theme**). For a screen that runs without a hub, \`--theme\` does
the same.
The panel and this documentation use day as light and night as dark.

| Role | Day | Night | What it is for |
|---|---|---|---|
${roles}

## Contrast

These are worked out from the values above (WCAG relative luminance). A test checks every pair at every
height of the sun, from -90 to 90 degrees. All must have 4.5:1 by day and by night. Only during the ten
minutes when the colours change at dusk is 2:1 enough; all text is bold and 22 design units or more.

| Text on field | Day | Night |
|---|---|---|
${pairs}

The panel does not offer a page colour that a widget on the page cannot be read on. The page of each
[widget](/docs/widgets/) lists the colours it works on.
`,
  );
}

// ---------------------------------------------------------------- run

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  tokens();
  templates();
  widgets();
  palette();
  pages();
  console.log(
    `generated: tokens, ${catalog.widgets.length} widget pages, ${catalog.templates.length} template pages`,
  );
}
