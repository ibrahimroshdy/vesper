---
title: Releases and versions
description: What a release is, how its version is chosen, the image tags, and how the hub, the screens and these docs follow it.
---

A push to `main` is a release. Nothing is released when a test fails.

| Step | What |
|---|---|
| Test | The panel and the docs built, the docs' tests, formatting, clippy, the Rust tests, the third-party notices, the panel's checks |
| Version | `Cargo.toml` sets MAJOR.MINOR; the release is the next patch in that series. A version that exists, or is not above every earlier one, stops the run. A run started by hand can name a version |
| Image | Built for linux/amd64 and linux/arm64, each natively and beside the tests, with the other architecture's screen program cross-built in |
| Tags | Only once the tests passed and both architectures exist: the git tag first, then `vX.Y.Z` and `latest` on one manifest list |
| Release | A GitHub release named `vX.Y.Z`, its notes the commits since the last release |

## Versions

`vX.Y.Z`, three numbers. A tag is never moved and never reused: once `vX.Y.Z` exists it always
means the same image. Pin `vX.Y.Z` when you deploy; `latest` moves with every release.

| Where | Says |
|---|---|
| `vesper version` | The release; a build from source says `vX.Y.Z-dev`, so it never passes for a release |
| `GET /api/v1/health` | `version` and the commit, `sha` |
| `/metrics` | `vesper_build_info{version,sha}` |
| The panel | **Settings**, the hub's and the panel's versions |
| A screen | Its top bar, after VESPER, quietly; its page in the panel |

## What follows a release

| | |
|---|---|
| The hub | Runs the tag you give it: nothing upgrades a hub on its own ([upgrades](/docs/hub/upgrades/)) |
| Installed screens | Follow their hub within ten minutes, never the newest release |
| Browser screens | Reload the page when their hub's version changes |
| These docs | Every hub serves the docs for its own release at `/docs`. A published copy names the release it describes |

## Where to find them

The releases, their notes and the images are on the repository on GitHub,
[github.com/ibrahimroshdy/vesper](https://github.com/ibrahimroshdy/vesper), and the image at
`ghcr.io/ibrahimroshdy/vesper`. These docs are also a site,
[ibrahimroshdy.com/vesper](https://ibrahimroshdy.com/vesper/), which names the release it
describes.
