---
title: Vesper
description: Self-hosted screen dashboard, built in Rust. Clock, weather, calendars and homelab status on any page, changed from your phone.
template: splash
hero:
  title: VESPER
  tagline: Self-hosted screen dashboard, built in Rust. Clock, weather, calendars and homelab status on any page, changed from your phone.
tableOfContents: false
prev: false
next: false
---

<div class="vd-land">

<div class="vd-band vd-band-now">
<div>

## NOW

The date, the clock with its seconds, the day from sunrise to sunset, the weather, the next prayer and the moon.

[More about NOW](/docs/pages/#now)

</div>
<div>
<div class="vd-day">

![A screen on NOW: the date, the clock with seconds, the day as a bar, the weather, the next prayer and the moon, by day](../../assets/screen/day-now.webp)

</div>
<div class="vd-night">

![A screen on NOW: the date, the clock with seconds, the day as a bar, the weather, the next prayer and the moon, by night](../../assets/screen/night-now.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-homelab">
<div>

## HOMELAB

Your machines and service checks. Its colour is its verdict: green, amber when something needs a look, red when something is down.

[More about HOMELAB](/docs/pages/#homelab)

</div>
<div>
<div class="vd-day">

![A screen on HOMELAB in green: two nodes and a Proxmox host with CPU, memory and disk, nothing needing a look, and every service check up, by day](../../assets/screen/day-homelab.webp)

</div>
<div class="vd-night">

![A screen on HOMELAB in green: two nodes and a Proxmox host with CPU, memory and disk, nothing needing a look, and every service check up, by night](../../assets/screen/night-homelab.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-world">
<div>

## WORLD

The real line between day and night on a map, and a card per city with its time.

[More about WORLD](/docs/pages/#world)

</div>
<div>
<div class="vd-day">

![A screen on WORLD: the map with the night side shaded and a card per city, by day](../../assets/screen/day-world.webp)

</div>
<div class="vd-night">

![A screen on WORLD: the map with the night side shaded and a card per city, by night](../../assets/screen/night-world.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-sky">
<div>

## SKY

The sun's path today, the five prayers on it or the sun's own times, and the moon.

[More about SKY](/docs/pages/#sky)

</div>
<div>
<div class="vd-day">

![A screen on SKY: the sun's arc, the prayer list and the moon, by day](../../assets/screen/day-sky.webp)

</div>
<div class="vd-night">

![A screen on SKY: the sun's arc, the prayer list and the moon, by night](../../assets/screen/night-sky.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-weather">
<div>

## WEATHER

Now, the tiles that matter, and the next 24 hours as one line of bars.

[More about WEATHER](/docs/pages/#weather)

</div>
<div>
<div class="vd-day">

![A screen on WEATHER: the temperature now, humidity, wind, rain, high and low, and the next 24 hours, by day](../../assets/screen/day-weather.webp)

</div>
<div class="vd-night">

![A screen on WEATHER: the temperature now, humidity, wind, rain, high and low, and the next 24 hours, by night](../../assets/screen/night-weather.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-markets">
<div>

## MARKETS

A board of markets, each with its move and the time it was struck.

[More about MARKETS](/docs/pages/#markets)

</div>
<div>
<div class="vd-day">

![A screen on MARKETS: seven markets with their prices and moves, by day](../../assets/screen/day-markets.webp)

</div>
<div class="vd-night">

![A screen on MARKETS: seven markets with their prices and moves, by night](../../assets/screen/night-markets.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-money">
<div>

## MONEY

A second board for currencies, metals and energy, or any markets you pick.

[More about MONEY](/docs/pages/#money)

</div>
<div>
<div class="vd-day">

![A screen on MONEY: an index, a currency, gold, silver and oil, by day](../../assets/screen/day-money.webp)

</div>
<div class="vd-night">

![A screen on MONEY: an index, a currency, gold, silver and oil, by night](../../assets/screen/night-money.webp)

</div>
</div>
</div>

<div class="vd-band vd-band-ahead">
<div>

## AHEAD

What is coming, counting down: releases, your calendar, the holidays.

[More about AHEAD](/docs/pages/#ahead)

</div>
<div>
<div class="vd-day">

![A screen on AHEAD: dated events with how long until each, by day](../../assets/screen/day-ahead.webp)

</div>
<div class="vd-night">

![A screen on AHEAD: dated events with how long until each, by night](../../assets/screen/night-ahead.webp)

</div>
</div>
</div>

<div class="vd-runs">

Runs on

- [Docker](/docs/hub/docker/)
- [Docker Compose](/docs/hub/compose/)
- [Kubernetes](/docs/hub/kubernetes/)
- [Raspberry Pi](/docs/screens/raspberry-pi/)
- [Any browser](/docs/screens/browser/)

</div>

</div>

Designed for low vision and for reading across a room: flat signage in solid colours, huge type,
a palette that follows the sun, one page at a time on a slow rotation. Every number carries its
source and the time it was read, and nothing is ever made up to fill a gap.

## Your own things on it

| | |
|---|---|
| [Calendars](/docs/feeds/calendar/) | Paste a calendar's link in the panel, or sign in to iCloud or another CalDAV server |
| [Photos](/docs/feeds/photos/) | From Immich albums or a folder the hub can read |
| [Messages](/docs/hub/messages/) | A few words over every screen or some, from the panel, a script, n8n or Home Assistant |
| [Your homelab](/docs/feeds/homelab/) | Service checks from Gatus; machines, pods and alerts from Prometheus |

<div class="vd-pair">

![An Agenda page: today and tomorrow, each event with its time and its calendar's colour](../../assets/screen/agenda.webp)

![A message over a screen's display: Dinner is ready in huge letters on amber, the clock still in the top bar](../../assets/screen/message.webp)

</div>

## One hub, many screens

| Part | What it is | Where |
|---|---|---|
| **Hub** | `vesper serve` with a data folder: reads every source, keeps the screens and their layouts, draws pictures for screens that cannot draw, serves the panel and these docs | One per home: Docker, Compose or Kubernetes |
| **Screen** | Any screen that shows Vesper: a Raspberry Pi, a VM, an old laptop, or a browser at `/display` on a tablet or a TV | As many as you like, on your network |
| **Panel** | The phone and browser app that changes what each screen shows: screens, layouts, pages, history | The hub's `/`, signed in |

## Add a screen in three steps

<div class="vd-steps">

1. On a Linux device with a screen: `curl -fsSL HUB/install | sudo sh`, with `HUB` the hub's
   screen address. Or open `HUB/display` in any browser.
2. The page shows **Claim this screen**, a six-character code and, when the hub knows its own
   address, a QR.
3. Open the panel, **Screens**, **Claim**, and type the code, or scan the QR.

</div>

The screen shows its layout within one poll, about ten seconds.

## Read next

| | |
|---|---|
| [Try it in five minutes](/docs/try-it/) | Docker on a laptop and a browser tab as the screen, no hardware |
| [Get started](/docs/get-started/) | From nothing to a claimed screen, step by step |
| [How it works](/docs/how-it-works/) | The hub, screens and panel; how a change reaches a screen; what happens when something is down |
