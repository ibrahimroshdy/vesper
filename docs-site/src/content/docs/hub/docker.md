---
title: Docker
description: The hub with one docker run - volumes, config, password, the wall address, and checking it.
---

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password   # 12+ characters, twice

docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -v "$PWD/dashboard.yaml:/config/dashboard.yaml:ro" \
  -e VESPER_PASSWORD_HASH='$argon2id$...' \
  -e VESPER_WALL_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:vX.Y.Z
```

Pin a release in place of `vX.Y.Z`
([releases](/docs/project/releases/)). The panel is at `http://192.168.1.10:7900/`, these docs at
`/docs/`, a browser wall at `/display`.

| Part | Why |
|---|---|
| `-p 7900:8080` | The image listens on 8080; any free port outside. The panel, the docs and the walls share it |
| `-v vesper-data:/data` | The database: walls, layouts, history, sessions. A named volume takes the image's owner, uid 1000 |
| `-v vesper-backups:/backups` | The nightly copies ([backups](/docs/hub/backups/)) |
| `-v .../dashboard.yaml` | Your config ([config](/docs/hub/config/)); without it, the image's example. `deploy/dashboard.yaml` in the repository is a neutral start |
| `VESPER_PASSWORD_HASH` | In single quotes: the hash is full of `$` ([sign-in](/docs/hub/sign-in/)) |
| `VESPER_WALL_URL` | This machine's LAN address and the outside port, plain HTTP: what `/install` gives new walls |
| `VESPER_MESSAGE_TOKEN` | Optional: `-e VESPER_MESSAGE_TOKEN=...` from `openssl rand -hex 32`, to send [messages](/docs/hub/messages/) from scripts |

A folder instead of a named volume (`-v /srv/vesper/data:/data`) must be writable by uid 1000:
`sudo chown -R 1000:1000 /srv/vesper`.

## Check it

```sh
curl -s http://192.168.1.10:7900/api/v1/health    # {"ok":true,"version":"vX.Y.Z","sha":"..."}
docker logs --tail 30 vesper
docker exec vesper /vesper version                # the image has no shell, but the binary runs
```

A bad config stops the container at once with one line naming the key:
`config error at widgets.weather.latitude: must be between -90 and 90`. Fix it and start again.

The image has no shell and no `wget`, so it carries no Docker health check; watch
`/api/v1/health` from outside ([monitoring](/docs/hub/monitoring/)).

## Change something

Environment variables are fixed when a container is created: to change one, remove the container
(`docker rm -f vesper`) and run the same command with the change. The volumes keep everything. A
config edit needs only `docker restart vesper`.

Upgrades: [upgrades and rollback](/docs/hub/upgrades/). Behind TLS: [reverse proxy](/docs/hub/reverse-proxy/).
Written down in a file instead: [Docker Compose](/docs/hub/compose/).
