---
title: Picture frames
description: How the hub draws finished pictures for displays that cannot draw themselves, such as a web browser or, later, an e-paper frame.
---

A picture frame does not draw. It asks the hub for a finished picture and shows it. A web browser at
`/display` works this way today; e-paper frames are planned. Next to an installed screen:

| | Installed screen | Picture frame |
|---|---|---|
| Who draws | The device: `vesper kiosk` | The hub: `GET /api/v1/screen/frame` |
| Devices | Linux with a display: a Pi, a VM, a laptop | A browser at `/display`; later an ESP32 panel (not built) |
| Motion | The pages slide and the seconds tick | What the display allows |
| When the hub is away | Draws from the copy on its disk | Keeps its last picture |

## The display profile

When a screen first contacts the hub, it says what its display can show. The hub draws to fit.

| Field | What |
|---|---|
| `width`, `height` | Pixels. Frames are fitted inside 1920 by 1200 at most (1200 by 1920 for an upright display) |
| `depth` | One of the depths below |
| `refreshSecs` | How often the display can take a new picture |
| `animated` | Whether pages slide and the seconds tick; off for e-paper |

| Depth | Picture | For |
|---|---|---|
| `rgb` | Full colour, 8 bits a channel | Browsers, ordinary displays |
| `rgb565` | 5, 6 and 5 bits, widened back, so the PNG shows what the panel will | Small SPI LCDs |
| `gray` | 8-bit grey | Grey e-paper |
| `bw` | 1 bit: black or white by brightness | Black and white e-paper |
| `three-colour` | 2 bits: black, white, red (a strongly red pixel is red) | Red e-paper |

## The frame call

`GET /api/v1/screen/frame`, with the screen's key as a bearer token, answers a PNG.

| | |
|---|---|
| Size | The size the screen last reported, else the profile's. A browser reports its window again when it turns or changes size. You can pick a smaller size for a browser screen ([picture size](/docs/screens/browser/#picture-size)) |
| Colours | The profile's `depth` |
| Unchanged | The answer has an `ETag`. Send it back as `If-None-Match`, and the same picture is a `304` with no body |
| What it shows | The page on now. The claim card while the screen waits to be claimed, and its name during Identify |

## Not built

The firmware for an ESP32 e-paper frame is not written. The board, the panel and the language will be
chosen when one is bought. The hub's side, above, is ready for it.
