---
title: Screen API
description: The HTTP API a screen uses to talk to the Vesper hub. Enrolment, layout, heartbeat, pictures and photos, for writing your own client.
---

A screen proves who it is with its key: 32 random bytes, base64url, which the screen makes when it first
starts and sends as `Authorization: Bearer <key>`. The hub keeps only the key's hash. With its key a
screen can read its own layout and data and send a heartbeat, and nothing else.

| Method | Path | Body | Answers |
|---|---|---|---|
| POST | `/api/v1/enrol` | `{ key, profile, version, suggestedName?, display? }` | `{ code, panelUrl?, zone }`, to show while waiting, or `{ claimed: true }` when the key already belongs to a screen. `panelUrl` is the panel's address, for the QR on the claim card; `zone` is the hub's home time zone, for its clock |
| GET | `/api/v1/screen` | | `{ screen, layout, rev, identifyUntil?, displaySettings, calibrateUntil? }`; 403 `{ state: "pending", code, panelUrl?, zone }` until it is claimed; 401 for a key the hub no longer knows (enrol again) |
| POST | `/api/v1/screen/heartbeat` | `{ version, page, pageSince?, rev, width, height, uptimeSecs, display? }` | 204. Send it every 30 seconds, and at once when the display's mode changed or a new revision of the layout arrived. A browser screen also sends it at once when it turned, changed size or went full screen |
| GET | `/api/v1/screen/frame` | | The finished picture, for a browser screen or a picture frame, as a PNG with an `ETag`; 304 when it has not changed. Its size is the one last reported (`display.mode`, else the heartbeat's size, else the profile's), or the picture size chosen in the panel, and at most 1920 by 1200 (1200 by 1920 upright). Its colours are the profile's `depth` ([picture frames](/docs/screens/picture-frames/)) |
| GET | `/api/v1/screen/photo` | query `visit` (which turn of the rotation; absent for a page held still), and `w`, `h` (the space for the photo in pixels, at least 16 each; over 3840 a side, or over 3840 by 2160 in all, it is made smaller, keeping its shape) | The [photo](/docs/feeds/photos/) for that turn as a JPEG of that size, with an `ETag` (304 for the same again), `Cache-Control: no-cache`, and `X-Vesper-Photo-Taken: YYYY-MM-DD` when the day is known. 204 when there is no photo to show now, 404 when the hub has no photo sources, 422 for a side under 16 |
| GET | `/api/v1/widgets` | | The data its layout needs. It always has `messages`, even when there are none: `{ items: [{ id, text, title?, since, until }], heldSecs, heldSince? }`, the [messages](/docs/hub/messages/) up for this screen and how long its rotation has stood still for them |

| Object | What it is |
|---|---|
| `profile` | `{ width, height, depth, refreshSecs, animated }` ([picture frames](/docs/screens/picture-frames/#the-display-profile)) |
| `display` | What the screen read about its display: `{ kind, connector?, mode, preferred?, modes, sizeMm?, pixelRatio?, fallback?, browser? }`. Each mode is `{ width, height, refreshHz }` ([displays and TVs](/docs/screens/displays-and-tvs/)) |
| `displaySettings` | How to drive the display: `{ mode, rotate, edges, textScale, renderSize? }`. `renderSize` is the picture size of a browser screen: `match`, `half`, `1280x720` or `1920x1080`, left out for `match` |
| `browser` | What a [browser screen](/docs/screens/browser/) measured: `{ name, version, os, userAgent, screen?, window?, orientation?, refreshHz?, fps?, frameMs?, frame?, fullscreen, canFullscreen, wake, installed }` |

Every field of `browser` may be missing, so older screens still work. In it, `screen`, `window` and
`frame` are `{ width, height }`: CSS pixels for the first two, the picture's own pixels for `frame`.
`orientation` is `landscape` or `portrait`, and `wake` is `wake-lock`, `video` or `none`. The hub
shortens long text (the user agent to 400 characters) and drops readings that cannot be real.

## A browser screen's loop

| When | Call |
|---|---|
| Once, at the start | `POST /api/v1/enrol` with its key, profile and display. The first time it makes a new key |
| Every second | `GET /api/v1/screen/frame` with `If-None-Match` |
| Every 5 seconds while it waits to be claimed, every 30 after | `GET /api/v1/screen` |
| Every 30 seconds, and at once when it turns, changes size or goes full screen | `POST /api/v1/screen/heartbeat` |
| When it turns or changes size before it is claimed | `POST /api/v1/enrol` again: the code stays the same, and the claim card gets the new shape |
| Every 10 minutes | `GET /api/v1/health`. When the version is new, it reloads itself |
| After a 401 | It makes a new key and enrols again |

## An installed screen's loop

| When | Call |
|---|---|
| Once, at the start | `POST /api/v1/enrol`. The first time it makes a new key |
| Every 10 seconds | `GET /api/v1/screen`, `GET /api/v1/widgets` |
| Every quarter of a second, while its rotation has a photo page | `GET /api/v1/screen/photo` for the photo on now and the next one, until it has both. After a 204 or an error it asks again 15 seconds later. It keeps at most those two |
| Every second, while `calibrateUntil` lasts | The calls it makes every 10 seconds, so that changes in the panel show at once |
| Every 30 seconds | `POST /api/v1/screen/heartbeat` |
| Every 10 minutes | `GET /kiosk/vesper.sha256?arch=`, the update check, made by a systemd timer and not by the program |

When there is no answer for 45 seconds, the top bar says OFFLINE, and the last layout and data stay on the
screen.
