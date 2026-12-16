// The code blocks' colours (lib/code-theme.mjs), by role, each the hex of a token in
// web/src/tokens.css (generated from crates/vesper-core/src/palette.rs): tests/code-theme.test.mjs
// checks that every one is the palette's, and that every text colour clears 4.5:1 on its black.
// No imports, so the tests can read it without Astro.

/** The two palettes, by role. Day is the light theme, night the dark, as everywhere in the docs. */
export const CODE_PALETTES = {
  day: {
    scheme: 'light',
    bg: '#0B0B0C', // black
    fg: '#FFFFFF', // white
    keyword: '#FFD400', // yellow
    string: '#13C060', // green
    number: '#FFB8D1', // pink
    variable: '#FFA800', // amber
    comment: '#6E9BE6', // bar
    entity: '#A9CCFF', // sky
    selection: '#3B3B3F', // mute
  },
  night: {
    scheme: 'dark',
    bg: '#070402', // black
    fg: '#EBCFA6', // white
    keyword: '#D9A04A', // accent
    string: '#4CC97C', // ok
    number: '#E8A850', // hot
    variable: '#C48A3C', // fill
    comment: '#B07830', // bar
    entity: '#EACB9B', // mute
    selection: '#3C2A18', // sky
  },
};
