---
title: The installer
description: One command turns a Linux device with a screen into a screen - what it does, its options, and what it leaves on the device.
---

```sh
curl -fsSL HUB/install | sudo sh
curl -fsSL HUB/install | sudo sh -s -- --name "Kitchen"
```

`HUB` is the hub's screen address, `VESPER_HUB_URL` (such as `http://192.168.1.10:7900`), plain
HTTP. The hub fills it into the script it serves. Run it again any time: it repairs or updates,
and never reboots.

| Option | What it does |
|---|---|
| `--name NAME` | Suggests the screen's name; you can change it when you claim it. No quotes, backslashes, `$`, `%` or backticks |
| `--hub URL` | The hub's screen address, for a copy of the script not downloaded from the hub (or `VESPER_HUB`). `http://` only: a screen does not speak https |
| `--uninstall` | Removes the screen and gives the console back |

## The seven steps

| Step | What it does | Stops when |
|---|---|---|
| 1. Checks | Linux, aarch64 or x86_64, no desktop running (it would hold the screen), a display (`/dev/dri/card*` or `/dev/fb0`), systemd, `curl`, `sha256sum`, and the hub's `/api/v1/health` | One of them fails; it names which and suggests the browser screen |
| 2. Program | Downloads `/kiosk/vesper?arch=` and its `.sha256`, checks it, runs `vesper version`, installs `/usr/local/bin/vesper` | The checksum differs, or it does not run here |
| 3. User | A system user `vesper` in `video`, `render` and `tty`; its folder `/var/lib/vesper`, mode 0700 | |
| 4. Service | `vesper-screen.service`: `vesper kiosk --hub HUB --state /var/lib/vesper --display auto`, on `tty1`, its output in the journal, restart always, 128 MB memory ceiling | |
| 5. Updates | `/usr/local/bin/vesper-screen-update` and `vesper-screen-update.timer`, every 10 minutes | |
| 6. Name | Passes `--name` along as the suggested name | |
| 7. Start | Turns the screen and its updates on, takes `tty1` from the login prompt, starts the screen. Run at the device's own keyboard, that login ends here and the screen comes up in its place. If it does not stay up as `vesper`, tries once as root (some displays need it); if it still fails, gives the console back and shows the log | The screen will not start |

Then the screen shows the [claim card](/docs/screens/claim/), or its layout if this screen was claimed before.

## What it leaves on the device

| Path | What |
|---|---|
| `/usr/local/bin/vesper` | The screen program |
| `/usr/local/bin/vesper-screen-update` | The updater |
| `/etc/systemd/system/vesper-screen.service` | The screen |
| `/etc/systemd/system/vesper-screen-update.service`, `.timer` | The update check |
| `/var/lib/vesper/` | `key` (the screen's identity, 0600), `layout.json`, `widgets.json` (the last data, written only when it changed; the clock, read every second, is left out) |
| User `vesper` | Runs the screen |

## Uninstall

```sh
curl -fsSL HUB/install | sudo sh -s -- --uninstall
```

Stops the screen, removes everything above, gives the login prompt on `tty1` back. Then in the
panel: the screen's page, the menu, **Forget screen**.

## Uninstall when the hub is gone

The command above needs the hub to answer. Without it, do the same by hand:

```sh
sudo systemctl disable --now vesper-screen.service vesper-screen-update.timer
sudo rm -f /etc/systemd/system/vesper-screen.service /etc/systemd/system/vesper-screen-update.*
sudo rm -f /usr/local/bin/vesper /usr/local/bin/vesper.prev /usr/local/bin/vesper-screen-update
sudo systemctl daemon-reload
sudo rm -rf /var/lib/vesper
sudo userdel vesper
sudo systemctl enable --now getty@tty1.service
```

The last line gives the login prompt on the screen back.
