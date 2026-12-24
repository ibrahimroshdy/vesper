---
title: The panel on a phone and a computer
description: Use the Vesper panel on a phone, tablet or computer. Navigation, touch gestures, keyboard shortcuts, and installing it as an app.
---

The panel has the same pages and the same addresses on a phone and on a computer.

<div class="vd-pair">

![The Screens page on a desktop: the black sidebar with every screen](../../../assets/panel/screens-1440.webp)

![The Screens page on a phone in the night palette: the black dock at the bottom](../../../assets/panel/screens-390-night.webp)

</div>

| | Phone (below 768 px) | Tablet and desktop |
|---|---|---|
| Navigation | A black bar at the bottom: Screens, Layouts, History, Settings. Tap the one you are on to scroll up | A black sidebar with the same four, and every screen under Screens. It folds to a narrow bar |
| Editing a part | A bottom sheet | A centred card from 768 px; the right pane from 1024 px |
| Pickers | A full-height sheet that stays above the keyboard | A small window next to the field |
| Moving things | Hold for 300 ms, then drag | Drag with the mouse (6 px), or use Space and the arrow keys |
| Undo | **Undo** in the note after a change | The same, or Cmd Z or Ctrl Z |

Every view and every open sheet has its own address, and Back closes the top sheet first. Long names
wrap; nothing is cut short.

## Install it as an app

In the browser's menu, choose **Add to Home Screen** (iOS) or **Install** (Chrome, Edge). The panel
then opens from the home screen in a window of its own. Its data is always live from the hub.

| The hub's address | What you get |
|---|---|
| `https://` ([reverse proxy](/docs/hub/reverse-proxy/)) | The app is kept on the device, so it opens at once. After a hub upgrade it says **A new version is ready**, with **Reload** |
| Plain `http://` | The same panel, loaded from the hub each time, because browsers keep an app on the device only over HTTPS. Chrome and Edge may offer a shortcut instead of **Install** |

## Colours

The panel follows the device's light or dark setting, or what you pick in **Settings**, **Panel
colours**. Light is the day palette of the screens, and dark their night palette
([palette](/docs/design/palette/)).
