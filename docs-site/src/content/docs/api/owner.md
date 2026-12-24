---
title: Owner routes
description: The panel's API. Sign-in, screens, messages, calendars, layouts, history, templates, agent keys, pictures, search, export and import.
---

All behind the session cookie (401 without it), except `login` and the first `password`. Lists take `q` (search) and
`page` (20 a page) and answer `{ items, total }`.

## Sign-in

| Method | Path | Body | Answers |
|---|---|---|---|
| POST | `/api/v1/auth/login` | `{ password }` | 204 and the cookie; 401 wrong; 429 throttled; 503 no password yet |
| GET | `/api/v1/auth/password` | | `{ set }`: whether the hub has a password. Open to anyone |
| POST | `/api/v1/auth/password` | `{ password }` | 204 and the cookie: a new hub's first password. 422 under 12 characters; 409 when there is one, or `VESPER_PASSWORD_HASH` sets it. With the hub's own local key (`vesper password`) it replaces the one chosen in the panel and ends every session |
| POST | `/api/v1/auth/logout` | | 204, cookie cleared |
| GET | `/api/v1/auth/me` | | 200 when signed in |
| GET | `/api/v1/auth/sessions` | | Every session, this one marked |
| DELETE | `/api/v1/auth/sessions/{id}` | | 204: that session signed out |

## Screens

| Method | Path | Body or query | Answers |
|---|---|---|---|
| GET | `/api/v1/screens` | `q`, `status=online\|offline`, `page` | `{ items, total, pending }`: the screens, and the ones waiting with their codes. Each screen's `rev` is the revision it draws (a browser screen's is the layout's) and `behind` is true when it is online and still on another one 60 seconds after the change |
| POST | `/api/v1/screens/claim` | `{ code, name?, layout }` | The new screen |
| GET | `/api/v1/screens/{slug}` | | One screen: its layout, last heartbeat, profile, address, `display` (what it read about its display), `displaySettings`, `calibrateUntil?` |
| PATCH | `/api/v1/screens/{slug}` | `{ name?, layout?, display? }` | Renamed, pointed at another layout, or its display set ([Displays and TVs](/docs/screens/displays-and-tvs/)). `display` is merged key by key: `{ mode, rotate, edges: { top, right, bottom, left }, textScale }`; a bad value is a 422 at its dotted key (`display.edges.left`) and changes nothing |
| DELETE | `/api/v1/screens/{slug}` | | Forgotten: its key revoked |
| POST | `/api/v1/screens/{slug}/identify` | | Its name full screen for ten seconds |
| POST | `/api/v1/screens/{slug}/calibrate` | | The calibration card for five minutes (again: five more); the screen |
| DELETE | `/api/v1/screens/{slug}/calibrate` | | Back to its pages; the screen |
| GET | `/api/v1/screens/{slug}/mirror.png` | `page`, `at` | What it draws now, at its display's shape with its edges and text size, the right way up |

## Messages

These four also take the message token, `Authorization: Bearer <token>` ([messages](/docs/hub/messages/)).

| Method | Path | Body | Answers |
|---|---|---|---|
| POST | `/api/v1/messages` | `{ text, title?, screens?, seconds? }` | 201 and the message; `ended` lists any ended to make room (20 at most). 422 at `text`, `title`, `seconds` or `screens[i]`; 429 with `Retry-After` past 30 a minute with the token |
| GET | `/api/v1/messages` | | The messages up now, newest first |
| DELETE | `/api/v1/messages/{id}` | | 204: ended now; 404 when it is not up |
| DELETE | `/api/v1/messages` | | `{ ended }`: every message ended now |

Each screen in `/api/v1/screens` carries `hold`: `{ secs, since?, until? }`, how long its rotation has
stood still under messages, so the panel's countdown follows the screen.

## Calendars

The hub's calendars, the config file's and the panel's ([calendar](/docs/feeds/calendar/)). Bodies
are JSON, 32 KB at most. No answer ever holds a link or a password: a link shows as its `host`.

| Method | Path | Body | Answers |
|---|---|---|---|
| GET | `/api/v1/calendars` | | `{ feeds, max, homeZone, horizonDays, icloudHelp }`. A feed is `{ id, source, kind, name, colour, host, account, status }`: `source` is `config` (its `id` is null: read only) or `panel`; `kind` is `link` or `caldav`; `account` is `{ id, provider, username, server }` for `caldav`, else null; `status` is `{ updatedAt, events, upcoming, skipped, firstOnly, stale, error }`, null before its first read |
| POST | `/api/v1/calendars/link` | `{ url, name, colour? }` | 201: the feed, with `test: { events, upcoming }`. The link is read first; 422 at `url`, and nothing saved, when it is not a calendar |
| POST | `/api/v1/calendars/discover` | `{ provider, server?, username, password }` | `{ account, calendars: [{ id, name, colour, host, added }] }`. `provider` is `icloud` or `caldav` (which needs `server`). Nothing is stored. An `id` is for the next call only, not the calendar's address |
| POST | `/api/v1/calendars/accounts` | the same, and `calendars: [{ id, name, colour? }]` | 201: `{ feeds }`, one for each calendar picked. An account already on the hub gains them and takes this password |
| PATCH | `/api/v1/calendars/{id}` | `{ name?, colour?, url? }` | The feed. `url` for a link only, read before it replaces the old one |
| POST | `/api/v1/calendars/accounts/{id}/sign-in` | `{ password }` | 204: the new password saved, once the server has taken it |
| DELETE | `/api/v1/calendars/{id}` | | `{ accountRemoved }`: true when it was its account's last and the password went with it |

A 422 carries `{ error, key }`, `key` naming the field: `url`, `name`, `colour`, `provider`, `server`,
`username`, `password`, `calendars`, or `calendars[i]` with its part. A server that refuses the
password is a 422 at `password`, never a 401, which means only that you are not signed in to the
hub. A `url` and a `server` are at most 2048 characters, a username 254, a password 256, a name 16.

## Agent keys

What an [agent](/docs/agents/) signs in with. Only the owner's session makes, lists and removes them.

| Method | Path | Body | Answers |
|---|---|---|---|
| GET | `/api/v1/keys` | | `[{ id, name, canChange, createdAt, lastUsedAt }]`, the newest first |
| POST | `/api/v1/keys` | `{ name, canChange? }` | 201: the same, and `key`, this once. `canChange` is false when left out. 20 keys at most |
| DELETE | `/api/v1/keys/{id}` | | 204: whatever used it is signed out |

With such a key, every GET here works but sessions, calendars, keys and the export. A key that may
change also makes the changes here, but for the deletes (it can end a message), calendars, keys and
the import. Anything else is a 403.

`POST /mcp` takes the same key and speaks the Model Context Protocol over Streamable HTTP.

## Layouts

| Method | Path | Body or query | Answers |
|---|---|---|---|
| GET | `/api/v1/layouts` | `q`, `page` | Name, slug, revision, screens, last change |
| POST | `/api/v1/layouts` | `{ name, from?: { template \| layout \| version } }` | A new layout |
| GET | `/api/v1/layouts/{slug}` | | `{ name, slug, rev, layout, screens, updatedAt }` |
| PUT | `/api/v1/layouts/{slug}` | `{ layout, baseRev, summary? }` | `{ rev, versionId, appliedTo }`: a new version, live. 409 when `baseRev` is old |
| PATCH | `/api/v1/layouts/{slug}` | `{ name }` | Renamed; the slug stays |
| DELETE | `/api/v1/layouts/{slug}` | | Deleted; 409 while a screen uses it |
| GET | `/api/v1/layouts/{slug}/turns` | | `{ turns }`: the pages its screens go round now, in order. One with nothing to show yet is not among them |
| POST | `/api/v1/layouts/{slug}/preview.png` | a layout; `page`, `before`, `screen` | A draft drawn without saving, its changed areas in `X-Vesper-Changed`. With `screen`, drawn at that screen's shape, edges and text size |

## History

| Method | Path | Body or query | Answers |
|---|---|---|---|
| GET | `/api/v1/versions` | `layout`, `kind=snapshot`, `q`, `page` | Versions, newest first |
| GET | `/api/v1/versions/{id}` | | One, with its whole layout as `content`. `agent` names the key that made it; none is the owner |
| GET | `/api/v1/versions/{id}/preview.png` | `page`, `before`, `screen` | That version drawn (at a screen's shape and settings with `screen`) |
| GET | `/api/v1/versions/{id}/changed` | `page` | `{ rects, page, before }`: what it changed against the one before |
| POST | `/api/v1/versions/{id}/restore` | | Made live again, as a new version |
| POST | `/api/v1/versions/{id}/snapshot` | `{ name }` | 201: a snapshot of it |
| GET | `/api/v1/snapshots` | | Every snapshot |
| PATCH, DELETE | `/api/v1/snapshots/{id}` | `{ name }` | Renamed, deleted |

## Templates

| Method | Path | Body | Answers |
|---|---|---|---|
| GET | `/api/v1/templates` | | Vesper default first, then yours |
| POST | `/api/v1/templates` | `{ name, from: { layout \| version } }` | A new template |
| GET, PATCH, DELETE | `/api/v1/templates/{id}` | `{ name }` | One; renamed; deleted (not the built-in one) |
| POST | `/api/v1/templates/{id}/apply` | `{ layout }` | The layout becomes a copy of it, as a new version |
| GET | `/api/v1/templates/{id}/preview.png` | `page` | It, drawn |

## The editor's choices and the whole configuration

| Method | Path | Query or body | Answers |
|---|---|---|---|
| GET | `/api/v1/catalog` | | Templates, pages, widgets with options and fits, posters, formats, zones, depths, dwell ([widgets](/docs/widgets/)), and `hub.hubUrl`: `VESPER_HUB_URL`, `null` when unset |
| GET | `/api/v1/search/place` | `q`, two letters at least | Up to ten places: name, admin, country, lat, lon, zone, and countryCode when the geocoder gives one |
| GET | `/api/v1/search/symbol` | `q`, `group` | Curated markets with their last reading |
| GET | `/api/v1/search/country` | `q` (none: every country) | Countries by name or code: code, name, and `publicHolidays` (whether Nager.Date has the country's public holidays; `null` when the hub could not tell) |
| GET | `/api/v1/export` | | The YAML export, as a download |
| POST | `/api/v1/import` | the YAML | A report: layouts created and updated, snapshots added, templates created and updated ([backups](/docs/hub/backups/)) |
