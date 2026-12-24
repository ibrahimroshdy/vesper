---
title: Sign-in and password
description: Choose the Vesper panel's password on the first visit, reset a forgotten one, or set it as an argon2id hash. How signed-in sessions work.
---

There is one owner and one password. The hub keeps only the password's argon2id hash.

## The first visit

A new hub has no password. Open the panel, and it asks for one: **Choose a password for this hub**, 12
characters or more. **Set password** signs you in.

Whoever opens the panel first chooses the password, so open it right after you start the hub. If
someone else was first, [set a new one](#a-new-password): that signs them out.

Until there is a password, screens and the widgets work, and sign-in answers 503: "This hub has no
password yet; open the panel and choose one".

## A new password

Forgotten, or time for another: run this on the machine the hub runs on. It asks for the new password
twice.

| Hub on | Command |
|---|---|
| Docker | `docker exec -it vesper vesper password` |
| Docker Compose | `docker compose exec vesper vesper password` |
| Kubernetes | `kubectl -n vesper exec -it deploy/vesper -- vesper password` |

The new password works at once, and every browser signs in again. On a hub that takes its password
from `VESPER_PASSWORD_HASH`, change it [there](#change-the-hash) instead.

## Set it as a hash instead

`VESPER_PASSWORD_HASH` gives the hub its password from outside. The panel then never asks for a first
one, and the password can be changed only there. This suits Kubernetes, and any setup whose
configuration is kept in files.

Make the hash:

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
```

In place of `vX.Y.Z`, put the release your hub runs, or [the
newest](/docs/hub/docker/#find-the-release). From a checkout:
`cargo run -q --release -p vesper -- hash-password`.

It asks twice, hides what you type, and refuses a mismatch or fewer than **12 characters**. Only
the hash goes to standard output (`$argon2id$v=19$m=...`), so `vesper hash-password > hash.txt`
saves nothing else. From a pipe it reads two lines and asks nothing.

Give it to the hub:

| Where | How |
|---|---|
| Docker | `-e VESPER_PASSWORD_HASH='$argon2id$...'`, in single quotes ([Docker](/docs/hub/docker/)) |
| Docker Compose | `VESPER_PASSWORD_HASH='$argon2id$...'` in a `.env` file beside `compose.yaml`, in single quotes so Compose takes the `$` signs as they are ([Compose](/docs/hub/compose/)) |
| Kubernetes | A Secret the Deployment reads, never committed in plain text ([Kubernetes](/docs/hub/kubernetes/#the-password)) |

| Hash | Hub |
|---|---|
| Unset or empty | Starts. The password is the one chosen in the panel |
| An argon2 PHC string | Starts. That is the password, even when one was chosen in the panel before |
| Anything else | Refuses to start, naming `VESPER_PASSWORD_HASH`, before it makes its database. The usual cause: the hash was not in single quotes, so the shell took its `$` signs for variables |

### Change the hash

1. Run `hash-password` as above and type the new password twice.
2. Replace `VESPER_PASSWORD_HASH` and restart the hub.
3. Browsers already signed in stay signed in. Sign them out in **Settings** if you want everyone to
   use the new password.

## Sessions

| | |
|---|---|
| Cookie | `vesper_session`, HttpOnly, SameSite=Strict, 30 days. `Secure` with `VESPER_COOKIE_SECURE=1`; signing in over plain HTTP is then refused, and so is choosing the first password ([reverse proxy](/docs/hub/reverse-proxy/#the-cookie)) |
| Where kept | The hub's database: a hash of the token, the browser, and when it was last seen |
| End one | **Settings**, **Signed in**: **Sign out** on any session, or sign out of this one |
| Limit | 5 sign-ins a minute per address, 30 for the whole hub. Each counts before its password is checked, so a burst sent at once meets the same limit; a right password does not count. One password is checked at a time (argon2 takes about 19 MiB for each). The counts are kept in memory |
| Address | The one the connection comes from. Behind a proxy, the address it adds in `X-Forwarded-For`, but only when `VESPER_TRUSTED_PROXIES` names that proxy ([environment](/docs/hub/environment/)) |
