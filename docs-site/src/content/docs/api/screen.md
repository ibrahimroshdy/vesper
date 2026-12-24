---
title: Screen routes
description: What a screen says to the hub - enrol, its state, the heartbeat, its frame.
---

A screen proves itself with its key: 32 random bytes, base64url, made by the screen on first start
and sent as `Authorization: Bearer <key>`. The hub keeps only its hash. A key can read its own
layout, read data and send a heartbeat; nothing else.

| Method | Path | Body | Answers |
|---|---|---|---|
| POST | `/api/v1/enrol` | `{ key, profile, version, suggestedName?, display? }` | `{ code, panelUrl?, zone }` to show while waiting (`panelUrl` is the panel's address, for the claim card's QR; `zone` the hub's home time zone, for its clock), or `{ claimed: true }` when the key is already a screen's |
| GET | `/api/v1/screen` | | `{ screen, layout, rev, identifyUntil?, displaySettings, calibrateUntil? }`; 403 `{ state: "pending", code, panelUrl?, zone }` until claimed; 401 for a key the hub forgot (enrol again) |
| POST | `/api/v1/screen/heartbeat` | `{ version, page, pageSince?, rev, width, height, uptimeSecs, display? }` | 204. Every 30 seconds, and at once after the screen changed its mode (a browser screen: after it turned, resized or went full screen) or got a new revision of its layout |
| GET | `/api/v1/screen/frame` | | A picture frame's picture: PNG at the size it last reported (its `display.mode`, else its heartbeat's size, else its profile), at the owner's picture size, at most 1920 by 1200 (1200 by 1920 upright), in its profile's depth, with an `ETag`; 304 when unchanged ([picture frames](/docs/screens/picture-frames/)) |
| GET | `/api/v1/screen/photo` | query `visit` (the rotation slot; absent for a page held still), `w`, `h` (its photo field in pixels, at least 16 each; a field over 3840 a side or 3840 by 2160 in all is brought within them, keeping its shape) | The [photo](/docs/feeds/photos/) for that turn as a JPEG at that size, with an `ETag` (304 for the same again), `Cache-Control: no-cache` and `X-Vesper-Photo-Taken: YYYY-MM-DD` when the day is known. 204 when there is no photo to show now, 404 when the hub has no photo sources, 422 for a side under 16 |
| GET | `/api/v1/widgets` | | The data its layout needs, and its `messages` every time (empty too): `{ items: [{ id, text, title?, since, until }], heldSecs, heldSince? }`, the [messages](/docs/hub/messages/) up for it and how long its rotation has stood still under them |

`profile` is `{ width, height, depth, refreshSecs, animated }`. `display` is what the screen read
about its screen: `{ kind, connector?, mode, preferred?, modes, sizeMm?, pixelRatio?, fallback?,
browser? }`, each mode `{ width, height, refreshHz }` ([Displays and TVs](/docs/screens/displays-and-tvs/)).
`displaySettings` is how to drive it: `{ mode, rotate, edges, textScale, renderSize? }`;
`renderSize` (`match`, `half`, `1280x720` or `1920x1080`, left out at `match`) is a browser
screen's picture size.

`browser` is what the [browser screen](/docs/screens/browser/)'s page measured, every field optional,
so an older screen still reads: `{ name, version, os, userAgent, page?, window?, orientation?,
refreshHz?, fps?, frameMs?, frame?, fullscreen, canFullscreen, wake, installed }`. `page`,
`window` and `frame` are `{ width, height }` (CSS pixels, but `frame` in the picture's own);
`orientation` is `landscape` or `portrait`; `wake` is `wake-lock`, `video` or `none`. The hub cuts
the words short (the user agent at 400 characters) and drops a reading out of any real range.

## A browser screen's loop

| Every | Call |
|---|---|
| Start, once | `POST /api/v1/enrol` with its key, profile and display (a new key first time) |
| 1 second | `GET /api/v1/screen/frame` with `If-None-Match` |
| 5 seconds while waiting, 30 once claimed | `GET /api/v1/screen` |
| 30 seconds, and at once on a turn, a resize or full screen | `POST /api/v1/screen/heartbeat` |
| A turn or resize while waiting | `POST /api/v1/enrol` again: the same code, the claim card at the new shape |
| 10 minutes | `GET /api/v1/health`: a new version loads the new page |
| A 401 | A new key, and enrol again |

## A installed screen's loop

| Every | Call |
|---|---|
| Start, once | `POST /api/v1/enrol` (a new key first time) |
| 10 seconds | `GET /api/v1/screen`, `GET /api/v1/widgets` |
| A quarter second, while its rotation shows a photo page | `GET /api/v1/screen/photo` for the photo drawn now and the next one, until it has them; a 204 or an error is asked again 15 seconds later. It holds those two at most |
| 1 second, while `calibrateUntil` lasts | The same, so the panel's changes show at once |
| 30 seconds | `POST /api/v1/screen/heartbeat` |
| 10 minutes | `GET /kiosk/vesper.sha256?arch=`, the update check (systemd, not the program) |

No answer for 45 seconds: the top bar says OFFLINE, and the last layout and data stay on screen.
