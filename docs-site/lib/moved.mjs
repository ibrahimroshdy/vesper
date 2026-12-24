// Pages that moved, old address to new, so a link from before keeps working: GitHub Pages has no
// redirects of its own, and Astro writes a small page at each old address that sends the reader on.
//
// 0.7 called a wall a screen, and what it shows a page. /screens/ was the gallery of pages, and is
// now where screens are added; /pages/ is the gallery.
import { withBase } from './base.mjs';

export const MOVED = {
  '/walls/choose/': '/screens/choose/',
  '/walls/install/': '/screens/install/',
  '/walls/claim/': '/screens/claim/',
  '/walls/raspberry-pi/': '/screens/raspberry-pi/',
  '/walls/vm-or-laptop/': '/screens/vm-or-laptop/',
  '/walls/browser/': '/screens/browser/',
  '/walls/frame-walls/': '/screens/picture-frames/',
  '/walls/screens-and-tvs/': '/screens/displays-and-tvs/',
  '/walls/troubleshooting/': '/screens/troubleshooting/',
  '/screens/': '/pages/',
  '/panel/walls/': '/panel/screens/',
  '/panel/wall/': '/panel/screen/',
  '/panel/new-screen/': '/panel/new-page/',
  '/panel/screen-editor/': '/panel/page-editor/',
  '/several/walls-and-layouts/': '/several/screens-and-layouts/',
  '/api/wall/': '/api/screen/',
  '/design/decisions/': 'https://github.com/ibrahimroshdy/vesper/blob/main/docs/design/decisions.md',
};

/** Astro's `redirects`: the old addresses without the base, the new ones with it. */
export const redirects = (base) =>
  Object.fromEntries(Object.entries(MOVED).map(([from, to]) => [from, to.startsWith('/') ? withBase(`/docs${to}`, base) : to]));
