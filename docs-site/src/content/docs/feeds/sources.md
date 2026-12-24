---
title: Where the data comes from
description: Every data source Vesper reads, from Open-Meteo weather to your own Prometheus, Gatus and calendars. How often, and what if one fails.
---

The hub reads every source; screens never do. It keeps each answer with its source and the time it was
read, and shares it with every screen that needs it. When a source fails, its last answer stays, marked
stale; a blank or a guess never takes its place ([how it
works](/docs/how-it-works/#data-read-once-shown-everywhere)). No source on the internet needs a key.

## On the internet

| Source | Gives | Read every | Widgets | On when |
|---|---|---|---|---|
| [Open-Meteo](https://open-meteo.com/), forecast | The weather now, the next 24 hours, today's high and low | 10 minutes, per place and units in use | Weather, Tiles, 24 hours | Always, unless `sources.weather: false` ([config](/docs/hub/config/)) |
| Open-Meteo, place search | Places by name | On a search of two letters or more; each answer is kept a day | None: it is for the panel's [place picker](/docs/panel/pickers/#places) | Always |
| [Aladhan](https://aladhan.com/prayer-times-api), timings | The day's prayer times and the Hijri date | Hour, per place and prayer settings in use | Next prayer, Prayers, Sun path, the Hijri line under the date | Always, unless `sources.prayer: false` |
| Aladhan, Hijri to Gregorian | The Islamic days of this Hijri year and the next | Day | The holidays: AHEAD, NOW's line, Countdown | A layout shows Islamic days ([your calendar](/docs/panel/your-calendar/)) |
| [Nager.Date](https://nagerholidays.com/api) | Each country's public holidays | Day, per country | The holidays | A layout shows public holidays |
| Yahoo Finance, chart endpoint | A market's last price, its move, and the time of that price | Minute, per symbol in use | Board, Ticker | Always ([markets](/docs/feeds/markets/)) |

When you save a place, a market or a country in the panel, the hub reads it at once. It then keeps it
fresh while a screen shows it, and drops it after an hour when none does. Two screens at the same place
cost one read.

## Your own

| Source | Gives | Read every | Widgets | Set |
|---|---|---|---|---|
| Gatus | Your service checks, up or down | Minute | Status, Attention, Services | `widgets.homelab.gatusUrl` ([homelab](/docs/feeds/homelab/)) |
| Prometheus | Machines (CPU, memory, disk, temperature, uptime), pods, firing alerts, a Proxmox host | 30 seconds | Machines, Status, Attention | `widgets.cluster.prometheusUrl` ([homelab](/docs/feeds/homelab/)) |
| Calendars (ICS links, iCloud, other CalDAV servers) | Your events, today and the next days, each calendar by name and colour | 5 minutes, each on its own | Events (AHEAD), Countdown, Agenda | The panel's Settings, or `widgets.calendars` for links ([calendar](/docs/feeds/calendar/)) |
| Immich albums, a folder | Your photos, prepared at each screen's size | 15 minutes for the list, each source on its own. Each picture is fetched once, then kept on the hub's disk | Photo | `widgets.photos` ([photos](/docs/feeds/photos/)) |

These are URLs the hub can reach, `http` or `https`. A token in one stays on the hub: `/api/v1/config`
cuts every URL to its origin and path and leaves out the addresses of calendar feeds, and screens show
a calendar only by its name. Links and passwords you enter in the panel are kept encrypted ([what is
stored](/docs/feeds/calendar/#what-is-stored)).

## The hub's own

| Source | Gives | Widgets |
|---|---|---|
| The hub's clock and the tz database | The time in every zone, and whether a market is in session | Clock, Date, Cities, the top bar |
| Its own maths | The sun's times and path, the moon, the day and night line on the map, both Easters and Christmas | Sun, Sun path, Moon, Map, the holidays |
| The machine it runs on | Load, memory, uptime; on a Raspberry Pi its temperature | Machines, when there is no Prometheus |
| Built-in lists | US release dates (FOMC, jobs, CPI), market closures (NYSE, EGX) | Events, Countdown, the boards ([markets](/docs/feeds/markets/)) |

The release dates are copied by hand, with the date they were last checked against their sources. 30
days after that, AHEAD says the list is due for a review.

## When a source is missing

| | What a screen shows |
|---|---|
| A source fails | Its last good value, marked stale, with the time it was read. Weather over an hour old says when it is from ("From 14:05", "From Mon 14:05") on NOW and WEATHER; the high and low of another day, and hours that have passed, are not shown. The hub tries again after half a minute, then waits twice as long each time, until its usual schedule comes sooner |
| A source has never answered | The widget says so, or leaves its space to the others. A page with nothing to show leaves the rotation |
| One market fails | That tile says "no reading"; the rest of the board stands |
| `sources.weather` or `sources.prayer` set to `false` | No weather or prayer data on this hub, whatever the layout's place |
| No Gatus | HOMELAB has no service checks |
| No Prometheus | Machines shows the machine the hub runs on |
| Neither Gatus nor Prometheus | HOMELAB leaves the rotation until one is connected ([homelab](/docs/feeds/homelab/)) |
| A country with no public holiday list | Its Islamic and Christian days. The panel says "No public holiday list for ..." |

The terms of each source, and the credits: [licence and credits](/docs/project/licence/).
