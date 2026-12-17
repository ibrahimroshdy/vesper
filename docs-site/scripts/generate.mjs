// Writes the generated parts of the docs site before `astro build`, from the repo's own sources:
//
//   src/styles/tokens.gen.css      web/src/tokens.css (generated from palette.rs), with the night
//                                  block keyed on Starlight's data-theme="dark" instead of .dark
//   src/content/docs/widgets/      one page per widget in fixtures/hub/catalog.json, and an index
//   src/content/docs/templates/    one page per template (its regions and a picture), and an index
//   src/content/docs/design/decisions.md   docs/design/decisions.md, as a page
//   src/content/docs/screens.md    the eight built-in screens, day and night, with their widgets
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

/** Built-in screens whose wall renders are in src/assets/wall/ (tools/docs-shots.sh). */
const RENDERED = new Set(['now', 'homelab', 'world', 'sky', 'weather', 'markets', 'money', 'ahead']);

const SIZE_WORDS = {
  hero: 'Hero: the whole screen below the bars',
  L: 'L: a large block',
  M: 'M: a card',
  S: 'S: a small tile',
  strip: 'Strip: a full-width band',
  full: 'Full: edge to edge between the top bar and the tab bar',
};

/**
 * A few words of its own for a widget or a template the catalog cannot say: where its data comes
 * from and how it behaves. Keyed by widget kind or template id.
 */
const WIDGET_NOTES = {
  photo: `A photo from the hub's photo sources, Immich or a folder ([Photos](/docs/feeds/photos/)),
a different one each time the screen comes round, none twice until all have been shown. Walls
on the same layout show the same photo at the same turn.

The photo fills the region when its shape is close to the region's, cropped at the edges;
otherwise it is shown whole, centred on black. The top bar and the tab bar stay. **Date taken**
puts the day the photo was taken in a black band at the bottom, when the photo says it. At night
the photo is dimmed with the rest of the wall, never switched off.

With no photo to show (no sources, or none listed yet) the screen leaves the rotation and comes
back when there is one; the panel's picture of it says **No photos to show**.`,
};

const TEMPLATE_NOTES = {
  photos: `One region, \`full\`, for the [Photo](/docs/widgets/photo/) widget. No built-in screen
uses it: add a screen from it with **New screen** once the hub has a photo source
([Photos](/docs/feeds/photos/)).`,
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

/** Which built-in screens use a widget, and in which region. */
function usedBy(kind) {
  const out = [];
  for (const s of catalog.screens) {
    for (const [region, w] of Object.entries(s.regions)) {
      if (w.kind === kind) out.push({ screen: s, region });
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
  return `<svg class="vd-template" viewBox="0 0 1280 800" role="img" aria-label="${t.name}: ${t.regions.length} regions on the 1280 by 800 design canvas"><rect class="canvas" x="0" y="0" width="1280" height="800"/>${rects}</svg>`;
}

function templates() {
  rmSync(join(docs, 'templates'), { recursive: true, force: true });
  const rows = [];
  catalog.templates.forEach((t, i) => {
    const screens = catalog.screens.filter((s) => s.template === t.id);
    const table = [
      '| Region | Size | x | y | Width | Height |',
      '|---|---|---|---|---|---|',
      ...t.regions.map((r) => `| \`${r.id}\` | ${r.size} | ${r.x} | ${r.y} | ${r.w} | ${r.h} |`),
    ].join('\n');
    const used = screens.length
      ? screens.map((s) => s.name).join(', ')
      : 'none; a screen made on the phone can use it';
    const renders = screens
      .filter((s) => RENDERED.has(s.id))
      .map((s) => `![${s.name} on the wall, by day](../../../assets/wall/day-${s.id}.webp)`)
      .join('\n\n');
    write(
      `templates/${t.id}.md`,
      `${frontmatter({ title: t.name, description: `The ${t.name} template: ${t.regions.length} regions.`, sidebar: { order: i + 1 } })}${GENERATED}

| | |
|---|---|
| Id | \`${t.id}\` |
| Regions | ${t.regions.length} |
| Built-in screens | ${used} |
${TEMPLATE_NOTES[t.id] ? `\n${TEMPLATE_NOTES[t.id]}\n` : ''}
${templateSvg(t)}

Design units, on the 1280 by 800 canvas the wall scales to its screen. Each region takes one
widget that fits its size ([sizes](/docs/widgets/)).

${table}
${renders ? `\n## On the wall\n\n${renders}\n` : ''}`,
    );
    rows.push(`| [${t.name}](/docs/templates/${t.id}/) | \`${t.id}\` | ${t.regions.length} | ${cell(screens.map((s) => s.name).join(', ') || 'none')} |`);
  });
  write(
    'templates/index.md',
    `${frontmatter({ title: 'Templates', description: 'Every screen template: its regions on the design canvas.', sidebar: { order: 0, label: 'All templates' } })}${GENERATED}

A template is the shape of a screen: named regions on the 1280 by 800 design canvas. A screen is
a template with a widget in each region. The eight built-in screens use six of them; a screen made
on the phone (**New screen** in the rotation) can start from any.

| Template | Id | Regions | Built-in screens |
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
      ? used.map(({ screen, region }) => `- **${screen.name}**, region \`${region}\` ([${templateName(screen.template)}](/docs/templates/${screen.template}/))`).join('\n')
      : '- None. Add it to a screen made on the phone.';
    write(
      `widgets/${w.kind}.md`,
      `${frontmatter({ title: w.name, description: `The ${w.name} widget (${w.kind}): sizes, options and where it is used.`, sidebar: { order: i + 1 } })}${GENERATED}

| | |
|---|---|
| Kind | \`${w.kind}\` |
| Sizes | ${w.sizes.length ? w.sizes.map((s) => SIZE_WORDS[s] ?? s).join('; ') : "None: it is on every screen, above the regions, and its options are the layout's (see [Date and time](/docs/panel/date-and-time/#the-top-bar))"} |
${WIDGET_NOTES[w.kind] ? `\n${WIDGET_NOTES[w.kind]}\n` : ''}
## Options

${opts}

"Same as layout" means the option follows a layout setting until it is set here; picking
"Same as layout" again unsets it.

## Posters it clears

The poster colours this widget's text clears its contrast floor on, per size. The panel offers
only these.

| Size | Posters |
|---|---|
${fits}

## Built-in screens

${usedList}
`,
    );
    const where = w.sizes.length ? cell(used.map((u) => u.screen.name).join(', ') || 'none') : 'every screen';
    rows.push(`| [${w.name}](/docs/widgets/${w.kind}/) | \`${w.kind}\` | ${w.sizes.join(', ') || 'the bar'} | ${w.options.length} | ${where} |`);
  });
  write(
    'widgets/index.md',
    `${frontmatter({ title: 'Widgets', description: 'Every widget the wall can draw: sizes, options, built-in screens.', sidebar: { order: 0, label: 'All widgets' } })}${GENERATED}

A widget is one thing the wall draws in one region of a screen: the clock, the next prayer, a
market board. Each fits some region sizes and has its own options, edited in the panel's widget
sheet. These pages come from the hub's catalog (\`GET /api/v1/catalog\`).

| Size | What it is |
|---|---|
${Object.entries(SIZE_WORDS)
  .map(([k, v]) => `| ${k} | ${v.split(': ')[1]} |`)
  .join('\n')}

| Widget | Kind | Sizes | Options | Built-in screens |
|---|---|---|---|---|
${rows.join('\n')}
`,
  );
}

function templateName(id) {
  return catalog.templates.find((t) => t.id === id)?.name ?? id;
}

// ---------------------------------------------------------------- decisions

function decisions() {
  const src = readFileSync(join(repo, 'docs/design/decisions.md'), 'utf8');
  const body = src
    .replace(/^# .*\n+/, '')
    // The log names repo files in backticks; there is nothing to link to from the hub.
    .trim();
  write(
    'design/decisions.md',
    `${frontmatter({ title: 'Decisions log', description: "The panel's design decisions (D) and the wall and data rules (W), numbered.", sidebar: { order: 9 } })}<!-- Generated by scripts/generate.mjs from docs/design/decisions.md. Edit that file. -->

${body}
`,
  );
}

// ---------------------------------------------------------------- screens

const SCREEN_WORDS = {
  now: 'The date, the clock with seconds, the day as a bar from sunrise to sunset, the weather, the next prayer or the sun\'s next moment, the moon.',
  homelab: 'A status banner, CPU, memory and disk for every machine, a tile for every service check, failing first. Its colour is its status: green, amber, red. It joins the rotation once a Prometheus or a Gatus is connected.',
  world: 'The real day and night line on a map, a card per city with its time.',
  sky: "The sun's path today, its times or the five prayers, the next of them, the moon.",
  weather: 'Now, the tiles (humidity, wind, rain, high and low), the next 24 hours as a row of bars.',
  markets: 'A board: S&P 500, Dow, Nasdaq, Russell 2000, VIX, the 10-year yield, the dollar index. Yahoo Finance, checked every minute. Off until you drag it out of Off.',
  money: 'A board: EGX30, USD/EGP, gold, silver, Brent, WTI. Off until you drag it out of Off.',
  ahead: 'What is coming: your calendar, the holidays and, when you pick them, the economic releases.',
};

function screens() {
  const parts = catalog.screens.map((s) => {
    const regions = Object.entries(s.regions)
      .map(([region, w]) => `| \`${region}\` | [${widgetName(w.kind)}](/docs/widgets/${w.kind}/) |`)
      .join('\n');
    const pics = RENDERED.has(s.id)
      ? `<div class="vd-two">

![${s.name} by day](../../assets/wall/day-${s.id}.webp)

![${s.name} by night](../../assets/wall/night-${s.id}.webp)

</div>
`
      : '';
    return `## ${s.name}

${SCREEN_WORDS[s.id] ?? ''}

${pics}
Template [${templateName(s.template)}](/docs/templates/${s.template}/).

| Region | Widget |
|---|---|
${regions}
`;
  });
  write(
    'screens.md',
    `${frontmatter({ title: 'Screens', description: 'The eight built-in screens, by day and by night, and the widgets in each.' })}<!-- Generated by scripts/generate.mjs from fixtures/hub/catalog.json. Do not edit. -->

The wall's eight screens as Vesper ships them, in their default order, each 14 seconds. Drawn by
\`vesper-core\` from payloads recorded off a running hub, with a demo homelab in place of a real one
(\`fixtures/demo\`): by day (12:30 in Cairo, with prayer times on; MARKETS at 17:30, when New York is open) and by night (21:30, the night
palette). Other shapes and text sizes: [shapes and sizes](/docs/see/shapes/). Every screen is a [template](/docs/templates/) with a
[widget](/docs/widgets/) in each region; the panel changes any of them, and adds screens of its own.

${parts.join('\n')}`,
  );
}

function widgetName(kind) {
  return catalog.widgets.find((w) => w.kind === kind)?.name ?? kind;
}

// ---------------------------------------------------------------- palette

const ROLES = {
  paper: 'The page and the plain fields',
  black: 'The top bar and the tab bar',
  ink: 'Text and line work on fields',
  white: 'Text on black, blue and red',
  mute: 'Second-rank text',
  yellow: "NOW's slab, the act colour (selected, primary, toasts)",
  amber: 'A poster; the homelab when something needs a look',
  red: 'A poster; the homelab when something is down; a fall',
  blue: "WORLD's poster",
  sky: "WEATHER's poster",
  pink: "AHEAD's poster",
  green: 'A poster; the homelab when all is well',
  land: 'Land on the map',
  accent: 'Text and marks on black',
  bar: 'Chart bars on paper',
  hot: 'A hot mark on a field',
  fill: 'Filled meters',
  ok: 'A status mark that must be seen on any field',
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
    `${frontmatter({ title: 'Palette', description: "The wall's colours, by day and by night, and the contrast of each text pair.", sidebar: { order: 2 } })}<!-- Generated by scripts/generate.mjs from web/src/tokens.css. Do not edit. -->

One palette, in \`crates/vesper-core/src/palette.rs\`. The wall, the panel and these docs use the
same values: the panel's \`web/src/tokens.css\` is generated from it
(\`cargo run -q -p vesper-core --example css_tokens\`), a test fails when they drift, and this page
is generated from that file.

The wall follows the sun at the local time: **day** (saturated fields, black text) by daylight,
**night** (warm ember browns, cream text, no blue light) after dusk, easing into **deep** (nearly
black, dim amber) once the sun is 8 to 14 degrees down. Dimmer at night, never a dark theme. A
layout or a wall can pin one. The panel and these docs use day as light and night as dark.

| Role | Day | Night | What it is for |
|---|---|---|---|
${roles}

## Contrast

Worked out from the values above (WCAG relative luminance). The wall's own test checks every text
pair at every solar elevation from -90 to 90 degrees: 4.5:1 by day and by night, a relaxed 2:1
only in the ten-minute dusk crossfade, where all text is 22 design units or more and bold.

| Text on field | Day | Night |
|---|---|---|
${pairs}

Posters a widget's text does not clear are not offered for that widget
([widgets](/docs/widgets/), "Posters it clears").
`,
  );
}

// ---------------------------------------------------------------- run

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  tokens();
  templates();
  widgets();
  decisions();
  palette();
  screens();
  console.log(
    `generated: tokens, ${catalog.widgets.length} widget pages, ${catalog.templates.length} template pages, the decisions log`,
  );
}
