---
title: Phone and browser
description: The panel on a phone and on a desktop - the shell, the gestures, the keys, installing it as an app.
---

Both first class. The same pages, the same URLs.

<div class="vd-pair">

![The Screens page on a desktop: the black sidebar with every screen](../../../assets/panel/screens-1440.webp)

![The Screens page on a phone in the night palette: the black dock at the bottom](../../../assets/panel/screens-390-night.webp)

</div>

| | Phone (below 768 px) | Tablet and desktop |
|---|---|---|
| Navigation | A black dock: Screens, Layouts, History, Settings. Tap the current tab to scroll up | A black sidebar: the same four, every screen under Screens; folds to a rail with words |
| Editing a part | A bottom sheet | A centred card from 768 px; the right pane from 1024 px |
| Pickers | A full-height sheet that rides the keyboard | A popover at the field |
| Moving things | Hold 300 ms | Drag 6 px, or Space and the arrows |
| Undo | The toast | The toast, or Cmd Z or Ctrl Z |

Every view and every open sheet has a URL; Back closes the top sheet first. Nothing is cut short
with an ellipsis; names wrap.

## Install it as an app

From the browser's menu, **Add to Home Screen** (iOS) or **Install** (Chrome, Edge). It opens
from the home screen in its own window; the data is always live from the hub, never an old picture.

| The hub's address | What you get |
|---|---|
| `https://` ([reverse proxy](/docs/hub/reverse-proxy/)) | The app opens at once from what it keeps, and a new release shows **A new version is ready**, with Reload |
| Plain `http://` | The same panel, loaded from the hub each time: browsers let a page keep itself only over HTTPS. Chrome and Edge may offer a shortcut instead of **Install** |

## Colours

The panel follows the device's light or dark setting, or **Settings**, **Panel colours**. Light
is the screen's day palette, dark its night palette ([palette](/docs/design/palette/)).
