#!/usr/bin/env bash
# The documentation's pictures, all real: the wall drawn by vesper-core from the recorded payloads
# (fixtures/live) with the demo set over them (fixtures/demo/widgets.json: generic machines,
# service checks and no alerts, so no picture shows anyone's own homelab), and the panel
# photographed by Playwright against a real hub on this machine.
#
#   tools/docs-shots.sh            # wall renders, cards and panel screenshots
#   tools/docs-shots.sh wall       # only the wall renders: the screens, the shapes and text sizes,
#                                  # the claim and offline cards
#   tools/docs-shots.sh cards      # only what a hub draws for a frame wall made here with curl:
#                                  # the identify and calibration cards, a message, an Agenda screen
#   tools/docs-shots.sh panel      # only the panel
#   tools/docs-shots.sh hero       # only the README's hero, from the pictures already there
#
# Writes WebP files to docs-site/src/assets/{wall,panel}/ and the README's hero to docs/assets/.
# The hub is a throwaway: DATA_DIR in a temporary folder, bound to 127.0.0.1 only, a random
# password made here, hashed with the binary's own `hash-password`, passed to the browser
# script through the environment and never written down. Two walls are this machine's kiosk
# drawing to PNG files (no screen, no device): one claimed as "Living room", one left waiting.
# The hub reads its widgets' upstreams (Open-Meteo, Aladhan, Yahoo) as it always does. Its place is
# a city where it is the middle of the day now (daytime_city), so the panel's pictures of the wall
# are in the day colours at whatever hour this runs. The two calendars are made here and served
# from this machine: made-up events, nobody's own.
#
# Needs: the panel built (web/dist) and its node_modules (Playwright and its Chromium), cargo,
# cwebp and dwebp, ImageMagick (`magick`, for the hero), curl, jq, openssl, python3.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
WHAT="${1:-all}"
WALL_OUT="$ROOT/docs-site/src/assets/wall"
PANEL_OUT="$ROOT/docs-site/src/assets/panel"
README_OUT="$ROOT/docs/assets"
PORT="${VESPER_SHOTS_PORT:-7931}"
HUB="http://127.0.0.1:$PORT"
# The pictures show the newest release's version, not a development build's.
APP_VERSION="${APP_VERSION:-$(git describe --tags --abbrev=0)}"
export APP_VERSION
DEMO="$ROOT/fixtures/demo/widgets.json"
# The layout the pictures are drawn with: the recorded weather, prayer and market data are for
# Cairo, so it stays home; the strip of other cities is a neutral spread, nobody's own.
DEMO_LAYOUT="$ROOT/fixtures/demo/layout.json"
for t in cwebp dwebp magick curl jq openssl python3; do command -v "$t" >/dev/null || { echo "docs-shots: $t is needed" >&2; exit 2; }; done

WORK="$(mktemp -d)"
PIDS=()
cleanup() {
  for p in "${PIDS[@]:-}"; do [ -n "$p" ] && kill "$p" 2>/dev/null || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT

webp() { cwebp -quiet -q "${3:-82}" -m 6 "$1" -o "$2"; }

# A city where the sun is well up now, whatever the season: "lat lon zone".
daytime_city() {
  case "$(date -u +%H)" in
    06 | 07 | 08 | 09) echo "25.2048 55.2708 Asia/Dubai" ;;
    10 | 11 | 12 | 13 | 14) echo "51.5074 -0.1278 Europe/London" ;;
    15 | 16 | 17 | 18 | 19 | 20) echo "40.7128 -74.0060 America/New_York" ;;
    21 | 22) echo "34.0522 -118.2437 America/Los_Angeles" ;;
    *) echo "35.6762 139.6503 Asia/Tokyo" ;;
  esac
}
read -r LAT LON ZONE <<<"$(daytime_city)"
export VESPER_SHOTS_ZONE="$ZONE"

# The example config, moved to that city; London takes its place among the other cities' clocks.
shots_config() {
  sed -e "s#$ZONE#@@#" -e "s#Europe/London#$ZONE#" -e "s#@@#Europe/London#" -e "s#^    latitude: .*#    latitude: $LAT#" \
    -e "s#^    longitude: .*#    longitude: $LON#" config/dashboard.example.yaml >"$WORK/dashboard.yaml"
}

# Two made-up calendars for the coming days: CAL_FAMILY and CAL_WORK are their links. They are at
# calendar.example.com, so the pictures show a neutral address: the hub is started with CAL_PROXY as
# its HTTP_PROXY, a file server on 127.0.0.1 that finds http://HOST/FILE at http:/HOST/FILE under its
# folder. Only plain http goes there; every real source is https.
serve_calendars() {
  local dir="$WORK/ics/http:/calendar.example.com"
  mkdir -p "$dir"
  python3 - "$dir" "$ZONE" <<'PY'
import sys
from datetime import datetime, timedelta
from zoneinfo import ZoneInfo

out, zone = sys.argv[1], sys.argv[2]
today = datetime.now(ZoneInfo(zone)).date()
FAMILY = [(0, "18:30", 60, "Swimming lesson"), (1, "16:00", 45, "Dentist"), (1, "19:30", 120, "Dinner with friends"),
          (2, None, 0, "School trip"), (4, "10:00", 90, "Farmers market")]
WORK = [(0, "17:00", 30, "Weekly review"), (1, "10:00", 60, "Planning"), (2, "14:00", 45, "Demo"), (3, "11:30", 30, "One to one")]
for name, events in (("family", FAMILY), ("work", WORK)):
    lines = ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//vesper//docs pictures//EN"]
    for n, (day, at, minutes, title) in enumerate(events):
        d = today + timedelta(days=day)
        lines += ["BEGIN:VEVENT", f"UID:{name}-{n}@example.com", f"DTSTAMP:{today:%Y%m%d}T000000Z", f"SUMMARY:{title}"]
        if at is None:
            lines += [f"DTSTART;VALUE=DATE:{d:%Y%m%d}", f"DTEND;VALUE=DATE:{d + timedelta(days=1):%Y%m%d}"]
        else:
            start = datetime.combine(d, datetime.strptime(at, "%H:%M").time())
            lines += [f"DTSTART;TZID={zone}:{start:%Y%m%dT%H%M%S}", f"DTEND;TZID={zone}:{start + timedelta(minutes=minutes):%Y%m%dT%H%M%S}"]
        lines.append("END:VEVENT")
    with open(f"{out}/{name}.ics", "w", newline="") as f:
        f.write("\r\n".join(lines + ["END:VCALENDAR", ""]))
PY
  local port=$((PORT + 2))
  python3 -m http.server "$port" --bind 127.0.0.1 --directory "$WORK/ics" >"$WORK/ics.log" 2>&1 &
  PIDS+=($!)
  CAL_PROXY="http://127.0.0.1:$port"
  CAL_FAMILY="http://calendar.example.com/family.ics"
  CAL_WORK="http://calendar.example.com/work.ics"
  for _ in $(seq 1 40); do curl -fsS -x "$CAL_PROXY" "$CAL_FAMILY" >/dev/null 2>&1 && return; sleep 0.25; done
  echo "docs-shots: the calendars were not served" >&2
  exit 1
}

# add_calendars HUB JAR: both calendars, added as the panel adds them.
add_calendars() {
  local hub=$1 jar=$2
  jq -n --arg u "$CAL_FAMILY" '{url: $u, name: "Family", colour: "blue"}' |
    curl -fsS -b "$jar" -H 'content-type: application/json' --data-binary @- "$hub/api/v1/calendars/link" >/dev/null
  jq -n --arg u "$CAL_WORK" '{url: $u, name: "Work", colour: "orange"}' |
    curl -fsS -b "$jar" -H 'content-type: application/json' --data-binary @- "$hub/api/v1/calendars/link" >/dev/null
}

# demo_at ISO: the demo set as a hub would have read it half a minute before, so a picture's weather
# and prices belong to its clock: the hour's own temperature, New York and Cairo open or closed.
# Prints the file's path.
demo_at() {
  local f="$WORK/demo-${1//[:]/}.json"
  jq --arg at "$1" '
    ($at | fromdateiso8601) as $t
    | ($t + 3 * 3600 | strftime("%Y-%m-%dT%H:00")) as $hour
    | map(.updatedAt = ($t - 30 | todate))
    | map(if .id == "weather" then
        .payload |= (.hourly |= map(select(.time >= $hour))[:24]
          | .hourly[0].temperatureC as $now | .temperatureC = $now | .apparentC = $now
          | .isDay = ($hour[11:13] | tonumber | . >= 7 and . < 18))
      elif .id == "markets" then
        .payload.quotes |= map(
          if .symbol == "^CASE30" and $t > ("2026-10-22T11:30:00Z" | fromdateiso8601)
          then .isClosed = true | .asOf = ("2026-10-22T11:30:00Z" | fromdateiso8601)
          else .asOf = $t - 60 end)
      else . end)' "$DEMO" >"$f"
  printf '%s' "$f"
}

# ---------------------------------------------------------------- the wall
if [ "$WHAT" = all ] || [ "$WHAT" = wall ]; then
  mkdir -p "$WALL_OUT"
  cargo build -q --release -p vesper-core --example preview
  PREVIEW="$ROOT/target/release/examples/preview"
  # Day: 12:30 in Cairo, and 17:30 for MARKETS, when New York is open. Night: 21:30, the night
  # palette pinned (the sun alone would ease into deep by then).
  NOON="$(demo_at 2026-10-22T09:30:00Z)"
  EVENING="$(demo_at 2026-10-22T18:30:00Z)"
  for s in now homelab world sky weather markets money ahead; do
    at=2026-10-22T09:30:00Z
    [ "$s" = markets ] && at=2026-10-22T14:30:00Z
    "$PREVIEW" "$WORK/day-$s.png" --screen "$s" --size 1280x800 --at "$at" --theme day --data "$(demo_at "$at")" --layout "$DEMO_LAYOUT" 2>/dev/null
    "$PREVIEW" "$WORK/night-$s.png" --screen "$s" --size 1280x800 --at 2026-10-22T18:30:00Z --theme night --data "$EVENING" --layout "$DEMO_LAYOUT" 2>/dev/null
    webp "$WORK/day-$s.png" "$WALL_OUT/day-$s.webp"
    webp "$WORK/night-$s.png" "$WALL_OUT/night-$s.webp"
  done
  # Shapes: NOW at 16:9, 4:3 and 21:9 (16:10 is day-now above), the canvas following the screen.
  # Text sizes: NOW and WEATHER at 115 and 130 percent on 16:10.
  for shape in 16x9:1280x720 4x3:1024x768 21x9:1680x720; do
    "$PREVIEW" "$WORK/shape-${shape%%:*}.png" --screen now --size "${shape#*:}" --at 2026-10-22T09:30:00Z --theme day --data "$NOON" --layout "$DEMO_LAYOUT" 2>/dev/null
    webp "$WORK/shape-${shape%%:*}.png" "$WALL_OUT/shape-${shape%%:*}.webp"
  done
  for s in now weather; do
    for scale in 115 130; do
      "$PREVIEW" "$WORK/scale-$s-$scale.png" --screen "$s" --size 1280x800 --scale "$scale" --at 2026-10-22T09:30:00Z --theme day --data "$NOON" --layout "$DEMO_LAYOUT" 2>/dev/null
      webp "$WORK/scale-$s-$scale.png" "$WALL_OUT/scale-$s-$scale.webp"
    done
  done
  "$PREVIEW" "$WORK/claim.png" --claim KQ7DXM --panel https://vesper.example.com --size 1280x800 --at 2026-10-22T09:30:00Z --theme day --data "$NOON" --layout "$DEMO_LAYOUT" 2>/dev/null
  webp "$WORK/claim.png" "$WALL_OUT/claim.webp"
  "$PREVIEW" "$WORK/offline.png" --screen now --offline --size 1280x800 --at 2026-10-22T09:30:00Z --theme day --data "$NOON" --layout "$DEMO_LAYOUT" 2>/dev/null
  webp "$WORK/offline.png" "$WALL_OUT/offline.webp"
  echo "wall: $(ls "$WALL_OUT" | wc -l | tr -d ' ') files in docs-site/src/assets/wall"
fi

# ---------------------------------------------------------------- the cards
# Identify and calibration are drawn by the hub only (a wall shows them when the panel asks), so a
# throwaway hub draws them here for a frame wall enrolled with curl: claimed as "Kitchen", asked to
# identify, then to show the calibration card, then sent a message. Last, an Agenda screen made
# from the Hero template, over the two calendars. Nothing runs on a screen.
if [ "$WHAT" = all ] || [ "$WHAT" = cards ]; then
  mkdir -p "$WALL_OUT"
  cargo build -q --release -p vesper
  BIN="$ROOT/target/release/vesper"
  CARDS_PORT=$((PORT + 1))
  CHUB="http://127.0.0.1:$CARDS_PORT"
  CARDS_PASSWORD="$(openssl rand -base64 24)"
  CHASH="$(printf '%s\n%s\n' "$CARDS_PASSWORD" "$CARDS_PASSWORD" | "$BIN" hash-password)"
  shots_config
  serve_calendars
  HTTP_PROXY="$CAL_PROXY" DATA_DIR="$WORK/cards-data" VESPER_PASSWORD_HASH="$CHASH" HOST=127.0.0.1 PORT="$CARDS_PORT" \
    CONFIG_PATH="$WORK/dashboard.yaml" LOG_LEVEL=warn "$BIN" serve >"$WORK/cards-hub.log" 2>&1 &
  PIDS+=($!)
  for _ in $(seq 1 60); do curl -fsS "$CHUB/api/v1/health" >/dev/null 2>&1 && break; sleep 0.5; done
  curl -fsS "$CHUB/api/v1/health" >/dev/null || { cat "$WORK/cards-hub.log" >&2; exit 1; }
  KEY="$(openssl rand -hex 32)"
  CJAR="$WORK/cards-jar"
  jq -n --arg k "$KEY" '{key: $k, version: "docs", suggestedName: "Kitchen",
      profile: {width: 1280, height: 800, depth: "rgb", refreshSecs: 1, animated: false}}' |
    curl -fsS -H 'content-type: application/json' --data-binary @- "$CHUB/api/v1/enrol" >"$WORK/enrol.json"
  CCODE="$(jq -r .code "$WORK/enrol.json")"
  jq -n --arg p "$CARDS_PASSWORD" '{password: $p}' |
    curl -fsS -c "$CJAR" -H 'content-type: application/json' --data-binary @- "$CHUB/api/v1/auth/login" >/dev/null
  jq -n --arg c "$CCODE" '{code: $c, name: "Kitchen", layout: "living-room"}' |
    curl -fsS -b "$CJAR" -H 'content-type: application/json' --data-binary @- "$CHUB/api/v1/walls/claim" >"$WORK/claimed.json"
  SLUG="$(jq -r .slug "$WORK/claimed.json")"
  curl -fsS -b "$CJAR" -X POST "$CHUB/api/v1/walls/$SLUG/identify" >/dev/null
  curl -fsS -H "authorization: Bearer $KEY" "$CHUB/api/v1/wall/frame" -o "$WORK/identify.png"
  curl -fsS -b "$CJAR" -X POST "$CHUB/api/v1/walls/$SLUG/calibrate" >/dev/null
  # Identify lasts ten seconds and wins over the calibration card meanwhile.
  sleep 11
  curl -fsS -H "authorization: Bearer $KEY" "$CHUB/api/v1/wall/frame" -o "$WORK/calibrate.png"
  curl -fsS -b "$CJAR" -X DELETE "$CHUB/api/v1/walls/$SLUG/calibrate" >/dev/null
  webp "$WORK/identify.png" "$WALL_OUT/identify.webp"
  webp "$WORK/calibrate.png" "$WALL_OUT/calibrate.webp"
  jq -n '{title: "Kitchen", text: "Dinner is ready", seconds: 60}' |
    curl -fsS -b "$CJAR" -H 'content-type: application/json' --data-binary @- "$CHUB/api/v1/messages" >/dev/null
  curl -fsS -H "authorization: Bearer $KEY" "$CHUB/api/v1/wall/frame" -o "$WORK/message.png"
  curl -fsS -b "$CJAR" -X DELETE "$CHUB/api/v1/messages" >/dev/null
  webp "$WORK/message.png" "$WALL_OUT/message.webp"
  add_calendars "$CHUB" "$CJAR"
  # The layout with the Agenda screen, drawn as the panel previews a change: nothing is saved.
  curl -fsS -b "$CJAR" "$CHUB/api/v1/layouts/living-room" |
    jq '.layout | .custom = [{id: "custom-1", name: "Agenda", template: "hero"}]
        | .screens["custom-1"] = {regions: {hero: {kind: "agenda", options: {days: 3}}}}
        | .rotation += [{screen: "custom-1", enabled: true, dwell: 14, colour: "blue"}]' >"$WORK/agenda.json"
  for _ in $(seq 1 40); do
    [ "$(curl -fsS -b "$CJAR" "$CHUB/api/v1/calendars" | jq '[.. | objects | select(has("events")) | .events] | map(select(type == "number" and . > 0)) | length')" -ge 2 ] && break
    sleep 0.5
  done
  curl -fsS -b "$CJAR" -H 'content-type: application/json' --data-binary @"$WORK/agenda.json" \
    "$CHUB/api/v1/layouts/living-room/preview.png?screen=custom-1&wall=$SLUG" -o "$WORK/agenda.png"
  webp "$WORK/agenda.png" "$WALL_OUT/agenda.webp"
  echo "cards: identify, calibrate, message and agenda .webp in docs-site/src/assets/wall"
fi

# ---------------------------------------------------------------- the panel
if [ "$WHAT" = all ] || [ "$WHAT" = panel ]; then
  [ -f web/dist/index.html ] || { echo "docs-shots: build the panel first (cd web && npm ci && npm run build)" >&2; exit 2; }
  [ -d web/node_modules/@playwright/test ] || { echo "docs-shots: npm ci in web/ first" >&2; exit 2; }
  mkdir -p "$PANEL_OUT" "$README_OUT"
  cargo build -q --release -p vesper
  BIN="$ROOT/target/release/vesper"
  VESPER_SHOTS_PASSWORD="$(openssl rand -base64 24)"
  export VESPER_SHOTS_PASSWORD
  HASH="$(printf '%s\n%s\n' "$VESPER_SHOTS_PASSWORD" "$VESPER_SHOTS_PASSWORD" | "$BIN" hash-password)"

  shots_config
  [ -n "${CAL_PROXY:-}" ] || serve_calendars
  HTTP_PROXY="$CAL_PROXY" DATA_DIR="$WORK/data" VESPER_PASSWORD_HASH="$HASH" VESPER_WALL_URL="$HUB" HOST=127.0.0.1 PORT="$PORT" \
    CONFIG_PATH="$WORK/dashboard.yaml" LOG_LEVEL=warn "$BIN" serve >"$WORK/hub.log" 2>&1 &
  PIDS+=($!)
  for _ in $(seq 1 60); do curl -fsS "$HUB/api/v1/health" >/dev/null 2>&1 && break; sleep 0.5; done
  curl -fsS "$HUB/api/v1/health" >/dev/null || { cat "$WORK/hub.log" >&2; exit 1; }

  # Two walls on this machine, drawing to PNG files: "Living room" gets claimed below, "Kitchen"
  # stays waiting for the claim pictures.
  for name in "Living room" Kitchen; do
    dir="$WORK/wall-${name// /-}"
    mkdir -p "$dir/png"
    "$BIN" kiosk --hub "$HUB" --state "$dir" --display "png:$dir/png" --size 1280x800 --suggest-name "$name" \
      >"$dir/log" 2>&1 &
    PIDS+=($!)
  done
  # Wait for both to enrol.
  JAR="$WORK/jar"
  jq -n --arg p "$VESPER_SHOTS_PASSWORD" '{password: $p}' |
    curl -fsS -c "$JAR" -H 'content-type: application/json' --data-binary @- "$HUB/api/v1/auth/login" >/dev/null
  for _ in $(seq 1 60); do
    [ "$(curl -fsS -b "$JAR" "$HUB/api/v1/walls" | jq '.pending | length')" -ge 2 ] && break
    sleep 0.5
  done
  CODE="$(curl -fsS -b "$JAR" "$HUB/api/v1/walls" | jq -r '.pending[] | select(.suggestedName == "Living room") | .code')"
  jq -n --arg c "$CODE" '{code: $c, name: "Living room", layout: "living-room"}' |
    curl -fsS -b "$JAR" -H 'content-type: application/json' --data-binary @- "$HUB/api/v1/walls/claim" >/dev/null
  add_calendars "$HUB" "$JAR"
  # A first heartbeat, so the wall's card says what it shows.
  sleep 12

  HUB="$HUB" OUT="$WORK/panel" node "$ROOT/tools/docs-shots.mjs"
  for f in "$WORK"/panel/*.png; do
    webp "$f" "$PANEL_OUT/$(basename "${f%.png}").webp" 80
  done
  echo "panel: $(ls "$PANEL_OUT" | wc -l | tr -d ' ') files in docs-site/src/assets/panel"
fi

# ---------------------------------------------------------------- the README's hero
if [ -f "$WALL_OUT/day-now.webp" ] && [ -f "$PANEL_OUT/walls-390.webp" ]; then
  mkdir -p "$README_OUT"
  # The wall (NOW, by day) with the phone's Walls page standing in front of its right edge.
  dwebp -quiet "$WALL_OUT/day-now.webp" -o "$WORK/hero-wall.png"
  dwebp -quiet "$PANEL_OUT/walls-390.webp" -o "$WORK/hero-phone.png"
  magick "$WORK/hero-phone.png" -resize x640 -bordercolor '#0B0B0C' -border 10 "$WORK/hero-phone-framed.png"
  pw="$(magick identify -format '%w' "$WORK/hero-phone-framed.png")"
  ph="$(magick identify -format '%h' "$WORK/hero-phone-framed.png")"
  magick -size 1520x800 xc:'#F3F0E8' \
    \( "$WORK/hero-wall.png" -resize 1240x775 \) -geometry +0+12 -composite \
    "$WORK/hero-phone-framed.png" -geometry "+$((1520 - pw - 12))+$((800 - ph - 12))" -composite \
    "$WORK/hero.png"
  webp "$WORK/hero.png" "$README_OUT/hero.webp" 82
  echo "readme: docs/assets/hero.webp"
fi

du -ch "$WALL_OUT" "$PANEL_OUT" "$README_OUT" 2>/dev/null | tail -1
