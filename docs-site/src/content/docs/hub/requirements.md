---
title: Requirements
description: What the hub, a screen and the panel need - architectures, memory, disk and network, with the figures measured.
---

## The hub

| | |
|---|---|
| Runs on | Linux containers, `linux/amd64` or `linux/arm64`: Docker, Docker Compose or Kubernetes. From source, anything Rust 1.84 builds for |
| Memory | About 6 MiB idle; under 50 MiB once it has drawn pictures (measured below). The example deployments set a 192 MiB limit |
| CPU | Next to nothing at rest. A full picture of a page takes about 5 ms on an M-series core, and the hub draws one at a time |
| Disk | Two volumes: the database (a layout is a few KB; years of edits are a few MB) and the nightly copies (14 of each). 1 GiB each is plenty. With photos, the prepared pictures sit beside the database: 200 MB by default ([photos](/docs/feeds/photos/)) |
| Ports | One, 8080 in the image: the panel, these docs and the screens all use it |

Measured on 2026-11-11 in the linux/arm64 image on an M-series Mac (Docker Desktop), with the data
and backup folders on temporary volumes. RSS is what `/metrics` reports; the container's own
figure (`docker stats`) is in brackets. A renderer stays allocated once it has drawn, so the
"after" figures are what the hub holds from then on. Two runs:

| | |
|---|---|
| Idle, a minute after start | 6.1 MiB (1.8 MiB), both runs |
| After one `/frame.png` (1680 by 1050) | 24.5 and 38.0 MiB (19.6 and 33.2 MiB) |
| Then after one panel mirror (1280 by 800) | 36.8 and 46.6 MiB (31.9 and 41.4 MiB) |
| The image, linux/arm64 | 15.5 MB, before these docs were embedded; they add about 5.9 MB to the binary |

Pictures are at most 1920 by 1200 (1200 by 1920 upright), and the hub keeps one renderer at most,
drawing one picture at a time, so a burst of requests waits its turn instead of growing the
memory. Photos are prepared one at a time too, within a budget: preparing a 28 megapixel photo for
a 4K screen took the hub to 112 MiB at its peak, measured from source on a Mac, not in the image
([photos](/docs/feeds/photos/#how-a-picture-is-prepared)).

## The network

| From | To | What |
|---|---|---|
| Screens | The hub, plain HTTP on the LAN | Their layout and data, or their pictures; a installed screen speaks no TLS ([reverse proxy](/docs/hub/reverse-proxy/)) |
| The panel | The hub, HTTP or HTTPS | Your phone or laptop, signed in |
| The hub | The internet, HTTPS | Open-Meteo (weather, place search), Aladhan (prayer times, the Hijri calendar), Nager.Date (public holidays), Yahoo Finance (markets) ([feeds](/docs/feeds/sources/)) |
| The hub | Your own services, if you set them | Gatus, Prometheus, calendar links, iCloud (`caldav.icloud.com` and hosts under `icloud.com`) or another CalDAV server, Immich |

Screens never call a source and never hold a credential; only the hub goes out. Nothing needs to
reach the hub from the internet.

## A screen

| | Installed screens | Browser screen |
|---|---|---|
| Device | Linux with systemd and a page: a Raspberry Pi (64-bit OS), a VM with a display device, a laptop | Anything with a browser: a tablet, a TV's own browser, a phone, a laptop |
| Processor | aarch64 or x86_64 | Any |
| Memory | About 37 MB on a Pi 3 (measured 2026-10-23, before the hub existed); the installer caps the service at 128 MB | The browser's |
| Drawing a full screen | About 1 s on a Pi 3 with the fetch, about 5 ms on an M-series core (measured 2026-10-23). From one second to the next it redraws two small rectangles | The hub draws it |
| Display | DRM/KMS, else `/dev/fb0`; no X, no Wayland | A browser as old as Chromium 38 runs the page; the oldest tried was Chrome 43 |
| Hub away | Keeps drawing from its own copy | Keeps its last picture |

Measured on the unit: a Raspberry Pi 3. Other Pi models are not verified on the unit. More:
[choose a screen](/docs/screens/choose/).

## The panel

A current browser on a phone, tablet or desktop. It can be installed as an app
([two apps](/docs/several/apps/)).
