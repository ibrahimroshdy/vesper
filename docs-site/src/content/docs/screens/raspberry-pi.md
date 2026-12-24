---
title: Raspberry Pi
description: Turn a Raspberry Pi and a display into a dashboard with one command, with no desktop and no browser. Set up, updates and removal.
---

## Set it up

<div class="vd-steps">

1. In Raspberry Pi Imager, choose your Pi, then **Raspberry Pi OS Lite (64-bit)**. Lite has no
   desktop: Vesper draws straight to the display.
2. **Edit settings**: a hostname (`kitchen-screen`), a user and password, Wi-Fi unless it is on
   Ethernet, and **Enable SSH** on the Services tab.
3. Write the SD card and put it in the Pi. Connect the display **before** the power, then wait about
   two minutes.
4. Connect with `ssh <user>@kitchen-screen.local`, then run
   `curl -fsSL HUB/install | sudo sh -s -- --name "Kitchen"`. `HUB` is your hub's address, such as
   `http://192.168.1.10:7900` ([the installer](/docs/screens/install/)).
5. [Claim it](/docs/screens/claim/).

</div>

## How it draws

| | |
|---|---|
| Display | DRM/KMS, a dumb buffer on the first `/dev/dri/card*` with a display connected; `/dev/fb0` when there is none. No browser, no X, no Wayland |
| Console | Takes `tty1` from the login prompt and switches it to graphics. SSH still works |
| Size | The display's own resolution. The 1280 by 800 design is scaled to it, and fills displays that are not 16:10 from edge to edge ([displays and TVs](/docs/screens/displays-and-tvs/)) |
| Every second | Redraws only the clock's seconds and what changed |
| Memory | About 37 MB on a Pi 3, measured on 2026-10-23, before the hub existed. The service has a 128 MB limit |
| 64-bit only | aarch64. The installer refuses a 32-bit OS |

The Pi 3 is the only Pi measured. Other models have not been tried.

## Updates and offline

Every ten minutes the screen asks the hub for the checksum of the screen program, and updates itself
when it has changed ([upgrades](/docs/hub/upgrades/)). When the hub is away, the screen keeps drawing
from its own copy in `/var/lib/vesper`, and the top bar says OFFLINE after 45 seconds. It starts from
that copy after a power cut too.

## Remove it

```sh
curl -fsSL HUB/install | sudo sh -s -- --uninstall
```

Then choose **Forget screen** in the screen's menu in the panel.
