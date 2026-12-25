---
title: Develop and test Vesper
description: Build and test Vesper from source. The Rust crates, the web panel, the documentation site, the pictures, and what runs in CI.
---

| You need | |
|---|---|
| Rust | 1.84 exactly. The workspace's `rust-version` decides which versions of the crates are used. When a crate needs a newer compiler, keep an older version of the crate, not a newer Rust. Do not run `cargo update` without checking what it changes |
| Node | 22 or newer, for the panel (`web/`) and this documentation (`docs-site/`) |
| For the pictures | `cwebp`, `curl`, `jq`, `openssl`, `python3`, and Playwright's Chromium for pictures of the panel |

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check

# The panel, embedded in the program at build time: build it before you run the hub.
(cd web && npm ci && npm run build && npm run check)

# The documentation, a site of its own.
(cd docs-site && npm ci && npm run build && npm test)

# Without DATA_DIR: no panel, only the default screen in a browser and the widget API.
CONFIG_PATH=config/dashboard.example.yaml PORT=7900 cargo run --release -p vesper -- serve

# One picture of a page, from the recorded data.
cargo run --release -p vesper-core --example preview -- out.png --page homelab

# A screen that draws to PNG files, for a hub with DATA_DIR (below).
cargo run --release -p vesper -- kiosk --hub http://localhost:7900 --state /tmp/vesper-screen --display png:/tmp/screen

# The panel with a pretend hub: no Rust needed.
(cd web && VITE_MOCK=1 npm run dev)

# Every picture in this documentation.
tools/docs-shots.sh
```

To run the whole hub from a checkout, set `DATA_DIR`:

```bash
DATA_DIR=/tmp/vesper-data CONFIG_PATH=config/dashboard.example.yaml PORT=7900 \
  cargo run --release -p vesper -- serve
```

Open `http://localhost:7900/` and choose a password. For the QR on the claim card, add `VESPER_HUB_URL`
with this machine's address on your network ([environment](/docs/hub/environment/)).

## The crates

| Crate | Job |
|---|---|
| `vesper-types` | What the parts send each other: the widgets' data, each with its source and the time it was read; the layout; what a screen and the hub say |
| `vesper-core` | The sun and moon maths, the palette that follows the sun, the pages, widgets and templates. The same input always gives the same pixels |
| `vesper-server` | The API, the widgets (which keep their last data when a source fails), and the hub: SQLite, sign-in, the owner's and the screens' routes, the agents' tools, pictures, backups, the installer |
| `vesper-kiosk` | The screen program: asks the hub for its layout and data, and draws to DRM, fbdev or PNG files |
| `vesper-demo` | The renderer as WebAssembly, for the live demo beside this documentation |
| `vesper` | The program itself, with the panel embedded: the hub, the screen program and the [command line](/docs/agents/). `vesper help` lists its commands |

The renderer has one rule above all: updating part of a picture every second gives the same pixels as
drawing the whole picture again. The tests compare pictures by hashes kept for each platform
(`crates/vesper-core/tests/golden/`). On a platform with no such file, that test passes without checking
anything.

Why things are the way they are, the design and data decisions, is in the [decisions
log](https://github.com/ibrahimroshdy/vesper/blob/main/docs/design/decisions.md).

## The docs

These pages are in `docs-site/`, made with Astro Starlight, with every version pinned exactly.

| Command | What it does |
|---|---|
| `npm run build` | Writes the generated pages (one for each widget and template from `fixtures/hub/catalog.json`, the gallery of pages, and the palette from `web/src/tokens.css`). Then builds the site and checks every internal link and heading anchor |
| `npm test` | Checks that every widget and template has its page, that the environment page has every variable the Rust code reads, that every page has a title and description of its own, and the house rules: no middle dots, no emoji, no ellipsis characters |

The documentation is a site of its own, [ibrahimroshdy.com/vesper](https://ibrahimroshdy.com/vesper/). It
is not in the hub or its image: a hub's `/docs` sends the browser there.
`.github/workflows/docs-pages.yml` publishes it to GitHub Pages. It is run by hand, and only from a
public repository.

Pages link to each other as `/docs/...`, and the build changes that to the path the site is served
under:

| Variable | Default | What it does |
|---|---|---|
| `VESPER_DOCS_BASE` | `/docs` | The path the site is served under; `/vesper` for the published one |
| `VESPER_DOCS_SITE` | unset | The origin the published site is read at: the custom domain where there is one, else `https://<owner>.github.io`. The canonical addresses, the sitemap and the share picture use it. When it is set, the site also names the release it describes |
| `APP_VERSION` | unset | That release, `vX.Y.Z` |

They are read when the site is built, never by the `vesper` program. Run `npm test` with the same
variables the build had.

The pictures are real. `tools/docs-shots.sh` makes them all, or one kind:

| Argument | Makes |
|---|---|
| `screen` | The pages, the shapes and text sizes, and the claim and offline cards, drawn from the recorded data in `fixtures/live` with the example home and homelab in `fixtures/demo` over it |
| `cards` | The identify and calibration cards, a message and an Agenda page, drawn by a test hub |
| `panel` | The panel, photographed with a test hub on this machine only (127.0.0.1), with a random password that is never written down |
| `share` | The README's first picture and the one a shared link shows, from the live demo |

## CI

`.github/workflows/ci.yml` runs the tests on a pull request: the panel's build, the documentation's
build and tests, the live demo's build, formatting, clippy, the Rust tests and the panel's checks. On a
push to `main` it runs the same, then makes a release ([releases](/docs/project/releases/)).
