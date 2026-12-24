---
title: Displays and TVs
description: How a screen fits any screen - what it detects, its own shape with no letterbox, the mode, upside down, text size and a TV's overscan, set from the panel.
---

A screen draws for the screen it has: a Pi's 16:10 panel, a 16:9 TV, a 4:3 monitor, an ultrawide.
It tells the hub what that screen is, and the panel sets how the screen drives it. Every setting
belongs to the screen, not to its layout.

## What a screen detects

The screen says what it read about its display when it enrols and in every heartbeat.

| Display | What the screen reports |
|---|---|
| DRM (a Pi or a PC from a VT) | The output (`HDMI-A-1`), the mode on now with its refresh, every mode the output offers, the one the screen calls best, and its width and height in millimetres when the screen's EDID says |
| Framebuffer (`/dev/fb0`) | Its size only: no modes to choose, no refresh, no physical size |
| PNG folder (development) | Its size only |
| Browser at `/display` | Its window in device pixels and its pixel ratio; no modes. And what it measured about itself: the browser, the system, the screen and window, the refresh rate, pictures a second, how long each takes to arrive, full screen, what keeps it awake ([browser screen](/docs/screens/browser/)) |

Modes are listed once each, most pixels first. Interlaced and double-scan modes are left out:
1080i is no sharper than 1080p for a screen. A screen that reports 0 by 0 millimetres (a projector,
some TVs) has no physical size.

## The shape, never letterboxed

The screen draws natively at its screen's shape. One design unit is
`u = text size x min(width / 1280, height / 800)` pixels, and the canvas is `width / u` by
`height / u` units.

| Screen | Canvas at 100% |
|---|---|
| 16:10 (1280 x 800, 1680 x 1050) | 1280 by 800, the design itself |
| 16:9 (1920 x 1080, 3840 x 2160) | 1422 by 800 |
| 21:9 | 1867 by 800 |
| 4:3 (1024 x 768) | 1280 by 960 |
| Upright 9:16 (1080 x 1920, a browser screen only) | 1280 by about 2276 |

The bars and the tabs run edge to edge. Every screen's regions widen and grow with the space;
type is never stretched. The world map crops the poles a little on a wide screen and sits in the
middle past that. Text sizes are units of the canvas, so the 22-unit floor holds at any shape
([text and contrast](/docs/design/text-and-contrast/)).

## The Display section

On a [screen's page](/docs/panel/screen/), under its buttons.

| Row | What it does |
|---|---|
| Detected | What the screen said in one line: "1920 x 1080, 60 Hz, 140 cm wide", the mode alone without a size, or "Detected size" for a screen that never said. The output under it. A browser screen says what the device is and how it is doing instead, and lists every reading ([browser screen](/docs/screens/browser/#what-the-panel-shows)) |
| Mode | "Best for this display" first, then every mode the screen offered. A screen that offered none says "This screen sets its own mode" |
| Picture size | A browser screen's, in the place of Mode: Match the screen, 1920 x 1080, 1280 x 720, or Half, for a slow TV ([browser screen](/docs/screens/browser/#picture-size)) |
| Turn upside down | For a screen hung the other way up. A installed screen cannot be turned 90 degrees yet; a browser screen is drawn at its window's shape, upright included |
| Text size | 100%, 115% or 130%: bigger for far away |
| Edges | How far in from each side the screen draws, and **Fit edges** |

Mode, picture size, upside down and text size apply at once, with Undo. The screen takes them on its next poll,
within ten seconds. When a mode will not set, the screen goes back to its best mode and the panel
says so under Detected.

## Fit edges

Many TVs crop the edges of the picture (overscan). Fit edges brings the picture back inside.

| Step | What happens |
|---|---|
| Open **Fit edges** | The screen shows its calibration card instead of its pages, for five minutes, asking the hub every second |
| On the card | A thick bracket in each corner of the area it draws in, "Fit this screen", the mode, a line at the screen's text size, and a 10 cm ruler when the screen gave its width in millimetres |
| In the panel | The screen's live picture at its real shape, the drawing area outlined, and a stepper for each edge: top, right, bottom, left |
| Each step | 0.5 % of the screen, from 0 to 10, saved at once; the card on the screen moves within a second |
| Same on all sides | The four edges move together |
| **Done** (or Back) | The screen goes back to its pages |

Bring each edge in until all four brackets show whole on the TV. The margin is the black of the
bars.

## Text size

At 115% and 130% everything on the screen is that much bigger, so less fits. Each part gives way
the same way, never overflowing and never under 22 units:

| Part | At a bigger text size |
|---|---|
| Cards (weather, next prayer, moon) | Their readings shrink together toward a floor, then the secondary line goes (a countdown, a phase name) |
| Market tiles | The unit line goes first; the price, the change and the time it was struck stay |
| Market board | Three or two columns instead of four; the note counts the rest: "+2 more" |
| Machine cards | The figures side by side under their labels when a bar each does not fit |
| City clocks, the 24 hours | Smaller times, the "ahead" line last; the bars take what height is left |
| Tabs | When names no longer fit: the screen on now first, the ones after it, "+N" |

## Picture frames and the mirror

The hub draws a [picture frame](/docs/screens/picture-frames/)'s picture with its edges and text size, and
turns it over when it hangs upside down. The panel's mirror of any screen is drawn at the screen's
shape with its edges and text size, the right way up, so the panel shows what the room sees.

## Not verified on a real screen

Display fit is tested in the renderer, the hub and the screen program's own tests. None of it has
been tried on a real screen yet:

| Not verified | Why it matters |
|---|---|
| Switching to another mode over DRM, and the fall back when one will not set | Drivers differ in which modes they accept |
| Overscan on a real TV | The steps are 0.5 %; a TV may crop unevenly |
| The 10 cm ruler | Only as true as the millimetres the screen's EDID gives |
| Upside down on a real mount | Drawn turned in software; no screen setting is used |
