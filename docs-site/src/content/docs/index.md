---
title: Vesper
description: "Self-hosted dashboard for any screen: a TV, a tablet, a picture frame or a Raspberry Pi. Clock, weather, calendars, photos and homelab status. Built in Rust."
template: splash
hero:
  title: VESPER
  tagline: Self-hosted dashboard for any screen, built in Rust. A TV, a tablet, a picture frame, a Raspberry Pi.
tableOfContents: false
prev: false
next: false
---

<div class="vd-land">

<div class="vd-band vd-band-now">
<div>

## NOW

The date, the clock with its seconds, the day from sunrise to sunset, the weather, the sun's next moment or the next prayer, and the moon.

[More about NOW](/docs/pages/#now)

</div>
<div>
<div class="vd-day">

![A screen showing NOW: the date, the clock with seconds, the day as a bar, the weather, the next golden hour or sunrise and the moon, by day](../../assets/screen/day-now.webp)

</div>
<div class="vd-night">

![A screen showing NOW: the date, the clock with seconds, the day as a bar, the weather, the next golden hour or sunrise and the moon, by night](../../assets/screen/night-now.webp)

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

![A screen showing WORLD: the map with the night side shaded and a card per city, by day](../../assets/screen/day-world.webp)

</div>
<div class="vd-night">

![A screen showing WORLD: the map with the night side shaded and a card per city, by night](../../assets/screen/night-world.webp)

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

![A screen showing SKY: the sun's arc, the day's sun times and the moon, by day](../../assets/screen/day-sky.webp)

</div>
<div class="vd-night">

![A screen showing SKY: the sun's arc, the day's sun times and the moon, by night](../../assets/screen/night-sky.webp)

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

![A screen showing WEATHER: the temperature now, humidity, wind, rain, high and low, and the next 24 hours, by day](../../assets/screen/day-weather.webp)

</div>
<div class="vd-night">

![A screen showing WEATHER: the temperature now, humidity, wind, rain, high and low, and the next 24 hours, by night](../../assets/screen/night-weather.webp)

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

![A screen showing MARKETS: seven markets with their prices and moves, by day](../../assets/screen/day-markets.webp)

</div>
<div class="vd-night">

![A screen showing MARKETS: seven markets with their prices and moves, by night](../../assets/screen/night-markets.webp)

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

![A screen showing MONEY: gold, silver and two kinds of oil, by day](../../assets/screen/day-money.webp)

</div>
<div class="vd-night">

![A screen showing MONEY: gold, silver and two kinds of oil, by night](../../assets/screen/night-money.webp)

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

![A screen showing AHEAD: dated events with how long until each, by day](../../assets/screen/day-ahead.webp)

</div>
<div class="vd-night">

![A screen showing AHEAD: dated events with how long until each, by night](../../assets/screen/night-ahead.webp)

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

Designed for low vision and for reading across a room: solid colours, huge type, colours that follow
the sun, one page at a time. Every number carries its source and the time it was read, and nothing is
ever made up to fill a gap.

## Change it from your phone, or ask an agent

The control panel is a web app: tap a part of the picture, change it, and every screen follows within
ten seconds. The [live demo](https://ibrahimroshdy.com/vesper/demo/) is that panel with example data.

Vesper also has an [MCP server and a command line](/docs/agents/) built in:

```sh
docker exec vesper vesper message "Dinner is ready" --minutes 10
```

Keys only look, or also change. Every change has its agent's name in the history, and an undo.

## Your own things on it

| | |
|---|---|
| [Calendars](/docs/feeds/calendar/) | Paste a calendar's link in the panel, or sign in to iCloud or another CalDAV server |
| [Photos](/docs/feeds/photos/) | From Immich albums or a folder the hub can read |
| [Messages](/docs/hub/messages/) | A few words over every screen or some, from the panel, a script, n8n or Home Assistant |
| [Your homelab](/docs/feeds/homelab/) | Service checks from Gatus; machines, pods and alerts from Prometheus |

<div class="vd-pair">

![An Agenda page: today and tomorrow, each event with its time and its calendar's colour](../../assets/screen/agenda.webp)

![A message on a screen: Dinner is ready in huge letters on amber, the clock still in the top bar](../../assets/screen/message.webp)

</div>

## One hub, many screens

| Part | What it is | Where |
|---|---|---|
| **Hub** | One container: reads every source, keeps the screens and their layouts, draws pictures for browsers, serves the panel | One per home: Docker, Compose or Kubernetes |
| **Screen** | Anything that shows Vesper: a browser on a tablet, a TV or a picture frame, a Raspberry Pi, a VM, an old laptop | As many as you like, on your network |
| **Panel** | The phone and browser app that changes what each screen shows: screens, layouts, pages, history | The hub's `/`, signed in |

## Add a screen in three steps

<div class="vd-steps">

1. Open `HUB/display` in any browser, with `HUB` the hub's address, such as
   `http://192.168.1.10:7900`. Or on a Linux device with a display: `curl -fsSL HUB/install | sudo sh`.
2. The screen shows **Claim this screen** and a six-character code.
3. Open the panel, **Screens**, **Claim**, and type the code.

</div>

The screen shows its layout within one poll, about ten seconds.

## Read next

| | |
|---|---|
| [Live demo](https://ibrahimroshdy.com/vesper/demo/) | The panel with example data, in your browser |
| [Try it in five minutes](/docs/try-it/) | One Docker command, and a browser tab as the screen |
| [Get started](/docs/get-started/) | From nothing to a claimed screen, step by step |
| [Agents](/docs/agents/) | MCP, the command line, and what a key may do |
| [How it works](/docs/how-it-works/) | The hub, the screens and the panel; how a change reaches a screen; what happens when something is down |
