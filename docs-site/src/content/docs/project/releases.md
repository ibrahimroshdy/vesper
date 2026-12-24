---
title: Releases and versions
description: How Vesper is released. Version numbers, image tags, what CI checks first, and how your hub and its screens move to a new release.
---

A push to `main` is a release. Nothing is released when a test fails.

| Step | What |
|---|---|
| Test | The panel, the documentation and the live demo are built. Then come the documentation's tests, formatting, clippy, the Rust tests, the third-party notices and the panel's checks |
| Version | `Cargo.toml` sets MAJOR.MINOR, and the release is the next patch of it. The run stops if the version exists already or is not above every earlier one. A run started by hand can name a version |
| Image | Built for linux/amd64 and linux/arm64, at the same time as the tests. Each is built on its own kind of machine and has the screen program for both |
| Tags | Made only when the tests have passed and both images exist: the git tag first, then `vX.Y.Z` and `latest` on one manifest list |
| Release | A GitHub release named `vX.Y.Z`. Its notes are the commits since the last one |

## Versions

A version is three numbers, `vX.Y.Z`. A tag is never moved and never reused: once `vX.Y.Z` exists, it
always means the same image. Pin `vX.Y.Z` when you deploy; `latest` moves with every release.

| Where to see it | What it says |
|---|---|
| `vesper version` | The release. A build from source says `vX.Y.Z-dev`, so it is never taken for a release |
| `GET /api/v1/health` | `version` and the commit, `sha` |
| `/metrics` | `vesper_build_info{version,sha}` |
| The panel | **Settings**, **About**: the version of the hub and of the panel |
| A screen | Its version, in small type after VESPER in the top bar, and on its page in the panel |

## What follows a release

| | |
|---|---|
| The hub | Runs the tag you give it: nothing upgrades a hub on its own ([upgrades](/docs/hub/upgrades/)) |
| Installed screens | Follow their hub within ten minutes, never the newest release |
| Browser screens | Reload themselves when their hub's version changes |
| This documentation | It is one site, published by hand, and names the release it describes. A hub's `/docs` forwards there |

## Where to find them

The releases, their notes and the images are on the repository on GitHub,
[github.com/ibrahimroshdy/vesper](https://github.com/ibrahimroshdy/vesper). The image is
`ghcr.io/ibrahimroshdy/vesper`. This documentation is at
[ibrahimroshdy.com/vesper](https://ibrahimroshdy.com/vesper/).
