---
title: Troubleshooting
description: What a screen says when it cannot start or reach the hub, and what to do.
---

| What you see | What it means | What to do |
|---|---|---|
| `no display was found` | No `/dev/dri/card*` and no `/dev/fb0` | Connect the screen before boot and reboot. A VM: add a graphics device. Or use the [browser screen](/docs/screens/browser/) |
| `a desktop is running on this device` | A desktop (GNOME, KDE) holds the screen, so a screen cannot draw there | Open `HUB/display` in its browser. Or `sudo systemctl set-default multi-user.target`, reboot, run the command again |
| `starts with https://` | A screen speaks plain http to the hub | Use the hub's screen address, `http://` and a port ([why](/docs/hub/reverse-proxy/#why-screens-skip-the-proxy)) |
| `the hub ... did not answer` | The device cannot reach the hub | `curl HUB/api/v1/health` from the device. Check the address, the Wi-Fi, that the hub is up |
| `does not match the hub's checksum` | A damaged download | Run the command again |
| `does not run on this device` | No build for this processor | `uname -m` must be `aarch64` or `x86_64`; the hub on the latest release |
| Black screen, the log says `another program holds this screen` | A desktop or another display program started after the screen was installed | Stop it; the screen tries again every few seconds and comes up by itself |
| Black screen, the log says `set_crtc` and nothing about another program | The display refused a non-root program | The installer already retries once as root. Else: `User=root` in `/etc/systemd/system/vesper-screen.service`, `sudo systemctl daemon-reload && sudo systemctl restart vesper-screen` |
| The login prompt keeps coming back | `getty@tty1` was started again | `sudo systemctl disable --now getty@tty1`, then `sudo systemctl restart vesper-screen` |
| The code never appears, the screen says OFFLINE | The screen cannot reach the hub | As "did not answer". It keeps its last layout and recovers by itself |
| A claimed screen shows a claim code again | The hub forgot it (Forget screen, or a database from before it was claimed) | Claim it again |
| The panel says the screen is on an older revision | It has not polled since the change, or cannot reach the hub | Wait ten seconds; then check the screen's network |

## On the device

```sh
systemctl is-active vesper-screen
journalctl -u vesper-screen -n 30 --no-pager
vesper version
systemctl list-timers vesper-screen-update.timer
vesper probe
```

`journalctl` shows what the screen itself said, its errors included; `vesper probe` what the display
stack looks like.

## On the hub

```sh
curl -s HUB/api/v1/health
curl -s HUB/kiosk/vesper.sha256?arch=aarch64
```

The installer has its own test: `sh pi/tests/run.sh` lints it and runs it in a Debian container
against a fake hub.
