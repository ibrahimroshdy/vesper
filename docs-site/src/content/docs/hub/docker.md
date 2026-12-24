---
title: Docker
description: Run Vesper with docker run. Volumes, ports, your own config file, choosing a release, checking that it runs, and changing it later.
---

The image is `ghcr.io/ibrahimroshdy/vesper`: amd64 and arm64, under 7 MB to download, one program in it and
nothing else.

## Run it

```sh
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -e VESPER_HUB_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:latest
```

Open `http://192.168.1.10:7900/` right away and choose a password: that is the panel. A browser
screen is at `/display`.

## Find the release

`latest` is the newest release at the moment you pull it. To say which release runs, and change it
only when you decide ([releases](/docs/project/releases/)), name it. This prints the newest one:

```sh
docker run --rm --pull always ghcr.io/ibrahimroshdy/vesper:latest version
```

Put that tag, `vX.Y.Z`, in place of `latest` in the command above.

## What each part is for

| Part | Why |
|---|---|
| `-p 7900:8080` | The image listens on 8080; any free port outside. The panel, the screens and agents share it |
| `-v vesper-data:/data` | The database: screens, layouts, history, sessions. A named volume takes the image's owner, uid 1000 |
| `-v vesper-backups:/backups` | The nightly copies ([backups](/docs/hub/backups/)) |
| `-v "$PWD/dashboard.yaml:/config/dashboard.yaml:ro"` | Optional: your own config, a file that must be there first ([config](/docs/hub/config/)). Without it the hub starts with the image's example; `docker cp vesper:/config/dashboard.yaml .` gives you that file to edit |
| `VESPER_PASSWORD_HASH` | Optional: the password's hash, instead of choosing one in the panel. In single quotes, as it is full of `$` ([sign-in](/docs/hub/sign-in/)) |
| `VESPER_HUB_URL` | Optional: this machine's LAN address and the outside port, plain HTTP. A new screen's QR code opens the panel there |
| `VESPER_MESSAGE_TOKEN` | Optional: `-e VESPER_MESSAGE_TOKEN=...` from `openssl rand -hex 32`, to send [messages](/docs/hub/messages/) from scripts |

A folder instead of a named volume (`-v /srv/vesper/data:/data`) must be writable by uid 1000:
`sudo chown -R 1000:1000 /srv/vesper`.

## Check it

```sh
curl -s http://192.168.1.10:7900/api/v1/health
docker logs --tail 30 vesper
docker exec vesper vesper version
```

The first answers `{"ok":true,"version":"vX.Y.Z","sha":"..."}`.

A bad config or environment variable stops the hub, and `--restart` starts it again, so `docker ps`
says **Restarting**. `docker logs vesper` has one line naming the key:
`config error at widgets.weather.latitude: must be between -90 and 90`. After fixing the config,
`docker restart vesper`.

The image has no shell and no `curl`, so it carries no Docker health check; watch
`/api/v1/health` from outside ([monitoring](/docs/hub/monitoring/)).

## Change something

Environment variables are fixed when a container is created: to change one, remove the container
(`docker rm -f vesper`) and run the same command with the change. The volumes keep everything. A
config edit needs only `docker restart vesper`.

Upgrades: [upgrades and rollback](/docs/hub/upgrades/). Behind TLS: [reverse proxy](/docs/hub/reverse-proxy/).
Written down in a file instead: [Docker Compose](/docs/hub/compose/).
