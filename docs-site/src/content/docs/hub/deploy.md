---
title: Deploy the hub
description: Ways to run the Vesper hub (Docker, Docker Compose, Kubernetes or from source), what is in the image, and every path it serves.
---

One container runs the hub. Pick how to run it:

| | For | Page |
|---|---|---|
| Docker | One machine, one command | [Docker](/docs/hub/docker/) |
| Docker Compose | The same, written down in a file | [Docker Compose](/docs/hub/compose/) |
| Kubernetes | A cluster you already run | [Kubernetes](/docs/hub/kubernetes/) |
| From source | Development, or a machine without containers | [below](#from-source) |

What it needs: [requirements](/docs/hub/requirements/). To put the panel behind TLS:
[behind a reverse proxy](/docs/hub/reverse-proxy/).

## The image

| | |
|---|---|
| Name | `ghcr.io/ibrahimroshdy/vesper` |
| Tags | `vX.Y.Z` for each release, and `latest`. Pin `vX.Y.Z` ([releases](/docs/project/releases/)) |
| Architectures | linux/amd64 and linux/arm64, one manifest list |
| Base | `scratch`: one static binary, no shell, no libc; certificates, time zones and fonts are compiled in |
| Inside | `/vesper` (the hub, with the panel embedded), `/opt/vesper/kiosk/<arch>/vesper` (the screen program for aarch64 and x86_64), `/config/dashboard.yaml` (the repository's example config) |
| User | uid and gid 1000 |
| Port | 8080 |
| Volumes | `/data` (the database) and `/backups` (the nightly copies), both owned by uid 1000 in the image |
| Defaults | `PORT=8080`, `DATA_DIR=/data` (hub on), `BACKUP_DIR=/backups`, `CONFIG_PATH=/config/dashboard.yaml` ([all variables](/docs/hub/environment/)) |
| Size | Under 7 MB to download, compressed |
| Command | `serve`. The same program manages a running hub: `docker exec vesper vesper screens`, or `docker exec -it vesper vesper password` for a new password. `vesper help` lists every command |
| Health check | None inside the image (no shell, no `wget`): probe `/api/v1/health` from outside ([monitoring](/docs/hub/monitoring/)) |

The built-in config is the repository's example: the weather for London until a layout picks another
place, and no homelab sources. Mount your own at `/config/dashboard.yaml`
([config](/docs/hub/config/)); `deploy/dashboard.yaml` in the repository is a good start.

A bad config stops the hub before it answers anything. One log line names the key.

## The password

Open the panel right after the hub starts: it asks you to choose a password, 12 characters or more.
Whoever opens it first chooses it. To keep the password in your own files instead, give the hub its
hash in `VESPER_PASSWORD_HASH`. Both ways, and what to do when you forget it:
[sign-in](/docs/hub/sign-in/).

## From source

The panel is embedded at build time, so it is built first:

```sh
(cd web && npm ci && npm run build)
cargo build --release -p vesper
DATA_DIR=/tmp/vesper-data CONFIG_PATH=config/dashboard.example.yaml PORT=7900 \
  target/release/vesper serve
```

A binary built without `web/dist` says so on `/`. More in [develop](/docs/project/develop/).

## What the hub serves

| Path | What | Who |
|---|---|---|
| `/` | With `DATA_DIR`, the panel. Without, the default screen, live in a browser | The owner |
| `/docs/` | Forwards to this documentation, `https://ibrahimroshdy.com/vesper/`, so it needs the internet. With or without `DATA_DIR` | Anyone who can reach the hub |
| `/display` | The page that makes a browser a screen | Any device with a browser |
| `/install` | The [installer](/docs/screens/install/), with the hub's address filled in: `VESPER_HUB_URL`, else the address it was asked at | A new installed screen |
| `/kiosk/vesper?arch=aarch64` | The screen program, and `.sha256` beside it | Installed screens, on install and update |
| `/mirror`, `/frame.png` | Without `DATA_DIR` only: the default screen, live in a browser and as one picture. With it, `/mirror` goes to `/display` and `/frame.png` is gone | Anyone who can reach the hub |
| `/api/v1/...` | The widgets, the owner's API, the screens' API ([API](/docs/api/overview/)) | Panel, screens |
| `/metrics` | Prometheus text ([monitoring](/docs/hub/monitoring/)) | Prometheus |
