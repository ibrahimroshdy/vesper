# Add a wall

A wall is any screen that shows Vesper. The hub (the Vesper server) decides what each wall shows;
a wall only draws it. Walls are never cluster nodes.

You need the hub's wall address, `http://<hub>:<port>` (the homelab's is on the LAN, plain HTTP).
Below it is written `HUB`.

## A Raspberry Pi

1. Open Raspberry Pi Imager. Choose your Pi, then **Raspberry Pi OS Lite (64-bit)**.
2. Choose the SD card, then Next, then **Edit settings**:
   - Set the **hostname** (for example `kitchen-wall`).
   - Set a username and password.
   - Set **Wi-Fi** (or skip it if the Pi will use Ethernet).
   - On the Services tab, turn on **Enable SSH**.
3. Write the card, put it in the Pi, connect the monitor and power, and wait about two minutes.
4. From your computer: `ssh <user>@kitchen-wall.local`
5. Run the one command:

   ```sh
   curl -fsSL HUB/install | sudo sh
   ```

   To suggest a name for the wall: `curl -fsSL HUB/install | sudo sh -s -- --name "Kitchen"`
6. The installer prints seven steps, then the screen shows a **claim code**. Open the panel,
   **Walls**, **Claim**, and type the code. The wall switches to its layout within seconds.

Nothing reboots. Running the command again repairs or updates the wall.

## A VM or an old laptop with a screen

The same command, on any Debian or Ubuntu style Linux (x86_64 or aarch64) with systemd and a
screen attached to the machine itself:

```sh
curl -fsSL HUB/install | sudo sh
```

The wall takes over the first console (`tty1`), so the login prompt on that screen goes away.
Keep an SSH session open to get in. A VM needs a virtual display device (a graphics adapter that
shows up as `/dev/dri/card0`, for example virtio-gpu); a VM with no display has nothing to draw on.

## A browser as a wall

No install. On any device with a browser, open `HUB/display`. It shows a claim code the same way;
claim it in the panel. Good for a tablet or a TV browser. It keeps its identity in that browser,
so clearing site data makes it a new wall.

## Updates

The installer sets a timer that, every 10 minutes, asks the hub for the checksum of its wall
program. When it differs, the wall downloads the new one, checks it, swaps it in and restarts
(a few seconds of black). If the new program does not stay up, the previous one is put back.

```sh
systemctl list-timers vesper-wall-update.timer
sudo vesper-wall-update            # check now
```

## Uninstall

```sh
curl -fsSL HUB/install | sudo sh -s -- --uninstall
```

or, if you saved the script, `sudo sh install.sh --uninstall`. This stops the wall, removes its
program, units, key, folder and user, and gives the login prompt on `tty1` back. Then open the
panel, **Walls**, and forget the wall so its entry goes away.

## Troubleshooting

| What you see | What it means | What to do |
|---|---|---|
| `no display was found` | No `/dev/dri/card*` and no `/dev/fb0`. | Plug in the screen before boot and reboot. On a VM, add a graphics device. Or use the browser wall. |
| `the hub ... did not answer` | The device can not reach the hub. | `curl HUB/api/v1/health` from the device. Check the address, the Wi-Fi, and that the hub is up. |
| `does not match the hub's checksum` | A damaged download. | Run the command again. |
| `does not run on this device` | The hub has no build for this device. | Check `uname -m` is `aarch64` or `x86_64`, and the hub runs the latest release. |
| The screen is black and the log says `set_crtc` or `DRM master` | The display refused a non-root program. | The installer already retries once as root. If it still fails: `journalctl -u vesper-wall -n 30`. To do it by hand, set `User=root` in `/etc/systemd/system/vesper-wall.service`, then `sudo systemctl daemon-reload && sudo systemctl restart vesper-wall`. |
| The login prompt keeps coming back | `getty@tty1` was started again. | `sudo systemctl disable --now getty@tty1`, then `sudo systemctl restart vesper-wall`. |
| The code never appears, the screen shows OFFLINE | The wall can not reach the hub. | Same as "did not answer". The wall keeps showing its last layout and recovers by itself. |

Useful commands:

```sh
systemctl is-active vesper-wall
journalctl -u vesper-wall -n 30 --no-pager
vesper version
```

## Tests

`sh pi/tests/run.sh` lints `install.sh` with shellcheck and runs it in a Debian container against
a fake hub (Docker and python3 needed). With no display it must stop at step 1; with
`VESPER_TEST_DISPLAY=png:/tmp/x` it must get through all seven steps; `--uninstall` must leave
nothing behind.

