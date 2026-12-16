---
title: How it works
description: The hub, the walls and the panel; how a change travels from the phone to a wall; what happens when the hub or the network is down; where the data lives.
---

One binary, `vesper`, plays every part. The **hub** holds the truth, a **wall** draws it, the
**panel** changes it.

<div class="vd-diagram-wrap">
<svg class="vd-diagram" viewBox="0 0 1000 870" role="img" aria-label="The panel on a phone talks to the hub over HTTPS. The hub reads the sources on their own schedules. Drawing walls fetch their layout and data from the hub every ten seconds and draw it themselves; frame walls fetch finished pictures the hub draws for them.">
  <defs>
    <marker id="vd-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path class="arrow" d="M0 0L10 5L0 10z"/></marker>
  </defs>
  <rect class="box" x="20" y="20" width="440" height="176"/>
  <rect class="bar" x="20" y="20" width="440" height="50"/>
  <text class="on-bar" x="40" y="54">PANEL</text>
  <text x="40" y="110">A phone or laptop, the hub's /</text>
  <text x="40" y="144">Sign in, walls, layouts,</text>
  <text x="40" y="178">screens, history, templates</text>

  <rect class="box ext" x="540" y="20" width="440" height="176"/>
  <rect class="bar" x="540" y="20" width="440" height="50"/>
  <text class="on-bar" x="560" y="54">SOURCES</text>
  <text x="560" y="110">Open-Meteo, Aladhan, Yahoo,</text>
  <text x="560" y="144">Gatus, Prometheus,</text>
  <text x="560" y="178">calendars, photos</text>

  <rect class="box hub" x="120" y="306" width="760" height="224"/>
  <rect class="bar" x="120" y="306" width="760" height="50"/>
  <text class="on-bar" x="140" y="340">HUB: vesper serve, DATA_DIR set</text>
  <text x="140" y="396">SQLite: walls, layouts, versions, snapshots,</text>
  <text x="140" y="430">templates, calendars, sessions; a nightly copy</text>
  <text x="140" y="464">Every source read here, cached, stale on error</text>
  <text x="140" y="498">Mirrors and frames drawn here</text>

  <rect class="box" x="20" y="660" width="460" height="190"/>
  <rect class="bar" x="20" y="660" width="460" height="50"/>
  <text class="on-bar" x="40" y="694">DRAWING WALL</text>
  <text x="40" y="748">A Pi, a VM, an old laptop:</text>
  <text x="40" y="782">vesper kiosk draws it, no browser.</text>
  <text x="40" y="816">Its last layout and data on disk</text>

  <rect class="box" x="520" y="660" width="460" height="190"/>
  <rect class="bar" x="520" y="660" width="460" height="50"/>
  <text class="on-bar" x="540" y="694">FRAME WALL</text>
  <text x="540" y="748">A browser at /display: a tablet,</text>
  <text x="540" y="782">a TV. The hub draws its pictures,</text>
  <text x="540" y="816">it shows them</text>

  <path class="line" d="M200 196V302" marker-end="url(#vd-arrow)" marker-start="url(#vd-arrow)"/>
  <text x="216" y="242">HTTPS,</text>
  <text x="216" y="274">session cookie</text>
  <path class="line" d="M800 196V302" marker-end="url(#vd-arrow)"/>
  <text x="784" y="242" text-anchor="end">read on their</text>
  <text x="784" y="274" text-anchor="end">own schedules</text>
  <path class="line" d="M240 530V656" marker-end="url(#vd-arrow)" marker-start="url(#vd-arrow)"/>
  <text x="256" y="584">layout and data, every 10 s</text>
  <text x="256" y="616">heartbeat, every 30 s</text>
  <path class="line" d="M760 530V656" marker-end="url(#vd-arrow)" marker-start="url(#vd-arrow)"/>
  <text x="776" y="584">a frame a second</text>
  <text x="776" y="616">LAN, plain HTTP</text>
</svg>
</div>

## The three parts

| | Hub | Drawing wall | Frame wall | Panel |
|---|---|---|---|---|
| Runs | `vesper serve` with `DATA_DIR` | `vesper kiosk --hub URL` under systemd | A browser at `HUB/display` | The hub's `/` in a browser or installed as an app |
| Holds | Walls, layouts, versions, snapshots, templates, calendars, sessions | Its key, last layout, last data | Its key, in that browser | Nothing: a cache of its own shell |
| Draws | Mirrors, previews and frame-wall pictures | Itself, every second | Nothing: shows the hub's picture | The hub's pictures |
| Talks to | Every source; answers walls and the panel | The hub, on the LAN | The hub, on the LAN | The hub, over HTTPS |
| How many | One per home | Any | Any | Any phone or browser |

A wall is never a cluster node. Its key can read its own layout, read data and send a heartbeat.
It cannot change anything.

## A change, from the phone to a wall

<div class="vd-steps">

1. **Apply** in the panel. The panel sends the whole layout with the revision it started from.
2. The hub checks it (the same checks as the config file, errors named by key), writes a new
   **version** and raises the layout's revision by one.
3. A toast says **Applied to N walls**, with **Undo** for ten seconds. Undo restores the
   version before, as a new version.
4. Every wall using that layout asks for its state **every ten seconds** and gets the new layout.
5. The wall draws it on its next frame. Its **heartbeat**, every thirty seconds, tells the
   hub which revision and screen it is on; the panel shows a wall that lags behind.

</div>

From tap to glass: about ten seconds. Nothing is published, nothing waits for a release.

| Change | Where it goes |
|---|---|
| A layout (rotation, screens, widgets, place, formats, units, theme) | The hub's database, live, versioned |
| A data source (Prometheus, Gatus, photos) | The config file: edit it and restart the hub, which reads it once at start ([config](/docs/hub/config/)) |
| A calendar | The panel's Settings, at once, or the config file ([calendar](/docs/feeds/calendar/)) |
| The password | Its hash, in the hub's secret ([sign-in](/docs/hub/sign-in/)) |
| The program | A new release of the hub's image; walls update themselves from the hub ([upgrades](/docs/hub/upgrades/)) |

## Data: read once, shown everywhere

- The hub reads every source on its own schedule and keeps the answer. A wall never calls a
  source and never holds a credential.
- Two walls showing the same city's weather cost one read. A place or a market saved in the panel
  is read at once, then kept warm while a wall shows it.
- Every number keeps its **source** and the **time it was read**. A source that fails keeps its
  last good value, marked stale, never a blank box and never a made-up number.

## When something is down

| What is down | Drawing wall | Frame wall | Panel |
|---|---|---|---|
| A source (Yahoo, Open-Meteo) | Last good value, marked stale | Same, drawn by the hub | Same, with its time |
| The hub, or the network | Keeps drawing from its disk copy; the clock, sun, moon and map are its own maths. **OFFLINE** after 45 s | Keeps its last picture, marked "Offline, showing the last picture" | Says the hub cannot be reached |
| The hub, and the wall reboots | Starts from its disk copy: the last layout, the last data, marked | Starts over when the hub is back | |
| A wall never claimed, hub away | Says it is looking for the hub | Keeps trying to reach the hub | |

![The NOW screen while the hub is away: the last data stays on screen with the OFFLINE marker in the top bar](../../assets/wall/offline.webp)

The hub restarts in seconds on an upgrade. Walls draw through the gap.

## Where things live

| What | Where | Backed up |
|---|---|---|
| Walls, layouts, versions, snapshots, templates, sessions | `DATA_DIR/vesper.db` on the hub (SQLite) | Nightly, 03:15 local: a copy of the database and a YAML export in `BACKUP_DIR`, 14 of each ([backups](/docs/hub/backups/)) |
| Data sources, the place for a fresh hub | The config file (`CONFIG_PATH`) | Yours to keep, wherever you keep your other config |
| The password hash | `VESPER_PASSWORD_HASH`, in the hub's environment or a secret | With your other secrets; a lost one is made again ([sign-in](/docs/hub/sign-in/)) |
| A drawing wall's key, last layout, last data | `/var/lib/vesper` on the device (`key`, `layout.json`, `widgets.json`) | No need: a lost wall is claimed again |
| A browser wall's key | That browser's storage | Clearing site data makes a new wall |
| The wall program | Inside the hub's image, served at `/kiosk/vesper` | The image registry |
