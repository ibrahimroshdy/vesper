---
title: Displays and TVs
description: Fit Vesper to any monitor or TV. Resolution, 16:9 and ultrawide shapes, upside-down mounting, text size, and a TV that crops the edges.
---

A screen draws for the display it has: a 16:10 panel on a Pi, a 16:9 TV, a 4:3 monitor, an ultrawide.
It tells the hub what that display is, and you set how to drive it in the panel. Every setting here
belongs to the screen, not to its layout.

## What a screen detects

A screen tells the hub what it read about its display when it first enrols, and again every 30 seconds.

| Display | What the screen reports |
|---|---|
| DRM (a Pi, or a PC with no desktop) | The output (`HDMI-A-1`), the mode on now with its refresh rate, every mode the output offers, the one the display calls best, and its width and height in millimetres when the display's EDID gives them |
| Framebuffer (`/dev/fb0`) | Its size only: no modes to choose, no refresh rate, no physical size |
| PNG folder (development) | Its size only |
| Browser at `/display` | Its window in device pixels and its pixel ratio; no modes. Also what it measured about itself: the browser, the system, the display and the window, the refresh rate, pictures a second, how long each takes to arrive, full screen or not, what keeps it awake ([browser screen](/docs/screens/browser/)) |

Modes are listed once each, most pixels first. Interlaced and double-scan modes are left out: 1080i
looks no sharper than 1080p here. A display that reports 0 by 0 millimetres (a projector, some TVs)
counts as having no physical size.

## The shape, never letterboxed

A screen draws at its display's own shape, with no black bars. One design unit is
`u = text size x min(width / 1280, height / 800)` pixels, and the canvas is `width / u` by
`height / u` units.

| Display | Canvas at 100% |
|---|---|
| 16:10 (1280 x 800, 1680 x 1050) | 1280 by 800, the design itself |
| 16:9 (1920 x 1080, 3840 x 2160) | 1422 by 800 |
| 21:9 | 1867 by 800 |
| 4:3 (1024 x 768) | 1280 by 960 |
| Upright 9:16 (1080 x 1920, a browser screen only) | 1280 by about 2276 |

The top bar and the tabs run edge to edge. The regions of every page grow with the space; letters are
never stretched. The world map crops the poles a little on a wide display, and sits in the middle on
a still wider one. Text sizes are in canvas units, so no text is under 22 units at any shape
([text and contrast](/docs/design/text-and-contrast/)).

## The Display section

It is on the [screen's page](/docs/panel/screen/) in the panel, under the buttons.

| Row | What it does |
|---|---|
| Detected | What the screen said, in one line: "1920 x 1080, 60 Hz, 140 cm wide", or the mode alone when there is no physical size. The output is under it. A screen that never said shows "Detected size". A browser screen says what the device is and how it is doing instead, and lists every reading ([browser screen](/docs/screens/browser/#what-the-panel-shows)) |
| Mode | "Best for this display" first, then every mode the display offers. When it offers none, the row says "This display sets its own mode" |
| Picture size | On a browser screen, in place of Mode: Match the screen, 1920 x 1080, 1280 x 720, or Half, for a slow TV ([browser screen](/docs/screens/browser/#picture-size)) |
| Turn upside down | For a display hung the other way up. An installed screen cannot be turned 90 degrees yet; a browser screen is drawn at its window's shape, upright included |
| Text size | 100%, 115% or 130%: bigger for far away |
| Edges | How far in from each side of the display it draws, and **Fit edges** |

Mode, picture size, upside down and text size apply at once, with **Undo**. The screen follows within
ten seconds. When the display refuses a mode, the screen goes back to the best one, and the panel says
so under Detected.

## Fit edges

Many TVs crop the edges of the picture (overscan). **Fit edges** brings the picture back inside.

| Step | What happens |
|---|---|
| Open **Fit edges** | The screen shows its calibration card instead of its pages, for five minutes, and asks the hub for changes every second |
| On the card | A thick bracket in each corner of the area it draws in, "Fit this screen", the mode, a line at the screen's text size, and a 10 cm ruler when the display gave its width in millimetres |
| In the panel | The screen's live picture at its real shape, with the drawing area outlined, and a stepper for each edge: top, right, bottom, left |
| Each step | 0.5 % of the display, from 0 to 10 %, saved at once. The card on the screen moves within a second |
| Same on all sides | The four edges move together |
| **Done**, or Back | The screen goes back to its pages |

Bring each edge in until you can see all four brackets whole on the TV. The margin outside them is
black, like the bars.

## Text size

At 115% and 130% everything on the screen is that much bigger, so less fits. Each part makes room in
its own fixed way. It never overflows, and no text goes under 22 units:

| Part | At a bigger text size |
|---|---|
| Cards (weather, next prayer, moon) | Their readings shrink together, down to a limit. Then the second line goes (a countdown, a phase name) |
| Market tiles | The unit line goes first; the price, the change and the time it was struck stay |
| Market board | Three or two columns instead of four. A note counts the markets left out: "+2 more" |
| Machine cards | When there is no room for a bar for each figure, the figures sit side by side under their labels |
| City clocks, the 24 hours | The times get smaller, and the "ahead" line goes last. The bars take what height is left |
| Tabs | When the names no longer fit: the page on now first, then the ones after it, then "+N" for the rest |

## Picture frames and the mirror

The hub draws the picture for a [picture frame](/docs/screens/picture-frames/) or a browser screen with
that screen's edges and text size, and turns it over when it hangs upside down. The panel's mirror of
any screen has the screen's shape, edges and text size too, and is always the right way up, so the
panel shows what the room sees.

## Not verified on a real display

All of this is covered by the tests of the renderer, the hub and the screen program. None of it has
been tried on a real monitor or TV yet:

| Not verified | Why it matters |
|---|---|
| Switching to another mode over DRM, and going back when a mode is refused | Drivers differ in which modes they accept |
| Overscan on a real TV | The steps are 0.5 %; a TV may crop unevenly |
| The 10 cm ruler | Only as true as the millimetres the display's EDID gives |
| Upside down on a real mount | The picture is turned in software; no setting of the display is used |
