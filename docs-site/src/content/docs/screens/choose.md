---
title: Choose a screen
description: Turn a Raspberry Pi, an old laptop, a tablet, a TV or any web browser into a dashboard screen. The two kinds, and which to pick.
---

Any device with a display can be a screen. There are two kinds. You claim and edit both the same way.

| | Installed screen | Browser screen |
|---|---|---|
| What it is | The screen program, `vesper kiosk`, drawing straight to the display | A web browser at `HUB/display`, showing pictures the hub draws for it |
| Devices | Linux with systemd and a display: a Raspberry Pi with a 64-bit OS, a VM with a display device, an old laptop | Anything with a browser: an iPad, a TV's own browser, a phone, a laptop, a desktop |
| Set up | One command, `curl -fsSL HUB/install \| sudo sh` ([installer](/docs/screens/install/)) | Open `HUB/display`, tap once for full screen ([browser screen](/docs/screens/browser/)) |
| Who draws | The device itself: the seconds tick, the pages slide | The hub, a picture a second; the browser only shows it |
| When the hub is away | Keeps drawing from its own copy of the layout and data. It works out the clock, the sun, the moon and the map itself. It says OFFLINE after 45 seconds | Keeps its last picture, marked offline |
| Restarted while the hub is away | Starts from its own copy | Starts again when the hub is back |
| Updates | Updates itself from the hub, within ten minutes of a hub upgrade | The web page reloads itself, within ten minutes too |
| Upright (portrait) | Not yet; it can only be turned upside down | Yes, at the window's shape |
| Memory | About 37 MB on a Pi 3 | The browser's |

## Which one

| You have | Pick |
|---|---|
| A tablet, a TV with a browser, a spare phone | A browser screen: nothing to install |
| A monitor or a TV with nothing to drive it | A Raspberry Pi, as an installed screen ([Raspberry Pi](/docs/screens/raspberry-pi/)) |
| An old laptop | Either: Linux and the installer for an installed screen ([VM or laptop](/docs/screens/vm-or-laptop/)), or any browser |
| A screen that must keep going when the hub or the network is down | An installed screen |
| macOS or Windows | A browser screen: the screen program is for Linux |

A screen is never a server. It needs only to reach the hub, over plain HTTP on your network
([reverse proxy](/docs/hub/reverse-proxy/#why-screens-skip-the-proxy)). Its key can read its own
layout and data and tell the hub it is there, and nothing else.

E-paper [picture frames](/docs/screens/picture-frames/) are planned, on the same protocol as the
browser screen ([not built yet](/docs/project/not-built/)).
