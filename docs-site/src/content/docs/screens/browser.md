---
title: Browser screen
description: Any screen with a browser is a screen at HUB/display - an iPad, a TV's browser, an old laptop, a phone. Full screen, never asleep, any shape, old TVs included.
---

Open `HUB/display` on any device with a screen and a browser: an iPad, a TV's own browser, an
old laptop, a phone. Scan the QR it shows, or type the code in the panel. No install, no sign-in.

| | |
|---|---|
| Claim | The same claim card as every screen, code and QR, drawn by the hub. [Claim it](/docs/screens/claim/) |
| Pictures | The hub draws each picture at the display's own size and shape; the page asks once a second with the last picture's tag, so an unchanged picture costs nothing |
| Heartbeat | Every 30 seconds, and at once when the screen turns, resizes or goes full screen. It carries what the page measured about the device |
| Hub away | The last picture stays, marked **Offline, showing the last picture** |
| Identity | A key in the browser's storage (a cookie where storage is shut off). Clearing site data makes it a new screen; forget the old one in the panel |
| Forgotten | If the hub forgets it, it starts over with a new key and code |
| Hub upgraded | The page loads the new page by itself within ten minutes |

It is a [picture frame](/docs/screens/picture-frames/): the hub does the drawing, the browser only shows
pictures. That is what lets a ten-year-old TV be a screen.

## Full screen

| Device | What happens |
|---|---|
| A browser that can put a page full screen (Chrome, Edge, Firefox, Samsung Internet, a TV's browser, Safari on an iPad) | The first screen says **Tap for full screen** in a yellow band under the picture. A tap, or OK on a remote, goes full screen. The band does not come back on that device |
| Full screen left (Escape, a swipe) | A small square button in the bottom right corner brings it back |
| A window that already fills the screen (a TV browser's own full screen, F11) | Counted as full screen: no band, no button |
| Safari on an iPhone | A page cannot go full screen there. The band says **Add to Home Screen for full screen** once; a tap closes it. Opened from the home screen the page has no browser bars (iOS keeps its status bar) |

The cursor hides after 3 seconds without moving. While the band shows, the picture sits above it,
a little smaller, so the band never covers the claim card's code or QR.

## Never asleep

| Browser | How the screen stays on |
|---|---|
| With the Screen Wake Lock API (current Chrome, Edge, Safari and Firefox), at an `https://` address | A wake lock, asked for again whenever the page comes back into view |
| Without it, at a plain `http://` address (browsers offer the wake lock on HTTPS only), or when the lock is refused | A tiny muted video (black, 64 by 64 pixels, two seconds, a few kilobytes) kept looping in a corner: a playing video keeps a browser from letting the screen sleep. The hub serves it at `/display/keep-awake.mp4` and `/display/keep-awake.webm` |

Some browsers start either only after a tap: the first tap does both. The page tries again every
15 seconds, and the panel says which way holds the screen on, or that nothing does.

A TV's own power saving (turning off after hours without the remote, often under Eco or General
in its settings) is the TV's, not the browser's: a page cannot stop it. Turn it off on the TV.

## Turned and resized

When the window turns or changes size, the page waits a second for it to settle, then says so in a
heartbeat. The next picture is drawn at the new shape, so it always fills the screen exactly.

| | |
|---|---|
| Picture size | The window in device pixels (CSS pixels times the pixel ratio), at most 1920 by 1200, or 1200 by 1920 upright (the same number of pixels) |
| Upright | Supported for browser screens. The pages lay themselves out at a tall shape as they do at a wide one, with the same checks (no text under 22 units, nothing cut, nothing outside its part); a tall screen shows more space between parts than a wide one |
| Before it is claimed | The page enrols again at the new size and keeps its code, so the claim card turns too |

## What the panel shows

The screen's page has a Display section ([Displays and TVs](/docs/screens/displays-and-tvs/)). For a
browser screen it says, in plain words:

| Line | Example |
|---|---|
| The device | Chrome 38 on webOS TV |
| How it is doing | 1920 x 1080, 60 Hz, 1 picture a second, full screen, kept awake by video |
| Every reading | The browser and its version, the system, the screen and the window in CSS pixels, the pixel ratio, upright or landscape, the refresh rate (measured over two seconds of the browser's animation frames), pictures a second, how long each new picture takes to arrive, the size pictures arrive at, full screen, what keeps it awake, opened from the home screen or in the browser |
| The browser's own words | Its user agent, as sent |

Pictures a second counts the times the picture was brought up to date: an unchanged picture the
hub did not send again counts too, since the screen shows the current one. When nothing keeps the
screen awake, a line in red says so.

## Picture size

A browser screen has **Picture size** where other screens have Mode. No typing:

| Choice | What the hub draws |
|---|---|
| Match the screen (the default) | The window's own pixels |
| 1920 x 1080 | The screen's shape inside 1920 by 1080 (1080 by 1920 upright) |
| 1280 x 720 | The screen's shape inside 1280 by 720 (720 by 1280 upright) |
| Half, for a slow TV | Half the window's pixels each way: a quarter of the work to draw, send and show |

Every choice keeps the screen's shape, so the picture still fills it; the browser scales it. Each
choice in the list says the size it gives on this screen. It applies at once, with Undo. Text size
and edges are set as on every screen.

## TVs and iPads

| Device | Notes |
|---|---|
| LG (webOS) and Samsung (Tizen) TVs | Open the TV's own browser at `HUB/display`. OK on the remote is the tap. A TV browser that already fills the screen shows no band |
| Android TV, Fire TV | A browser from the store; the same page |
| iPad | Safari, then **Tap for full screen**; or Share, Add to Home Screen, and open it from there |
| iPhone | Add to Home Screen, then open it from there |
| An old laptop | Any browser; the band or F11 for full screen. Plugged in: a laptop on battery may sleep on its own terms |

## Old TVs

The page is one small HTML file and one plain script written for browsers as old as Chromium 38
(2014, still in many TVs on screens), and it works in current Safari, Chrome, Firefox and Edge. It is
not built from the panel and never loads the panel's code.

| | |
|---|---|
| Script | ES5 only: no `let`, `const`, arrow functions, classes, template strings, modules or Promises of its own. A test parses it with an ES5-only parser and fails on anything newer |
| Requests | `XMLHttpRequest`; the picture as a blob URL, else as bytes in a `data:` URL |
| Newer APIs | Wake Lock, full screen with every prefix, `requestAnimationFrame`, blob URLs: each tested before use. A test fails on one that is not |
| Pictures | Placed by the script, not by CSS an old browser may lack |

## What was and was not tried

| Tried | Result |
|---|---|
| Chromium 156 (Playwright) against a local hub | Enrol, claim, pictures, a turn to upright, half size, offline and back, forgotten and back, full screen. Kept awake by video: headless Chromium refuses the wake lock |
| WebKit 27.2 (Playwright), as an iPad at 2x | The same. This WebKit build has no full-screen API, so it showed the Add to Home Screen band; the video held the screen before the tap, the wake lock after it |
| Firefox 157 (Playwright) | The same, with full screen and the wake lock |
| Google Chrome 43 (2015) in a container | Enrol, claim card, claim, pictures, full screen through the prefixed API, kept awake by video, turned upright |

Not tried: a real TV, a real iPad or iPhone, Chromium 38 itself (the oldest Chrome found that runs
was 43), and whether a playing video keeps every TV's browser from dimming the screen.
