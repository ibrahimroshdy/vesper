---
title: Licence and credits
description: Vesper is free software under AGPL-3.0. What the licence asks of you, the Inter font, and the terms of each data source it reads.
---

## Vesper

Vesper is free software under the GNU Affero General Public License, version 3 only
(AGPL-3.0-only).

| | |
|---|---|
| Use it | For anything, at home or at work |
| Change it | Yes; your changes are under the same licence |
| Run a changed Vesper for other people | Offer those people its source. The AGPL covers people who use it over a network, not only people you give a copy to |
| Third-party code | The notices of the crates and packages in the program come with it: `vesper notices`, or `/notices.txt` on a hub |

The full text is the repository's `LICENSE` file, and `/licence.txt` on a hub.

## The font

Inter, copyright 2016 The Inter Project Authors ([github.com/rsms/inter](https://github.com/rsms/inter)),
under the SIL Open Font License 1.1. The program that draws the screens has three weights of it. The
panel and this documentation use the variable font.

## Data

The hub reads these. Every number on a screen comes with its source and the time it was read ([where the
data comes from](/docs/feeds/sources/)).

| Source | For | Its terms, as it states them |
|---|---|---|
| [Open-Meteo](https://open-meteo.com/) | The weather, and the place search in the panel | Its data is under CC BY 4.0, attribution required. Place names are based on [GeoNames](https://www.geonames.org) |
| [Aladhan](https://aladhan.com/prayer-times-api) | Prayer times, and the Hijri dates of the Islamic days | A public API, read without a key |
| [Nager.Date](https://nagerholidays.com/api) | Public holidays by country | Free for private or non-profit projects; commercial use needs a sponsorship |
| Yahoo Finance | Market prices | Read through an unofficial chart endpoint, for personal use. Not a public API: it may change or stop working without notice |
| Natural Earth | The coastlines on the WORLD map (110m land, from the `world-atlas` package), built into the program | Public domain |
| The IANA tz database | Every time zone, and which country each belongs to | Public domain |
| [Unicode CLDR](https://cldr.unicode.org/) | The Windows time zone names Outlook and Exchange calendar feeds use, each with its IANA zone (`windowsZones.xml`), built into the program | Unicode License V3 |

Your own sources (Gatus, Prometheus, Immich, a calendar) are yours.

The market closures and the US release dates are copied by hand from the exchanges' and agencies' own
pages, each with the date it was checked.
