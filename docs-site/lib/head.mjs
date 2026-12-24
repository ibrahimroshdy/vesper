// What a search result and a shared link show for a page: the title, and on a published copy the
// picture. Starlight makes the rest (the description, the canonical address, the sitemap link).
// Applied by src/route-data.ts; kept free of Astro so tests/head.test.mjs can run it.

/** What Vesper is, in one line: the site's description and, but for its length, the repository's. */
export const DESCRIPTION =
  'Self-hosted dashboard for any screen: a TV, a tablet, a picture frame or a Raspberry Pi. Clock, weather, calendars, photos and homelab status. Built in Rust.';

/** The landing page's title: Starlight's own would be "Vesper | Vesper". */
export const HOME_TITLE = 'Vesper: self-hosted dashboard for any screen';

/** What follows a page's own title, while both fit in what a search result shows; else the name alone. */
export const SUFFIX = 'Vesper, self-hosted dashboard';

/** The picture a shared link shows (public/): the repository's own share picture, 1200 wide. */
export const SOCIAL_IMAGE = {
  file: 'social.jpg',
  width: 1200,
  height: 675,
  alt: 'A screen showing the NOW page: the date, the clock, the weather, the sun and the moon. In front of it, the control panel on a phone, editing a page.',
};

/** About where a search result cuts a title. */
const TITLE_MAX = 60;

export const pageTitle = (title) => {
  const whole = `${title} | ${SUFFIX}`;
  return whole.length <= TITLE_MAX ? whole : `${title} | Vesper`;
};

const meta = (key, name, content) => ({ tag: 'meta', attrs: { [key]: name, content }, content: '' });

/** Vesper as schema.org describes a program: free, self-hosted, where its source and image are. */
const about = (url, image, version) => ({
  '@context': 'https://schema.org',
  '@type': 'SoftwareApplication',
  name: 'Vesper',
  description: DESCRIPTION,
  url,
  image,
  applicationCategory: 'HomeApplication',
  operatingSystem: 'Linux, Docker, Kubernetes',
  ...(version ? { softwareVersion: version.replace(/^v/, '') } : {}),
  license: 'https://www.gnu.org/licenses/agpl-3.0.html',
  downloadUrl: 'https://github.com/users/ibrahimroshdy/packages/container/package/vesper',
  sameAs: 'https://github.com/ibrahimroshdy/vesper',
  offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
});

/**
 * A page's head with Vesper's titles; when `site` (a published copy) is set, the picture too, and on
 * the landing page what Vesper is in schema.org's words, for a search engine.
 */
export function pageHead(head, { title, home, site, base = '/', version }) {
  const out = head.map((t) => {
    if (t.tag === 'title') return { ...t, content: home ? HOME_TITLE : pageTitle(title) };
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
  if (home) {
    const root = new URL(`${base.replace(/\/+$/, '')}/`, site).href;
    out.push({ tag: 'script', attrs: { type: 'application/ld+json' }, content: JSON.stringify(about(root, url, version)) });
  }
  return out;
}
