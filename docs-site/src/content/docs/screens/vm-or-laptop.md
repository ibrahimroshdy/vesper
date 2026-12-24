---
title: VM or laptop
description: Use an old laptop or a virtual machine as a dashboard screen. Any Debian or Ubuntu style Linux with a display and systemd works.
---

The installer's command works on any Debian or Ubuntu style Linux, x86_64 or aarch64, with systemd
and a display attached to the machine itself:

```sh
curl -fsSL HUB/install | sudo sh -s -- --name "Desk"
```

| | |
|---|---|
| An old laptop | It draws on the laptop's own display. Keep the lid open, and set the power settings so it does not sleep |
| A VM | It needs a virtual display device that shows up as `/dev/dri/card0` or another `card*` (virtio-gpu, for example). A VM with no display has nothing to draw on: use a [browser screen](/docs/screens/browser/) |
| A desktop (GNOME, KDE and the like) | The desktop holds the display, so Vesper cannot draw there, and the installer stops and says so. Keep the desktop and open `HUB/display` in its [browser](/docs/screens/browser/). Or start without it: `sudo systemctl set-default multi-user.target`, reboot, run the command again |
| The login prompt | Vesper takes the first console (`tty1`) from it, and the device's keyboard does nothing from then on. Turn SSH on first (`sudo apt-get install -y openssh-server`): it is how you get in afterwards. You can still type the command itself at the device's own keyboard |
| macOS, Windows | The screen program does not run there. Open `HUB/display` in a browser instead |

To try a screen without a display, let it draw to PNG files, on any machine (from a checkout):

```sh
cargo run --release -p vesper -- kiosk --hub http://127.0.0.1:7900 --state /tmp/vesper-screen --display png:/tmp/screen
```

The first file is the claim card. Claim it in the panel, and the next files show its layout.
