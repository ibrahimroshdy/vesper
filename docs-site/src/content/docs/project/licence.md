---
title: Licence and credits
description: Vesper's licence, the font, and the sources the hub reads, with what each one's terms say.
---

## Vesper

Vesper is free software under the GNU Affero General Public License, version 3 only
(AGPL-3.0-only).

| | |
|---|---|
| Use it | For anything, at home or at work |
| Change it | Yes; your changes are under the same licence |
| Run a changed Vesper for other people | Offer those people its source: the AGPL's network clause covers people who use it over a network, not only people you give a copy to |
| Third-party code | The notices for the crates and packages built into the binary ship with it |

The full text is the repository's `LICENSE` file.

## The font

Inter, copyright 2016 The Inter Project Authors ([github.com/rsms/inter](https://github.com/rsms/inter)),
under the SIL Open Font License 1.1. Three weights are embedded in the screen's renderer, and the
variable font in the panel and these docs.

## Data

The hub reads these, and every number on a screen names its source and when it was read
([feeds](/docs/feeds/sources/)).

| Source | For | Terms, as each states them |
|---|---|---|
| [Open-Meteo](https://open-meteo.com/) | The weather, and the place search in the panel | Its data is under CC BY 4.0, attribution required. Place names are based on [GeoNames](https://www.geonames.org) |
| [Aladhan](https://aladhan.com/prayer-times-api) | Prayer times, and the Hijri dates of the Islamic days | A public API, read without a key |
| [Nager.Date](https://nagerholidays.com/api) | Public holidays by country | Free for private or non-profit projects; commercial use needs a sponsorship |
| Yahoo Finance | Market prices | Read through an unofficial chart endpoint, for personal use. Not a public API: it may change or stop working without notice |
| Natural Earth | The coastlines on the WORLD map (110m land, from the `world-atlas` package), baked into the binary | Public domain |
| The IANA tz database | Every time zone, and which country each belongs to | Public domain |
| [Unicode CLDR](https://cldr.unicode.org/) | The Windows time zone names Outlook and Exchange calendar feeds use, each with its IANA zone (`windowsZones.xml`), baked into the binary | Unicode License V3 |

Your own sources (Gatus, Prometheus, a calendar feed) are yours.

The market closures and the US release dates are kept by hand from the exchanges' and agencies'
own pages, each with the date it was checked.
