#!/bin/sh
# The documentation's live demo: the panel with an example hub inside the page (web/src/demo/) and
# the screen's own renderer as WebAssembly (crates/vesper-demo). Built to web/dist-demo/, and
# copied to a folder when one is named:
#
#   tools/demo.sh [docs-site/dist/demo]
#
# VESPER_DOCS_BASE, VESPER_DOCS_SITE and APP_VERSION as for the documentation (docs-site/lib/base.mjs).
# Needs the wasm target (rustup target add wasm32-unknown-unknown) and web/node_modules.
set -eu
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
RUSTFLAGS="-C target-feature=+simd128" \
  cargo build --release --locked --target wasm32-unknown-unknown -p vesper-demo
cp "$target/wasm32-unknown-unknown/release/vesper_demo.wasm" web/src/demo/
(cd web && ./node_modules/.bin/tsc -b && ./node_modules/.bin/vite build -c vite.demo.config.ts --logLevel warn)
if [ $# -gt 0 ]; then
  mkdir -p "$1"
  cp -R web/dist-demo/. "$1/"
fi
