---
title: Docker
description: Run Vesper, the self-hosted screen dashboard, with one docker run - volumes, config, password, the screen address, and checking it.
---

## Find the release

```sh
docker run --rm --pull always ghcr.io/ibrahimroshdy/vesper:latest version
```

It prints the newest release, `vesper vX.Y.Z`. Put that tag in place of `vX.Y.Z` in every command
here. Run the hub on a release, not on `latest`: then it changes only when you change it
([releases](/docs/project/releases/)).

## Run it

Make the password's hash. It asks twice, 12 characters at least:

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
```

Start the hub with it:

```sh
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -v "$PWD/dashboard.yaml:/config/dashboard.yaml:ro" \
  -e VESPER_PASSWORD_HASH='$argon2id$...' \
  -e VESPER_HUB_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:vX.Y.Z
```

The panel is at `http://192.168.1.10:7900/`, these docs at `/docs/`, a browser screen at `/display`.

| Part | Why |
|---|---|
| `-p 7900:8080` | The image listens on 8080; any free port outside. The panel, the docs and the screens share it |
| `-v vesper-data:/data` | The database: screens, layouts, history, sessions. A named volume takes the image's owner, uid 1000 |
| `-v vesper-backups:/backups` | The nightly copies ([backups](/docs/hub/backups/)) |
| `-v .../dashboard.yaml` | Your config, a file that must be there first ([config](/docs/hub/config/)). Leave the line out to start with the image's own example; `docker cp vesper:/config/dashboard.yaml .` then gives you that file to edit |
| `VESPER_PASSWORD_HASH` | In single quotes: the hash is full of `$` ([sign-in](/docs/hub/sign-in/)) |
| `VESPER_HUB_URL` | This machine's LAN address and the outside port, plain HTTP: what `/install` gives new screens, and where the claim card's QR opens the panel |
| `VESPER_MESSAGE_TOKEN` | Optional: `-e VESPER_MESSAGE_TOKEN=...` from `openssl rand -hex 32`, to send [messages](/docs/hub/messages/) from scripts |

A folder instead of a named volume (`-v /srv/vesper/data:/data`) must be writable by uid 1000:
`sudo chown -R 1000:1000 /srv/vesper`.

## Check it

```sh
curl -s http://192.168.1.10:7900/api/v1/health
docker logs --tail 30 vesper
docker exec vesper /vesper version
```

The first answers `{"ok":true,"version":"vX.Y.Z","sha":"..."}`.

A bad config or environment variable stops the hub, and `--restart` starts it again, so `docker ps`
says **Restarting**. `docker logs vesper` has one line naming the key:
`config error at widgets.weather.latitude: must be between -90 and 90`. After fixing the config,
`docker restart vesper`.

The image has no shell and no `wget`, so it carries no Docker health check; watch
`/api/v1/health` from outside ([monitoring](/docs/hub/monitoring/)).

## Change something

Environment variables are fixed when a container is created: to change one, remove the container
(`docker rm -f vesper`) and run the same command with the change. The volumes keep everything. A
config edit needs only `docker restart vesper`.

Upgrades: [upgrades and rollback](/docs/hub/upgrades/). Behind TLS: [reverse proxy](/docs/hub/reverse-proxy/).
Written down in a file instead: [Docker Compose](/docs/hub/compose/).
