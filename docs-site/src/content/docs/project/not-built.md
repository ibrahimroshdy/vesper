---
title: Not built yet
description: What Vesper does not do yet, and what has not been tried on real hardware.
---

Said plainly, so nothing here is mistaken for a feature.

## Not built

| | Where it stands |
|---|---|
| E-paper and ESP32 picture frames | The hub's side is ready: the frame call, the colour depths for grey, black and white, and red e-paper. The firmware is not written; the board and the panel are chosen when one is bought ([picture frames](/docs/screens/picture-frames/)) |
| A installed screen turned 90 degrees | Upside down only. A browser screen can stand upright ([Displays and TVs](/docs/screens/displays-and-tvs/)) |
| Photos from Google Photos, iCloud, or any source other than Immich and a folder | Immich albums and a folder only ([photos](/docs/feeds/photos/)) |
| Videos, and the motion of live photos | Photos only: a video in an album is passed over, a live photo shows its still |
| Immich's people, places, memories and favourites | Albums only |
| A choice of photos per screen or per page, and a photo's own dwell | Every photo page deals from all of the hub's photos, and stays its screen's dwell |
| Sign in with Google | Google signs people in to an app through the app's own Google Cloud registration, and a hub on a home network would need one of its own. The calendar's secret iCal link, pasted in the panel, shows the same events ([paste a link](/docs/feeds/calendar/#paste-a-link)) |
| CalDAV servers that take only HTTP Digest | Basic over HTTPS only ([sign in](/docs/feeds/calendar/#sign-in)) |
| HEIC, AVIF, TIFF and RAW files in a folder | JPEG, PNG and WebP only. From Immich any format Immich can preview works, as the hub reads the preview Immich made |

## By design, for now

| | |
|---|---|
| One owner | One password; no accounts, no roles ([sign-in](/docs/hub/sign-in/)) |
| One hub per home | Screens belong to one hub; there is no hub-to-hub link |
| Eight calendars per hub | From the panel and the config file together, shared by every layout; the config file's are changed in the file ([calendar](/docs/feeds/calendar/)) |
| Calendars are read, never written | No event is added, changed or answered from Vesper |
| Some repeating rules | `BYSETPOS`, `BYWEEKNO`, `BYYEARDAY`, hourly and finer, and `RDATE` show their first date only ([calendar](/docs/feeds/calendar/#repeating-events)) |
| Markets from a curated list | The picker offers checked symbols only ([markets](/docs/feeds/markets/)) |
| Proxmox | Read through Prometheus's exporter only, never from Proxmox itself ([homelab](/docs/feeds/homelab/)) |
| Messages: now, for a while | No message sent for later, no repeating ones, no sound, one colour. One token, with no scopes and no list of who used it ([messages](/docs/hub/messages/)) |
| Photo sources set in the config file | The panel shows them but cannot add one; the order is shuffled again when the hub restarts ([photos](/docs/feeds/photos/)) |

## Not verified on the unit

Tested in code, in the renderer's, the hub's and the screen program's own tests, but not yet seen on
real hardware:

| | |
|---|---|
| Switching a screen's mode over DRM, and the fall back when one will not set | Drivers differ in which modes they accept |
| Overscan on a real TV, and Fit edges | The steps are 0.5 %; a TV may crop unevenly |
| The 10 cm ruler on the calibration card | Only as true as the millimetres the page's EDID gives |
| Upside down on a real mount | Drawn turned in software; no page setting is used |
| Browser screens on a real TV, iPad or iPhone | Tried in Playwright's Chromium, WebKit and Firefox and in Chrome 43 in a container ([browser screen](/docs/screens/browser/#what-was-and-was-not-tried)) |
| Raspberry Pi models other than the Pi 3 | The Pi 3 is the one measured |
| The message card on a real TV across a room | Fitted and checked for contrast in tests at every supported shape and text size ([messages](/docs/hub/messages/)) |
| Calendars from a real iCloud account | Signing in was tried against a real Radicale 3.9.3 and, for iCloud, against a stand-in that answers as Apple's hosts are documented to; no real Apple Account yet ([calendar](/docs/feeds/calendar/#limits)) |
| Photos on a real screen, from a real Immich server | Tested against a stand-in that answers as Immich 3.4.2's OpenAPI document says, with generated pictures; never a real camera's photo. Memory measured on a Mac, not on a Pi or in the image ([photos](/docs/feeds/photos/#how-a-picture-is-prepared)) |
