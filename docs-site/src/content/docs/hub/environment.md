---
title: Environment
description: Every environment variable of Vesper, for the hub, for a screen and for the command line, with its default and what happens without it.
---

Every variable the `vesper` binary reads. A test (`docs-site/tests/env.test.mjs`) reads the
Rust sources and fails when one is missing here, or when a row names one the code no longer reads.

## The hub (`vesper serve`)

| Variable | Default | What it does |
|---|---|---|
| `DATA_DIR` | `/data` in the image; unset from source | Turns the hub on: `vesper.db` lives here, created and seeded with **Living room** from the config on first start. Unset or empty: the plain widget API, `/` is the live screen |
| `VESPER_PASSWORD_HASH` | unset | The password as an argon2id PHC string, from `vesper hash-password`. Unset: the one chosen in the panel on the first visit. Not argon2, or cut short: the hub refuses to start, naming the variable ([sign-in](/docs/hub/sign-in/)) |
| `VESPER_HUB_URL` | unset | How screens reach the hub, `http://<lan-address>:<port>` (`http://192.168.1.10:7900`). Filled into `/install`. Unset: `/install` and the panel's **Add a screen** use the address they were opened at; when no screen could use that one (`localhost`, or an address behind TLS), both say how to set this. An `https://` address, or one without `http://`, counts as unset, with a warning in the log: screens speak plain HTTP. Its name before 0.7, `VESPER_WALL_URL`, still works ([reverse proxy](/docs/hub/reverse-proxy/#why-screens-skip-the-proxy)) |
| `VESPER_PANEL_URL` | unset | The panel's address as you type it in a browser, `https://vesper.example.com`. Waiting screens get it with their code: the claim card prints it and carries a QR that opens the claim sheet there. Unset: `VESPER_HUB_URL`, where the panel is too, unless that is plain HTTP and `VESPER_COOKIE_SECURE` is `1`; without either the card shows the code and "Open your Vesper panel", no address and no QR. Not an `http://` or `https://` address, or over 100 characters: the hub refuses to start, naming the variable ([claim](/docs/screens/claim/)) |
| `BACKUP_DIR` | `/backups` in the image; unset from source | Where the nightly copy goes (03:15 local): `vesper-YYYY-MM-DD.db` and `.yaml`, 14 of each. Unset or empty: no backups ([backups](/docs/hub/backups/)) |
| `VESPER_MESSAGE_TOKEN` | unset | The token that may send, list and end [messages](/docs/hub/messages/) as `Authorization: Bearer <token>`, and nothing else. Make one with `openssl rand -hex 32`. Unset or empty: only the panel sends messages. Shorter than 32 characters or not visible ASCII: the hub refuses to start, naming the variable, never the value |
| `VESPER_SECRET_KEY` | unset | The key that encrypts the links and passwords of the [calendars added in the panel](/docs/feeds/calendar/#what-is-stored): exactly 64 hex characters, from `openssl rand -hex 32`. Unset or empty: the hub makes one in `DATA_DIR/secret.key` (mode 0600) the first time it needs it. Anything else: the hub refuses to start, naming the variable, never the value. Set it, change it or remove it later and the calendars saved with the other key must be added or signed in to again |
| `VESPER_COOKIE_SECURE` | unset | `1` adds `Secure` to the session cookie, and refuses a sign-in over plain HTTP, where the browser would drop it. Set it when the panel is behind TLS ([reverse proxy](/docs/hub/reverse-proxy/#the-cookie)) |
| `VESPER_TRUSTED_PROXIES` | unset | The proxies in front of the hub whose `X-Forwarded-For` names the client, addresses or ranges separated by commas (`10.42.0.0/16, 127.0.0.1`). Anyone else's header is ignored, so a client talking to the hub directly cannot choose the address the sign-in throttle counts. Unset: every address is the TCP peer's. A bad entry: the hub refuses to start, naming the variable ([sign-in](/docs/hub/sign-in/)) |
| `VESPER_KIOSK_DIR` | `/opt/vesper/kiosk` | Where `/kiosk/vesper?arch=` finds `<arch>/vesper` for new and updating screens |
| `CONFIG_PATH` | `config/dashboard.example.yaml`; `/config/dashboard.yaml` in the image | The config file ([config](/docs/hub/config/)). `--config PATH` wins |
| `PORT` | `8080` | The port. `--port N` wins |
| `HOST` | `0.0.0.0` | The address to bind. `127.0.0.1` keeps a test hub on this machine |
| `LOG_LEVEL` | `info` | `error`, `warn`, `info` or `debug`, to stderr |
| `HOSTNAME` | the system's | The host widget's machine name, when neither the kernel nor `/etc/hostname` gives one. The host widget is the machine the hub runs on: HOMELAB calls it **Hub** |

A calendar feed's address can also come from a variable whose name you choose in the config
(`urlEnv`, [calendar feeds](/docs/feeds/calendar/)), so a private address stays out of the file.
The hub reads it at start; unset, empty or not an `http` or `https` address, the hub refuses to
start, naming the config key, never the value. The Immich API key for
[photos](/docs/feeds/photos/) comes the same way, from the variable `apiKeyEnv` names
(`IMMICH_API_KEY` in the examples); unset or empty, the hub refuses to start.

## Both

| Variable | Default | What it does |
|---|---|---|
| `APP_VERSION` | baked in at build time, else `vX.Y.Z-dev` from `Cargo.toml` | The release label (`vX.Y.Z`): `/api/v1/health`, `/metrics`, `vesper version`, the screen's top bar. CI passes it as a build argument |
| `GIT_SHA` | `dev` | The commit, in `/api/v1/health` and `/metrics` |

## A screen (`vesper kiosk`)

The installer writes these as flags in the service; the variables are the fallback.

| Variable | Flag | What it does |
|---|---|---|
| `VESPER_HUB` | `--hub URL` | The hub's screen address. Makes the screen belong to the hub: enrol, claim code, then its layout. `http://` only |
| `VESPER_STATE` | `--state DIR` | Its key, last layout and last data. Default `/var/lib/vesper` |
| `VESPER_THEME` | `--theme` | Pin `day`, `night` or `deep`; `auto` follows the sun. A layout's own theme wins on a hub screen |
| `VESPER_ENDPOINT` | `--endpoint URL` | A screen without a hub: the plain widget API to poll. Default `http://localhost:7900` |

## The command line (`vesper screens`, `vesper mcp`)

In the hub's own container nothing needs setting ([agents](/docs/agents/#the-command-line)).

| Variable | Flag | What it does |
|---|---|---|
| `VESPER_HUB_URL` | `--hub URL` | The hub to talk to |
| `VESPER_KEY` | `--key KEY` | An agent's key, from the panel's **Settings**, **Agents** |

## For development

| Variable | What it does |
|---|---|
| `VESPER_BLESS` | Set to anything, it makes the golden frame test and the catalog test write the current output as the new expected one (`crates/vesper-core/tests/golden`, `fixtures/hub/catalog.json`) |
| `VESPER_FIT_DUMP` | A directory: the display fit tests write every problem they find there, one file per test, instead of only the first 80 (`crates/vesper-core/tests/display_fit.rs`) |
| `VESPER_PHOTO_OUT` | A file: the ignored test `a_24_megapixel_jpeg_for_measuring` writes a generated 6000 by 4000 JPEG there, to measure the hub preparing a big photo ([photos](/docs/feeds/photos/#how-a-picture-is-prepared)) |

The hub reads every zone from its config and its layouts, never from `TZ`.

The documentation has build-time variables of its own: [develop](/docs/project/develop/#the-docs).
