---
title: API overview
description: The hub's HTTP API. Who may call what, sign-in, screen and agent keys, the shape of answers and errors, and the routes open to anyone.
---

Everything the panel and the screens do goes through `/api/v1`. The routes are in
`crates/vesper-server/src/routes.rs` and `crates/vesper-server/src/hub_routes/mod.rs`; the panel's
side of the contract is `web/src/api/types.ts`, and `tools/smoke-hub.sh` checks every route the
panel calls, shape by shape, against a running throwaway hub.

| Caller | Proves itself with | Routes |
|---|---|---|
| Anyone on the LAN | Nothing | Health, metrics, the installer, the screen program, and a new screen asking to be claimed. Widgets and config too when the hub is off |
| The owner (the panel) | The `vesper_session` cookie from sign-in | [Owner routes](/docs/api/owner/) |
| A screen | Its key as `Authorization: Bearer <key>` | [Screen routes](/docs/api/screen/) |
| An agent | Its key, `vsp_...`, as `Authorization: Bearer <key>` | The owner's routes that read, and with a key that may change, those that change layouts, add screens, send messages and restore ([agent keys](/docs/api/owner/#agent-keys)); and `/mcp` |

The owner's and the screens' routes exist only with `DATA_DIR` set (the hub on); without it they
answer 404, and the hub is the plain widget API.

## Answers and errors

| | |
|---|---|
| Bodies | JSON, camelCase. Send `Content-Type: application/json` (else 415) |
| An error | `{ "error": "plain words", "key": "dotted.path" }`, the key when one field is at fault |
| 401 | Sign in first (owner), or an unknown key |
| 403 | A screen not claimed yet: `{ "state": "pending", "code": "KQ7DXM", "panelUrl"?, "zone" }`, `panelUrl` when the hub knows the panel's address, `zone` the hub's home time zone. Or an agent whose key may not do this |
| 404 | No such screen, layout, version or route |
| 409 | A conflict, said in words: a layout saved from an older revision, a layout still in use |
| 422 | A value that breaks a rule, with its `key` (`layout.rotation[3].dwell`) |
| 429 | Too many sign-in attempts |
| 503 | Sign-in before the hub has a password |

## Open routes

| Method | Path | Answers |
|---|---|---|
| GET | `/api/v1/health` | `{ "ok": true, "version": "vX.Y.Z", "sha": "..." }`. Liveness |
| GET | `/api/v1/health/ready` | The same. Readiness |
| GET | `/api/v1/widgets` | Every widget's data, each `{ id, ok, updatedAt, source, stale, error?, payload }`. With a claimed screen's key: that screen's layout's data. With the hub on: only with a claimed screen's key or the owner's session, else 401 |
| GET | `/api/v1/widgets/{id}` | One widget, the same way |
| GET | `/api/v1/config` | The resolved config, URLs cut to origin and path. With the hub on: a claimed screen's key or the owner's session, else 401 |
| GET | `/install` | The screen installer, `VESPER_HUB_URL` filled in, else the address it was asked at (`text/x-shellscript`). When a screen could use neither: a script that says to set the variable and exits 1, still 200 so `curl -f` shows why |
| GET | `/docs/...` | 307 to the same page of this site |
| GET | `/kiosk/vesper?arch=aarch64` | The screen program for `aarch64` or `x86_64`; without `arch`, this binary |
| GET | `/kiosk/vesper.sha256?arch=aarch64` | Its sha256 |
| GET | `/mirror`, `/frame.png` | Without the hub: the default screen in a browser, and one picture of it (`?page=`, `?theme=`). With the hub: `/mirror` sends the browser to `/display`, and `/frame.png` answers 410 (a browser screen at `/display`, a screen's mirror in the panel) |
| GET | `/metrics` | Prometheus text: each widget's health, the process, the backups. With the hub on, per screen (label `screen`, its slug): `vesper_screen_up` (a heartbeat within 90 seconds), `vesper_screen_last_seen_seconds` (-1 never), `vesper_screen_rev` against `vesper_screen_layout_rev`, `vesper_screen_behind`; and `vesper_frames_drawn_total`, `vesper_frame_draw_seconds_total` for the pictures the hub draws; `vesper_messages_sent_total{sender}` for the [messages](/docs/hub/messages/) sent |
