---
title: Upgrades and rollback
description: How a release reaches the hub and every screen, what happens to the database, and how to go back.
---

## Upgrade

Run the new release's image, `ghcr.io/ibrahimroshdy/vesper:vX.Y.Z`, in place of the old one, with
the same volumes and environment. Which is the newest: [find the
release](/docs/hub/docker/#find-the-release).

| Run with | Upgrade |
|---|---|
| Docker | `docker pull` the new tag, `docker rm -f vesper`, then the same `docker run` with the new tag |
| Docker Compose | Change `VESPER_VERSION` in `.env`, then `docker compose up -d` |
| Kubernetes | Change `newTag` in `kustomization.yaml` (or your GitOps tool's image policy), then apply |

What follows:

| Step | Who | When |
|---|---|---|
| The hub | It stops and starts on the new image | Seconds of downtime; screens draw through it |
| The database | The hub runs any new migrations once, at start | As it starts |
| Every installed screen | The screen's own timer, `vesper-screen-update` | Within ten minutes of the hub |
| Browser screens | The page sees the new version and loads itself again | Within ten minutes |
| The panel | Opened over HTTPS it says **A new version is ready**, Reload. On plain HTTP nothing is kept, so it is the new one at once | On its next open |
| These docs | Embedded in the hub: `/docs` is the new release's | With the hub |

Before an upgrade you might want to undo, keep that day's nightly copy aside: going back past a
change to the database needs it ([backups](/docs/hub/backups/)).

## Screens update themselves

Every ten minutes (and three minutes after boot) a installed screen asks the hub for the checksum of
its program. Only when it differs does it download, check, swap and restart, a few seconds of
black. If the new program does not stay up, the old one is put back. Check or force it on the
device:

```sh
systemctl list-timers vesper-screen-update.timer
sudo vesper-screen-update
vesper version
```

A screen follows its hub, never the newest release: a hub held back keeps its screens with it. The
screen's top bar shows its version after VESPER, quietly; the panel shows it on the screen's page.

## The database

The schema is numbered migrations (`store/schema.sql`), run once by the hub at start, each in a
transaction. A newer hub opens an older database. An older hub does not know a newer database's
tables: to go back past a migration, restore the nightly copy from before the upgrade
([backups](/docs/hub/backups/)).

## Roll back

Run the earlier tag the same way you upgraded. Never retag a release: tags are never moved or
reused. If the newer release changed the database, restore the copy from before the upgrade too.
Screens follow the hub within ten minutes.
