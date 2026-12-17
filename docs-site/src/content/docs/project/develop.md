---
title: Develop
description: Build and test Vesper from a checkout - the crates, the panel, these docs, the pictures, and how CI runs it all.
---

| You need | |
|---|---|
| Rust | 1.84 exactly: the workspace's `rust-version` pins dependency resolution, so a crate that needs a newer compiler is pinned back, never the toolchain bumped. Never `cargo update` blindly |
| Node | 22 or newer, for the panel (`web/`) and these docs (`docs-site/`) |
| For the pictures | `cwebp`, `dwebp`, ImageMagick, `curl`, `jq`, `openssl`; Playwright's Chromium for the panel's |

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
(cd web && npm ci && npm run build && npm run check)           # the panel, embedded at build time
(cd docs-site && npm ci && npm run build && npm test)          # these docs, embedded at build time
CONFIG_PATH=config/dashboard.example.yaml PORT=7900 cargo run --release -p vesper -- serve
cargo run --release -p vesper-core --example preview -- out.png --screen homelab   # one frame from the recorded payloads
cargo run --release -p vesper -- kiosk --hub http://localhost:7900 --state /tmp/vesper-wall --display png:/tmp/wall
(cd web && VITE_MOCK=1 npm run dev)                            # the panel against its mock hub, no Rust
tools/docs-shots.sh                                            # every picture in these docs
```

A hub from a checkout needs `DATA_DIR` (and `VESPER_PASSWORD_HASH` to sign in):

```bash
DATA_DIR=/tmp/vesper-data VESPER_PASSWORD_HASH='$argon2id$...' VESPER_WALL_URL=http://192.168.1.10:7900 \
  CONFIG_PATH=config/dashboard.example.yaml PORT=7900 cargo run --release -p vesper -- serve
```

## The crates

| Crate | Job |
|---|---|
| `vesper-types` | The wire contract: every payload carries its source and read time; the layout; what a wall and the hub say |
| `vesper-core` | Sun and moon maths, the sun-coloured palette, the screens, widgets and templates. Pure: same inputs, same pixels |
| `vesper-server` | The API, widgets with stale-on-error caching, and the hub: SQLite, sign-in, owner and wall routes, pictures, backups, the installer |
| `vesper-kiosk` | The wall: poller and hub client, DRM, fbdev and PNG displays |
| `vesper` | The binary: `serve`, `kiosk`, `preview`, `probe`, `hash-password`, `notices`, `version`. Embeds the panel and these docs |

The renderer keeps one invariant above all: a per-second partial update equals a full redraw.
Golden frame hashes are per platform (`crates/vesper-core/tests/golden/`); a platform with no file
passes vacuously.

## The docs

These pages are `docs-site/`: Astro Starlight, versions pinned exactly. `npm run build` first
writes the generated pages (every widget and template from `fixtures/hub/catalog.json`, the
palette from `web/src/tokens.css`, the decisions log), then builds and checks every internal link
and heading anchor. `npm test` checks that every widget and template has its page, that the
environment page matches every variable the Rust code reads, and the house rules: no middle dots,
no emoji, no ellipsis characters.

Pages link to each other as `/docs/...`. The build rewrites that to its base, so one source builds
both copies:

| Variable | Default | What it does |
|---|---|---|
| `VESPER_DOCS_BASE` | `/docs` | The path the docs are served under. `/docs` for the copy each hub embeds; `/vesper` for a project site |
| `VESPER_DOCS_SITE` | unset | The site's origin, `https://<owner>.github.io`, for a published copy. Set, the docs also name the release they describe |
| `APP_VERSION` | unset | That release, `vX.Y.Z`, shown on a published copy |

These are read when the docs are built, never by the `vesper` binary. Run `npm test` with the
same `VESPER_DOCS_BASE` the build had. `.github/workflows/docs-pages.yml` publishes a copy to
GitHub Pages, by hand and only from a public repository.

The pictures are real: `tools/docs-shots.sh wall` renders the wall with the preview example from
`fixtures/live`, with the demo homelab in `fixtures/demo` over it; `cards` has a throwaway hub
draw the identify and calibration cards; `panel` photographs the panel against a throwaway hub
on this machine, bound to 127.0.0.1, with a random password it never writes down.

## CI

`.github/workflows/ci.yml`: on a pull request, the tests (the panel build, the docs build and
tests, clippy, the Rust tests, the panel's checks). On a push to `main`, the same, then a release
([releases](/docs/project/releases/)).
