<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/vesper-lockup-dark.svg">
    <img src="docs/assets/vesper-lockup-light.svg" alt="Vesper" width="300">
  </picture>
</p>

<p align="center">
  Self-hosted wall dashboard, built in Rust.<br>
  Clock, weather, calendars and homelab status on any screen, changed from your phone.
</p>

<!--
  One style for every badge: flat-square, the wall's black (#0B0B0C) label and yellow (#FFD400)
  value (crates/vesper-core/src/palette.rs). CI is GitHub's own workflow badge, in GitHub's style;
  the rest are static badges that carry no data from the repository.
-->
<p align="center">
  <a href="https://github.com/ibrahimroshdy/vesper/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/ibrahimroshdy/vesper/actions/workflows/ci.yml/badge.svg"></a>
  <a href="Cargo.toml"><img alt="Rust 1.84" src="https://img.shields.io/badge/rust-1.84-FFD400?style=flat-square&labelColor=0B0B0C"></a>
  <a href="https://github.com/users/ibrahimroshdy/packages/container/package/vesper"><img alt="Container image: ghcr.io/ibrahimroshdy/vesper" src="https://img.shields.io/badge/image-ghcr.io%2Fibrahimroshdy%2Fvesper-FFD400?style=flat-square&labelColor=0B0B0C"></a>
  <a href="LICENSE"><img alt="Licence: AGPL-3.0-only" src="https://img.shields.io/badge/licence-AGPL--3.0--only-FFD400?style=flat-square&labelColor=0B0B0C"></a>
  <a href="https://ibrahimroshdy.com/vesper/"><img alt="Documentation" src="https://img.shields.io/badge/docs-ibrahimroshdy.com%2Fvesper-FFD400?style=flat-square&labelColor=0B0B0C"></a>
</p>

<p align="center">
  <img src="docs/assets/hero.webp" alt="A wall on the NOW screen by day: the date, the clock with seconds, the sun's day as a bar, the weather, the next prayer and the moon; in front of it, the panel on a phone with a wall waiting to be claimed above the live picture of another" width="860">
</p>

Designed for low vision and for reading across a room: flat signage in solid colours, huge type, one
screen at a time on a slow rotation, a palette that follows the sun. Every number carries its source
and the time it was read. One static Rust binary is the hub, the wall and the installer.

## What it is

| Part | What | Where |
|---|---|---|
| **Hub** | `vesper serve` with `DATA_DIR`: reads every source, keeps walls, layouts and their history in SQLite, draws mirrors and frames, serves the panel and the docs | One per home: Docker, Docker Compose or Kubernetes |
| **Wall** | Any screen: `vesper kiosk --hub URL` drawing straight to DRM (a Pi, a VM, an old laptop), or a browser at `/display` that shows the hub's pictures | On your network, as many as you like |
| **Panel** | The phone and browser app at the hub's `/`: walls, layouts, the screen editor, history, templates | Any phone or browser, signed in |

**Eight screens to start from:** NOW (date, clock, sun, weather, moon, the next prayer if you want
it), HOMELAB (machines and service checks, its colour its status), WORLD (the day and night line,
city clocks), SKY (the sun's path), WEATHER (now and the next 24 hours), MARKETS and MONEY (boards
you pick), AHEAD (what is coming, counting down). Each is a template of widgets: the panel changes
any of them and makes new ones.

**Your own things on them:**

| | |
|---|---|
| Calendars | Paste a calendar's link in the panel, or sign in to iCloud or another CalDAV server. Up to eight, each in its own colour |
| Photos | From Immich albums or a folder the hub can read |
| Messages | "Dinner is ready" over every wall or some, from the panel, a script, n8n or Home Assistant |
| Your homelab | Service checks from Gatus; machines, pods and alerts from Prometheus |

<p align="center">
  <img src="docs-site/src/assets/wall/day-world.webp" alt="The WORLD screen by day: the map with the real night side shaded and a card per city" width="420">
  <img src="docs-site/src/assets/wall/night-markets.webp" alt="The MARKETS screen by night in the warm ember palette: seven markets with their moves" width="420">
</p>
<p align="center">
  <img src="docs-site/src/assets/wall/agenda.webp" alt="An Agenda screen: today and tomorrow, each event with its time and its calendar's colour" width="420">
  <img src="docs-site/src/assets/wall/message.webp" alt="A message over a wall's screen: Dinner is ready in huge letters on amber, the clock still in the top bar" width="420">
</p>

## How it fits

```
 Phone or laptop ── HTTPS, session cookie ──> HUB: vesper serve, DATA_DIR set
   the panel at /                              SQLite: walls, layouts, versions, snapshots,
                                               templates, calendars, sessions;
                                               nightly copy to BACKUP_DIR
                                               every source read here, cached, stale on error
                                                 ^                          ^
            layout and data every 10 s,          |                          | a frame a second,
            heartbeat every 30 s (LAN, HTTP)     |                          | 304 when unchanged
                                                 |                          |
 Drawing wall: vesper kiosk --hub URL                    Frame wall: a browser at /display
   tiny-skia to DRM/KMS or /dev/fb0, no browser            the hub draws its pictures
   its key, last layout and data on disk:
   it draws through a hub outage
```

A change in the panel is a new version on the hub; every wall on that layout has it within one
poll. Without `DATA_DIR` the server is the plain widget API and `/` is the live wall.

## Quick start

**The hub**, with Docker. This says which [release](https://github.com/ibrahimroshdy/vesper/releases)
is the newest; put it in place of `vX.Y.Z` below:

```bash
docker run --rm --pull always ghcr.io/ibrahimroshdy/vesper:latest version
```

Make the password's hash (it asks twice, 12 characters at least), then start the hub with it, in
single quotes:

```bash
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password

docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -e VESPER_PASSWORD_HASH='$argon2id$...' -e VESPER_WALL_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:vX.Y.Z
```

`192.168.1.10` stands for the machine's own LAN address. The panel is at
`http://192.168.1.10:7900/`. Docker Compose and Kubernetes: [`deploy/`](deploy/).

Nothing here needs to be reachable from the internet. Keep the hub on your own network, or behind a
VPN or a reverse proxy with TLS.

**A wall**: any browser at `http://192.168.1.10:7900/display`, or on a Raspberry Pi with Raspberry
Pi OS Lite (64-bit), a VM or a laptop with a screen:

```bash
curl -fsSL http://192.168.1.10:7900/install | sudo sh -s -- --name "Kitchen"
```

The screen shows a claim code and a QR. Open the panel, **Walls**, **Claim**, and type the code,
or scan the QR.

## Develop

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check

# The panel and the docs, both embedded at build time.
(cd web && npm ci && npm run build && npm run check)
(cd docs-site && npm ci && npm run build && npm test)

CONFIG_PATH=config/dashboard.example.yaml PORT=7900 cargo run --release -p vesper -- serve
cargo run --release -p vesper -- kiosk --hub http://localhost:7900 --state /tmp/vesper-wall --display png:/tmp/wall

# One frame from the recorded payloads.
cargo run --release -p vesper-core --example preview -- out.png --screen homelab

# The panel against its mock hub.
(cd web && VITE_MOCK=1 npm run dev)

# The pictures in the docs.
tools/docs-shots.sh
```

| Crate | Job |
|---|---|
| `vesper-types` | The wire contract: every payload carries its source and read time; the layout; what a wall and the hub say |
| `vesper-core` | Sun and moon maths, the sun-coloured palette, the screens, widgets and templates. Pure: same inputs, same pixels |
| `vesper-server` | The API, widgets with stale-on-error caching, and the hub: SQLite, sign-in, owner and wall routes, pictures, backups, the installer |
| `vesper-kiosk` | The wall: poller and hub client, DRM, fbdev and PNG displays |
| `vesper` | The binary: `serve`, `kiosk`, `preview`, `probe`, `hash-password`, `notices`, `version`. Embeds the panel and the docs |

A push to `main` is a release: CI tests, tags the next `vX.Y.Z`, builds the image for amd64 and
arm64 and writes the release notes. A hub runs the tag it is given, and every wall updates itself
from its hub within ten minutes. How to work on it: [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Docs

[ibrahimroshdy.com/vesper](https://ibrahimroshdy.com/vesper/): trying it on a laptop,
running the hub, adding walls, every panel page, widget and template, the feeds, the API. Every hub
also serves the docs for its own release at **`/docs`**.

What Vesper does not do yet, and what has not been tried on real hardware, is
[written down too](https://ibrahimroshdy.com/vesper/project/not-built/). Design records:
[`docs/design/decisions.md`](docs/design/decisions.md).

## Weight

| | |
|---|---|
| Hub, idle | 6 MiB of memory |
| Hub, after drawing pictures | Under 50 MiB |
| A drawing wall on a Raspberry Pi 3 | 37 MB of memory |
| Drawing a full screen | About 5 ms on an M-series core, about 1 s on the Pi 3 with the fetch |

How and when each was measured: [requirements](https://ibrahimroshdy.com/vesper/hub/requirements/).

## Licence

AGPL-3.0-only ([`LICENSE`](LICENSE)). If you run a modified Vesper for other people, offer them its
source. The Inter font is under the SIL Open Font License 1.1, and the third-party notices ship
with it. The data sources and their terms: the docs' Licence and credits page.
