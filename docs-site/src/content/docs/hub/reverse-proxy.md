---
title: Behind a reverse proxy
description: Put the Vesper panel behind Caddy, nginx, Traefik or an ingress with TLS, and why screens keep a plain HTTP address of their own.
---

Put the panel behind TLS when you reach it from anywhere but your own desk. The hub itself speaks
plain HTTP on one port. A reverse proxy (Caddy, nginx, Traefik, an ingress controller) adds TLS in
front of it. Three settings tell the hub about the proxy, and a fourth gives screens an address that
does not go through it.

| Set | To | Why |
|---|---|---|
| `VESPER_COOKIE_SECURE` | `1` | The session cookie gets `Secure`: the browser sends it only over HTTPS |
| `VESPER_TRUSTED_PROXIES` | The proxy's address or range | The sign-in limit counts each client by its own address, not the proxy's |
| `VESPER_PANEL_URL` | The panel's address, `https://vesper.example.com` | The claim card's QR opens the panel there. Without it, a hub with a `Secure` cookie shows the code and no QR |
| `VESPER_HUB_URL` | The hub's own port, plain HTTP, `http://192.168.1.10:7900` | The address new screens are given. It skips the proxy. Set it here even though a hub without a proxy can do without: the panel and the installer cannot work it out from an `https://` address |

## The host and the path

Give the hub a host name of its own and proxy the whole of it, from `/`. The panel, its cookie
(`Path=/`) and the API sit at fixed paths from the root, so a sub-path of another site is not
supported. Nothing in the panel needs WebSockets.

For example, with Caddy, which adds `X-Forwarded-For` and `X-Forwarded-Proto` by itself:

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
    proxy_set_header X-Forwarded-Proto $scheme;
}
```

On Kubernetes the Ingress in `deploy/kubernetes` is this proxy ([Kubernetes](/docs/hub/kubernetes/)).

## The cookie

The session cookie is `vesper_session`, `HttpOnly`, `SameSite=Strict`, 30 days. With
`VESPER_COOKIE_SECURE=1` it is also `Secure`. A browser drops a `Secure` cookie on plain HTTP, so the
hub then refuses a sign-in there and the panel says why: "This hub accepts sign-in over HTTPS only".
The hub tells HTTP from HTTPS by the address the browser says it is on (`Origin`), else by the
proxy's `X-Forwarded-Proto`. The machine itself, `http://localhost`, is not refused.
Choosing the first password follows the same rule.

## The client's address

The hub counts sign-in attempts per address (5 a minute each, 30 for the whole hub) and shows each
screen's address in the panel. By default that is the address the connection comes from. Behind a
proxy every connection comes from the proxy, so every client shares one count.

`VESPER_TRUSTED_PROXIES` lists the proxies, as addresses or ranges separated by commas:

| Proxy | Example |
|---|---|
| On the same machine | `127.0.0.1` |
| Another container on the same Docker network | The network's range, `172.16.0.0/12` covers Docker's default ones |
| An ingress controller | The cluster's pod range, such as `10.42.0.0/16` |

When a connection comes from one of them, the hub reads `X-Forwarded-For` from the right and takes
the first address that is not a proxy itself. Anyone else's `X-Forwarded-For` is ignored, so a
client talking to the hub directly cannot choose the address it is counted as. A bad entry stops
the hub at start, naming the variable ([sign-in](/docs/hub/sign-in/#sessions)).

## Why screens skip the proxy

An installed screen speaks only plain HTTP, on purpose, and refuses an `https://` hub address. A
screen on the LAN has nothing secret to fetch: its key can read its own layout and data and nothing
else. And it should keep working when your DNS, your proxy or your certificate renewal does not.

So screens use the hub's own port: with Docker or Compose, the published port
(`http://192.168.1.10:7900`); on Kubernetes, the `vesper-screens` NodePort. That address is
`VESPER_HUB_URL`. A browser screen at `/display` works at either address. At the plain one it keeps
working when the proxy does not.

From your own network the panel works at the plain address too, unless `VESPER_COOKIE_SECURE=1` is
set: then you sign in through the proxy only.
