---
title: Designed for low vision
description: Why Vesper has huge type, flat colours and strong contrast. Its design rules for low vision and for reading from across a room.
sidebar:
  order: 1
---

Vesper is designed for low vision and for reading from across a room. A screen is not touched, and
nobody has to go up close to read it. Every rule follows from that.

| Rule | Why | How it is kept |
|---|---|---|
| **Huge type** | You can read it from the sofa | Nothing under 22 design units ([text and contrast](/docs/design/text-and-contrast/)) |
| **Flat colours, like a road sign** | Solid fields and hard edges are read faster than glass, gradients or shadows (the third design tried those, and they were rejected) | The renderer has no gradients, shadows or rounded corners |
| **One colour for each page** | You know which page is on before you read a word | Each page's own colour: NOW yellow, WORLD blue, WEATHER sky, AHEAD pink; HOMELAB is its status |
| **Contrast at every hour** | The colours change with the sun | A test at every height of the sun ([palette](/docs/design/palette/)) |
| **Dimmer at night, never dark** | A bright screen glares at night, and a dark one cannot be read | The night and deep palettes, tested |
| **Digits of one width** | Clocks and prices do not move about as they change | Inter's tabular figures |
| **A slow rotation** | There is time to read | A page stays 14 s by default, and 8 to 60 s by choice. The slide between pages takes 0.9 s, and 1.2 s to settle |
| **What is wrong comes back** | You see it when a service is down | While something is down, HOMELAB comes after every other page, and the top bar says so on every page |
| **Every number has its source and time** | You can trust it, and know when it is old | The data type itself carries both; stale values are marked |
| **Nothing made up** | A blank or a guess is worse than "no reading" | A widget with no data gives up its space or says so |
| **Nothing cut short** | Three dots hide the very word you need | No "..." on a screen or in the panel; long names wrap |

The panel follows the same rules at phone size: the Inter typeface, the same palette, flat colours,
touch targets of 44 px, 16 px text in fields, and nothing under 12 px. Why each choice was made is in
the [decisions log](https://github.com/ibrahimroshdy/vesper/blob/main/docs/design/decisions.md).
