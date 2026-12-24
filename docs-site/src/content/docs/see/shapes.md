---
title: Shapes and sizes
description: The same page on a 16:10 panel, a 16:9 TV, a 4:3 monitor and an ultrawide, and at 100, 115 and 130 percent text.
---

A screen draws at its own screen's shape, never letterboxed, and at one of three text sizes. The
pictures below are real renders of the NOW and WEATHER pages by vesper-core, the same code a
screen runs. How it works: [Displays and TVs](/docs/screens/displays-and-tvs/).

## Shapes

One design unit is `u = text size x min(width / 1280, height / 800)` pixels; the canvas is
`width / u` by `height / u` units. The bars run edge to edge, the regions widen and grow with the
space, and type is never stretched.

| Page | Canvas at 100% |
|---|---|
| 16:10 | 1280 by 800, the design itself |
| 16:9 | 1422 by 800 |
| 4:3 | 1280 by 960 |
| 21:9 | 1867 by 800 |

<div class="vd-two">

![NOW on a 16:10 screen, 1280 by 800: the design canvas itself](../../../assets/screen/day-now.webp)

![NOW on a 16:9 screen, 1280 by 720: the same parts, a little wider](../../../assets/screen/shape-16x9.webp)

![NOW on a 4:3 screen, 1024 by 768: the canvas taller, the parts taller](../../../assets/screen/shape-4x3.webp)

![NOW on a 21:9 page, 1680 by 720: the canvas much wider, the cards wider](../../../assets/screen/shape-21x9.webp)

</div>

16:10, 16:9, 4:3 and 21:9, in that order. A browser screen can also stand upright; a installed screen
cannot turn 90 degrees yet ([browser screen](/docs/screens/browser/#turned-and-resized)).

## Text sizes

100%, 115% or 130%, per screen, on its page in the panel. Bigger text means less fits: each part
gives way the same way, never overflowing and never under the 22-unit floor
([text and contrast](/docs/design/text-and-contrast/)).

<div class="vd-two">

![NOW at 115 percent text on 16:10](../../../assets/screen/scale-now-115.webp)

![NOW at 130 percent text on 16:10: the same parts, every word larger](../../../assets/screen/scale-now-130.webp)

![WEATHER at 115 percent text on 16:10](../../../assets/screen/scale-weather-115.webp)

![WEATHER at 130 percent text on 16:10: fewer tabs fit, so the bar shows the page on now first and counts the rest](../../../assets/screen/scale-weather-130.webp)

</div>

At 130%, the tabs that no longer fit are counted ("+1"), the page on now first.

## Make your own

The renders come from the preview example, from a checkout, with the payloads recorded in
`fixtures/live` and the demo set in `fixtures/demo`:

```sh
cargo run --release -p vesper-core --example preview -- out.png \
  --page weather --size 1920x1080 --scale 130 --data fixtures/demo/widgets.json
```

| Flag | What |
|---|---|
| `--page` | `now`, `homelab`, `world`, `sky`, `weather`, `markets`, `money`, `ahead` |
| `--size WxH` | The page in pixels (default 1680x1050) |
| `--scale` | `100`, `115` or `130` |
| `--at` | The moment, RFC 3339 (`2026-10-22T09:30:00Z`) |
| `--theme` | `auto`, `day`, `night` or `deep` |
| `--phase` | Seconds into the page's turn in the rotation, mid slide at 0.45 |
| `--offline`, `--empty` | The screen with the hub away, or with no data at all |
| `--claim CODE` | The claim card |
| `--layout FILE`, `--data FILE` | A layout as JSON; more widget data over the recorded payloads |

`tools/docs-shots.sh screen` makes every screen picture in these docs.
