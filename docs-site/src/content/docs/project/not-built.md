---
title: Not built yet
description: What Vesper cannot do yet, what is left out on purpose, and what has been tested in code but never tried on a real TV, iPad or frame.
---

This page is here so that nothing on it is mistaken for a feature.

## Not built

| | Where it stands |
|---|---|
| E-paper and ESP32 picture frames | The hub's side is ready: it can draw for grey, black and white, and red e-paper. The firmware is not written. The board and the e-paper panel will be chosen when one is bought ([picture frames](/docs/screens/picture-frames/)) |
| An installed screen turned 90 degrees | It can only be turned upside down. A browser screen can stand upright ([Displays and TVs](/docs/screens/displays-and-tvs/)) |
| Photos from Google Photos, iCloud, or any source other than Immich and a folder | Immich albums and a folder only ([photos](/docs/feeds/photos/)) |
| Videos, and the motion of live photos | Photos only. A video in an album is skipped, and a live photo shows its still picture |
| Immich's people, places, memories and favourites | Albums only |
| Choosing photos for one screen or one page, or how long one photo stays | Every photo page takes from all of the hub's photos, and each photo stays as long as its page does |
| Sign in with Google | Google lets an app sign people in only when the app is registered with Google Cloud, and every hub on a home network would need its own registration. Paste the calendar's secret iCal link in the panel instead: it shows the same events ([paste a link](/docs/feeds/calendar/#paste-a-link)) |
| CalDAV servers that take only HTTP Digest | Only HTTP Basic, over HTTPS, works ([sign in](/docs/feeds/calendar/#sign-in)) |
| HEIC, AVIF, TIFF and RAW files in a folder | JPEG, PNG and WebP only. From Immich, any format Immich can preview works, because the hub reads Immich's preview |

## By design, for now

| | |
|---|---|
| One owner | One password, with no accounts and no roles ([sign-in](/docs/hub/sign-in/)). [Agents](/docs/agents/) get keys of their own |
| One hub per home | Screens belong to one hub; there is no hub-to-hub link |
| Eight calendars per hub | From the panel and the config file together, shared by every layout. Those in the config file are changed there ([calendar](/docs/feeds/calendar/)) |
| Calendars are read, never written | No event is added, changed or answered from Vesper |
| Some rules for repeating events | `BYSETPOS`, `BYWEEKNO`, `BYYEARDAY`, hourly and finer, and `RDATE` show their first date only ([calendar](/docs/feeds/calendar/#repeating-events)) |
| Markets from a fixed list | You can pick only symbols that have been checked ([markets](/docs/feeds/markets/)) |
| Proxmox | Read through Prometheus's exporter only, never from Proxmox itself ([homelab](/docs/feeds/homelab/)) |
| Messages: now, and for a while | They cannot be sent for later or repeated, have no sound, and come in one colour. There is one message token, with no list of who used it ([messages](/docs/hub/messages/)) |
| Photo sources in the config file | The panel shows them but cannot add one. The photos are shuffled again when the hub restarts ([photos](/docs/feeds/photos/)) |

## Not tried on real hardware

The tests of the renderer, the hub and the screen program cover these, but nobody has seen them on a real
device yet:

| | |
|---|---|
| Switching a display's mode over DRM, and going back when a mode is refused | Drivers differ in which modes they accept |
| Overscan on a real TV, and Fit edges | The steps are 0.5 %; a TV may crop unevenly |
| The 10 cm ruler on the calibration card | Only as true as the millimetres the display's EDID gives |
| Upside down on a real mount | The picture is turned in software; no setting of the display is used |
| Browser screens on a real TV, iPad or iPhone | Tried in Playwright's Chromium, WebKit and Firefox and in Chrome 43 in a container ([browser screen](/docs/screens/browser/#what-was-and-was-not-tried)) |
| Raspberry Pi models other than the Pi 3 | The Pi 3 is the one measured |
| The message card on a real TV, from across a room | Its size and contrast are tested at every supported shape and text size ([messages](/docs/hub/messages/)) |
| Calendars from a real iCloud account | Signing in was tried with a real Radicale 3.9.3 server. For iCloud it was tried only with a stand-in that answers as Apple documents, not yet with a real Apple Account ([calendar](/docs/feeds/calendar/#limits)) |
| Photos on a real display, from a real Immich server | Tested with a stand-in that answers as Immich 3.4.2's OpenAPI document says, and with generated pictures, never a photo from a camera. Memory was measured on a Mac, not on a Pi or in the image ([photos](/docs/feeds/photos/#how-a-picture-is-prepared)) |
