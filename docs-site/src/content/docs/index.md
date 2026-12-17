---
title: Vesper
description: Self-hosted wall dashboard, built in Rust. Clock, weather, calendars and homelab status on any screen, changed from your phone.
template: splash
hero:
  title: VESPER
  tagline: Self-hosted wall dashboard, built in Rust. Clock, weather, calendars and homelab status on any screen, changed from your phone.
tableOfContents: false
prev: false
next: false
---

<div class="vd-land">

<div class="vd-band vd-band-now">
<div>

## NOW

The date, the clock with its seconds, the day from sunrise to sunset, the weather, the next prayer and the moon.

[More about NOW](/docs/screens/#now)

</div>
<div>
<div class="vd-day">

![A wall on NOW: the date, the clock with seconds, the day as a bar, the weather, the next prayer and the moon, by day](../../assets/wall/day-now.webp)

</div>
<div class="vd-night">

![A wall on NOW: the date, the clock with seconds, the day as a bar, the weather, the next prayer and the moon, by night](../../assets/wall/night-now.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-homelab">
<div>

## HOMELAB

Your machines and service checks. Its colour is its verdict: green, amber when something needs a look, red when something is down.

[More about HOMELAB](/docs/screens/#homelab)

</div>
<div>
<div class="vd-day">

![A wall on HOMELAB in green: two nodes and a Proxmox host with CPU, memory and disk, nothing needing a look, and every service check up, by day](../../assets/wall/day-homelab.webp)

</div>
<div class="vd-night">

![A wall on HOMELAB in green: two nodes and a Proxmox host with CPU, memory and disk, nothing needing a look, and every service check up, by night](../../assets/wall/night-homelab.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-world">
<div>

## WORLD

The real line between day and night on a map, and a card per city with its time.

[More about WORLD](/docs/screens/#world)

</div>
<div>
<div class="vd-day">

![A wall on WORLD: the map with the night side shaded and a card per city, by day](../../assets/wall/day-world.webp)

</div>
<div class="vd-night">

![A wall on WORLD: the map with the night side shaded and a card per city, by night](../../assets/wall/night-world.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-sky">
<div>

## SKY

The sun's path today, the five prayers on it or the sun's own times, and the moon.

[More about SKY](/docs/screens/#sky)

</div>
<div>
<div class="vd-day">

![A wall on SKY: the sun's arc, the prayer list and the moon, by day](../../assets/wall/day-sky.webp)

</div>
<div class="vd-night">

![A wall on SKY: the sun's arc, the prayer list and the moon, by night](../../assets/wall/night-sky.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-weather">
<div>

## WEATHER

Now, the tiles that matter, and the next 24 hours as one line of bars.

[More about WEATHER](/docs/screens/#weather)

</div>
<div>
<div class="vd-day">

![A wall on WEATHER: the temperature now, humidity, wind, rain, high and low, and the next 24 hours, by day](../../assets/wall/day-weather.webp)

</div>
<div class="vd-night">

![A wall on WEATHER: the temperature now, humidity, wind, rain, high and low, and the next 24 hours, by night](../../assets/wall/night-weather.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-markets">
<div>

## MARKETS

A board of markets, each with its move and the time it was struck.

[More about MARKETS](/docs/screens/#markets)

</div>
<div>
<div class="vd-day">

![A wall on MARKETS: seven markets with their prices and moves, by day](../../assets/wall/day-markets.webp)

</div>
<div class="vd-night">

![A wall on MARKETS: seven markets with their prices and moves, by night](../../assets/wall/night-markets.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-money">
<div>

## MONEY

A second board for currencies, metals and energy, or any markets you pick.

[More about MONEY](/docs/screens/#money)

</div>
<div>
<div class="vd-day">

![A wall on MONEY: an index, a currency, gold, silver and oil, by day](../../assets/wall/day-money.webp)

</div>
<div class="vd-night">

![A wall on MONEY: an index, a currency, gold, silver and oil, by night](../../assets/wall/night-money.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-ahead">
<div>

## AHEAD

What is coming, counting down: releases, your calendar, the holidays.

[More about AHEAD](/docs/screens/#ahead)

</div>
<div>
<div class="vd-day">

![A wall on AHEAD: dated events with how long until each, by day](../../assets/wall/day-ahead.webp)

</div>
<div class="vd-night">

![A wall on AHEAD: dated events with how long until each, by night](../../assets/wall/night-ahead.webp)

</div>
</div>
</div>

<div class="vd-runs">

Runs on

- [Docker](/docs/hub/docker/)
- [Docker Compose](/docs/hub/compose/)
- [Kubernetes](/docs/hub/kubernetes/)
- [Raspberry Pi](/docs/walls/raspberry-pi/)
- [Any browser](/docs/walls/browser/)

</div>

</div>

Designed for low vision and for reading across a room: flat signage in solid colours, huge type,
a palette that follows the sun, one screen at a time on a slow rotation. Every number carries its
source and the time it was read, and nothing is ever made up to fill a gap.

## Your own things on it

| | |
|---|---|
| [Calendars](/docs/feeds/calendar/) | Paste a calendar's link in the panel, or sign in to iCloud or another CalDAV server |
| [Photos](/docs/feeds/photos/) | From Immich albums or a folder the hub can read |
| [Messages](/docs/hub/messages/) | A few words over every wall or some, from the panel, a script, n8n or Home Assistant |
| [Your homelab](/docs/feeds/homelab/) | Service checks from Gatus; machines, pods and alerts from Prometheus |

<div class="vd-pair">

![An Agenda screen: today and tomorrow, each event with its time and its calendar's colour](../../assets/wall/agenda.webp)

![A message over a wall's screen: Dinner is ready in huge letters on amber, the clock still in the top bar](../../assets/wall/message.webp)

</div>

## One hub, many walls

| Part | What it is | Where |
|---|---|---|
| **Hub** | `vesper serve` with a data folder: reads every source, keeps the walls and their layouts, draws pictures for walls that cannot draw, serves the panel and these docs | One per home: Docker, Compose or Kubernetes |
| **Wall** | Any screen that shows Vesper: a Raspberry Pi, a VM, an old laptop, or a browser at `/display` on a tablet or a TV | As many as you like, on your network |
| **Panel** | The phone and browser app that changes what each wall shows: walls, layouts, screens, history | The hub's `/`, signed in |

## Add a wall in three steps

<div class="vd-steps">

1. On a Linux device with a screen: `curl -fsSL HUB/install | sudo sh`, with `HUB` the hub's
   wall address. Or open `HUB/display` in any browser.
2. The screen shows **Claim this wall**, a six-character code and, when the hub knows its own
   address, a QR.
3. Open the panel, **Walls**, **Claim**, and type the code, or scan the QR.

</div>

The wall shows its layout within one poll, about ten seconds.

## Read next

| | |
|---|---|
| [Try it in five minutes](/docs/try-it/) | Docker on a laptop and a browser tab as the wall, no hardware |
| [Get started](/docs/get-started/) | From nothing to a claimed wall, step by step |
| [How it works](/docs/how-it-works/) | The hub, walls and panel; how a change reaches a wall; what happens when something is down |
