---
title: Vesper, MagicMirror and DAKboard
description: A self-hosted alternative to MagicMirror and DAKboard, side by side. Where each runs, how you change it, what a Raspberry Pi needs, when to pick the others.
---

All three put a clock, the weather and a calendar on a screen at home.

| | Vesper | MagicMirror² | DAKboard |
|---|---|---|---|
| Runs | On your own hub, for every screen at home | On the device behind the screen; a server-only mode serves browsers | On DAKboard's own service |
| You change it | From your phone or a browser | In a text file, `config.js` | In a visual editor online, signed in |
| On a Raspberry Pi | Raspberry Pi OS Lite: no desktop, no browser | Full Raspberry Pi OS: it needs a desktop | A browser |
| More to show | Its own widgets; no add-ons | Community modules | Connects to other apps and services |
| Touch on the screen | None: the screen is only read | Not built in | Yes |
| Price | Free, AGPL | Free, MIT | A free tier and paid plans |

## Pick Vesper for

- Reading from across a room: huge type, solid colours, one page at a time
- Several screens, changed from one place
- Asking an agent to change it ([agents](/docs/agents/))
- Your homelab on the screen, from Gatus and Prometheus
- Screens that keep drawing when the hub or the network is down

## Pick MagicMirror² for

- A real mirror: two-way glass with the words floating in it
- A module for something Vesper has no widget for

## Pick DAKboard for

- Nothing to host
- A touch screen: ticking off chores, adding events
- Photos from Google Photos or Apple Photos

What Vesper does not do yet is [written down](/docs/project/not-built/).

Read on 2026-12-20 from [MagicMirror's documentation](https://docs.magicmirror.builders/) and
[DAKboard's own comparison](https://dakboard.com/c/comparisons/dakboard-vs-magicmirror/).
