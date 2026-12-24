# Contributing to Vesper

Thank you for wanting to help. Vesper is a screen dashboard: one Rust binary that is both the hub
(the API, the panel, the docs) and the screen that draws the pages, plus the panel (`web/`, React)
and the docs (`docs-site/`, Starlight).

The project is maintainer-led. For anything larger than a fix, open an issue first, so the work
fits Vesper's design before you write it.

## Prerequisites

- **Rust 1.84**, the workspace's `rust-version`. The lockfile is resolved for it: never run
  `cargo update`, and add a crate only at a version that builds on 1.84.
- **Node 22**, for the panel and the docs.
- **Python 3**, for `tools/make_notices.py`.

## Build

The binary embeds the panel and the docs, so build them first:

```sh
(cd web && npm ci && npm run build)
(cd docs-site && npm ci && npm run build)
cargo build --release -p vesper
```

Run the widget API and the screen in a browser at `http://localhost:7900/`:

```sh
CONFIG_PATH=config/dashboard.example.yaml PORT=7900 cargo run --release -p vesper -- serve
```

The panel alone, against an in-memory mock hub: `(cd web && VITE_MOCK=1 npm run dev)`. A screen
drawn to PNG files instead of a page:
`cargo run --release -p vesper -- kiosk --display png:/tmp/screen --frames 3 --endpoint http://localhost:7900`.

## Tests

Run all of these before a pull request:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd web && npm run check)
(cd docs-site && npm run build && npm test)
python3 tools/make_notices.py --check
```

- **Write the failing test first**, then the code.
- Tests pin `TZ=Africa/Cairo`.
- The screen's pixels are hashed per platform (`crates/vesper-core/tests/golden/`). A deliberate
  visual change re-blesses them: `VESPER_BLESS=1 cargo test -p vesper-core --test golden`.
- **Dependencies:** a new crate or npm package that ships must carry a licence on the allowlist
  in `tools/make_notices.py`. Run `python3 tools/make_notices.py` and commit the regenerated
  `THIRD-PARTY-NOTICES.txt` with it.

## Commits

- One topic per commit, with a plain message that says what changed and why.
- **No AI attribution, anywhere:** commit messages, authors, co-author trailers, pull-request
  descriptions and release notes never name an AI tool or assistant. No `Co-Authored-By` lines
  for one, no "Generated with" lines. The author is the person who contributes the change.
- Pull requests go to `main`, and every change that lands there is released.

## Sign the CLA once

Sign the [Contributor License Agreement](CLA.md) once, on your first pull request: a bot asks you
to reply with a comment, and that covers every later contribution. Vesper is AGPL-3.0-only; the
CLA also lets the maintainer offer Vesper under other terms. You keep the copyright in your work.

## Security issues

Never in a public issue. See [`SECURITY.md`](SECURITY.md).
