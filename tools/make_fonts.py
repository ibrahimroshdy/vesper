#!/usr/bin/env python3
"""Derive the static TTFs the native renderer embeds.

Inter (SIL OFL): a screen-first face with a tall x-height, open apertures and clean,
unslashed numerals — chosen for legibility at a distance. Source: the Latin-subset variable
woff2 from Google Fonts, kept in assets/fonts-src/ so this is reproducible:

    curl -o assets/fonts-src/Inter-latin.woff2 \
      https://fonts.gstatic.com/s/inter/v20/UcC73FwrK3iLTeHuS_nVMrMxCp50SjIa1ZL7W0Q5nw.woff2
    python3 tools/make_fonts.py            # needs fonttools + brotli

Outputs under crates/vesper-core/assets/: medium (500), bold (700), black (850).
"""
import os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets/fonts-src/Inter-latin.woff2")
OUT = os.path.join(ROOT, "crates/vesper-core/assets")
for w, name in [(500, "Inter-Medium"), (700, "Inter-Bold"), (850, "Inter-Black")]:
    t = instancer.instantiateVariableFont(TTFont(SRC), {"wght": w})
    t.flavor = None
    out = os.path.join(OUT, name + ".ttf")
    t.save(out)
    print(name, os.path.getsize(out) // 1024, "KB")
