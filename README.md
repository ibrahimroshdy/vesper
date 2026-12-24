<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/vesper-lockup-dark.svg">
    <img src="docs/assets/vesper-lockup-light.svg" alt="Vesper" width="300">
  </picture>
</h1>

<p align="center">
  Self-hosted screen dashboard, built in Rust.<br>
  Clock, weather, calendars and homelab status on any page, changed from your phone.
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
  <a href="https://ibrahimroshdy.com/vesper/try-it/"><b>Try it in five minutes</b></a> |
  <a href="#quick-start"><b>Quick start</b></a> |
  <a href="https://ibrahimroshdy.com/vesper/pages/"><b>The pages</b></a> |
  <a href="https://ibrahimroshdy.com/vesper/"><b>Docs</b></a>
</p>

<p align="center">
  <img src="docs/assets/hero.webp" alt="A screen on the NOW page by day: the date, the clock with seconds, the sun's day as a bar, the weather, golden hour and the moon; in front of it, the panel on a phone, editing the WEATHER page" width="860">
</p>

Most dashboards are made for a laptop. Vesper is made for the screen: huge type, solid colours, one
page at a time, read from across the room. Designed for low vision first.

- **Any page:** a tablet, a TV or an old laptop opens a page. A Raspberry Pi takes one command, and
  needs no browser and no desktop.
- **Changed from your phone:** tap a part of the picture and change it. The screens follow within ten
  seconds, and every change can be undone.
- **Calendars:** paste a link, or sign in to iCloud or another CalDAV server. Up to eight, each in
  its own colour.
- **Homelab:** service checks from Gatus; machines, pods and alerts from Prometheus. The whole screen
  is green, amber or red.
- **Photos:** Immich albums or a folder.
- **Messages:** "Dinner is ready" over every screen, from the panel, a script, n8n or Home Assistant.
- **Day and night:** bright by day, warm amber after sunset, following the sun where you live.
- **Keeps going:** a Raspberry Pi screen draws from its own copy when the hub or the network is down.
- **Yours:** no cloud account, no API keys to start. [Every address the hub
  reaches](https://ibrahimroshdy.com/vesper/hub/requirements/#the-network) is written down.

<p align="center">
  <img src="docs/assets/tour.webp" alt="A screen going through its pages by day: the homelab in green, the world map with its night side, the sun's path, the weather, the markets, what is ahead and the agenda; then a message over the screen, sunset, and the same pages in warm night colours" width="840">
</p>

## Quick start

You need Docker, and any screen with a browser. On Linux or a Mac, in bash or zsh:

**1. The password.** This finds the newest release, asks for a password twice (12 characters at
least), and prints its hash:

```bash
V=$(docker run --rm --pull always \
  ghcr.io/ibrahimroshdy/vesper:latest version | cut -d' ' -f2)
docker run --rm -it "ghcr.io/ibrahimroshdy/vesper:$V" hash-password
```

**2. The hub.** Put in the hash, in single quotes, and this machine's LAN address in place of
`192.168.1.10`:

```bash
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -e VESPER_PASSWORD_HASH='$argon2id$...' \
  -e VESPER_HUB_URL=http://192.168.1.10:7900 \
  "ghcr.io/ibrahimroshdy/vesper:$V"
```

**3. A screen.** On any page, open `http://192.168.1.10:7900/display`. On a Raspberry Pi with
Raspberry Pi OS Lite (64-bit), or any Linux machine with a screen:

```bash
curl -fsSL http://192.168.1.10:7900/install | sudo sh -s -- --name "Kitchen"
```

**4. Claim it.** The page shows a code and a QR. Sign in at `http://192.168.1.10:7900/` on your
phone, **Screens**, **Claim**, and type the code, or scan the QR.

Keep the hub on your own network, or behind a VPN or a reverse proxy with TLS: nothing here needs to
be reachable from the internet. Docker Compose and Kubernetes: [`deploy/`](deploy/). Every step with
pictures: [Get started](https://ibrahimroshdy.com/vesper/get-started/).

## What it runs on

| | |
|---|---|
| Hub | Docker, Docker Compose or Kubernetes, amd64 and arm64 |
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

Each is a template of widgets: the panel changes any of them and makes new ones. Every number
carries its source and the time it was read.

<p align="center">
  <img src="docs/assets/world.webp" alt="The WORLD page by day: the map with the real night side shaded and a card per city" width="420">
  <img src="docs/assets/night.webp" alt="The HOMELAB page by night in the warm palette: two nodes and a Proxmox host, every service check up" width="420">
</p>
<p align="center">
  <img src="docs-site/src/assets/screen/agenda.webp" alt="An Agenda page: today and tomorrow, each event with its time and its calendar's colour" width="420">
  <img src="docs-site/src/assets/screen/message.webp" alt="A message over a screen's display: Dinner is ready in huge letters on amber, the clock still in the top bar" width="420">
</p>

## How it works

One Rust binary is the hub, the screen and the installer.

| Part | What | Where |
|---|---|---|
| **Hub** | Reads every source, keeps screens, layouts and their history in SQLite, serves the panel and the docs, makes a nightly backup | One per home |
| **Screen** | A browser that shows the hub's pictures, or the screen program drawing straight to its display | On your network, as many as you like |
| **Panel** | The phone and browser app: screens, layouts, the page editor, history, templates | The hub's own address, signed in |

[How it works](https://ibrahimroshdy.com/vesper/how-it-works/) has the diagram, and what happens when
something is down. Next to MagicMirror and DAKboard: [side by
side](https://ibrahimroshdy.com/vesper/compare/).

## Docs

[ibrahimroshdy.com/vesper](https://ibrahimroshdy.com/vesper/): running the hub, adding screens, every
panel page, widget and template, the feeds, the API. Every hub also serves the docs for its own
release at **`/docs`**.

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
