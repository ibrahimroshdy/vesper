#!/usr/bin/env python3
"""The panel's icons: the Vesper mark (assets/brand/vesper-mono.svg geometry) in the screen's
yellow on the top bar's black, flat and square. Run from web/: python3 scripts/make_icons.py
(needs Pillow). Writes public/icon.svg and the PNGs the manifest and iOS ask for."""
import os
from PIL import Image, ImageDraw

BLACK = (0x0B, 0x0B, 0x0C)
YELLOW = (0xFF, 0xD4, 0x00)
STAR = [(46, 5), (48.26, 12.74), (56, 15), (48.26, 17.26), (46, 25), (43.74, 17.26), (36, 15), (43.74, 12.74)]
BARS = [(6, 48, 52, 3), (14, 54, 36, 3), (22, 60, 20, 3)]
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "public")


def icon(size, share):
    """`share` of the canvas holds the 64-unit mark, centred."""
    ss = 4  # supersample, then shrink: smooth edges without a blur filter on the page
    S = size * ss
    im = Image.new("RGB", (S, S), BLACK)
    d = ImageDraw.Draw(im)
    k = S * share / 64
    ox = oy = (S - 64 * k) / 2
    at = lambda x, y: (ox + x * k, oy + y * k)
    d.pieslice([at(13, 26), at(51, 64)], 180, 360, fill=YELLOW)
    for x, y, w, h in BARS:
        d.rectangle([at(x, y), at(x + w, y + h)], fill=YELLOW)
    d.polygon([at(x, y) for x, y in STAR], fill=YELLOW)
    return im.resize((size, size), Image.LANCZOS)


for name, size, share in [
    ("icon-192.png", 192, 0.75),
    ("icon-512.png", 512, 0.75),
    ("icon-maskable-512.png", 512, 0.6),
    ("apple-touch-icon.png", 180, 0.7),
]:
    icon(size, share).save(os.path.join(OUT, name), optimize=True)

SVG = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <title>Vesper</title>
  <rect width="64" height="64" fill="#0B0B0C"/>
  <g fill="#FFD400" transform="translate(8 8) scale(0.75)">
    <path d="M13 45a19 19 0 0 1 38 0z"/>
    <rect x="6" y="48" width="52" height="3"/>
    <rect x="14" y="54" width="36" height="3"/>
    <rect x="22" y="60" width="20" height="3"/>
    <path d="M46 5 48.26 12.74 56 15 48.26 17.26 46 25 43.74 17.26 36 15 43.74 12.74Z"/>
  </g>
</svg>
"""
open(os.path.join(OUT, "icon.svg"), "w").write(SVG)
print("icons written to", OUT)
