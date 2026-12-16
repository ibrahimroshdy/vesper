---
title: Behind a reverse proxy
description: The panel over TLS behind a proxy - the Secure cookie, the client's address for the sign-in throttle, and why walls keep a plain HTTP door of their own.
---

Put the panel behind TLS when it is reached from anywhere but your own desk. The hub itself speaks
plain HTTP on one port; a reverse proxy (Caddy, nginx, Traefik, an ingress controller) adds TLS in
front of it. Two settings tell the hub about the proxy, and walls keep a door that does not go
through it.

| Set | To | Why |
|---|---|---|
| `VESPER_COOKIE_SECURE` | `1` | The session cookie gets `Secure`: the browser sends it only over HTTPS |
| `VESPER_TRUSTED_PROXIES` | The proxy's address or range | The sign-in throttle counts each client by its own address, not the proxy's |
| `VESPER_WALL_URL` | The hub's own port, plain HTTP | What `/install` gives new walls: the door that skips the proxy |

## The host and the path

Give the hub a host name of its own and proxy the whole of it, from `/`: the panel, its cookie
(`Path=/`) and the API sit at fixed paths from the root, and the docs at `/docs`, so a sub-path of
another site is not supported. Nothing in the panel needs WebSockets.

For example, with Caddy, which adds `X-Forwarded-For` by itself:

```text
vesper.example.com {
	reverse_proxy 192.168.1.10:7900
}
```

With nginx, the same in a `server` block for `vesper.example.com`:

```text
location / {
    proxy_pass http://192.168.1.10:7900;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
}
```

On Kubernetes the Ingress in `deploy/kubernetes` is this proxy ([Kubernetes](/docs/hub/kubernetes/)).

## The cookie

The session cookie is `vesper_session`, `HttpOnly`, `SameSite=Strict`, 30 days. With
`VESPER_COOKIE_SECURE=1` it is also `Secure`. Set it only when every way to the panel is HTTPS: a
browser drops a `Secure` cookie on plain HTTP, so signing in on the plain door then does not hold.

## The client's address

The hub counts sign-in attempts per address (5 a minute each, 30 for the whole hub) and shows each
wall's address in the panel. By default that address is the TCP peer's. Behind a proxy every peer
is the proxy, so every client shares one count.

`VESPER_TRUSTED_PROXIES` lists the proxies, as addresses or ranges separated by commas:

| Proxy | Example |
|---|---|
| On the same machine | `127.0.0.1` |
| Another container on the same Docker network | The network's range, `172.16.0.0/12` covers Docker's default ones |
| An ingress controller | The cluster's pod range, such as `10.42.0.0/16` |

When the peer is one of them, the hub reads `X-Forwarded-For` from the right and takes the first
hop that is not a proxy itself. Anyone else's `X-Forwarded-For` is ignored, so a client talking to
the hub directly cannot choose the address it is counted as. A bad entry stops the hub at start,
naming the variable ([sign-in](/docs/hub/sign-in/#sessions)).

## Why walls skip the proxy

A drawing wall speaks only plain HTTP: it refuses an `https://` hub address rather than quietly
fall back. That is on purpose. A wall on the LAN has nothing secret to fetch (its key can read its
own layout and data and nothing else), and it should keep drawing whether or not your DNS, proxy
or certificate renewal is up today.

So walls use the hub's own port: with Docker or Compose, the published port
(`http://192.168.1.10:7900`); on Kubernetes, the `vesper-walls` NodePort. That address is
`VESPER_WALL_URL`. A browser wall at `/display` works through either door; on the plain one it
keeps working when the proxy does not.

The panel can use the plain door too, from your own network; with `VESPER_COOKIE_SECURE=1` set,
sign in through the proxy.
