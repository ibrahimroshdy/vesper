---
title: Feeds
description: Every source the hub reads - on the internet or your own, whether it needs a key, how often it is read, which widgets use it, and what shows when it is missing.
---

The hub reads every source; screens never do. Each answer is kept with its source and the time it
was read, shared by every screen that needs it, and kept after a failure, marked stale, never
replaced by a blank or a guess ([how it works](/docs/how-it-works/#data-read-once-shown-everywhere)).
No source needs a key.

## On the internet

| Source | Gives | Read every | Widgets | Switched on by |
|---|---|---|---|---|
| [Open-Meteo](https://open-meteo.com/), forecast | The weather now, the next 24 hours, today's high and low | 10 minutes, per place and units in use | Weather, Tiles, 24 hours | Always, unless `sources.weather: false` ([config](/docs/hub/config/)) |
| Open-Meteo, geocoding | Places by name, for the panel's place picker | On a search, two letters at least; each answer kept a day | The [place picker](/docs/panel/pickers/#places) | Always |
| [Aladhan](https://aladhan.com/prayer-times-api), timings | The day's prayer times and the Hijri date | Hourly, per place and prayer settings in use | Next prayer, Prayers, Sun path, the Hijri line under the date | Always, unless `sources.prayer: false` |
| Aladhan, Hijri to Gregorian | The Islamic days of this Hijri year and the next | Daily | The holidays: AHEAD, NOW's line, Countdown | A layout that shows Islamic days ([your calendar](/docs/panel/your-calendar/)) |
| [Nager.Date](https://nagerholidays.com/api) | Each country's public holidays | Daily, per country | The holidays | A layout that shows public holidays |
| Yahoo Finance, chart endpoint | A market's last price, its move, the time it was struck | Every minute, per symbol in use | Board, Ticker | Always ([markets](/docs/feeds/markets/)) |

A place, a market or a country saved in the panel is read at once, then kept fresh while a screen
shows it and dropped after an hour nobody needs it. Two screens at the same place cost one read.

## Your own

| Source | Gives | Read every | Widgets | Set |
|---|---|---|---|---|
| Gatus | Your service checks, up or down | Every minute | Status, Attention, Services | `widgets.homelab.gatusUrl` ([homelab](/docs/feeds/homelab/)) |
| Prometheus | Machines (CPU, memory, disk, temperature, uptime), pods, firing alerts, a Proxmox host | Every 30 seconds | Machines, Status, Attention | `widgets.cluster.prometheusUrl` ([homelab](/docs/feeds/homelab/)) |
| Calendars (ICS links, iCloud, other CalDAV servers) | Your events, today and the next days, each calendar by name and colour | Every 5 minutes, each on its own | Events (AHEAD), Countdown, Agenda | The panel's Settings, or `widgets.calendars` for links ([calendar](/docs/feeds/calendar/)) |
| Immich albums, a folder | Your photos, prepared at each screen's size | Listed every 15 minutes, each source on its own; each picture fetched once, then from the hub's disk | Photo | `widgets.photos` ([photos](/docs/feeds/photos/)) |

These are plain URLs the hub can reach, `http` or `https`. A token in a feed's URL stays on the
hub: `/api/v1/config` cuts every URL to its origin and path and drops calendar feeds' addresses,
and the screen shows a calendar feed by its name. Links and passwords from the panel are kept
encrypted ([what is stored](/docs/feeds/calendar/#what-is-stored)).

## The hub's own

| Source | Gives | Widgets |
|---|---|---|
| The hub's clock and the tz database | The time in every zone, the market session | Clock, Date, Cities, the top bar |
| Its own maths | The sun's times and path, the moon, the day and night line on the map, Easter both ways and Christmas | Sun, Sun path, Moon, Map, the holidays |
| The machine it runs on | Load, memory, uptime; on a Raspberry Pi its temperature | Machines, when there is no Prometheus |
| Built-in lists | US release dates (FOMC, jobs, CPI), market closures (NYSE, EGX) | Events, Countdown, the boards ([markets](/docs/feeds/markets/)) |

The release dates are curated by hand, with the date they were last checked against their
sources: some days past it, AHEAD says the list is due for a review.

## When a source is missing

| | What the screen shows |
|---|---|
| A source fails | Its last good value, marked stale, with the time it was read. Weather over an hour old says when it is from ("From 14:05", "From Mon 14:05") on NOW and WEATHER, and another day's high, low and passed hours are not shown. It is tried again after half a minute, then after twice as long each time, until its usual schedule is sooner |
| A source never answered | The widget says so, or gives its space to the others; a page with nothing to show leaves the rotation |
| One market fails | That tile says "no reading"; the rest of the board stands |
| `sources.weather` or `sources.prayer` set to `false` | No weather or prayer data on this hub, whatever the layout's place |
| No Gatus | HOMELAB has no service checks |
| No Prometheus | Machines shows the machine the hub runs on |
| Neither Gatus nor Prometheus | HOMELAB leaves the rotation until one is connected ([homelab](/docs/feeds/homelab/)) |
| A country with no public holiday list | Said in the panel ("No public holiday list for ..."); its Islamic and Christian days still show |

What each source's terms say, and the credits: [licence and credits](/docs/project/licence/).
