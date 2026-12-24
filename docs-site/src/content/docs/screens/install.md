---
title: The installer
description: One command turns a Raspberry Pi, VM or laptop running Linux into a Vesper screen. What it does, its options, and how to uninstall it.
---

Run one of these on the device. The second one suggests a name:

```sh
curl -fsSL HUB/install | sudo sh
curl -fsSL HUB/install | sudo sh -s -- --name "Kitchen"
```

`HUB` is the hub's plain HTTP address on your network, such as `http://192.168.1.10:7900`. The panel
shows the whole command, on **Screens**, under **Add a screen**. You can run it again any time: it
repairs or updates, and never reboots.

The hub fills its own address into the script it serves: `VESPER_HUB_URL` when that is set, else the
address you asked at. If you asked at `localhost`, at `127.x` or over TLS, a screen could not use that
address, so the script says to set `VESPER_HUB_URL` and stops ([environment](/docs/hub/environment/)).

| Option | What it does |
|---|---|
| `--name NAME` | Suggests the screen's name; you can change it when you claim it. No quotes, backslashes, `$`, `%` or backticks |
| `--hub URL` | The hub's address, for a copy of the script that did not come from the hub. `VESPER_HUB` does the same. `http://` only: an installed screen does not speak https |
| `--uninstall` | Removes the screen program and gives the login prompt back |

## The seven steps

| Step | What it does | Stops when |
|---|---|---|
| 1. Checks | Linux, aarch64 or x86_64, no desktop running (it would hold the display), a display (`/dev/dri/card*` or `/dev/fb0`), systemd, `curl`, `sha256sum`, and the hub's `/api/v1/health` | One of them fails; it names which and suggests the browser screen |
| 2. Program | Downloads `/kiosk/vesper?arch=` and its `.sha256`, checks it, runs `vesper version`, installs `/usr/local/bin/vesper` | The checksum differs, or it does not run here |
| 3. User | Makes a system user `vesper`, in the groups `video`, `render` and `tty`, and its folder `/var/lib/vesper`, mode 0700 | |
| 4. Service | Writes `vesper-screen.service`: `vesper kiosk --hub HUB --state /var/lib/vesper --display auto`, on `tty1`, with its output in the journal. It always restarts, and has a 128 MB memory limit | |
| 5. Updates | Writes `/usr/local/bin/vesper-screen-update` and `vesper-screen-update.timer`, which runs it every 10 minutes | |
| 6. Name | Passes `--name` on as the suggested name | |
| 7. Start | Turns the service and its updates on, takes `tty1` from the login prompt, and starts the screen. If you typed the command at the device's own keyboard, your login ends here and the screen comes up in its place. If the program does not stay up as `vesper`, it is tried once as root, which some displays need. If that fails too, the login prompt comes back and the log is shown | The program will not start |

The screen then shows the [claim card](/docs/screens/claim/), or its layout if it was claimed before.

## What it leaves on the device

| Path | What |
|---|---|
| `/usr/local/bin/vesper` | The screen program |
| `/usr/local/bin/vesper-screen-update` | The updater |
| `/etc/systemd/system/vesper-screen.service` | The service that runs it |
| `/etc/systemd/system/vesper-screen-update.service`, `.timer` | The update check |
| `/var/lib/vesper/` | `key` (the screen's identity, mode 0600), `layout.json`, and `widgets.json` (the last data, written only when it changes; the clock, which changes every second, is left out) |
| User `vesper` | Runs the screen program |

## Uninstall

```sh
curl -fsSL HUB/install | sudo sh -s -- --uninstall
```

This stops the screen program, removes everything above, and gives the login prompt on `tty1` back.
Then, in the panel, open the screen's page, its menu, **Forget screen**.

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

The last line brings the login prompt back on the display. A device set up before 0.7 has `vesper-wall` in
place of `vesper-screen` in these names.
