---
title: How it works
description: How Vesper works. The hub, the screens and the panel, how a change gets from your phone to a screen, and what happens when the network is down.
---

One binary, `vesper`, plays every part. The **hub** holds the truth, a **screen** draws it, the
**panel** changes it.

<div class="vd-diagram-wrap">
<svg class="vd-diagram" viewBox="0 0 1000 870" role="img" aria-label="The panel on a phone talks to the hub over HTTPS. The hub reads the sources on their own schedules. Installed screens fetch their layout and data from the hub every ten seconds and draw it themselves; browser screens fetch finished pictures the hub draws for them.">
  <defs>
    <marker id="vd-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path class="arrow" d="M0 0L10 5L0 10z"/></marker>
  </defs>
  <rect class="box" x="20" y="20" width="440" height="176"/>
  <rect class="bar" x="20" y="20" width="440" height="50"/>
  <text class="on-bar" x="40" y="54">PANEL</text>
  <text x="40" y="110">A phone or laptop, the hub's /</text>
  <text x="40" y="144">Sign in, screens, layouts,</text>
  <text x="40" y="178">pages, history, templates</text>

  <rect class="box ext" x="540" y="20" width="440" height="176"/>
  <rect class="bar" x="540" y="20" width="440" height="50"/>
  <text class="on-bar" x="560" y="54">SOURCES</text>
  <text x="560" y="110">Open-Meteo, Aladhan, Yahoo,</text>
  <text x="560" y="144">Gatus, Prometheus,</text>
  <text x="560" y="178">calendars, photos</text>

  <rect class="box hub" x="120" y="306" width="760" height="224"/>
  <rect class="bar" x="120" y="306" width="760" height="50"/>
  <text class="on-bar" x="140" y="340">HUB: vesper serve, DATA_DIR set</text>
  <text x="140" y="396">SQLite: screens, layouts, versions, snapshots,</text>
  <text x="140" y="430">templates, calendars, sessions; a nightly copy</text>
  <text x="140" y="464">Every source read here, cached, stale on error</text>
  <text x="140" y="498">Mirrors and frames drawn here</text>

  <rect class="box" x="20" y="660" width="460" height="190"/>
  <rect class="bar" x="20" y="660" width="460" height="50"/>
  <text class="on-bar" x="40" y="694">INSTALLED SCREEN</text>
  <text x="40" y="748">A Pi, a VM, an old laptop:</text>
  <text x="40" y="782">vesper kiosk draws it, no browser.</text>
  <text x="40" y="816">Its last layout and data on disk</text>

  <rect class="box" x="520" y="660" width="460" height="190"/>
  <rect class="bar" x="520" y="660" width="460" height="50"/>
  <text class="on-bar" x="540" y="694">BROWSER SCREEN</text>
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

| | Hub | Installed screen | Browser screen | Panel |
|---|---|---|---|---|
| Runs | `vesper serve` with `DATA_DIR` | `vesper kiosk --hub URL` under systemd | A browser at `HUB/display` | The hub's `/` in a browser or installed as an app |
| Holds | Screens, layouts, versions, snapshots, templates, calendars, sessions | Its key, last layout, last data | Its key, in that browser | Nothing: a cache of its own shell |
| Draws | Mirrors, previews and the pictures of browser screens | Itself, every second | Nothing: shows the hub's picture | The hub's pictures |
| Talks to | Every source; answers screens and the panel | The hub, on the LAN | The hub, on the LAN | The hub, over HTTPS |
| How many | One per home | Any | Any | Any phone or browser |

A screen is never a cluster node. Its key can read its own layout, read data and send a heartbeat.
It cannot change anything.

## A change, from the phone to a screen

<div class="vd-steps">

1. **Apply** in the panel. The panel sends the whole layout with the revision it started from.
2. The hub checks it (the same checks as the config file, errors named by key), writes a new
   **version** and raises the layout's revision by one.
3. A toast says **Applied to N screens**, with **Undo** for ten seconds. Undo restores the
   version before, as a new version.
4. Every screen using that layout asks for its state **every ten seconds** and gets the new layout.
5. The screen draws it on its next frame. Its **heartbeat**, every thirty seconds, tells the
   hub which revision and page it is on; the panel shows a screen that lags behind.

</div>

From the tap to the screen: about ten seconds. An [agent](/docs/agents/)'s change goes the same way,
with the agent's name in the history.

| Change | Where it goes |
|---|---|
| A layout (rotation, pages, widgets, place, formats, units, theme) | The hub's database, live, versioned |
| A data source (Prometheus, Gatus, photos) | The config file: edit it and restart the hub, which reads it once at start ([config](/docs/hub/config/)) |
| A calendar | The panel's Settings, at once, or the config file ([calendar](/docs/feeds/calendar/)) |
| The password | Chosen in the panel on the first visit, or its hash in the hub's environment ([sign-in](/docs/hub/sign-in/)) |
| The program | A new release of the hub's image; screens update themselves from the hub ([upgrades](/docs/hub/upgrades/)) |

## Data: read once, shown everywhere

- The hub reads every source on its own schedule and keeps the answer. A screen never calls a
  source and never holds a credential.
- Two screens showing the same city's weather cost one read. A place or a market saved in the panel
  is read at once, then kept warm while a screen shows it.
- Every number keeps its **source** and the **time it was read**. A source that fails keeps its
  last good value, marked stale, never a blank box and never a made-up number.

## When something is down

| What is down | Installed screen | Browser screen | Panel |
|---|---|---|---|
| A source (Yahoo, Open-Meteo) | Last good value, marked stale | Same, drawn by the hub | Same, with its time |
| The hub, or the network | Keeps drawing from its disk copy; the clock, sun, moon and map are its own maths. **OFFLINE** after 45 s | Keeps its last picture, marked "Offline, showing the last picture" | Says the hub cannot be reached |
| The hub, and the screen reboots | Starts from its disk copy: the last layout, the last data, marked | Starts over when the hub is back | |
| The hub, and the screen was never claimed | Says it is looking for the hub | Keeps trying to reach the hub | |

![The NOW page while the hub is away: the last data stays on screen with the OFFLINE marker in the top bar](../../assets/screen/offline.webp)

The hub restarts in seconds on an upgrade. Screens draw through the gap.

## Where things live

| What | Where | Backed up |
|---|---|---|
| Screens, layouts, versions, snapshots, templates, sessions, the password's hash | `DATA_DIR/vesper.db` on the hub (SQLite) | Nightly, 03:15 local: a copy of the database and a YAML export in `BACKUP_DIR`, 14 of each ([backups](/docs/hub/backups/)) |
| Data sources, the place for a fresh hub | The config file (`CONFIG_PATH`) | Yours to keep, wherever you keep your other config |
| `VESPER_PASSWORD_HASH`, when you set the password there | The hub's environment or a secret | With your other secrets; a lost one is made again ([sign-in](/docs/hub/sign-in/)) |
| An installed screen's key, last layout, last data | `/var/lib/vesper` on the device (`key`, `layout.json`, `widgets.json`) | No need: a lost screen is claimed again |
| A browser screen's key | That browser's storage | Clearing site data makes a new screen |
| The screen program | Inside the hub's image, served at `/kiosk/vesper` | The image registry |
