---
title: Text size and contrast
description: The smallest text and the lowest contrast Vesper allows, on a screen and in the panel, and the tests that check both.
sidebar:
  order: 3
---

## On a screen

| | |
|---|---|
| Canvas | 1280 by 800 design units on a 16:10 display. Any other shape gets more width or height, never black bars: `u = text size x min(width / 1280, height / 800)` ([Displays and TVs](/docs/screens/displays-and-tvs/)) |
| Smallest text | **22 design units**, on every page and at every text size |
| Typeface | Inter (OFL), with three weights embedded in the program. Clocks and figures use digits of one width |
| Contrast | At least **4.5:1** for all text, by day and by night, at every height of the sun. In the change at dusk, at least **2:1**; that takes about ten minutes, and all text is large and bold |
| Tested by | `crates/vesper-core/tests/render.rs` and the palette's own tests: text sizes, contrast at every hour, the cards, and the claim QR (dark on light, scannable at every size and hour). `tests/display_fit.rs`: every page at six display sizes and three text sizes |

## In the panel

| | |
|---|---|
| Sizes, in px, with line height | Display 28/34, title 20/26, body 15/22, small 13/18, label 12 in capitals |
| Smallest text | **12 px**. Fields have 16 px, so a phone does not zoom in |
| Contrast | At least **4.5:1** for every pair of text and background colour, in both palettes, tested (`web/src/lib/contrast.test.ts`) |
| Touch targets | 44 px |

## In this documentation

The same palette and typeface. The text is 16 px, and nothing is under 13 px. Light is day, dark is night.
