---
title: One screen's page
description: Watch one screen live and control it. What it shows next, Identify, day or night colours, display settings, renaming and forgetting it.
---

`/screens/<name>` in the panel shows one screen, live.

<div class="vd-pair">

![A screen's page on a desktop: the live mirror with the page on now and its seconds left, the pages up next, Identify, Sun and Edit Living room, and the last heartbeat](../../../assets/panel/screen-1440.webp)

![A screen's page on a phone](../../../assets/panel/screen-390.webp)

</div>

| Part | What it says or does |
|---|---|
| Mirror | A picture of what the screen shows now, at its own shape, renewed once a second while you look at it. Tap it to see it full screen (`/screens/<name>/mirror`) |
| Status line | Online or Offline, the page on now and its seconds left, the screen's version, its size in pixels and its network address |
| Up next | The pages of the rotation as small pictures, the one on now marked. Pages with nothing to show yet are left out, as they are on the screen |
| **Identify** | The screen shows its name full screen for ten seconds. When it is offline it cannot, and the panel says so |
| **Sun** | The colours: follow the sun, or stay on day, night or deep. This is the layout's theme, so it changes every screen on that layout; the panel says how many |
| **Edit** and the layout's name | Opens its [layout](/docs/panel/layouts/) |
| Heartbeat | When the hub last heard from it, which page it was on, and whether it shows the layout's latest change ("Showing the latest change"). A screen follows a change within ten seconds; if it has not after a minute, this says **Not showing the latest change yet**, in red. The hub draws for a browser screen, so that is always up to date. An offline screen says since when, and that it takes the latest change when it is back |
| Display | What the screen detected, its mode, upside down, text size, and **Fit edges** for a TV that crops the edges ([Displays and TVs](/docs/screens/displays-and-tvs/)). A browser screen says what the device is and how it is doing, lists every reading, and has Picture size instead of Mode ([browser screen](/docs/screens/browser/#what-the-panel-shows)) |
| Menu | Rename, change layout, duplicate its layout (when it is shared), **Forget screen** |

![A screen's page on a desktop in the night palette](../../../assets/panel/screen-1440-night.webp)
