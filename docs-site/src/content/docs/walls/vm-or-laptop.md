---
title: VM or laptop
description: Any Debian or Ubuntu style machine with a screen and systemd can be a wall.
---

The same command, on any Debian or Ubuntu style Linux, x86_64 or aarch64, with systemd and a
screen attached to the machine itself:

```sh
curl -fsSL HUB/install | sudo sh -s -- --name "Desk"
```

| | |
|---|---|
| An old laptop | Its own panel is the wall. The lid stays open; set the power settings so it does not sleep |
| A VM | Needs a virtual display device that shows up as `/dev/dri/card0` (virtio-gpu, for example). A VM with no display has nothing to draw on: use a [browser wall](/docs/walls/browser/) |
| A desktop session | The wall takes `tty1`. A graphical login on `tty1` is replaced; keep an SSH session open to get in |
| macOS, Windows | Not walls. Open `HUB/display` in a browser instead |

For a test without a screen, a wall can draw to PNG files on any machine (from a checkout):

```sh
cargo run --release -p vesper -- kiosk --hub http://127.0.0.1:7900 --state /tmp/vesper-wall --display png:/tmp/wall
```

The first file is the claim card; claim it in the panel and the next frames are its layout.
