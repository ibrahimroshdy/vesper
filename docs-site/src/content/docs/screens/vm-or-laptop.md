---
title: VM or laptop
description: Any Debian or Ubuntu style machine with a screen and systemd can be a screen.
---

The same command, on any Debian or Ubuntu style Linux, x86_64 or aarch64, with systemd and a
screen attached to the machine itself:

```sh
curl -fsSL HUB/install | sudo sh -s -- --name "Desk"
```

| | |
|---|---|
| An old laptop | Its own panel is the screen. The lid stays open; set the power settings so it does not sleep |
| A VM | Needs a virtual display device that shows up as `/dev/dri/card0` or another `card*` (virtio-gpu, for example). A VM with no display has nothing to draw on: use a [browser screen](/docs/screens/browser/) |
| A desktop (GNOME, KDE and the like) | It holds the screen, so a screen cannot draw there and the installer stops and says so. Keep the desktop and open `HUB/display` in its [browser](/docs/screens/browser/), or start without it: `sudo systemctl set-default multi-user.target`, reboot, run the command again |
| The login prompt | The screen takes the first console (`tty1`) from it, and its keyboard does nothing from then on. Turn SSH on first (`sudo apt-get install -y openssh-server`): it is how you get in afterwards. The command itself can be typed at the device's own keyboard |
| macOS, Windows | Not screens. Open `HUB/display` in a browser instead |

For a test without a screen, a screen can draw to PNG files on any machine (from a checkout):

```sh
cargo run --release -p vesper -- kiosk --hub http://127.0.0.1:7900 --state /tmp/vesper-screen --display png:/tmp/screen
```

The first file is the claim card; claim it in the panel and the next frames are its layout.
