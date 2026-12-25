---
title: Display shapes and text sizes
description: See the same Vesper page on a 16:10 display, a 16:9 TV, a 4:3 monitor and an ultrawide, and at 100, 115 and 130 percent text.
---

A screen draws at its display's own shape, with no black bars at the sides, and at one of three text
sizes. The pictures below show the NOW and WEATHER pages, drawn by `vesper-core`, the same code a
screen runs. How it works: [displays and TVs](/docs/screens/displays-and-tvs/).

## Shapes

One design unit is `u = text size x min(width / 1280, height / 800)` pixels; the canvas is
`width / u` by `height / u` units. The bars run edge to edge, the regions grow with the space, and
letters are never stretched.

| Display | Canvas at 100% |
|---|---|
| 16:10 | 1280 by 800, the design itself |
| 16:9 | 1422 by 800 |
| 4:3 | 1280 by 960 |
| 21:9 | 1867 by 800 |

<div class="vd-two">

![NOW on a 16:10 screen, 1280 by 800: the design canvas itself](../../../assets/screen/day-now.webp)

![NOW on a 16:9 screen, 1280 by 720: the same parts, a little wider](../../../assets/screen/shape-16x9.webp)

![NOW on a 4:3 screen, 1024 by 768: the canvas taller, the parts taller](../../../assets/screen/shape-4x3.webp)

![NOW on a 21:9 screen, 1680 by 720: the canvas much wider, the cards wider](../../../assets/screen/shape-21x9.webp)

</div>

They are 16:10, 16:9, 4:3 and 21:9, in that order. A browser screen can also stand upright; an
installed screen cannot turn 90 degrees yet ([browser screen](/docs/screens/browser/#turned-and-resized)).

## Text sizes

Each screen can have its text at 100%, 115% or 130%; you set it on the screen's page in the panel. With
bigger text, less fits. Each part makes room in its own fixed way. It never overflows, and no text is
under 22 units ([text and contrast](/docs/design/text-and-contrast/)).

<div class="vd-two">

![NOW at 115 percent text on 16:10](../../../assets/screen/scale-now-115.webp)

![NOW at 130 percent text on 16:10: the same parts, every word larger](../../../assets/screen/scale-now-130.webp)

![WEATHER at 115 percent text on 16:10](../../../assets/screen/scale-weather-115.webp)

![WEATHER at 130 percent text on 16:10: fewer tabs fit, so the bar shows the page on now first and counts the rest](../../../assets/screen/scale-weather-130.webp)

</div>

At 130% the tab bar starts with the page on now, and counts the tabs that no longer fit ("+1").

## Make your own

You can make such pictures from a checkout with the preview example. It draws recorded data
(`fixtures/live`), here with the example home over it (`fixtures/demo`):

```sh
cargo run --release -p vesper-core --example preview -- out.png \
  --page weather --size 1920x1080 --scale 130 --at 2026-10-22T19:30:00Z \
  --layout fixtures/demo/layout.json --data fixtures/demo/widgets.json
```

| Flag | What |
|---|---|
| `--page` | `now`, `homelab`, `world`, `sky`, `weather`, `markets`, `money`, `ahead` |
| `--size WxH` | The display's size in pixels (default 1680x1050) |
| `--scale` | `100`, `115` or `130` |
| `--at` | The date and time to draw, as RFC 3339 (`2026-10-22T09:30:00Z`) |
| `--theme` | `auto`, `day`, `night` or `deep` |
| `--phase` | Seconds into the page's turn; 0.45 is in the middle of the slide |
| `--offline`, `--empty` | The screen with the hub away, or with no data at all |
| `--claim CODE` | The claim card |
| `--layout FILE`, `--data FILE` | A layout as JSON; more widget data, over the recorded data |

`tools/docs-shots.sh screen` makes the pictures of the pages in this documentation.
