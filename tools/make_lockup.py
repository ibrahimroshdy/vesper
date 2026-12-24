#!/usr/bin/env python3
"""The README's lockup: the Vesper mark and VESPER, as outlines, for light and dark pages.

    python3 tools/make_lockup.py           # needs fonttools + brotli, as tools/make_fonts.py

The mark is assets/brand/vesper-mono.svg's geometry (64 by 64). The word is Inter at weight 800
from assets/fonts-src/Inter-latin.woff2, tracked 0.08 em like the screen's top bar, turned into
paths so the SVG needs no font where it is shown. Writes docs/assets/vesper-lockup-light.svg (ink,
for a light page) and vesper-lockup-dark.svg (paper, for a dark one).
"""
import os

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets/fonts-src/Inter-latin.woff2")
OUT = os.path.join(ROOT, "docs/assets")

MARK = """<path d="M13 45a19 19 0 0 1 38 0z"/>
    <rect x="6" y="48" width="52" height="3"/>
    <rect x="14" y="54" width="36" height="3"/>
    <rect x="22" y="60" width="20" height="3"/>
    <path d="M46 5 48.26 12.74 56 15 48.26 17.26 46 25 43.74 17.26 36 15 43.74 12.74Z"/>"""

WORD = "VESPER"
CAP = 40.0  # cap height of the word, in the mark's units (the mark is 64 tall)
TRACK = 0.08  # em
GAP = 18.0  # between the mark and the word


def word_path():
    font = instancer.instantiateVariableFont(TTFont(SRC), {"wght": 800})
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    upm = font["head"].unitsPerEm
    cap = font["OS/2"].sCapHeight
    scale = CAP / cap
    pen = SVGPathPen(glyphs)
    x = 0.0
    for i, ch in enumerate(WORD):
        name = cmap[ord(ch)]
        g = glyphs[name]
        # Font units, y up; the SVG is y down, the caps centred on the mark (baseline at 54).
        g.draw(TransformPen(pen, (scale, 0, 0, -scale, x, 54)))
        x += g.width * scale
        if i < len(WORD) - 1:
            x += TRACK * upm * scale
    return pen.getCommands(), x


def main():
    path, width = word_path()
    total = 64 + GAP + width + 2
    for theme, colour in [("light", "#0B0B0C"), ("dark", "#F3F0E8")]:
        svg = f"""<!-- Vesper lockup ({theme}): the mark and the word as outlines. Made by tools/make_lockup.py. -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total:.1f} 64" width="{total * 3:.0f}" height="192" fill="{colour}">
  <title>Vesper</title>
  <g>
    {MARK}
  </g>
  <path transform="translate({64 + GAP} 0)" d="{path}"/>
</svg>
"""
        os.makedirs(OUT, exist_ok=True)
        with open(os.path.join(OUT, f"vesper-lockup-{theme}.svg"), "w") as f:
            f.write(svg)
        print(f"docs/assets/vesper-lockup-{theme}.svg", len(svg) // 1024, "KB")


if __name__ == "__main__":
    main()
