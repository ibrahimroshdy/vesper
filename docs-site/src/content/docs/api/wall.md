---
title: Wall routes
description: What a wall says to the hub - enrol, its state, the heartbeat, its frame.
---

A wall proves itself with its key: 32 random bytes, base64url, made by the wall on first start
and sent as `Authorization: Bearer <key>`. The hub keeps only its hash. A key can read its own
layout, read data and send a heartbeat; nothing else.

| Method | Path | Body | Answers |
|---|---|---|---|
| POST | `/api/v1/enrol` | `{ key, profile, version, suggestedName?, display? }` | `{ code, panelUrl?, zone }` to show while waiting (`panelUrl` is the panel's address, for the claim card's QR; `zone` the hub's home time zone, for its clock), or `{ claimed: true }` when the key is already a wall's |
| GET | `/api/v1/wall` | | `{ wall, layout, rev, identifyUntil?, displaySettings, calibrateUntil? }`; 403 `{ state: "pending", code, panelUrl?, zone }` until claimed; 401 for a key the hub forgot (enrol again) |
| POST | `/api/v1/wall/heartbeat` | `{ version, screen, screenSince?, rev, width, height, uptimeSecs, display? }` | 204. Every 30 seconds, and at once after the wall changed its mode (a browser wall: after it turned, resized or went full screen) or got a new revision of its layout |
| GET | `/api/v1/wall/frame` | | A frame wall's picture: PNG at the size it last reported (its `display.mode`, else its heartbeat's size, else its profile), at the owner's picture size, at most 1920 by 1200 (1200 by 1920 upright), in its profile's depth, with an `ETag`; 304 when unchanged ([frame walls](/docs/walls/frame-walls/)) |
| GET | `/api/v1/wall/photo` | query `visit` (the rotation slot; absent for a screen held still), `w`, `h` (its photo field in pixels, at least 16 each; a field over 3840 a side or 3840 by 2160 in all is brought within them, keeping its shape) | The [photo](/docs/feeds/photos/) for that turn as a JPEG at that size, with an `ETag` (304 for the same again), `Cache-Control: no-cache` and `X-Vesper-Photo-Taken: YYYY-MM-DD` when the day is known. 204 when there is no photo to show now, 404 when the hub has no photo sources, 422 for a side under 16 |
| GET | `/api/v1/widgets` | | The data its layout needs, and its `messages` every time (empty too): `{ items: [{ id, text, title?, since, until }], heldSecs, heldSince? }`, the [messages](/docs/hub/messages/) up for it and how long its rotation has stood still under them |

`profile` is `{ width, height, depth, refreshSecs, animated }`. `display` is what the wall read
about its screen: `{ kind, connector?, mode, preferred?, modes, sizeMm?, pixelRatio?, fallback?,
browser? }`, each mode `{ width, height, refreshHz }` ([screens and TVs](/docs/walls/screens-and-tvs/)).
`displaySettings` is how to drive it: `{ mode, rotate, edges, textScale, renderSize? }`;
`renderSize` (`match`, `half`, `1280x720` or `1920x1080`, left out at `match`) is a browser
wall's picture size.

`browser` is what the [browser wall](/docs/walls/browser/)'s page measured, every field optional,
so an older wall still reads: `{ name, version, os, userAgent, screen?, window?, orientation?,
refreshHz?, fps?, frameMs?, frame?, fullscreen, canFullscreen, wake, installed }`. `screen`,
`window` and `frame` are `{ width, height }` (CSS pixels, but `frame` in the picture's own);
`orientation` is `landscape` or `portrait`; `wake` is `wake-lock`, `video` or `none`. The hub cuts
the words short (the user agent at 400 characters) and drops a reading out of any real range.

## A browser wall's loop

| Every | Call |
|---|---|
| Start, once | `POST /api/v1/enrol` with its key, profile and display (a new key first time) |
| 1 second | `GET /api/v1/wall/frame` with `If-None-Match` |
| 5 seconds while waiting, 30 once claimed | `GET /api/v1/wall` |
| 30 seconds, and at once on a turn, a resize or full screen | `POST /api/v1/wall/heartbeat` |
| A turn or resize while waiting | `POST /api/v1/enrol` again: the same code, the claim card at the new shape |
| 10 minutes | `GET /api/v1/health`: a new version loads the new page |
| A 401 | A new key, and enrol again |

## A drawing wall's loop

| Every | Call |
|---|---|
| Start, once | `POST /api/v1/enrol` (a new key first time) |
| 10 seconds | `GET /api/v1/wall`, `GET /api/v1/widgets` |
| A quarter second, while its rotation shows a photo screen | `GET /api/v1/wall/photo` for the photo drawn now and the next one, until it has them; a 204 or an error is asked again 15 seconds later. It holds those two at most |
| 1 second, while `calibrateUntil` lasts | The same, so the panel's changes show at once |
| 30 seconds | `POST /api/v1/wall/heartbeat` |
| 10 minutes | `GET /kiosk/vesper.sha256?arch=`, the update check (systemd, not the program) |

No answer for 45 seconds: the top bar says OFFLINE, and the last layout and data stay on screen.
