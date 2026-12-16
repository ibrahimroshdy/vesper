---
title: Choose a wall
description: A drawing wall or a browser wall - what each needs, what each does when the hub is away, and which to pick.
---

Any screen can be a wall. There are two kinds, and both are claimed and edited the same way.

| | Drawing wall | Browser wall |
|---|---|---|
| What it is | `vesper kiosk`, the wall program, drawing straight to the screen | A browser at `HUB/display`, showing pictures the hub draws for it |
| Devices | Linux with systemd and a screen: a Raspberry Pi with a 64-bit OS, a VM with a display device, an old laptop | Anything with a browser: an iPad, a TV's own browser, a phone, a laptop, a desktop |
| Set up | One command, `curl -fsSL HUB/install \| sudo sh` ([installer](/docs/walls/install/)) | Open `HUB/display`, tap once for full screen ([browser wall](/docs/walls/browser/)) |
| Who draws | The device: every second, the seconds and the slides | The hub, a picture a second; the browser only shows it |
| Hub away | Keeps drawing from its own copy of the layout and data; the clock, the sun, the moon and the map are its own maths. OFFLINE after 45 seconds | Keeps its last picture, marked offline |
| Reboot with the hub away | Starts from its own copy | Starts over when the hub is back |
| Updates | Itself, from the hub, within ten minutes of a hub upgrade | The page reloads itself within ten minutes |
| Upright (portrait) | Not yet: upside down only | Yes, at the window's shape |
| Memory | About 37 MB on a Pi 3 | The browser's |

## Which one

| You have | Pick |
|---|---|
| A tablet, a TV with a browser, a spare phone | A browser wall: nothing to install |
| A screen for the wall and nothing to drive it | A Raspberry Pi as a drawing wall ([Raspberry Pi](/docs/walls/raspberry-pi/)) |
| An old laptop | Either: Linux and the installer for a drawing wall ([VM or laptop](/docs/walls/vm-or-laptop/)), or any browser |
| A screen that must keep going when the hub or the network is down | A drawing wall |
| macOS or Windows | A browser wall: the wall program is for Linux |

A wall is never a server: it needs only to reach the hub, plain HTTP on your network
([reverse proxy](/docs/hub/reverse-proxy/#why-walls-skip-the-proxy)). Its key can read its own
layout and data and send a heartbeat, nothing else.

Later, frame walls on e-paper are planned on the same protocol as the browser wall
([frame walls](/docs/walls/frame-walls/), [not built yet](/docs/project/not-built/)).
