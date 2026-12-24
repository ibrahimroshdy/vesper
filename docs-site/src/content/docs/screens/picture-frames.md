---
title: Picture frames
description: Screens that cannot draw - a browser, later an e-paper panel - get finished pictures from the hub, sized and coloured for their display.
---

Two kinds of screen, one protocol:

| | Installed screens | Picture frame |
|---|---|---|
| Who draws | The device: `vesper kiosk` | The hub: `GET /api/v1/screen/frame` |
| Devices | Linux with a screen: Pi, VM, laptop | A browser at `/display`; later an ESP32 panel (not built) |
| Motion | Slides, the seconds | As the display allows |
| Hub away | Draws from its disk copy | Keeps its last picture |

## The display profile

A screen says what its display can show when it enrols. The hub draws for that.

| Field | What |
|---|---|
| `width`, `height` | Pixels. Frames are fitted inside 1920 by 1200 at most (1200 by 1920 for an upright display) |
| `depth` | One of the depths below |
| `refreshSecs` | How often the display can take a new picture |
| `animated` | Slides and the seconds; off for e-paper |

| Depth | Picture | For |
|---|---|---|
| `rgb` | Full colour, 8 bits a channel | Screens, browsers |
| `rgb565` | 5, 6 and 5 bits, widened back, so the PNG shows what the panel will | Small SPI LCDs |
| `gray` | 8-bit grey | Grey e-paper |
| `bw` | 1 bit: black or white by brightness | Black and white e-paper |
| `three-colour` | 2 bits: black, white, red (a strongly red pixel is red) | Red e-paper |

## The frame call

`GET /api/v1/screen/frame` with the screen's key as a bearer token answers a PNG at the size the screen
last reported (a browser's window follows it as it turns and resizes; else the profile's size)
and the profile's depth, with an `ETag`. Sent back as `If-None-Match`, the same picture is a `304`
with no body. While the screen waits to be claimed the frame is the claim card; during Identify, its
name. A browser screen's owner can pick a smaller picture size ([browser screen](/docs/screens/browser/#picture-size)).

## Not built

The ESP32 firmware. The board, the panel and the language are chosen when one is bought; the
hub side above is ready for it.
