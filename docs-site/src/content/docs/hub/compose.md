---
title: Docker Compose
description: Run Vesper, the self-hosted screen dashboard, with Docker Compose - the compose file, its .env, the config beside it, and what each line does.
---

Three files from the repository's `deploy/` folder, side by side on the machine. This gets them:

```sh
git clone https://github.com/ibrahimroshdy/vesper
cd vesper/deploy
cp .env.example .env
```

| File | What |
|---|---|
| `compose.yaml` | The hub: the image, the port, the two volumes, the config, the environment |
| `.env` | Your values, copied from `.env.example`: the release, the screen address, the password hash. Never committed |
| `dashboard.yaml` | Your config: a neutral example to edit ([config](/docs/hub/config/)) |

Put the newest release in `.env` as `VESPER_VERSION`. This says which it is:

```sh
docker run --rm --pull always ghcr.io/ibrahimroshdy/vesper:latest version
```

Make the password's hash, and put it in `.env` in single quotes:

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
```

Set `VESPER_HUB_URL` there too, and your place in `dashboard.yaml`. The hub reads that place on its
first start only, to make the first layout; after that, change it on the layout's page in the panel
([layouts](/docs/panel/layouts/)). Then:

```sh
docker compose up -d
```

## compose.yaml

```yaml
name: vesper

services:
  vesper:
    # Pin a release, vX.Y.Z.
    image: ghcr.io/ibrahimroshdy/vesper:${VESPER_VERSION:?set VESPER_VERSION in .env, a release such as v1.2.3}
    restart: unless-stopped
    ports:
      - "7900:8080"
    environment:
      # How screens reach the hub: this machine's LAN address and the port above.
      VESPER_HUB_URL: ${VESPER_HUB_URL:?set VESPER_HUB_URL in .env, such as http://192.168.1.10:7900}
      # From `docker run --rm -it ghcr.io/ibrahimroshdy/vesper:<version> hash-password`. Empty:
      # sign-in answers 503 and screens still work.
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
      - ./dashboard.yaml:/config/dashboard.yaml:ro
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
VESPER_PASSWORD_HASH='$argon2id$v=19$m=19456,t=2,p=1$...'
VESPER_MESSAGE_TOKEN=
IMMICH_API_KEY=
```

The hash goes in single quotes: Compose then takes its `$` signs as they are.
`VESPER_MESSAGE_TOKEN` is optional: `openssl rand -hex 32` to send [messages](/docs/hub/messages/)
from scripts, n8n or Home Assistant; empty, only the panel sends them. `IMMICH_API_KEY` is
optional too: an Immich key for [photos](/docs/feeds/photos/), with its line in `compose.yaml`
uncommented. Checked with
`docker compose config` (Docker Compose 2.24), which shows the hash whole.

## What each part does

| Part | Why |
|---|---|
| `${VESPER_VERSION:?...}`, `${VESPER_HUB_URL:?...}` | Compose refuses to start without them, and says which |
| `7900:8080` | The image listens on 8080. The panel, the docs and the screens share the port |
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

Upgrade: change `VESPER_VERSION` in `.env`, `docker compose up -d`
([upgrades](/docs/hub/upgrades/)). Restore a backup: [backups](/docs/hub/backups/#docker-and-compose).
Behind TLS: uncomment the two lines and see [reverse proxy](/docs/hub/reverse-proxy/).
Photos: uncomment the key, the folder or both, and see [photos](/docs/feeds/photos/).
