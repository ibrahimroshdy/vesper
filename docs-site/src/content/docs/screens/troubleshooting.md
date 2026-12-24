---
title: Troubleshoot a screen
description: Fix a Vesper screen that stays black, says OFFLINE, shows no claim code or cannot reach the hub. Each message, its cause, what to do.
---

| What you see | What it means | What to do |
|---|---|---|
| `no display was found` | No `/dev/dri/card*` and no `/dev/fb0` | Connect the display, then reboot. For a VM, add a graphics device. Or use the [browser screen](/docs/screens/browser/) |
| `a desktop is running on this device` | A desktop (GNOME, KDE) holds the display, so Vesper cannot draw there | Open `HUB/display` in its browser. Or run `sudo systemctl set-default multi-user.target`, reboot, and run the installer again |
| `starts with https://` | An installed screen speaks only plain HTTP to the hub | Use the hub's own address, `http://` and a port ([why](/docs/hub/reverse-proxy/#why-screens-skip-the-proxy)) |
| `this hub does not know the address screens reach it at` | `/install` was asked at `localhost` or over TLS, and `VESPER_HUB_URL` is not set | Ask at the hub's address on your network, `http://192.168.1.10:7900/install`. Or set `VESPER_HUB_URL` on the hub and restart it |
| `the hub ... did not answer` | The device cannot reach the hub | `curl HUB/api/v1/health` from the device. Check the address, the Wi-Fi, that the hub is up |
| `does not match the hub's checksum` | A damaged download | Run the installer again |
| `does not run on this device` | No build for this processor | `uname -m` must say `aarch64` or `x86_64`, and the hub should be on the latest release |
| Black screen, the log says `another program holds this display` | A desktop or another program that draws on the display started after Vesper was installed | Stop that program. Vesper tries again every few seconds and comes up by itself |
| Black screen, the log says `set_crtc` and nothing about another program | The display refused a program that is not root | The installer already tries once as root. If that did not help, set `User=root` in `/etc/systemd/system/vesper-screen.service`, then `sudo systemctl daemon-reload && sudo systemctl restart vesper-screen` |
| The login prompt keeps coming back | `getty@tty1` was started again | `sudo systemctl disable --now getty@tty1`, then `sudo systemctl restart vesper-screen` |
| The code never appears, or the screen says OFFLINE | The screen cannot reach the hub | The same as for "did not answer". It keeps its last layout and recovers by itself |
| A claimed screen shows a claim code again | The hub no longer knows it: someone chose **Forget screen**, or a backup from before it was claimed was restored | Claim it again |
| The panel says **Not showing the latest change yet** | The screen has not asked the hub since the change, or cannot reach it | Wait ten seconds, then check the screen's network |

## Commands on the device

```sh
systemctl is-active vesper-screen
journalctl -u vesper-screen -n 30 --no-pager
vesper version
systemctl list-timers vesper-screen-update.timer
vesper probe
```

`journalctl` shows what the screen program said, its errors included. `vesper probe` shows what
display it finds. A device set up before 0.7 has `vesper-wall` in place of `vesper-screen` in these
names, until you run the installer again.

## Commands for the hub

```sh
curl -s HUB/api/v1/health
curl -s 'HUB/kiosk/vesper.sha256?arch=aarch64'
```

If you change the installer in a checkout, `sh pi/tests/run.sh` checks it and runs it in a Debian
container against a fake hub.
