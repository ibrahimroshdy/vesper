# Fixtures

Recorded responses the tests read, and where each came from. Third-party responses are kept
as the services returned them, for testing only.

## `fixtures/`

| Path | What it is |
|---|---|
| `live/*.json` | Vesper's own widget payloads (`/api/v1/widgets`), captured from a running hub. Each file's `source` names where its reading came from and `updatedAt` when: `weather.json` from Open-Meteo, `prayer.json` from Aladhan, `markets.json` from Yahoo Finance's chart endpoint, `cluster.json` from a Prometheus, `homelab-gatus.json` from a Gatus, `clock.json` and `host.json` from the machine itself (`system clock`, `system`), `events.json` from the curated calendar, and `homelab.json`, whose source says `fixture`. |
| `demo/` | The example home of the documentation's pictures and the live demo: `layout.json`, Los Angeles and its settings, and `widgets.json`, laid over `live/`. The weather is Open-Meteo's for that city on 22 and 23 October 2026, the prices are Yahoo Finance's, and the machines and service checks are made up. |
| `hub/catalog.json` | The registry's templates, pages and widgets, written by a Rust test (`VESPER_BLESS=1` re-blesses it). Not a recorded response. |
| `layouts/v0.1.25.json` | A layout in v0.1.25's wire shape, for the layout v2 tests. Not a recorded response. |
| `photos/red-64x36.jpg` | A solid red JPEG, 64 by 36, written by the hub's own encoder in a Rust test (`VESPER_BLESS=1` re-blesses it), for the kiosk's photo tests. Made, not a photograph. |
| `photos/cmyk-16x8.jpg` | An Adobe CMYK JPEG, 16 by 8: the left half no ink, the right half full cyan. Written with Pillow (`Image.new("CMYK", (16, 8), (0, 0, 0, 0))`, the right half set to `(255, 0, 0, 0)`, saved at quality 95), for the CMYK colour test. Made, not a photograph. |
| `calendar/widget.json` | A calendar widget payload of three feeds (Family, School, Work, one stale) for Thursday 22 October 2026, for the screen's calendar tests and golden frames and the panel's mock. Written by hand, not a recorded response; no real person's events. |

## `crates/vesper-server/fixtures/`

| Files | Service |
|---|---|
| `open-meteo-*.json` | Open-Meteo: the forecast API (`api.open-meteo.com`) and the geocoding API (`geocoding-api.open-meteo.com`), whose location data is based on GeoNames |
| `aladhan-*.json` | Aladhan: prayer times (`timings`, `timingsByCity`) and Hijri to Gregorian dates (`hToG`) |
| `nager-*.json` | Nager.Date: available countries and public holidays |
| `gatus-statuses.json` | A Gatus (`/api/v1/endpoints/statuses`) |
| `prom/*.json` | A Prometheus: one instant query each |
| `sample.ics` | Written by hand: a calendar with time zones and repeats |
| `calendar/google.ics`, `calendar/icloud.ics`, `calendar/outlook.ics` | Written by hand in the shape each app's export takes (an embedded `VTIMEZONE`, Apple's `X-` properties, Windows zone names), with repeats, exceptions, moved and cancelled occurrences, all-day spans and rules outside what the hub works out. Not recorded from the apps; no real person's events |

The request each file answers is in the test that reads it (`crates/vesper-server/src/`).
