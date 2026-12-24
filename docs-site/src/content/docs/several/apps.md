---
title: The panel app and the screen app
description: Install Vesper from the browser. The panel as an app on your phone or laptop, and the full-screen app on a tablet that shows your dashboard.
---

The hub serves two web apps, and you can install each from a browser. Install the panel on the device
you change things from, and the screen app on a device that is a screen.

| | The panel | The screen app |
|---|---|---|
| Name on the home screen | Vesper | Vesper |
| Its full name | Vesper | Vesper screen |
| Opens at | `/screens` | `/display` |
| Covers | Everything on the hub, `/` | `/display` only |
| Opens as | An app window of its own | Full screen, upright or landscape |
| Install it on | Your phone, your laptop | The tablet, phone or TV browser that is the screen |
| Signed in | Yes, with the password | Never. The screen's own key is kept in that browser |

The panel's manifest is `web/public/manifest.webmanifest`; the screen app's is the hub's own
`/display/manifest.webmanifest` (`crates/vesper-server/src/display_page/`). Both say `Vesper` under
the icon. If you install both on one phone, give one of them another name.

## The panel

In the browser's menu, choose **Add to Home Screen** (iOS) or **Install** (Chrome, Edge). The panel
then opens from the home screen in a window of its own, and its data is always live from the hub. Over
HTTPS the app is also kept on the device, so it opens at once, and after a hub upgrade it says **A new
version is ready**, with **Reload** ([phone and
browser](/docs/panel/phone-and-browser/#install-it-as-an-app)).

## The screen app

On the device that is the screen, open `HUB/display`, then add it to the home screen. Opened from
there it has no browser bars. On an iPhone that is the only way to fill the display, because Safari
cannot put a web page full screen there (iOS keeps its status bar). On an iPad, **Tap for full screen**
in Safari works too ([browser screen](/docs/screens/browser/#full-screen)).

The screen's identity is a key kept in that browser's storage. If you clear the site's data, it becomes
a new screen, waiting to be claimed; forget the old one in the panel.

None of this has been verified on a real iPad, iPhone or TV. Full screen and the home screen were tried
in Playwright's WebKit, Chromium and Firefox, and in an old Chrome in a container.
