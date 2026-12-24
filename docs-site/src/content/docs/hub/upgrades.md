---
title: Upgrades and rollback
description: Upgrade Vesper with Docker, Compose or Kubernetes. How every screen follows the hub, what happens to the database, how to roll back.
---

## Upgrade

Run the new release's image, `ghcr.io/ibrahimroshdy/vesper:vX.Y.Z`, in place of the old one, with
the same volumes and environment. To see which is the newest, [find the
release](/docs/hub/docker/#find-the-release).

| Run with | Upgrade |
|---|---|
| Docker | `docker pull` the new tag, `docker rm -f vesper`, then the same `docker run` with the new tag |
| Docker Compose | Change `VESPER_VERSION` in `.env`, or run `docker compose pull` if you have not set one. Then `docker compose up -d` |
| Kubernetes | Change `newTag` in `kustomization.yaml` (or your GitOps tool's image policy), then apply |

What follows:

| What | How it is upgraded | When |
|---|---|---|
| The hub | It stops, and starts on the new image | Seconds of downtime; screens carry on |
| The database | The hub runs any new migrations once, at start | As it starts |
| Installed screens | By their own timer, `vesper-screen-update` | Within ten minutes of the hub |
| Browser screens | The web page sees the new version and reloads itself | Within ten minutes of the hub |
| The panel | Over HTTPS it says **A new version is ready**, with **Reload**. Over plain HTTP the browser keeps nothing, so you get the new one at once | The next time you open it |
| This documentation | Not part of the hub: it is its own site, for the newest release. A hub's `/docs` forwards there | Nothing to do |

Before you upgrade, set the last nightly copy aside. If the new release changes the database, you
need that copy to go back ([backups](/docs/hub/backups/)).

## From 0.6 to 0.7

0.7 calls a wall a screen, and what a screen shows a page. Your layouts, history, claimed screens and
settings carry over. `VESPER_WALL_URL` still works, and so does a message sent with `walls`.

| Changed | What to do |
|---|---|
| The database is renamed inside | Nothing. The hub first copies it as the last release left it, to `vesper.db.before-5` beside `vesper.db` |
| Metrics: `vesper_wall_*` is `vesper_screen_*`, and its label `wall` is `screen` | Change the dashboards and alerts that read them ([monitoring](/docs/hub/monitoring/)) |
| The API: `/api/v1/walls` is `/api/v1/screens`, and a layout's `screens` are `pages` | Change scripts of your own that call it ([API](/docs/api/overview/)) |
| The documentation is no longer in the image | Nothing. A hub's `/docs` sends you to this site |

To go back to 0.6: stop the hub, put the copy in place of `vesper.db` (and remove `vesper.db-wal` and
`vesper.db-shm`), start the old release. Changes made since the upgrade are lost.

| Run with | The two moves, with the hub stopped |
|---|---|
| Docker | `docker run --rm -v vesper-data:/data alpine:3.21 sh -c 'cd /data && cp vesper.db.before-5 vesper.db && rm -f vesper.db-wal vesper.db-shm && chown 1000:1000 vesper.db'` |
| Kubernetes | The same three commands in a pod that mounts the claim ([backups](/docs/hub/backups/)) |

## Screens update themselves

Every ten minutes, and three minutes after it boots, an installed screen asks the hub for the
checksum of the screen program. Only when it differs does the screen download the new program, check
it, swap it in and restart, with a few seconds of black. If the new program does not stay up, the old
one is put back. To check this on the device, or to update now:

```sh
systemctl list-timers vesper-screen-update.timer
sudo vesper-screen-update
vesper version
```

A device set up before 0.7 has the older names, `vesper-wall-update.timer` and
`vesper-wall-update`. They keep working; running the [installer](/docs/screens/install/) again
replaces them.

A screen follows its hub, never the newest release: when a hub stays on an older release, so do its
screens. A screen shows its version in small type after VESPER in the top bar, and the panel shows it
on the screen's page.

## The database

Changes to the database are numbered migrations (`store/schema.sql`). The hub runs each new one once,
at start, in a transaction. A newer hub opens an older database. An older hub does not know a newer
database: to go back past a migration, restore the nightly copy from before the upgrade
([backups](/docs/hub/backups/)).

## Roll back

Run the earlier tag the same way you upgraded. A tag always means the same release: tags are never
moved or reused. If the newer release changed the database, restore the copy from before the upgrade
too. Screens follow the hub within ten minutes.
