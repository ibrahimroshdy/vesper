# No `# syntax=` directive on purpose: it makes BuildKit fetch the dockerfile
# frontend from Docker Hub before the build can start, a round trip that hung
# indefinitely on a local build here. Nothing below needs a newer frontend.
#
# One image, one binary, three jobs: the hub (`vesper serve`, the panel and the
# docs embedded in it), and the screen binary it hands out to new screens for both
# architectures.
# The runtime image is `scratch`: no shell, no libc, no CA bundle (rustls ships
# webpki roots), no tz database (chrono-tz compiles it in), no fonts (embedded).

# ---- panel -------------------------------------------------------------------
# web/package.json asks for Node >= 22; 22.23 is what node:22-alpine pointed at
# on 2026-11-11. Only the build runs here: `npm run check` needs cargo (the
# tokens test runs the css_tokens example), so CI runs it in the Rust job.
FROM node:22.23-alpine AS panel
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web ./
RUN npm run build

# ---- docs --------------------------------------------------------------------
# The documentation (Astro Starlight, docs-site/), embedded like the panel and served at /docs.
# Its build reads the repo's own sources: the panel's tokens and font, the hub's catalog (a page
# per widget and template), the decisions log and the brand icon. Same Node as the panel; its
# tests (complete widget pages, the environment table against crates/) run in CI's test job.
FROM node:22.23-alpine AS docs
WORKDIR /src/docs-site
COPY docs-site/package.json docs-site/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY docs-site ./
COPY web/src/tokens.css /src/web/src/tokens.css
COPY web/src/assets/Inter-latin.woff2 /src/web/src/assets/Inter-latin.woff2
COPY fixtures/hub/catalog.json /src/fixtures/hub/catalog.json
COPY docs/design/decisions.md /src/docs/design/decisions.md
COPY assets/brand/vesper-icon.svg /src/assets/brand/vesper-icon.svg
RUN npm run build

# ---- build -------------------------------------------------------------------
FROM rust:1.84-alpine AS build
# musl-dev: the native build, as before. zig + cargo-zigbuild: the screen binary
# for the other architecture, with bundled SQLite and ring compiled by zig's
# cross C compiler (zig carries musl headers for every target). Alpine 3.21
# packages zig 0.13.0; cargo-zigbuild 0.20.1 is the newest release that
# declares a Rust version this toolchain meets (1.74; 0.21 and later need 1.85).
RUN apk add --no-cache musl-dev zig=~0.13.0 \
 && cargo install --locked cargo-zigbuild --version 0.20.1 \
 && rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY fixtures ./fixtures
# The brand mark: served as /favicon.svg via include_str!.
COPY assets/brand ./assets/brand
# The screen installer: served at /install via include_str!.
COPY pi/install.sh ./pi/install.sh
# The licence and the notices: built into every binary (include_str! in crates/vesper), served
# at /licence.txt and /notices.txt, printed by `vesper notices`.
COPY LICENSE NOTICE THIRD-PARTY-NOTICES.txt ./
# The panel and the docs, embedded by crates/vesper/build.rs.
COPY --from=panel /web/dist ./web/dist
COPY --from=docs /src/docs-site/dist ./docs-site/dist
# The release label, baked into every binary built below (option_env! in
# crates/vesper/src/main.rs): the screen binaries the hub hands out have no
# runtime environment of the image, so `vesper version` and the screen's top bar
# read it from here. CI passes the same build-arg the runtime stage gets.
ARG APP_VERSION=dev
ENV APP_VERSION=$APP_VERSION
# The hub: the musl target links statically by default. --locked: the lockfile
# is the resolved MSRV-1.84 set; never re-resolve in CI. The same binary is the
# screen binary for this architecture, so that one is a link to /vesper rather
# than a second copy; the other architecture's is cross-built with zig.
RUN set -eu; \
    native="$(uname -m)"; \
    case "$native" in \
      x86_64) other=aarch64 ;; \
      aarch64) other=x86_64 ;; \
      *) echo "no screen binary plan for $native" >&2; exit 1 ;; \
    esac; \
    cargo build --release --locked -p vesper; \
    cargo zigbuild --release --locked -p vesper --target "$other-unknown-linux-musl"; \
    mkdir -p /out/kiosk/"$native" /out/kiosk/"$other" /out/data /out/backups; \
    cp target/release/vesper /out/vesper; \
    ln -s /vesper /out/kiosk/"$native"/vesper; \
    cp target/"$other"-unknown-linux-musl/release/vesper /out/kiosk/"$other"/vesper

# ---- runtime -----------------------------------------------------------------
FROM scratch
ARG GIT_SHA=dev
ARG APP_VERSION=dev
# Vesper is AGPL-3.0-only; the source address is the repository the README links.
LABEL org.opencontainers.image.licenses="AGPL-3.0-only" \
      org.opencontainers.image.source="https://github.com/ibrahimroshdy/vesper"
# DATA_DIR turns the hub on (screens, layouts, the panel at /); set it to an empty
# string to run the plain widget API with the live screen at /, as before.
ENV GIT_SHA=$GIT_SHA \
    APP_VERSION=$APP_VERSION \
    PORT=8080 \
    HOST=0.0.0.0 \
    CONFIG_PATH=/config/dashboard.yaml \
    DATA_DIR=/data \
    BACKUP_DIR=/backups \
    VESPER_KIOSK_DIR=/opt/vesper/kiosk
COPY --from=build /out/vesper /vesper
COPY --from=build /out/kiosk /opt/vesper/kiosk
# Owned by the runtime user, so the hub starts without a volume too (state then
# lives and dies with the container) and a fresh named volume inherits it.
COPY --from=build --chown=1000:1000 /out/data /data
COPY --from=build --chown=1000:1000 /out/backups /backups
COPY config/dashboard.example.yaml /config/dashboard.yaml
# The licence and the notices beside the binary too, for anyone reading the image's files.
COPY LICENSE NOTICE THIRD-PARTY-NOTICES.txt /
# Numeric, because scratch has no /etc/passwd.
USER 1000:1000
EXPOSE 8080
# exec-form so the binary is PID 1 and gets each stop's SIGTERM itself (it has a handler).
# No HEALTHCHECK: scratch has no wget; Kubernetes probes /api/v1/health.
ENTRYPOINT ["/vesper"]
CMD ["serve"]
