// Code blocks in Vesper's palette (crates/vesper-core/src/palette.rs, as web/src/tokens.css has
// it): a black field like the screen's bars, by day and by night, its words in the colours the screen
// draws on black. Every colour clears 4.5:1 on its black (worked out in tests/code-theme.test.mjs),
// and Expressive Code is told to hold that floor rather than its own 5.5, so it never shifts a
// colour away from the palette.
import { ExpressiveCodeTheme } from '@astrojs/starlight/expressive-code';
import { CODE_PALETTES } from './code-palette.mjs';

function theme(name, p) {
  const scope = (scopes, foreground, fontStyle) => ({ scope: scopes, settings: { foreground, ...(fontStyle ? { fontStyle } : {}) } });
  return new ExpressiveCodeTheme({
    name,
    type: p.scheme,
    colors: {
      'editor.background': p.bg,
      'editor.foreground': p.fg,
      'editor.selectionBackground': p.selection,
      'terminal.background': p.bg,
      'terminal.foreground': p.fg,
      'editorGroupHeader.tabsBackground': p.bg,
      'tab.activeBackground': p.bg,
      'tab.activeForeground': p.fg,
      'tab.inactiveBackground': p.bg,
      'titleBar.activeBackground': p.bg,
      'titleBar.activeForeground': p.fg,
      'titleBar.border': p.bg,
      'focusBorder': p.keyword,
    },
    tokenColors: [
      scope(['comment', 'punctuation.definition.comment'], p.comment, 'italic'),
      scope(['string', 'string.quoted', 'markup.inline.raw'], p.string),
      scope(['constant.numeric', 'constant.language', 'constant.character', 'constant.other'], p.number),
      scope(['keyword', 'storage', 'storage.type', 'keyword.control', 'keyword.operator.new', 'support.function.builtin', 'entity.name.function', 'support.function'], p.keyword),
      scope(['variable', 'variable.parameter', 'variable.other', 'entity.other.attribute-name', 'support.variable', 'meta.object-literal.key', 'entity.name.tag.yaml'], p.variable),
      scope(['entity.name.type', 'entity.name.class', 'support.type', 'support.class', 'entity.name.tag'], p.entity),
      scope(['punctuation', 'meta.brace', 'keyword.operator'], p.fg),
    ],
  });
}

/** The day (light) and night (dark) code themes, for Starlight's expressiveCode.themes. */
export function codeThemes() {
  return [theme('vesper-day', CODE_PALETTES.day), theme('vesper-night', CODE_PALETTES.night)];
}
