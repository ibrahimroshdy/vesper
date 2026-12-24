---
title: Config file
description: The hub's YAML config - data sources and the starting layout - key by key.
---

One YAML file at `CONFIG_PATH`: where the data comes from, and what a fresh hub's first layout
looks like. The hub reads it once, at start: after an edit, restart it (on Kubernetes the
ConfigMap's content hash rolls the pod, [Kubernetes](/docs/hub/kubernetes/)).

The image carries the repository's own example (`config/dashboard.example.yaml`: London, and no
homelab sources). Mount yours over `/config/dashboard.yaml`; `deploy/dashboard.yaml` in the
repository, below, is a good start.

**A bad value stops the hub** before it answers anything, and so does a missing key it needs:
`config error at widgets.weather.latitude: must be between -90 and 90`.

**A key it does not know is ignored**, and the log says so once at each start, so a spelling
mistake or a line indented wrongly is easy to find:
`config: widgets.gatusUrl is not a key this hub reads, so it is ignored. Did you mean widgets.homelab.gatusUrl?`
The blocks `sources`, `widgets.calendars` and `widgets.photos` are stricter: an unknown key there
stops the hub.

## What lives where

| In the config (Git) | In the hub's database (the panel) |
|---|---|
| Data sources: Prometheus, Gatus, calendar links, photos | Screens, their names and layouts; calendars added in the panel |
| Weather and prayer times switched off (`sources`) | Each layout: rotation, pages, widgets and options |
| The default weather and prayer place, the zones a fresh hub starts with | Places, cities, markets, formats, units, colours, theme |

The config seeds the first layout (**Living room**) and the built-in template once, on a fresh
database: at the config's place (the weather's coordinates and `name`; without a name, the prayer
block's city or the zone's; without coordinates, the home zone's city), with the config's strip of cities, the sun's daily
rhythm, AHEAD without the US economic releases, and MARKETS and MONEY switched off. Later edits
to the config do not move existing layouts; the panel does.

Every zone has a city: `Europe/Madrid` alone gives Madrid's sun, weather and public holidays.
A zone that is only an offset (`UTC`, `Etc/GMT+3`) has none, and neither has an old name such
as `US/Eastern`. There the screen keeps the time and says "No place set" where a place is needed,
until a layout gets one in the panel.

## Keys

| Key | Type | Required | Rules | What it does |
|---|---|---|---|---|
| `timezone` | IANA zone | yes | a real zone (`America/Atlanta` is not) | The hub's own zone |
| `zones.home` | IANA zone | yes | | The home clock and the sky; the nightly backup runs at 03:15 here |
| `zones.strip` | list of zones | no | | The cities on WORLD for a fresh layout |
| `sources.weather` | `true` or `false` | no | default `true` | Weather from Open-Meteo (no key), at each layout's place. `false`: no weather is read anywhere, the block below included |
| `sources.prayer` | `true` or `false` | no | default `true` | Prayer times from Aladhan (no key), at each layout's place. `false`: none are read |
| `widgets.weather.name` | text | no | not empty | What the screen calls that place, when the zone's city is another: Austin is in `America/Chicago` |
| `widgets.weather.latitude`, `.longitude` | number | with `weather` | -90 to 90, -180 to 180 | The default weather's place: the plain widget API, `/mirror`, a new hub's first layout, and a layout in this block's zone with no place of its own. Without the block, a layout reads weather at its own place |
| `widgets.weather.timezone` | IANA zone | with `weather` | | |
| `widgets.prayer.city`, `.country` | text | with `prayer` | not empty | The default prayer times (Aladhan) by city, as for weather. Without the block, a layout reads them at its own place |
| `widgets.prayer.timezone` | IANA zone | with `prayer` | | |
| `widgets.prayer.method` | number | with `prayer` | 1 or more | Aladhan's calculation method (5 is Egypt). Each widget can pick its own |
| `markets`, `widgets.markets` | | no | | Not read: blocks older configs may still have. The boards' markets are each layout's own |
| `widgets.events.timezone` | IANA zone | with `events` | | The release calendars' zone (US Eastern) |
| `widgets.events.pastDays` | number | with `events` | 0 to 30 | How far back AHEAD looks |
| `widgets.homelab.show` | list of check keys | no | empty is every check | Which Gatus checks, in order |
| `widgets.homelab.gatusUrl` | URL | no | `http` or `https` | The Gatus instance. Unset, and with no Prometheus either: HOMELAB leaves the rotation |
| `widgets.host` | `{}` | no | | The machine the hub runs on |
| `widgets.cluster.prometheusUrl` | URL | no | `http` or `https` | Prometheus, for machines, pods and alerts. The widget is built only when set |
| `widgets.calendars.homeZone` | IANA zone | with `calendars` | | The zone of events that name none, the panel's calendars too (without the block: `timezone`). A screen shows every event on its own place's clock |
| `widgets.calendars.horizonDays` | number | no | 0 to 14, default 7 | How far ahead, the panel's calendars too |
| `widgets.calendars.feeds` | list | with `calendars` | 1 to 8 feeds, counted with the panel's | The ICS feeds ([calendar](/docs/feeds/calendar/)) |
| `widgets.calendars.feeds[].name` | text | yes | 1 to 16 characters, no two alike (capitals make no difference, A to Z only) | What the screen and the panel call it |
| `widgets.calendars.feeds[].url` | URL | one of the two | `http` or `https` | The feed's address. Never leaves the hub |
| `widgets.calendars.feeds[].urlEnv` | variable name | one of the two | set, and an `http` or `https` address | The environment variable holding the address, read at start |
| `widgets.calendars.feeds[].colour` | colour | no | `blue`, `orange`, `green`, `pink`, `yellow`, `purple`, `teal`, `red`; default the first no other feed has | Its marker on the screen |
| `widgets.calendar.url`, `.homeZone`, `.horizonDays` | | no | as before; not with `calendars` | The one-feed form from before 2026-12-14: one feed named by its host, blue |
| `widgets.photos` | | no | `immich`, `folder` or both; needs `DATA_DIR` | Photos for the Photo widget ([photos](/docs/feeds/photos/)) |
| `widgets.photos.immich.url` | URL | with `immich` | `http` or `https`, no query | The Immich server, as its web page opens |
| `widgets.photos.immich.apiKeyEnv` | variable name | with `immich` | set and not empty | The environment variable holding the API key, read at start. The key never leaves the hub |
| `widgets.photos.immich.albums` | list of album ids | with `immich` | 1 to 32 | The albums shown |
| `widgets.photos.folder` | path | no | absolute, an existing folder | A folder inside the hub (a read-only mount): its JPEG, PNG and WebP files, folders below it included |
| `widgets.photos.cacheMb` | number | no | 16 to 100000, default 200 | The disk the prepared pictures may take, under `DATA_DIR` |

A widget absent from `widgets:` is not built, except the always-on set (clock, host, markets,
homelab, events), which needs no network. Weather and prayer times are keyless: without a block
the default set has none, but each layout still reads them at its own place unless `sources`
switches them off.

## The example

`deploy/dashboard.yaml`, which [Docker Compose](/docs/hub/compose/) and
[Kubernetes](/docs/hub/kubernetes/) mount:

```yaml
timezone: Europe/London

zones:
  # The home clock and the sky; the nightly backup runs at 03:15 here.
  home: Europe/London
  # The cities on WORLD for a fresh layout. Later, the panel changes them per layout.
  strip: [America/New_York, Asia/Tokyo, Australia/Sydney]

# Weather (Open-Meteo) and prayer times (Aladhan) need no key and are on by default: every layout
# reads them at its own place. Set either to false to read nothing from that source.
sources:
  weather: true
  prayer: true

widgets:
  # The default place. A fresh hub's first layout starts here, on its first start only: after
  # that, change the layout's place in the panel. A city that is not its zone's own can be named:
  # { name: Austin, latitude: 30.2672, longitude: -97.7431, timezone: America/Chicago }
  weather: { latitude: 51.5085, longitude: -0.1257, timezone: Europe/London }
  # The city the default prayer times are for. method 3: the Muslim World League.
  prayer: { city: London, country: United Kingdom, timezone: Europe/London, method: 3 }

  # Your own services, when you have them. Uncomment and point at yours.
  # homelab:
  #   gatusUrl: http://gatus.example.lan:8080
  # cluster:
  #   prometheusUrl: http://prometheus.example.lan:9090
  # Calendar feeds (ICS), each with the name and colour the screen shows. The panel can add
  # calendars too, without this block (Settings, Calendars). An address here can come
  # from an environment variable instead, so a private one stays out of this file.
  # calendars:
  #   homeZone: Europe/London
  #   horizonDays: 7
  #   feeds:
  #     - { name: Family, url: https://calendar.example.com/family.ics, colour: blue }
  #     - { name: School, urlEnv: SCHOOL_CALENDAR_URL, colour: green }
  # Photos for the Photo widget, from Immich albums, a folder mounted read-only, or both. The
  # Immich key comes from the environment variable named here, never from this file.
  # photos:
  #   immich:
  #     url: https://immich.example.com
  #     apiKeyEnv: IMMICH_API_KEY
  #     albums: [00000000-0000-4000-8000-000000000001]
  #   folder: /photos
```

What each source gives and how often it is read: [feeds](/docs/feeds/sources/).

`GET /api/v1/config` serves the resolved config with URLs cut to origin and path, so a token in
a feed URL never leaves the hub; calendar feeds lose their address altogether (the one-feed form
keeps its origin), and the Immich key is never in it (its variable's name is).
