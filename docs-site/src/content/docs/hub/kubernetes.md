---
title: Kubernetes
description: Run Vesper, the self-hosted screen dashboard, on Kubernetes or K3s - plain manifests, with one Deployment, two volumes, two Services, an Ingress.
---

`deploy/kubernetes/` in the repository: plain manifests and a Kustomize file. Edit four things,
apply, then add the password.

```sh
git clone https://github.com/ibrahimroshdy/vesper
cd vesper
```

| File | What |
|---|---|
| `kustomization.yaml` | The namespace (`vesper`), the release to run, the config as a ConfigMap |
| `namespace.yaml` | The namespace |
| `vesper.yaml` | The Deployment, its two volume claims, and two Services |
| `ingress.yaml` | The panel and the docs over TLS |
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

The first shows what will be applied, the second applies it. Or point your GitOps tool at the
folder. The hub starts without a password: next, [make one](#the-password).

## What is in it

| Part | What | Why |
|---|---|---|
| Deployment `vesper` | One replica, `Recreate`, uid 1000, read-only root, every capability dropped | SQLite on a ReadWriteOnce volume: two pods writing one file is corruption. Screens draw through the seconds the hub is away |
| Claim `vesper-data` | 1Gi at `/data` | `vesper.db`: a layout is a few KB, years of edits a few MB |
| Claim `vesper-backups` | 1Gi at `/backups` | 14 nightly database copies and 14 YAML exports ([backups](/docs/hub/backups/)) |
| ConfigMap `vesper-config` | `dashboard.yaml` at `/config/dashboard.yaml`, from `configMapGenerator` | Its name carries a hash of the content, so an edit rolls the pod: the hub reads the config once, at start |
| Service `vesper` | ClusterIP, port 8080 | The panel and the docs, behind the Ingress |
| Service `vesper-screens` | NodePort 30790 (any free port from 30000 to 32767) | The screens' door, plain HTTP on every node's address |
| Ingress `vesper` | TLS for `vesper.example.com` | The panel over HTTPS, with `VESPER_COOKIE_SECURE=1` set in the Deployment |

Requests 20m CPU and 48Mi, limit 192Mi ([requirements](/docs/hub/requirements/)). Probes:
`/api/v1/health/ready` for startup and readiness, `/api/v1/health` for liveness. A bad config
stops the process before it listens, naming the key: a CrashLoopBackOff with one clear log line.

## Two doors

The panel goes through the Ingress, with TLS. Screens do not: a installed screen speaks only plain HTTP
(no TLS client, on purpose), and a screen should keep drawing whether or not your DNS, ingress
controller or certificate is up. So screens get their own Service, a NodePort on every node, and
`VESPER_HUB_URL` names it. A `LoadBalancer` Service with a fixed LAN address works as well. More
in [reverse proxy](/docs/hub/reverse-proxy/).

## The password

The Deployment reads `VESPER_PASSWORD_HASH` from a Secret named `vesper`, and starts without it
(sign-in answers 503, screens still work). The Secret goes in the `vesper` namespace, so apply the
manifests first. Make the hash, then the Secret, and never commit it in plain text:

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
kubectl -n vesper create secret generic vesper --from-literal=VESPER_PASSWORD_HASH='$argon2id$...'
kubectl -n vesper rollout restart deploy/vesper
```

The same Secret can carry `VESPER_MESSAGE_TOKEN`, the token that may send
[messages](/docs/hub/messages/) (optional; add `--from-literal=VESPER_MESSAGE_TOKEN=` with the
output of `openssl rand -hex 32`), and `IMMICH_API_KEY`, an Immich key for
[photos](/docs/feeds/photos/) (uncomment its lines in `vesper.yaml`).

With GitOps, encrypt the Secret with the tool you already use for secrets, and keep it beside
these files.

## Behind the Ingress

Set `VESPER_TRUSTED_PROXIES` in `vesper.yaml` to your cluster's pod range, so the sign-in
throttle counts each client by its own address and not the ingress controller's
([reverse proxy](/docs/hub/reverse-proxy/#the-clients-address)).

## Check it

```sh
kubectl -n vesper get pods
kubectl -n vesper logs deploy/vesper --tail=30
curl -s http://192.168.1.10:30790/api/v1/health
```

Prometheus: [monitoring](/docs/hub/monitoring/). Upgrades: change `newTag`, apply
([upgrades](/docs/hub/upgrades/)). Restore: [backups](/docs/hub/backups/#kubernetes).
