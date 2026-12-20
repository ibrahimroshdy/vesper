// What a search result and a shared link show for a page: the title, and on a published copy the
// picture. Starlight makes the rest (the description, the canonical address, the sitemap link).
// Applied by src/route-data.ts; kept free of Astro so tests/head.test.mjs can run it.

/** The landing page's title: Starlight's own would be "Vesper | Vesper". */
export const HOME_TITLE = 'Vesper: self-hosted wall dashboard for any screen';

/** What follows a page's own title. */
const SUFFIX = 'Vesper wall dashboard';

/** The picture a shared link shows (public/): the repository's own share picture, 1200 wide. */
export const SOCIAL_IMAGE = {
  file: 'social.jpg',
  width: 1200,
  height: 675,
  alt: 'A wall on the NOW screen: the date, the clock, the weather, the sun and the moon. In front of it, the panel on a phone, editing a screen.',
};

const meta = (key, name, content) => ({ tag: 'meta', attrs: { [key]: name, content }, content: '' });

/**
 * A page's head with Vesper's titles, and the picture when `site` (a published copy) is set. A hub's
 * own copy names no picture: its pages are on a home network, where nothing that makes a preview
 * can read them.
 */
export function pageHead(head, { title, home, site, base = '/' }) {
  const out = head.map((t) => {
    if (t.tag === 'title') return { ...t, content: home ? HOME_TITLE : `${title} | ${SUFFIX}` };
    if (home && t.tag === 'meta' && t.attrs?.property === 'og:title') return { ...t, attrs: { ...t.attrs, content: HOME_TITLE } };
    if (home && t.tag === 'meta' && t.attrs?.property === 'og:type') return { ...t, attrs: { ...t.attrs, content: 'website' } };
    return t;
  });
  if (!site) return out;
  const url = new URL(`${base.replace(/\/+$/, '')}/${SOCIAL_IMAGE.file}`, site).href;
  out.push(
    meta('property', 'og:image', url),
    meta('property', 'og:image:width', String(SOCIAL_IMAGE.width)),
    meta('property', 'og:image:height', String(SOCIAL_IMAGE.height)),
    meta('property', 'og:image:alt', SOCIAL_IMAGE.alt),
    meta('name', 'twitter:image', url),
  );
  return out;
}
