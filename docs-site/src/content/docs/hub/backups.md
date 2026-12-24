---
title: Backups and restore
description: Back up Vesper every night, export and import layouts as YAML, and restore the hub on Docker, Docker Compose or Kubernetes.
---

## Nightly

At **03:15** in the config's home zone, with `BACKUP_DIR` set, the hub writes two files and keeps
the newest **14** of each:

| File | What | Restores |
|---|---|---|
| `vesper-YYYY-MM-DD.db` | A consistent copy of the whole database (`VACUUM INTO`) | Everything: the screens and their keys, layouts, every version, snapshots, templates, sessions, and the hash of the password chosen in the panel |
| `vesper-YYYY-MM-DD.yaml` | The export: every layout, snapshot and template | The layouts, snapshots and templates, into any hub, by Import |

A second run on the same day replaces that day's files. In the image `BACKUP_DIR` is `/backups`.
Give it a volume of its own ([Docker](/docs/hub/docker/), [Compose](/docs/hub/compose/),
[Kubernetes](/docs/hub/kubernetes/)). Then copy that volume off the machine: a backup on the same
disk as the database is lost with that disk.

Use the nightly copy when you can. To copy the live database yourself, take `vesper.db`,
`vesper.db-wal` and `vesper.db-shm` together: while the hub runs, its newest changes are in the
second. Stopping the hub (`docker stop`) puts everything in `vesper.db` alone.

`/metrics` says when the last nightly run wrote both files and how many failed
([monitoring](/docs/hub/monitoring/)).

## Export and Import

In the panel: **Settings**, **Export and import**. Export downloads the same YAML as the nightly file
(`vesper-export-YYYY-MM-DD.yaml`). Import takes one back:

- The whole file is checked first. A bad file changes nothing, and the panel says which key is wrong.
- Layouts are **merged by name**. One the hub already has gets a new version when it differs; a new
  name is created. Two of one name come back as two.
- Templates are merged the same way. The built-in one is left alone.
- A snapshot is added unless its layout already has the same one.
- Screens are not in the file. They stay as they are.
- A file may be up to 32 MB.

The YAML is Vesper's own format (`vesper: 1`), not the config file's. You cannot make a config file
from it.

## Restore the whole hub

You restore from a nightly database copy, with the hub stopped. The copy replaces `vesper.db`. Remove
the `vesper.db-wal` and `vesper.db-shm` beside it: they belong to the old database. The hub's image
has no shell and no `cp`, so a small helper container with both volumes does the copying.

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

Scale the hub to zero, run a helper pod with both claims, copy, remove the helper, scale back up:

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

Both claims are ReadWriteOnce, so the helper can mount them only once the hub is scaled to zero. The
helper runs as uid 1000, so the restored file belongs to the hub's user.

### Then

Installed screens keep drawing from their own copy meanwhile, and browser screens keep their last
picture. A screen claimed after the backup was taken is not in it: it shows a new claim code. Sign-ins
in the backup come back with it.

### Panel calendars

The nightly copy holds the links and passwords of calendars added in the panel, encrypted. It does
**not hold the key that opens them**: that is `secret.key` in `DATA_DIR`, beside `vesper.db` (or
`VESPER_SECRET_KEY`, when you set it).

If you restore onto the same volume, the key is still there. To restore anywhere else, you need a
copy of `secret.key`, kept with your other secrets and away from the backups. Put it in the new
`DATA_DIR`, owned by the hub's user, before the hub starts.

The key exists once the first calendar is added. Copy it out, then move it to where you keep secrets:

```sh
docker cp vesper:/data/secret.key .
```

On Kubernetes, read it from the helper pod [above](#kubernetes), which has both claims.

Without the key, everything else is restored. Those calendars say they cannot be read, and you add
them or sign in to them again.

A backup from before the first calendar was added does not know there was one. After restoring it, a
screen may keep showing the old events. To clear them, add any calendar in the panel and remove it
again; the events go at the screens' next update.

## What is not backed up

| What | Why |
|---|---|
| A screen's own key and copy of its data | They are on the device. A lost screen is claimed again in a minute |
| A password set with `VESPER_PASSWORD_HASH` | It is in the hub's environment, not its database. Keep the hash with your other secrets, or make a new one ([sign-in](/docs/hub/sign-in/)) |
| The config | It is your file: keep it with your other config |
| `secret.key` | Together with the backup, it would open the calendars' links and passwords: keep it apart ([panel calendars](#panel-calendars)) |
| Panel calendars, in the YAML file | Only the database copy has them, encrypted. Export and Import leave them out |
