---
title: Raspberry Pi
description: Turn a Raspberry Pi into a screen dashboard with one command - no browser, no desktop. The card, how it draws, how it updates, how to remove it.
---

## Set it up

<div class="vd-steps">

1. Raspberry Pi Imager: your Pi, then **Raspberry Pi OS Lite (64-bit)**. Lite: no desktop, the
   screen draws straight to the screen.
2. **Edit settings**: a hostname (`kitchen-screen`), a user and password, Wi-Fi unless it is on
   Ethernet, and **Enable SSH** on the Services tab.
3. Write the card, connect the screen **before** power, wait about two minutes.
4. `ssh <user>@kitchen-screen.local`, then
   `curl -fsSL HUB/install | sudo sh -s -- --name "Kitchen"`.
5. [Claim it](/docs/screens/claim/).

</div>

## How it draws

| | |
|---|---|
| Display | DRM/KMS, a dumb buffer on the first `/dev/dri/card*` with a connected screen; `/dev/fb0` when there is none. No browser, no X, no Wayland |
| Console | Takes `tty1` from the login prompt, switches it to graphics. SSH still works |
| Size | The panel's own resolution, the 1280 by 800 design scaled to fit, the bars running past the design box on screens that are not 16:10 |
| Every second | Only the clock's seconds and the changed areas are redrawn |
| Memory | About 37 MB on a Pi 3, measured 2026-10-23 before the hub; a 128 MB ceiling in the service |
| 64-bit only | aarch64. A 32-bit OS is refused at step 1 |

Measured on the unit: the Pi 3 (2026-10-23). Other Pi models are not verified on the unit.

## Updates and offline

Every ten minutes the screen asks the hub for its program's checksum and updates itself when it
changed ([upgrades](/docs/hub/upgrades/)). When the hub is away it keeps drawing from
`/var/lib/vesper` and marks the top bar OFFLINE after 45 seconds; it starts from there after a
power cut too.

## Remove it

```sh
curl -fsSL HUB/install | sudo sh -s -- --uninstall
```

Then **Forget screen** in the panel.
