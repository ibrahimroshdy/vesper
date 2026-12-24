---
title: Requirements
description: What Vesper's hub, its screens and the panel need to run. Processor, memory, disk and network, with measured figures.
---

## The hub

| | |
|---|---|
| Runs on | Linux containers, `linux/amd64` or `linux/arm64`: Docker, Docker Compose or Kubernetes. From source, anything Rust 1.84 builds for |
| Memory | About 6 MiB idle; under 50 MiB once it has drawn pictures (measured below). The example deployments set a 192 MiB limit |
| CPU | Next to nothing at rest. Drawing a whole page takes about 5 ms on an M-series core, and the hub draws one picture at a time |
| Disk | Two volumes: the database (a layout is a few KB, years of edits a few MB) and the nightly copies (14 of each). 1 GiB each is plenty. With photos, the prepared pictures sit beside the database: 200 MB at most by default ([photos](/docs/feeds/photos/)) |
| Download | The image is under 7 MB, compressed: 6.7 for amd64, 6.4 for arm64 (v0.7.0) |
| Ports | One, 8080 in the image, for the panel and the screens |

Measured on 2026-11-11, twice, in the linux/arm64 image on an M-series Mac (Docker Desktop), with
the data and backup folders on temporary volumes. The first figure is the resident memory `/metrics`
reports; the container's own (`docker stats`) is in brackets. The hub keeps the memory it drew with,
so the "after" figures are what it holds from then on.

| | |
|---|---|
| Idle, a minute after start | 6.1 MiB (1.8 MiB), both runs |
| After one `/frame.png` (1680 by 1050) | 24.5 and 38.0 MiB (19.6 and 33.2 MiB) |
| Then after one panel mirror (1280 by 800) | 36.8 and 46.6 MiB (31.9 and 41.4 MiB) |

Pictures are at most 1920 by 1200 (1200 by 1920 upright). The hub draws them one at a time, so a
burst of requests waits its turn and the memory does not grow. Photos are prepared one at a time
too, within a budget: a 28 megapixel photo for a 4K screen took the hub to 112 MiB at its peak,
measured from source on a Mac, not in the image
([photos](/docs/feeds/photos/#how-a-picture-is-prepared)).

## The network

| From | To | What |
|---|---|---|
| Screens | The hub, plain HTTP on the LAN | Their layout and data, or their pictures; an installed screen speaks no TLS ([reverse proxy](/docs/hub/reverse-proxy/)) |
| Your phone or laptop, in the panel | The hub, HTTP or HTTPS | What the screens show, once you are signed in |
| The hub | The internet, HTTPS | Open-Meteo (weather, place search), Aladhan (prayer times, the Hijri calendar), Nager.Date (public holidays), Yahoo Finance (markets) ([feeds](/docs/feeds/sources/)) |
| The hub | Your own services, if you set them | Gatus, Prometheus, calendar links, iCloud (`caldav.icloud.com` and hosts under `icloud.com`) or another CalDAV server, Immich |

Screens never call a source and never hold a credential; only the hub goes out. Nothing needs to
reach the hub from the internet.

## A screen

| | Installed screen | Browser screen |
|---|---|---|
| Device | Linux with systemd and a display: a Raspberry Pi (64-bit OS), a VM with a display device, a laptop | Anything with a browser: a tablet, a TV's own browser, a phone, a laptop |
| Processor | aarch64 or x86_64 | Any |
| Memory | About 37 MB on a Pi 3 (measured 2026-10-23, before the hub existed); the installer caps the service at 128 MB | The browser's |
| Drawing a whole page | About 1 s on a Pi 3, fetching the data included; about 5 ms on an M-series core (measured 2026-10-23). From one second to the next it redraws two small rectangles | The hub draws it |
| Display | DRM/KMS, else `/dev/fb0`; no X, no Wayland | Written for browsers as old as Chromium 38; the oldest tried was Chrome 43 |
| When the hub is away | Keeps drawing from its own copy | Keeps its last picture |

The Raspberry Pi 3 is the only Pi measured; other models have not been tried. More:
[choose a screen](/docs/screens/choose/).

## The panel

A current browser on a phone, tablet or desktop. It can be installed as an app
([two apps](/docs/several/apps/)).
