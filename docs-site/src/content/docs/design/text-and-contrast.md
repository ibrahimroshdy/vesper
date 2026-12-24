---
title: Text and contrast
description: The text floor, the type scale and the contrast floors, on the screen and in the panel.
sidebar:
  order: 3
---

## The screen

| | |
|---|---|
| Canvas | 1280 by 800 design units on a 16:10 screen; any other shape gets more width or height, never a letterbox: `u = text size x min(width / 1280, height / 800)` ([Displays and TVs](/docs/screens/displays-and-tvs/)) |
| Text floor | **22 design units**. No text is smaller, at any size or on any page |
| Face | Inter (OFL), three weights embedded in the binary; tabular digits in clocks and figures |
| Contrast | Every text pair clears **4.5:1** by day and by night, at every solar elevation; **2:1** in the dusk crossfade (about ten minutes, all text large and bold) |
| Tested by | `crates/vesper-core/tests/render.rs` and the palette's own tests: text sizes, contrast at every hour, cards, the claim QR (dark on light, scannable at every size and hour); `tests/display_fit.rs`: every page at six screen sizes and three text sizes |

## The panel

| | |
|---|---|
| Scale | Display 28/34, title 20/26, body 15/22, small 13/18, label 12 caps |
| Floor | **12 px**; fields 16 px so a phone does not zoom |
| Contrast | Every text token pair **4.5:1** in both palettes, tested (`web/src/lib/contrast.test.ts`) |
| Touch | 44 px targets |

## These docs

The same palette and Inter. Body 16 px, nothing under 13 px. Light is day, dark is night.
