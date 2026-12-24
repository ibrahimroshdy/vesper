---
title: Two apps
description: The panel and the /display page are two installable web apps - which is which, and where to install each.
---

The hub serves two web apps, each installable from a browser. Install the panel where you change
things, and the screen app on a device that is a screen.

| | The panel | The screen app |
|---|---|---|
| Name on the home screen | Vesper | Vesper |
| Its full name | Vesper | Vesper screen |
| Opens at | `/screens` | `/display` |
| Covers | The whole hub, `/` | `/display` only |
| Shows | Standalone, an app window | Full screen, any orientation |
| Install it on | Your phone, your laptop | The tablet, phone or TV browser that is the screen |
| Signed in | Yes, with the password | Never: the screen's key is in that browser |

The panel's manifest is `web/public/manifest.webmanifest`; the screen app's is the hub's own
`/display/manifest.webmanifest` (`crates/vesper-server/src/display_page/`). Both say `Vesper` under
the icon: name the one on the screen's device something else if both live on one phone.

## The panel

From the browser's menu, **Add to Home Screen** (iOS) or **Install** (Chrome, Edge). It opens from
the home screen in its own window; the data is always live from the hub. Over HTTPS it also keeps
itself on the device, so it opens at once, and a new release shows **A new version is ready**, with
Reload ([phone and browser](/docs/panel/phone-and-browser/#install-it-as-an-app)).

## The screen app

On the screen's device, open `HUB/display`, then add it to the home screen. Opened from there it has
no browser bars. On an iPhone that is the only way to fill the screen, since Safari on an iPhone
cannot put a page full screen (iOS keeps its status bar); on an iPad, Safari's **Tap for full
page** works too ([browser screen](/docs/screens/browser/#full-screen)).

The screen's identity is a key kept in that browser's storage: clear the site's data and it becomes a
new screen, waiting to be claimed. Forget the old one in the panel.

Not verified on a real iPad, iPhone or TV: the full screen and home screen behaviour above was
tried in Playwright's WebKit, Chromium and Firefox and in an old Chrome in a container.
