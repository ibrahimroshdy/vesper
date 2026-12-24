// Vesper's documentation: Starlight, built to static files in dist/. One source, two builds
// (lib/base.mjs):
//
//   the hub's copy   no variables: base /docs, no site. Embedded in the vesper binary
//                    (crates/vesper/build.rs) and served at /docs on every hub, with or without
//                    DATA_DIR, so every hub carries the docs for its own release.
//   a public copy    VESPER_DOCS_BASE=/<repo>, VESPER_DOCS_SITE=<the site's own origin> and
//                    APP_VERSION=vX.Y.Z: GitHub Pages, from .github/workflows/docs-pages.yml (run
//                    by hand, and only once the repository is public). It names the release it
//                    describes.
//
// No remote font, script or stylesheet in either. Astro's telemetry is off in the package scripts
// (ASTRO_TELEMETRY_DISABLED=1), so a build makes no network call.
//
// The look is Vesper's: web/src/tokens.css (generated from palette.rs) is copied into
// src/styles/tokens.gen.css with its night block keyed on Starlight's data-theme="dark", so the
// docs' light theme is the screen's day palette and the dark theme its night palette; Inter from the
// repo's own font file; flat signage (no radius, shadows or gradients), a black header and a black
// sidebar with the current page in yellow, as the screen's top bar and the panel's sidebar
// (src/styles/vesper.css, src/components/); the landing page's poster field is the Hero
// (src/components/Hero.astro). Code blocks are a black field in the palette (lib/code-theme.mjs).
// The theme picker says Day, Night and Like this device, as the panel does
// (src/content/i18n/en.json).
//
// Generated before each build by scripts/generate.mjs: a page per widget and per template from
// fixtures/hub/catalog.json, the decisions log from docs/design/decisions.md, the tokens, the
// favicon. Pages link to each other as `/docs/hub/deploy/`; lib/base.mjs rewrites that to the
// build's base, and the link check fails the build on a broken internal link or heading anchor.
import starlight from '@astrojs/starlight';
import { defineConfig, passthroughImageService } from 'astro/config';
import starlightLinksValidator from 'starlight-links-validator';
import { baseLinks, docsBase, docsSite, docsVersion } from './lib/base.mjs';
import { codeThemes } from './lib/code-theme.mjs';

const base = docsBase();
const site = docsSite();
// Only a published copy says which release it describes: a hub's own copy is that hub's release.
const version = site ? docsVersion() : undefined;

export default defineConfig({
  base,
  ...(site ? { site } : {}),
  trailingSlash: 'always',
  // Screenshots are committed as optimised WebP (tools/docs-shots.sh): nothing to resize, and
  // no native image library in the build.
  image: { service: passthroughImageService() },
  vite: {
    // The font lives in web/src/assets, one level above this package.
    server: { fs: { allow: ['..'] } },
    define: {
      'import.meta.env.VESPER_DOCS_VERSION': JSON.stringify(version ?? ''),
      'import.meta.env.VESPER_DOCS_PUBLISHED': JSON.stringify(Boolean(site)),
    },
  },
  // Before Starlight: its link check reads the links after this rewrites them.
  integrations: [
    baseLinks(base),
    starlight({
      title: 'Vesper',
      description: 'Self-hosted screen dashboard, built in Rust. Clock, weather, calendars and homelab status on any page, changed from your phone.',
      favicon: '/favicon.svg',
      // Every page's title and share picture (lib/head.mjs).
      routeMiddleware: './src/route-data.ts',
      components: {
        SiteTitle: './src/components/SiteTitle.astro',
        Hero: './src/components/Hero.astro',
      },
      customCss: ['./src/styles/tokens.gen.css', './src/styles/vesper.css'],
      expressiveCode: {
        themes: codeThemes(),
        useStarlightUiThemeColors: false,
        // The palette's colours already clear 4.5:1 on the black (tests/code-theme.test.mjs);
        // Expressive Code's own floor of 5.5 would shift one of them.
        minSyntaxHighlightingColorContrast: 4.5,
        styleOverrides: {
          borderRadius: '0',
          borderWidth: '0',
          codeFontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
          uiFontFamily: 'Inter, system-ui, sans-serif',
          frames: { shadowColor: 'transparent', frameBoxShadowCssValue: 'none' },
        },
      },
      plugins: [
        starlightLinksValidator({
          // The hub's own routes are not docs pages; the pages name them in code, but the
          // panel's address is linked from a few.
          exclude: ['/', '/screens/', '/display/'],
        }),
      ],
      sidebar: [
        {
          label: 'Start',
          items: [
            { label: 'Try it in five minutes', slug: 'try-it' },
            { label: 'Get started', slug: 'get-started' },
            { label: 'How it works', slug: 'how-it-works' },
            { label: 'MagicMirror and DAKboard', slug: 'compare' },
          ],
        },
        {
          label: 'See it',
          items: [{ label: 'Pages', slug: 'pages' }, 'see/shapes', 'see/panel', 'see/cards'],
        },
        {
          label: 'Run the hub',
          items: [
            'hub/requirements',
            'hub/deploy',
            'hub/docker',
            'hub/compose',
            'hub/kubernetes',
            'hub/reverse-proxy',
            'hub/config',
            'hub/environment',
            'hub/sign-in',
            'hub/messages',
            'hub/backups',
            'hub/upgrades',
            'hub/monitoring',
          ],
        },
        {
          label: 'Add screens',
          items: [
            'screens/choose',
            'screens/install',
            'screens/claim',
            'screens/raspberry-pi',
            'screens/vm-or-laptop',
            'screens/browser',
            'screens/picture-frames',
            'screens/displays-and-tvs',
            'screens/troubleshooting',
          ],
        },
        { label: 'Several screens', items: ['several/screens-and-layouts', 'several/apps'] },
        {
          label: 'Make it yours',
          items: [
            'panel/screens',
            'panel/screen',
            'panel/layouts',
            'panel/new-page',
            'panel/page-editor',
            'panel/widget-sheet',
            'panel/pickers',
            'panel/your-calendar',
            'panel/date-and-time',
            'panel/history',
            'panel/templates',
            'panel/settings',
            'panel/phone-and-browser',
          ],
        },
        {
          label: 'Feeds and widgets',
          items: [
            'feeds/sources',
            'feeds/homelab',
            'feeds/markets',
            'feeds/calendar',
            'feeds/photos',
            { label: 'Widgets', collapsed: true, items: [{ autogenerate: { directory: 'widgets' } }] },
            { label: 'Templates', collapsed: true, items: [{ autogenerate: { directory: 'templates' } }] },
          ],
        },
        { label: 'Design', items: ['design/low-vision', 'design/palette', 'design/text-and-contrast'] },
        { label: 'API', items: ['api/overview', 'api/owner', 'api/screen'] },
        {
          label: 'Project',
          items: ['project/develop', 'project/releases', 'project/licence', 'design/decisions', 'project/not-built'],
        },
      ],
    }),
  ],
});
