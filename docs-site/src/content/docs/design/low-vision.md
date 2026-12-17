---
title: Low vision
description: What the wall is designed for and the rules that follow from it.
sidebar:
  order: 1
---

Vesper is designed for low vision and for reading across a room: never touched, never studied up
close. Every rule follows from that.

| Rule | Why | Held by |
|---|---|---|
| **Huge type** | Readable from the sofa | Nothing under 22 design units ([text and contrast](/docs/design/text-and-contrast/)) |
| **Flat signage** | Solid fields and hard edges read faster than glass, gradients or shadows (v3 tried them; rejected) | The design; no gradient, shadow or radius in the renderer |
| **One poster colour per screen** | Which screen is on is known before a word is read | Each screen's field: NOW yellow, WORLD blue, WEATHER sky, AHEAD pink; HOMELAB is its status |
| **Contrast at every hour** | The palette changes with the sun | A test at every solar elevation ([palette](/docs/design/palette/)) |
| **Dimmer at night, never dark** | A bright wall at night glares; a dark one is unreadable | Night and deep palettes, tested |
| **Tabular digits** | Clocks and prices do not jitter as they change | Inter's tabular figures |
| **A slow rotation** | Time to read; 14 s a screen by default, 0.9 s wipe, 1.2 s settle | The layout's dwell, 8 to 60 s |
| **What is wrong comes back** | A service down is seen | HOMELAB after every other screen while something is down or needs a look; the verdict in the top bar on every screen |
| **Every number has its source and time** | Trust, and knowing when it is old | The data type itself; stale values are marked |
| **Nothing made up** | A blank or a guess is worse than "no reading" | Empty sources collapse or say so |
| **Nothing cut short** | An ellipsis hides the one word needed | No "..." on the wall or in the panel; names wrap |

The panel follows the same rules at phone size: Inter, the same palette, flat, 44 px touch targets,
16 px fields, nothing under 12 px ([decisions](/docs/design/decisions/)).
