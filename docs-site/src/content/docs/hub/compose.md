---
title: Docker Compose
description: Run Vesper, a self-hosted dashboard, with Docker Compose. One compose file to download and start, then your own values, config and upgrades.
---

One file, one command:

```sh
curl -fsSLO https://raw.githubusercontent.com/ibrahimroshdy/vesper/main/deploy/compose.yaml
docker compose up -d
```

Open `http://192.168.1.10:7900/`, with this machine's address, right away and choose a password, 12
characters or more: whoever opens the panel first chooses it ([sign-in](/docs/hub/sign-in/)).

## Your own values

All optional. They go in two files beside `compose.yaml`; examples of both are in the repository's
[`deploy/`](https://github.com/ibrahimroshdy/vesper/tree/main/deploy) folder.

| File | What |
|---|---|
| `.env` | [The release, addresses and keys](#env). Never commit it |
| `dashboard.yaml` | Your place and your sources ([config](/docs/hub/config/)). Uncomment its line in `compose.yaml` first: Docker makes a folder of a file that is not there |

The hub reads the place in `dashboard.yaml` on its first start only, to make the first layout; after
that, change it on the layout's page in the panel ([layouts](/docs/panel/layouts/)).

## compose.yaml

```yaml
name: vesper

services:
  vesper:
    # The newest release, or the one VESPER_VERSION names.
    image: ghcr.io/ibrahimroshdy/vesper:${VESPER_VERSION:-latest}
    restart: unless-stopped
    ports:
      - "7900:8080"
    environment:
      # This machine's LAN address and the port above, for the QR code on a new screen.
      VESPER_HUB_URL: ${VESPER_HUB_URL:-}
      # The password as a hash, from `docker run --rm -it ghcr.io/ibrahimroshdy/vesper hash-password`.
      # Empty: the one chosen in the panel on the first visit.
      VESPER_PASSWORD_HASH: ${VESPER_PASSWORD_HASH:-}
      # The token that may send messages to the screens, from `openssl rand -hex 32`. Empty: only
      # the panel sends them (the docs' Messages page).
      VESPER_MESSAGE_TOKEN: ${VESPER_MESSAGE_TOKEN:-}
      # VESPER_COOKIE_SECURE: "1"
      # VESPER_PANEL_URL: https://vesper.example.com
      # VESPER_TRUSTED_PROXIES: 172.16.0.0/12
      # Photos from Immich: the API key the config's apiKeyEnv names (the docs' Photos page).
      # IMMICH_API_KEY: ${IMMICH_API_KEY:-}
    volumes:
      - vesper-data:/data
      - vesper-backups:/backups
      # Your own config: where home is, your homelab's addresses.
      # - ./dashboard.yaml:/config/dashboard.yaml:ro
      # Photos from a folder, read-only: the config's widgets.photos.folder.
      # - ./photos:/photos:ro
    # The hub writes only to /data and /backups.
    read_only: true
    tmpfs:
      - /tmp
    cap_drop: [ALL]
    security_opt:
      - no-new-privileges:true
    # Measured: about 6 MiB idle, under 50 MiB after drawing pictures (the docs' Requirements).
    mem_limit: 192m

volumes:
  vesper-data:
  vesper-backups:
```

## .env

```sh
VESPER_VERSION=vX.Y.Z
VESPER_HUB_URL=http://192.168.1.10:7900
VESPER_PASSWORD_HASH=
VESPER_MESSAGE_TOKEN=
IMMICH_API_KEY=
```

| Value | |
|---|---|
| `VESPER_VERSION` | The release to run. Empty: the newest one at each `docker compose pull`. This prints the newest: `docker run --rm --pull always ghcr.io/ibrahimroshdy/vesper:latest version` |
| `VESPER_HUB_URL` | This machine's LAN address and the port. A new screen's QR code opens the panel there |
| `VESPER_PASSWORD_HASH` | The password as a hash, if you want it kept in this file and not chosen in the panel ([how to make it](/docs/hub/sign-in/#set-it-as-a-hash-instead)). Put it in single quotes, so Compose takes its `$` signs as they are. `docker compose config` shows the hash as Compose read it (checked with Docker Compose 2.24) |
| `VESPER_MESSAGE_TOKEN` | Lets scripts, n8n or Home Assistant send [messages](/docs/hub/messages/). Make one with `openssl rand -hex 32`. Empty: only the panel sends them |
| `IMMICH_API_KEY` | An Immich key for [photos](/docs/feeds/photos/). Uncomment its line in `compose.yaml` too |

## What each part does

| Part | Why |
|---|---|
| `${VESPER_VERSION:-latest}` and its like | The value from `.env`, or what comes after `:-` |
| `7900:8080` | The image listens on 8080. The panel and the screens share the port |
| The named volumes | The database and the nightly copies; they take the image's owner, uid 1000. With Compose their names get the project's in front: `vesper_vesper-data`, `vesper_vesper-backups` |
| `read_only`, `tmpfs`, `cap_drop`, `no-new-privileges` | The hub needs no more: it writes only to its two volumes |
| `mem_limit` | A ceiling for a leak, far above what it uses ([requirements](/docs/hub/requirements/)) |
| No `healthcheck` | The image has no shell or `wget` to run one; probe `/api/v1/health` from outside ([monitoring](/docs/hub/monitoring/)) |

## Day to day

```sh
docker compose logs --tail 30 vesper
curl -s http://192.168.1.10:7900/api/v1/health
```

| After editing | Run |
|---|---|
| `dashboard.yaml` | `docker compose restart vesper` |
| `.env` or `compose.yaml` | `docker compose up -d` |

A new password: `docker compose exec vesper vesper password`
([sign-in](/docs/hub/sign-in/#a-new-password)). Upgrade: change `VESPER_VERSION` in `.env`,
`docker compose up -d`; without one, `docker compose pull` first ([upgrades](/docs/hub/upgrades/)). Restore a backup: [backups](/docs/hub/backups/#docker-and-compose).
Behind TLS: uncomment the three lines about it and see [reverse proxy](/docs/hub/reverse-proxy/).
Photos: uncomment the key's line, the folder's or both, and see [photos](/docs/feeds/photos/).
