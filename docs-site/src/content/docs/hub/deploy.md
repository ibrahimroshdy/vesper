---
title: Deploy
description: The hub's image, the ways to run it, building it from source, and every path it serves.
---

One container runs the hub. Pick how to run it:

| | For | Page |
|---|---|---|
| Docker | One machine, one command | [Docker](/docs/hub/docker/) |
| Docker Compose | The same, written down in a file next to its config | [Docker Compose](/docs/hub/compose/) |
| Kubernetes | A cluster you already run | [Kubernetes](/docs/hub/kubernetes/) |
| From source | Development, or a machine without containers | [below](#from-source) |

Before you pick, [requirements](/docs/hub/requirements/); if the panel is going behind TLS,
[behind a reverse proxy](/docs/hub/reverse-proxy/).

## The image

| | |
|---|---|
| Name | `ghcr.io/ibrahimroshdy/vesper` |
| Tags | `vX.Y.Z` for each release, and `latest`. Pin `vX.Y.Z` ([releases](/docs/project/releases/)) |
| Architectures | linux/amd64 and linux/arm64, one manifest list |
| Base | `scratch`: one static binary, no shell, no libc; certificates, time zones and fonts are compiled in |
| Inside | `/vesper` (the hub, with the panel and these docs embedded), `/opt/vesper/kiosk/<arch>/vesper` (the screen program for aarch64 and x86_64), `/config/dashboard.yaml` (the repository's example config) |
| User | uid and gid 1000 |
| Port | 8080 |
| Volumes | `/data` (the database) and `/backups` (the nightly copies), both owned by uid 1000 in the image |
| Defaults | `PORT=8080`, `DATA_DIR=/data` (hub on), `BACKUP_DIR=/backups`, `CONFIG_PATH=/config/dashboard.yaml` ([all variables](/docs/hub/environment/)) |
| Command | `serve`; also `hash-password`, `version`, `notices` |
| Health check | None inside the image (no shell, no `wget`): probe `/api/v1/health` from outside ([monitoring](/docs/hub/monitoring/)) |

The built-in config is the repository's example: the weather for London until a layout picks another
place, and no homelab sources. Mount your own at `/config/dashboard.yaml`
([config](/docs/hub/config/)); `deploy/dashboard.yaml` in the repository is a good start.

A bad config stops the process before it listens, naming the key: one clear log line.

## From source

The panel and these docs are embedded at build time, so they are built first:

```sh
(cd web && npm ci && npm run build)
(cd docs-site && npm ci && npm run build)
cargo build --release -p vesper
DATA_DIR=/tmp/vesper-data VESPER_PASSWORD_HASH='$argon2id$...' \
  CONFIG_PATH=config/dashboard.example.yaml PORT=7900 target/release/vesper serve
```

A binary built without `web/dist` or `docs-site/dist` says so on `/` or `/docs`. More in
[develop](/docs/project/develop/).

## What the hub serves

| Path | What | Who |
|---|---|---|
| `/` | The panel (with `DATA_DIR`); the live screen in a browser (without) | The owner |
| `/docs/` | These docs, for this hub's own release, with or without `DATA_DIR` | Anyone who can reach the hub |
| `/display` | A browser screen | Any page |
| `/install` | The screen installer, with `VESPER_HUB_URL` filled in | A new screen |
| `/kiosk/vesper?arch=aarch64` | The screen program, and `.sha256` beside it | Screens, on install and update |
| `/mirror`, `/frame.png` | Without the hub only: the default screen in a browser, one picture. With the hub, `/mirror` goes to `/display` and `/frame.png` is gone | Anyone who can reach the hub |
| `/api/v1/...` | The widgets, the owner's API, the screens' API ([API](/docs/api/overview/)) | Panel, screens |
| `/metrics` | Prometheus text ([monitoring](/docs/hub/monitoring/)) | Prometheus |
