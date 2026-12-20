// Where the docs live, and links that follow them there.
//
// One source, two builds:
//
//   the hub's      VESPER_DOCS_BASE unset (/docs), VESPER_DOCS_SITE unset: embedded in the
//                  binary by crates/vesper/build.rs and served at /docs on every hub
//   a public copy  VESPER_DOCS_BASE=/vesper, VESPER_DOCS_SITE=the origin it is read at:
//                  .github/workflows/docs-pages.yml, for GitHub Pages. The canonical address and
//                  the sitemap are made from it, so it is the custom domain where there is one
//
// These are build-time variables of the docs, not of the vesper binary (tests/env.test.mjs reads
// only crates/). The pages are written with `/docs/` as the marker (`/docs/hub/deploy/`); the
// Markdown plugin below rewrites a leading `/docs/` to the configured base, before the link check
// sees it, so the check holds on both builds. Astro components use import.meta.env.BASE_URL.

/** The configured base: a leading slash, no trailing slash (`/docs`), or `/` for a site root. */
export function docsBase(env = process.env) {
  const raw = (env.VESPER_DOCS_BASE ?? '').trim() || '/docs';
  if (!raw.startsWith('/')) throw new Error(`VESPER_DOCS_BASE must start with a slash, got ${JSON.stringify(raw)}`);
  if (/\s|\?|#/.test(raw)) throw new Error(`VESPER_DOCS_BASE must be a plain path, got ${JSON.stringify(raw)}`);
  const trimmed = raw.replace(/\/+$/, '');
  return trimmed === '' ? '/' : trimmed;
}

/** The configured site (`https://example.com`), or undefined for the hub's own copy. */
export function docsSite(env = process.env) {
  const raw = (env.VESPER_DOCS_SITE ?? '').trim();
  if (!raw) return undefined;
  const u = new URL(raw);
  if (u.protocol !== 'https:' && u.protocol !== 'http:') throw new Error(`VESPER_DOCS_SITE must be an http(s) URL, got ${JSON.stringify(raw)}`);
  return raw.replace(/\/+$/, '');
}

/** The release a published copy describes (APP_VERSION at build), or undefined. */
export function docsVersion(env = process.env) {
  const v = (env.APP_VERSION ?? '').trim();
  return v && v !== 'dev' ? v : undefined;
}

/** `/docs/x/` under `base`: `/vesper/x/`, `/x/` at a site root. Anything else is left as it is. */
export function withBase(href, base) {
  if (typeof href !== 'string') return href;
  if (href !== '/docs' && !href.startsWith('/docs/') && !href.startsWith('/docs#')) return href;
  const rest = href.slice('/docs'.length); // '', '/x/', '#anchor'
  const prefix = base === '/' ? '' : base;
  if (rest === '' || rest.startsWith('#')) return `${prefix}/${rest}`;
  return `${prefix}${rest}`;
}

/**
 * An Astro integration that adds the rewrite to the Markdown processor (Satteri, Astro's default),
 * as a hast plugin on every `<a href>`. List it before Starlight: plugins run in the order they
 * were added, and the link check (starlight-links-validator) adds its own in Starlight's setup.
 */
export function baseLinks(base) {
  const plugin = () => ({
    name: 'vesper-docs-base-links',
    element: {
      filter: ['a'],
      visit(node, ctx) {
        const href = node.properties?.href;
        const next = withBase(href, base);
        if (next !== href) ctx.setProperty(node, 'href', next);
      },
    },
  });
  return {
    name: 'vesper-docs-base-links',
    hooks: {
      'astro:config:setup': ({ config }) => {
        const p = config.markdown.processor;
        if (p?.name !== 'satteri' || !Array.isArray(p.options?.hastPlugins)) {
          throw new Error(`vesper-docs-base-links: expected the Satteri Markdown processor, found ${p?.name ?? 'none'}`);
        }
        if (base !== '/docs') p.options.hastPlugins.push(plugin);
      },
    },
  };
}
