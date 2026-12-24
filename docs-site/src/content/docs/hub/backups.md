---
title: Backups and restore
description: The nightly copy, Export and Import, and how to restore the hub.
---

## Nightly

At **03:15** in the config's home zone, with `BACKUP_DIR` set, the hub writes two files and keeps
the newest **14** of each:

| File | What | Restores |
|---|---|---|
| `vesper-YYYY-MM-DD.db` | A consistent copy of the whole database (`VACUUM INTO`) | Everything: screens and their keys, layouts, every version, snapshots, templates, sessions |
| `vesper-YYYY-MM-DD.yaml` | The export: every layout, snapshot and template | The configuration, into any hub, by Import |

A second run the same day replaces that day's files. In the image `BACKUP_DIR` is `/backups`: give
it a volume of its own ([Docker](/docs/hub/docker/), [Compose](/docs/hub/compose/),
[Kubernetes](/docs/hub/kubernetes/)), and copy that volume off the machine the way you copy
everything else: a backup on the same disk as the database does not survive the disk.

The nightly copy is the one to take. To copy the live database yourself, take the three files
`vesper.db`, `vesper.db-wal` and `vesper.db-shm` together: while the hub runs, its newest changes are
in the second. Stopping the hub (`docker stop`) puts everything in `vesper.db` alone.

`/metrics` says when the last nightly run wrote both files and how many failed
([monitoring](/docs/hub/monitoring/)).

## Export and Import

**Settings**, **Export and import**. Export downloads the same YAML as the nightly file
(`vesper-export-YYYY-MM-DD.yaml`). Import takes one back:

- everything is checked first, then written in one transaction; a bad file changes nothing and
  says which key is wrong;
- **merged by name**: a layout with a known name gets a new version when it differs, an unknown
  one is created; templates the same, the built-in one left alone; a snapshot is added unless its
  layout already has the same one. Two of one name come back as two;
- screens are not in the file: they stay as they are;
- a file may be up to 32 MB.

The YAML is Vesper's own format (`vesper: 1`), not the config file's. A config cannot be made
from it.

## Restore the whole hub

From a nightly database copy. The database runs in SQLite's WAL mode, so the restore replaces
`vesper.db` and removes the `vesper.db-wal` and `vesper.db-shm` beside it, which belong to the
database being replaced. The image is `scratch` (no shell, no `cp`): the copy is done by a small
helper container with both volumes mounted, while the hub is stopped.

### Docker and Compose

Stop the hub and pick a day:

```sh
docker stop vesper
docker run --rm -v vesper-backups:/backups alpine:3.21 ls /backups
```

Put that day's copy in place and start again:

```sh
docker run --rm --user 1000:1000 -v vesper-data:/data -v vesper-backups:/backups alpine:3.21 \
  sh -c 'cp /backups/vesper-YYYY-MM-DD.db /data/vesper.db && rm -f /data/vesper.db-wal /data/vesper.db-shm'
docker start vesper
```

With Compose, `docker compose stop` and `docker compose start`; the volumes are named after the
project: `vesper_vesper-data` and `vesper_vesper-backups` (`docker volume ls`).

### Kubernetes

Scale the hub to nothing, run a helper pod with both claims, copy, remove the helper, scale back:

```sh
kubectl -n vesper scale deploy/vesper --replicas=0
kubectl -n vesper apply -f restore-pod.yaml
kubectl -n vesper exec vesper-restore -- ls /backups
kubectl -n vesper exec vesper-restore -- sh -c \
  'cp /backups/vesper-YYYY-MM-DD.db /data/vesper.db && rm -f /data/vesper.db-wal /data/vesper.db-shm'
kubectl -n vesper delete pod vesper-restore
kubectl -n vesper scale deploy/vesper --replicas=1
```

```yaml
# restore-pod.yaml
apiVersion: v1
kind: Pod
metadata:
  name: vesper-restore
spec:
  securityContext: { runAsUser: 1000, runAsGroup: 1000, fsGroup: 1000 }
  containers:
    - name: restore
      image: alpine:3.21
      command: ["sleep", "3600"]
      volumeMounts:
        - { name: data, mountPath: /data }
        - { name: backups, mountPath: /backups }
  volumes:
    - name: data
      persistentVolumeClaim: { claimName: vesper-data }
    - name: backups
      persistentVolumeClaim: { claimName: vesper-backups }
```

Both claims are ReadWriteOnce, which is why the hub is scaled to nothing first: then the helper can
mount them. The helper runs as uid 1000, so the restored file keeps the hub's owner.

### Then

Screens keep drawing from their own disk copy meanwhile. A screen claimed after the copy was taken
is not in it: it enrols again and shows a new claim code. Sessions in the copy come back with it.

### Panel calendars

The copy holds the links and passwords of calendars added in the panel encrypted, and **not the key
that opens them**: `secret.key` in `DATA_DIR`, beside `vesper.db` (or `VESPER_SECRET_KEY`, when you
set it). Restoring onto the same volume leaves the key in place. To restore anywhere else, keep a
copy of `secret.key` with your other secrets, away from the backups, and put it in the new
`DATA_DIR`, owned by the hub's user, before the hub starts.

It is there once the first calendar is added. Copy it out, then move it to where your secrets live:

```sh
docker cp vesper:/data/secret.key .
```

On Kubernetes, read it from the helper pod [above](#kubernetes), which has both claims.

Without it everything else is restored; those calendars say they cannot be read, and are added or
signed in to again.

A copy from before the first calendar was ever added does not know there was one, so a screen may
keep showing the old events after it is restored. Add any calendar in the panel and remove it
again: the screens let go of them at their next update.

## What is not backed up

| What | Why |
|---|---|
| A screen's key and cache | A lost screen is claimed again in a minute |
| The password | It is only a hash, in the hub's environment: keep it with your other secrets, or make a new one |
| The config | It is your file: keep it with your other config |
| `secret.key` | With the copy, it would open the calendars' links and passwords: keep it apart ([panel calendars](#panel-calendars)) |
| Panel calendars, in the YAML | Only the database copy has them, encrypted. Export and Import leave them out |
