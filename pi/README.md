# Screens that install

`install.sh` turns a Linux device with a display into a Vesper screen. Each hub serves it with its own
address filled in:

```sh
curl -fsSL http://192.168.1.10:7900/install | sudo sh
```

How to use it is in the documentation:

| | |
|---|---|
| [Raspberry Pi](https://ibrahimroshdy.com/vesper/screens/raspberry-pi/) | From a blank SD card to a screen |
| [VM or laptop](https://ibrahimroshdy.com/vesper/screens/vm-or-laptop/) | Any other 64-bit Linux with a display |
| [The installer](https://ibrahimroshdy.com/vesper/screens/install/) | Its seven steps, its options, what it leaves behind, how to uninstall |
| [Troubleshooting](https://ibrahimroshdy.com/vesper/screens/troubleshooting/) | What each message means |

## Tests

`sh pi/tests/run.sh` lints `install.sh` with shellcheck and runs it in a Debian container against
a fake hub (Docker and python3 needed). With no display it must stop at step 1; with
`VESPER_TEST_DISPLAY=png:/tmp/x` it must get through all seven steps; `--uninstall` must leave
nothing behind.

`sh pi/tests/tty1.sh` types the one command at a real `tty1`, in an Ubuntu container with systemd,
and checks the screen is up after it and after a reboot. Run it by hand when step 7 or the service
changes.
