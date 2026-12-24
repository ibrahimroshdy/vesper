# Add a screen

A screen is any screen that shows Vesper. The hub (the Vesper server) decides what each screen shows;
a screen only draws it. Screens are never cluster nodes.

You need the hub's screen address, `http://<hub>:<port>` (a hub on your LAN, plain HTTP).
Below it is written `HUB`.

## A Raspberry Pi

1. Open Raspberry Pi Imager. Choose your Pi, then **Raspberry Pi OS Lite (64-bit)**.
2. Choose the SD card, then Next, then **Edit settings**:
   - Set the **hostname** (for example `kitchen-screen`).
   - Set a username and password.
   - Set **Wi-Fi** (or skip it if the Pi will use Ethernet).
   - On the Services tab, turn on **Enable SSH**.
3. Write the card, put it in the Pi, connect the monitor and power, and wait about two minutes.
4. From your computer: `ssh <user>@kitchen-screen.local`
5. Run the one command:

   ```sh
   curl -fsSL HUB/install | sudo sh
   ```

   To suggest a name for the screen: `curl -fsSL HUB/install | sudo sh -s -- --name "Kitchen"`
6. The installer prints seven steps, then the screen shows a **claim code**. Open the panel,
   **Screens**, **Claim**, and type the code. The screen switches to its layout within seconds.

Nothing reboots. Running the command again repairs or updates the screen.

## A VM or an old laptop with a screen

The same command, on any Debian or Ubuntu style Linux (x86_64 or aarch64) with systemd and a
screen attached to the machine itself:

```sh
curl -fsSL HUB/install | sudo sh
```

The screen takes over the first console (`tty1`), so the login prompt on that screen goes away. The
command works at the device's own keyboard too, but turn SSH on first: it is how you get in
afterwards. A desktop (GNOME, KDE) holds the screen, so the installer stops there and says so.
A VM needs a virtual display device (a graphics adapter that shows up as `/dev/dri/card0` or
another `card*`, for example virtio-gpu); a VM with no display has nothing to draw on.

## A browser as a screen

No install. On any device with a browser, open `HUB/display`. It shows a claim code the same way;
claim it in the panel. Good for a tablet or a TV browser. It keeps its identity in that browser,
so clearing site data makes it a new screen.

## Updates

The installer sets a timer that, every 10 minutes, asks the hub for the checksum of its screen
program. When it differs, the screen downloads the new one, checks it, swaps it in and restarts
(a few seconds of black). If the new program does not stay up, the previous one is put back.

```sh
systemctl list-timers vesper-screen-update.timer
```

Check now:

```sh
sudo vesper-screen-update
```

## Uninstall

```sh
curl -fsSL HUB/install | sudo sh -s -- --uninstall
```

or, if you saved the script, `sudo sh install.sh --uninstall`. This stops the screen, removes its
program, units, key, folder and user, and gives the login prompt on `tty1` back. Then open the
panel, **Screens**, and forget the screen so its entry goes away.

### When the hub is gone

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

## Troubleshooting

| What you see | What it means | What to do |
|---|---|---|
| `no display was found` | No `/dev/dri/card*` and no `/dev/fb0`. | Plug in the screen before boot and reboot. On a VM, add a graphics device. Or use the browser screen. |
| `a desktop is running on this device` | A desktop holds the screen, so a screen cannot draw there. | Use the browser screen on it. Or `sudo systemctl set-default multi-user.target`, reboot, run this again. |
| `starts with https://` | A screen speaks plain http to the hub. | Use the hub's screen address, `http://` and a port. |
| `the hub ... did not answer` | The device cannot reach the hub. | `curl HUB/api/v1/health` from the device. Check the address, the Wi-Fi, and that the hub is up. |
| `does not match the hub's checksum` | A damaged download. | Run the command again. |
| `does not run on this device` | The hub has no build for this device. | Check `uname -m` is `aarch64` or `x86_64`, and the hub runs the latest release. |
| The screen is black and the log says `another program holds this screen` | A desktop or another display program started after the screen was installed. | Stop it; the screen tries again every few seconds. |
| The screen is black and the log says `set_crtc` and nothing about another program | The display refused a non-root program. | The installer already retries once as root. If it still fails: `journalctl -u vesper-screen -n 30`. To do it by hand, set `User=root` in `/etc/systemd/system/vesper-screen.service`, then `sudo systemctl daemon-reload && sudo systemctl restart vesper-screen`. |
| The login prompt keeps coming back | `getty@tty1` was started again. | `sudo systemctl disable --now getty@tty1`, then `sudo systemctl restart vesper-screen`. |
| The code never appears, the screen shows OFFLINE | The screen cannot reach the hub. | Same as "did not answer". The screen keeps showing its last layout and recovers by itself. |

Useful commands:

```sh
systemctl is-active vesper-screen
journalctl -u vesper-screen -n 30 --no-pager
vesper version
```

## Tests

`sh pi/tests/run.sh` lints `install.sh` with shellcheck and runs it in a Debian container against
a fake hub (Docker and python3 needed). With no display it must stop at step 1; with
`VESPER_TEST_DISPLAY=png:/tmp/x` it must get through all seven steps; `--uninstall` must leave
nothing behind.

`sh pi/tests/tty1.sh` types the one command at a real `tty1`, in an Ubuntu container with systemd,
and checks the screen is up after it and after a reboot. Run it by hand when step 7 or the service
changes.
