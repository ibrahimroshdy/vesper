---
title: Pickers
description: The place and market pickers - search as you type, recent first, results with their source.
---

## Places

The layout's place, a map's home, the cities on WORLD. Type two letters; results come from
Open-Meteo's geocoder through the hub (kept a day), each with its country and its time against
yours.

<div class="vd-pair">

![The place picker on a desktop, searching Lon: London, Ontario, Long Beach and others, each with its time difference](../../../assets/panel/picker-place-1440.webp)

![The place picker on a phone, a full-height sheet](../../../assets/panel/picker-place-390.webp)

</div>

## Markets

A board's markets, a ticker's symbol. The ones in use as chips you hold to move, then search and
groups (US, Egypt, Currency, Metals, Energy). Each result says its last reading, its move, when
and where from.

<div class="vd-pair">

![The market picker on a desktop: the board's seven markets as chips, then the list with each reading and its source](../../../assets/panel/picker-symbol-1440.webp)

![The market picker on a phone](../../../assets/panel/picker-symbol-390.webp)

</div>

| | Phone | From 768 px |
|---|---|---|
| Opens as | A full-height sheet that rides the keyboard | A popover pinned to the field |
| Search field | 16 px, the search keyboard, no autocorrect | Same |
| Close | **Done** | Escape, or click away |

Markets come from a curated list checked against Yahoo Finance (`symbols.yaml`), not free text.
