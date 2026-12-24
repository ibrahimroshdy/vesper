---
title: Sign-in
description: The owner's password, its hash, sessions, and how to change it.
---

One owner, one password. The hub keeps only its argon2id hash.

## Make the hash

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
```

From a checkout: `cargo run -q --release -p vesper -- hash-password`. The release to put in place of
`vX.Y.Z`: the one your hub runs, or [the newest](/docs/hub/docker/#find-the-release).

It asks twice, hides the typing, and refuses a mismatch or fewer than **12 characters**. Only
the hash goes to stdout (`$argon2id$v=19$m=...`), so `vesper hash-password > hash.txt` holds
nothing else. From a pipe it reads two lines and asks nothing.

## Give it to the hub

| Where | How |
|---|---|
| Docker | `-e VESPER_PASSWORD_HASH='$argon2id$...'`, in single quotes ([Docker](/docs/hub/docker/)) |
| Docker Compose | `VESPER_PASSWORD_HASH='$argon2id$...'` in the `.env` beside `compose.yaml`, in single quotes so Compose takes the `$` signs as they are ([Compose](/docs/hub/compose/)) |
| Kubernetes | A Secret the Deployment reads, never committed in plain text ([Kubernetes](/docs/hub/kubernetes/#the-password)) |

| Hash | Hub |
|---|---|
| Unset or empty | Starts. Sign-in answers 503; screens, the widgets and these docs work |
| An argon2 PHC string | Starts, sign-in on |
| Anything else | Refuses to start, naming `VESPER_PASSWORD_HASH`, before it makes its database. Most often the hash was not in single quotes and the shell took its `$` signs for variables |

## Sessions

| | |
|---|---|
| Cookie | `vesper_session`, HttpOnly, SameSite=Strict, 30 days. `Secure` with `VESPER_COOKIE_SECURE=1`; signing in over plain HTTP is then refused ([reverse proxy](/docs/hub/reverse-proxy/#the-cookie)) |
| Where kept | The hub's database, as a hash of the token; the browser and when it was last seen |
| Revoke | **Settings**, **Signed in**: **Sign out** on any session, or sign out of this one |
| Throttle | 5 sign-ins per address a minute, 30 for the whole hub, each counted before its password is checked, so a burst sent at once meets the same limit; a right password takes its own back off. One password check at a time (argon2 takes about 19 MiB for each). In memory |
| Address | The TCP peer's. Behind a proxy, the `X-Forwarded-For` hop it adds, only when `VESPER_TRUSTED_PROXIES` names that proxy ([environment](/docs/hub/environment/)) |

## Change the password

1. `vesper hash-password`, the new password twice.
2. Replace `VESPER_PASSWORD_HASH`, restart the hub.
3. Sessions already signed in stay signed in. Revoke them in **Settings** if the old password
   should stop working everywhere.

A lost password: make a new hash; nothing else is tied to it.
