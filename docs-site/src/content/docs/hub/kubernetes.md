---
title: Kubernetes
description: Run Vesper on Kubernetes or K3s from plain manifests. One Deployment, two volumes, two Services and an Ingress for the panel.
---

`deploy/kubernetes/` in the repository: plain manifests and a Kustomize file. Edit four things,
apply, then set the password.

```sh
git clone https://github.com/ibrahimroshdy/vesper
cd vesper
```

| File | What |
|---|---|
| `kustomization.yaml` | The namespace (`vesper`), the release to run, the config as a ConfigMap |
| `namespace.yaml` | The namespace |
| `vesper.yaml` | The Deployment, its two volume claims, and two Services |
| `ingress.yaml` | The panel over TLS |
| `dashboard.yaml` | Your config ([config](/docs/hub/config/)) |

## Edit

<div class="vd-steps">

1. `kustomization.yaml`: `newTag` to the release you run, `vX.Y.Z` ([the
   newest](/docs/hub/docker/#find-the-release)).
2. `vesper.yaml`: `VESPER_HUB_URL` to a node's LAN address and the screens' NodePort,
   `http://192.168.1.10:30790`, and `VESPER_PANEL_URL` to the panel's host below.
3. `ingress.yaml`: your host (`vesper.example.com`), your ingress class, your certificate.
4. `dashboard.yaml`: your place and your sources. The place is read on the first start only; after
   that, the panel changes it.

</div>

## Apply

```sh
kubectl kustomize deploy/kubernetes
kubectl apply -k deploy/kubernetes
```

The first command shows what will be applied, the second applies it. Or point your GitOps tool at
the folder. The hub starts without a password: next, [set one](#the-password).

## What is in it

| Part | What | Why |
|---|---|---|
| Deployment `vesper` | One replica, `Recreate`, uid 1000, read-only root, every capability dropped | SQLite on a ReadWriteOnce volume: two pods writing one file would corrupt it. Screens carry on for the seconds the hub is away |
| Claim `vesper-data` | 1Gi at `/data` | `vesper.db`: a layout is a few KB, years of edits a few MB |
| Claim `vesper-backups` | 1Gi at `/backups` | 14 nightly database copies and 14 YAML exports ([backups](/docs/hub/backups/)) |
| ConfigMap `vesper-config` | `dashboard.yaml` at `/config/dashboard.yaml`, from `configMapGenerator` | Its name carries a hash of the content, so an edit rolls the pod: the hub reads the config once, at start |
| Service `vesper` | ClusterIP, port 8080 | The panel, behind the Ingress |
| Service `vesper-screens` | NodePort 30790 (any free port from 30000 to 32767) | The screens' door, plain HTTP on every node's address |
| Ingress `vesper` | TLS for `vesper.example.com` | The panel over HTTPS, with `VESPER_COOKIE_SECURE=1` set in the Deployment |

Requests 20m CPU and 48Mi, limit 192Mi ([requirements](/docs/hub/requirements/)). Probes:
`/api/v1/health/ready` for startup and readiness, `/api/v1/health` for liveness. A bad config
stops the hub before it answers anything: a CrashLoopBackOff, with one log line that names the key.

## Two doors

The panel goes through the Ingress, with TLS. Screens do not. An installed screen speaks only plain
HTTP, on purpose, and a screen should keep working when your DNS, ingress controller or certificate
is down. So screens get a Service of their own, a NodePort on every node, and `VESPER_HUB_URL`
names it. A `LoadBalancer` Service with a fixed LAN address works as well. More in
[reverse proxy](/docs/hub/reverse-proxy/).

## The password

There are two ways:

| | |
|---|---|
| In the panel | Open it right after you apply: it asks you to choose a password, 12 characters or more. Whoever opens it first chooses it |
| In a Secret | The Deployment reads the password's hash, `VESPER_PASSWORD_HASH`, from a Secret named `vesper`. The panel then never asks. Pick this to keep the password with your manifests |

The hub starts with or without the Secret. It goes in the `vesper` namespace, so apply the manifests
first. Then make the hash and the Secret. Never commit the Secret in plain text:

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
kubectl -n vesper create secret generic vesper --from-literal=VESPER_PASSWORD_HASH='$argon2id$...'
kubectl -n vesper rollout restart deploy/vesper
```

The same Secret can carry two more keys, both optional:

| Key | For |
|---|---|
| `VESPER_MESSAGE_TOKEN` | The token that may send [messages](/docs/hub/messages/). Add `--from-literal=VESPER_MESSAGE_TOKEN=` with the output of `openssl rand -hex 32` |
| `IMMICH_API_KEY` | An Immich key for [photos](/docs/feeds/photos/). Uncomment its lines in `vesper.yaml` |

With GitOps, encrypt the Secret with the tool you already use for secrets, and keep it beside
these files. A forgotten password, and the rest: [sign-in](/docs/hub/sign-in/).

## Behind the Ingress

Set `VESPER_TRUSTED_PROXIES` in `vesper.yaml` to your cluster's pod range. The sign-in limit then
counts each client by its own address, not the ingress controller's
([reverse proxy](/docs/hub/reverse-proxy/#the-clients-address)).

## Check it

```sh
kubectl -n vesper get pods
kubectl -n vesper logs deploy/vesper --tail=30
curl -s http://192.168.1.10:30790/api/v1/health
```

Prometheus: [monitoring](/docs/hub/monitoring/). Upgrades: change `newTag`, apply
([upgrades](/docs/hub/upgrades/)). Restore: [backups](/docs/hub/backups/#kubernetes).
