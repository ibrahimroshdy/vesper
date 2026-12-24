<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/vesper-lockup-dark.svg">
    <img src="docs/assets/vesper-lockup-light.svg" alt="Vesper" width="300">
  </picture>
</h1>

<p align="center">
  Self-hosted dashboard for any screen, built in Rust.<br>
  A TV, a tablet, a picture frame, a Raspberry Pi: anything with a web browser.
</p>

<!--
  One style for every badge: flat-square, the screen's black (#0B0B0C) label and yellow (#FFD400)
  value (crates/vesper-core/src/palette.rs). The release is live (shields.io reads GitHub) and CI is
  GitHub's own workflow badge, in GitHub's style; the rest are static.
-->
<p align="center">
  <a href="https://github.com/ibrahimroshdy/vesper/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ibrahimroshdy/vesper?sort=semver&display_name=tag&style=flat-square&label=release&labelColor=0B0B0C&color=FFD400"></a>
  <a href="https://github.com/ibrahimroshdy/vesper/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/ibrahimroshdy/vesper/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/users/ibrahimroshdy/packages/container/package/vesper"><img alt="Container image: ghcr.io/ibrahimroshdy/vesper" src="https://img.shields.io/badge/image-ghcr.io%2Fibrahimroshdy%2Fvesper-FFD400?style=flat-square&labelColor=0B0B0C"></a>
  <a href="https://ibrahimroshdy.com/vesper/"><img alt="Documentation" src="https://img.shields.io/badge/docs-ibrahimroshdy.com%2Fvesper-FFD400?style=flat-square&labelColor=0B0B0C"></a>
  <a href="LICENSE"><img alt="Licence: AGPL-3.0-only" src="https://img.shields.io/badge/licence-AGPL--3.0--only-FFD400?style=flat-square&labelColor=0B0B0C"></a>
</p>

<p align="center">
  <a href="https://ibrahimroshdy.com/vesper/demo/"><b>Live demo</b></a> |
  <a href="#quick-start"><b>Quick start</b></a> |
  <a href="#agents"><b>Agents</b></a> |
  <a href="https://ibrahimroshdy.com/vesper/"><b>Docs</b></a>
</p>

<p align="center">
  <img src="docs/assets/hero.webp" alt="A screen showing the NOW page by day: the date, the clock with seconds, the sun's day as a bar, the weather, golden hour and the moon; in front of it, the control panel on a phone, editing the WEATHER page" width="860">
</p>

One page at a time, in huge type and solid colours, read from across the room. Designed for low
vision first.

| | |
|---|---|
| **Pages** | Clock, weather, calendars, photos, homelab status, markets, world clock, sun and moon |
| **Screens** | Any web browser. A Raspberry Pi, a VM or an old laptop runs Vesper itself: one command, no browser, no desktop |
| **Changed from your phone** | Tap a part of the picture and change it. Every screen follows within ten seconds, and every change can be undone |
| **Calendars** | A link, iCloud or any CalDAV server. Up to eight, each in its own colour |
| **Homelab** | Service checks from Gatus; machines, pods and alerts from Prometheus. The whole screen is green, amber or red |
| **Photos** | Immich albums or a folder |
| **Messages** | "Dinner is ready" on every screen, from the panel, a script, n8n or Home Assistant |
| **Agents** | An MCP server and a command line, built in |
| **Day and night** | Bright by day, warm amber after sunset, following the sun where you live |
| **Offline** | A Raspberry Pi keeps drawing when the hub or the network is down |
| **Private** | No account, no cloud, no API keys to start. [Every address it reaches](https://ibrahimroshdy.com/vesper/hub/requirements/#the-network) is written down |

<p align="center">
  <img src="docs/assets/tour.webp" alt="A screen going through its pages by day: the homelab in green, the world map with its night side, the sun's path, the weather, the markets, what is ahead and the agenda; then a message over the screen, sunset, and the same pages in warm night colours" width="840">
</p>

## Quick start

**1. Start it with Docker.**

```bash
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  ghcr.io/ibrahimroshdy/vesper:latest
```

**2. Choose a password.** Open `http://192.168.1.10:7900`, with this machine's address in place of
`192.168.1.10`. That is the control panel.

**3. Add a screen.** On the TV, tablet or laptop, open `http://192.168.1.10:7900/display`. On a
Raspberry Pi or another Linux machine with a display:

```bash
curl -fsSL http://192.168.1.10:7900/install | sudo sh
```

The screen shows a code. In the panel: **Screens**, **Claim**, type the code.

Keep it on your own network, or behind a VPN or a reverse proxy with TLS. Docker Compose and
Kubernetes: [`deploy/`](deploy/). Every step with pictures: [Get
started](https://ibrahimroshdy.com/vesper/get-started/).

## Agents

Vesper has its own MCP server at `/mcp`, and the same tools as a command line. "Put the school run on
the kitchen screen for ten minutes." "12-hour clock, and the weather page stays longer."

| | |
|---|---|
| **MCP** | Make a key in the panel: **Settings**, **Agents**. For Claude Code: `claude mcp add --transport http vesper http://192.168.1.10:7900/mcp --header "Authorization: Bearer vsp_..."` |
| **Command line** | `docker exec vesper vesper message "Dinner is ready"`; `vesper help` lists the rest |
| **Keys** | Only look, or look and change. An agent never deletes, and never sees a password or a calendar's link |
| **Undo** | Every change is in History with the agent's name, one tap from being undone |

What it can do, tool by tool: [Agents](https://ibrahimroshdy.com/vesper/agents/).

## What it runs on

| | |
|---|---|
| Hub | Docker, Docker Compose or Kubernetes, amd64 and arm64 |
| Image | Under 7 MB to download |
| Hub, memory | 6 MiB idle, under 50 MiB after drawing pictures |
| Screen | Any browser; or a Raspberry Pi, a VM or a laptop with 64-bit Linux |
| Screen on a Raspberry Pi 3, memory | 37 MB |

How and when each was measured: [requirements](https://ibrahimroshdy.com/vesper/hub/requirements/).

The Pi 3 is the only Pi measured so far. Tried another Pi, a TV or a tablet? Say how it went in an
[issue](https://github.com/ibrahimroshdy/vesper/issues). What Vesper does not do yet is
[written down too](https://ibrahimroshdy.com/vesper/project/not-built/).

## The pages

| Page | Shows |
|---|---|
| NOW | The date, the clock, the sun, the weather, the moon, the next prayer if you want it |
| HOMELAB | Machines and service checks, its colour its status |
| WORLD | The line between day and night, and city clocks |
| SKY | The sun's path and the moon |
| WEATHER | Now and the next 24 hours |
| MARKETS, MONEY | Boards you pick |
| AHEAD | What is coming, counting down |

Change any part of them, or make your own. Every number carries its source and the time it was read.

<p align="center">
  <img src="docs/assets/world.webp" alt="The WORLD page by day: the map with the real night side shaded and a card per city" width="420">
  <img src="docs/assets/night.webp" alt="The HOMELAB page by night in the warm palette: two nodes and a Proxmox host, every service check up" width="420">
</p>
<p align="center">
  <img src="docs-site/src/assets/screen/agenda.webp" alt="An Agenda page: today and tomorrow, each event with its time and its calendar's colour" width="420">
  <img src="docs-site/src/assets/screen/message.webp" alt="A message on a screen: Dinner is ready in huge letters on amber, the clock still in the top bar" width="420">
</p>

## How it works

| Part | What | Where |
|---|---|---|
| **Hub** | One Rust binary. Reads every source, keeps screens, layouts and their history in SQLite, serves the panel, makes a nightly backup | One per home |
| **Screen** | A browser that shows the hub's pictures, or the screen program drawing straight to its display | On your network, as many as you like |
| **Panel** | The phone and browser app: screens, layouts, the page editor, history, templates | The hub's own address, signed in |

[How it works](https://ibrahimroshdy.com/vesper/how-it-works/) has the diagram, and what happens when
something is down. Next to MagicMirror and DAKboard: [side by
side](https://ibrahimroshdy.com/vesper/compare/).

## Develop

Build it, test it, send a change: [`CONTRIBUTING.md`](CONTRIBUTING.md). The crates, the panel and
how CI runs them: [Develop](https://ibrahimroshdy.com/vesper/project/develop/). Design records:
[`docs/design/decisions.md`](docs/design/decisions.md).

A push to `main` is a release: CI tests, tags the next `vX.Y.Z`, builds the image for amd64 and
arm64 and writes the release notes. A hub runs the tag it is given, and every screen updates itself
from its hub within ten minutes.

## Licence

AGPL-3.0-only ([`LICENSE`](LICENSE)). If you run a modified Vesper for other people, offer them its
source. The Inter font is under the SIL Open Font License 1.1, and the third-party notices ship
with it. The data sources and their terms: [licence and
credits](https://ibrahimroshdy.com/vesper/project/licence/).
