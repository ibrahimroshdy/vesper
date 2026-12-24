---
title: Browser screen
description: Use an iPad, a tablet, a smart TV or any web browser as a full-screen dashboard with nothing to install. Keeps the display awake.
---

Open `HUB/display` on any device with a browser: an iPad, a TV's own browser, an old laptop, a
phone. `HUB` is your hub's address, such as `http://192.168.1.10:7900`. Then scan the QR it shows, or
type the code in the panel. There is nothing to install and no sign-in.

| | |
|---|---|
| Claim | The same claim card as on every screen, drawn by the hub. [Claim it](/docs/screens/claim/) |
| Pictures | The hub draws each picture at the display's own size and shape. The browser asks for one every second, and an unchanged picture is not sent again |
| Heartbeat | The browser tells the hub how it is doing every 30 seconds, and at once when it turns, changes size or goes full screen |
| When the hub is away | The last picture stays, marked **Offline, showing the last picture** |
| Identity | A key in the browser's storage (a cookie where storage is shut off). If you clear the site's data, it becomes a new screen; forget the old one in the panel |
| Forgotten | After **Forget screen** in the panel, it starts over with a new key and a new code |
| After a hub upgrade | It reloads itself within ten minutes |

It works as a [picture frame](/docs/screens/picture-frames/) does: the hub draws, and the browser only
shows pictures. That is why a ten-year-old TV can be a screen.

## Full screen

| Device | What happens |
|---|---|
| A browser that can go full screen (Chrome, Edge, Firefox, Samsung Internet, a TV's browser, Safari on an iPad) | A yellow band under the first picture says **Tap for full screen**. A tap, or OK on a remote, goes full screen. The band does not come back on that device |
| After you leave full screen (Escape, a swipe) | A small square button in the bottom right corner brings it back |
| A window that already fills the display (a TV browser's own full screen, F11) | Counts as full screen: no band, no button |
| Safari on an iPhone | A web page cannot go full screen there. The band says **Add to Home Screen for full screen** once, and a tap closes it. Opened from the home screen, it has no browser bars (iOS keeps its status bar) |

The mouse pointer hides after 3 seconds without moving. While the band shows, the picture sits above
it, a little smaller, so the band never covers the claim card's code or QR.

## Never asleep

| Browser | How the display stays on |
|---|---|
| With the Screen Wake Lock API (current Chrome, Edge, Safari and Firefox), at an `https://` address | A wake lock, asked for again whenever the browser tab comes back into view |
| Without it, at a plain `http://` address (browsers offer the wake lock on HTTPS only), or when the lock is refused | A tiny muted video (black, 64 by 64 pixels, two seconds, a few kilobytes) kept looping in a corner: a playing video keeps a browser from letting the display sleep. The hub serves it at `/display/keep-awake.mp4` and `/display/keep-awake.webm` |

Some browsers allow either one only after a tap; the first tap, for full screen, is enough. Vesper
tries again every 15 seconds. The panel says which of the two keeps the display on, or that nothing
does.

Many TVs turn themselves off after hours without the remote. A web page cannot stop that. Turn it off
on the TV, often under Eco or General in its settings.

## Turned and resized

When the window turns or changes size, the browser waits a second for it to settle, then tells the
hub. The next picture is drawn at the new shape, so it always fills the display exactly.

| | |
|---|---|
| Picture size | The window in device pixels (CSS pixels times the pixel ratio), at most 1920 by 1200, or 1200 by 1920 upright (the same number of pixels) |
| Upright | Browser screens can stand upright. The pages fit a tall shape as they fit a wide one, with the same checks: no text under 22 units, nothing cut, nothing outside its part. A tall screen has more space between the parts |
| Before it is claimed | The claim card turns too, and the code stays the same |

## What the panel shows

The screen's page in the panel has a **Display** section ([displays and
TVs](/docs/screens/displays-and-tvs/)). For a browser screen it says, in plain words:

| Line | Example |
|---|---|
| The device | Chrome 38 on webOS TV |
| How it is doing | 1920 x 1080, 60 Hz, 1 picture a second, full screen, kept awake by video |
| Every reading | The browser and its version, the system, the display and the window in CSS pixels, the pixel ratio, upright or landscape, the refresh rate (measured over two seconds of the browser's animation frames), pictures a second, how long each new picture takes to arrive, the size pictures arrive at, full screen or not, what keeps it awake, and whether it was opened from the home screen or in the browser |
| The browser's own words | Its user agent, as sent |

"Pictures a second" also counts a picture the hub did not send again because nothing had changed: the
screen still shows the current one. When nothing keeps the display awake, a line in red says so.

## Picture size

A browser screen has **Picture size** where other screens have **Mode**:

| Choice | What the hub draws |
|---|---|
| Match the screen (the default) | The window's own pixels |
| 1920 x 1080 | The window's shape, fitted inside 1920 by 1080 (1080 by 1920 upright) |
| 1280 x 720 | The window's shape, fitted inside 1280 by 720 (720 by 1280 upright) |
| Half, for a slow TV | Half the window's pixels each way: a quarter of the work to draw, send and show |

Every choice keeps the window's shape, so the picture still fills it; the browser scales it up. Each
choice in the list says the size it gives on this screen. It applies at once, with **Undo**. Text size
and edges are set as on every other screen.

## TVs and iPads

| Device | Notes |
|---|---|
| LG (webOS) and Samsung (Tizen) TVs | Open `HUB/display` in the TV's own browser. OK on the remote is the tap. A TV browser that already fills the display shows no band |
| Android TV, Fire TV | Install a browser from the TV's app store, then open the same address |
| iPad | Safari, then **Tap for full screen**; or Share, Add to Home Screen, and open it from there |
| iPhone | Add to Home Screen, then open it from there |
| An old laptop | Any browser; the band or F11 for full screen. Plugged in: a laptop on battery may sleep on its own terms |

## Old TVs

`/display` is one small HTML file and one plain script. They are written for browsers as old as
Chromium 38 (2014, still in many TVs), and work in current Safari, Chrome, Firefox and Edge too. They
are not part of the panel and never load its code.

| | |
|---|---|
| Script | ES5 only: no `let`, `const`, arrow functions, classes, template strings, modules or Promises of its own. A test parses it with an ES5-only parser and fails on anything newer |
| Requests | `XMLHttpRequest`; the picture as a blob URL, else as bytes in a `data:` URL |
| Newer APIs | Wake Lock, full screen with every prefix, `requestAnimationFrame`, blob URLs: the script checks that each is there before using it. A test fails when one is used without the check |
| Pictures | Placed by the script, as an old browser may lack the CSS |

## What was and was not tried

| Tried | Result |
|---|---|
| Chromium 156 (Playwright) against a local hub | Enrol, claim, pictures, a turn to upright, half size, offline and back, forgotten and back, full screen. Kept awake by video: headless Chromium refuses the wake lock |
| WebKit 27.2 (Playwright), as an iPad at 2x | The same. This WebKit build has no full-screen API, so it showed the Add to Home Screen band; the video held the screen before the tap, the wake lock after it |
| Firefox 157 (Playwright) | The same, with full screen and the wake lock |
| Google Chrome 43 (2015) in a container | Enrol, claim, pictures, full screen through the prefixed API, kept awake by video, turned upright |

Not tried: a real TV, a real iPad or iPhone, and Chromium 38 itself (43 was the oldest Chrome found
that still runs). Whether a playing video keeps every TV's browser from dimming the display is not
known either.
