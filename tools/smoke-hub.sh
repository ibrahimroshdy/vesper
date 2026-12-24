#!/usr/bin/env bash
# Smoke test of a running hub against the panel's contract (web/src/api/types.ts): every route the
# panel calls, each answer's JSON shape checked field by field.
#
# Run it against a throwaway hub only: it saves versions and a snapshot.
#
#   DATA_DIR=$(mktemp -d) VESPER_PASSWORD_HASH='$argon2id$...' CONFIG_PATH=config/dashboard.example.yaml \
#     PORT=7911 cargo run --release -p vesper -- serve &
#   VESPER_SMOKE_PASSWORD='the password that hash is of' tools/smoke-hub.sh [http://127.0.0.1:7911]
#
# The password comes from the environment and goes to curl on stdin, never on a command line.
# Needs curl and jq. Place search reads Open-Meteo through the hub; without a network it is
# reported as skipped, not failed. Exits 1 when any check fails.
set -uo pipefail

HUB="${1:-${HUB:-http://127.0.0.1:7911}}"
: "${VESPER_SMOKE_PASSWORD:?set VESPER_SMOKE_PASSWORD to the hub owner password}"
command -v jq >/dev/null || { echo "jq is needed" >&2; exit 2; }

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
JAR="$WORK/jar"
FAILS=0

pass() { printf 'PASS  %s\n' "$1"; }
fail() { printf 'FAIL  %s\n' "$1"; FAILS=$((FAILS + 1)); }
skip() { printf 'SKIP  %s\n' "$1"; }

# req METHOD PATH [BODY_FILE] -> body in $WORK/body, headers in $WORK/head, status in $CODE
req() {
  local method="$1" path="$2" body="${3:-}"
  local args=(-s -b "$JAR" -c "$JAR" -X "$method" -D "$WORK/head" -o "$WORK/body" -w '%{http_code}')
  if [ -n "$body" ]; then args+=(-H 'content-type: application/json' --data-binary "@$body"); fi
  CODE="$(curl "${args[@]}" "$HUB$path")"
}

# check NAME JQ_EXPR: the expression must be true of the last body.
check() {
  if jq -e "$2" "$WORK/body" >/dev/null 2>&1; then pass "$1"; else fail "$1"; jq -c . "$WORK/body" 2>/dev/null | cut -c1-300; fi
}

# The panel's shapes, as sorted key lists (web/src/api/types.ts).
K_PLACE='["admin","country","lat","lon","name","zone"]'
K_SYMBOL='["exchange","group","kind","name","quote","symbol"]'
K_QUOTE='["at","changePct","price","source"]'
K_LAYOUT='["calendar","custom","formats","home","markets","money","pages","rotation","theme","units","zones"]'
K_DETAIL='["layout","name","rev","screens","slug","updatedAt"]'
K_LISTED='["name","rev","screens","slug","updatedAt"]'
K_SAVED='["appliedTo","rev","versionId"]'
K_REGION='["h","id","size","w","x","y"]'
K_TEMPLATE='["id","name","regions"]'
K_SCREEN='["custom","id","name","regions","template"]'
K_WIDGET='["fits","icon","kind","name","options","sizes"]'
K_CHANGED='["before","page","rects"]'
K_RECT='["h","w","x","y"]'
K_VERSION='["createdAt","id","layout","rev","summary"]'
TYPES='["checks","choice","count","dateFormat","feeds","machines","multi","place","places","poster","prayers","symbol","symbols","text","toggle"]'
SIZES='["hero","L","M","S","strip","full"]'

echo "Hub: $HUB"

# ---- health (no session) ----
req GET /api/v1/health
[ "$CODE" = 200 ] && check "health: { ok, version, sha }" '.ok == true and (.version|type) == "string" and (.version|length) > 0 and (.sha|type) == "string"' || fail "health: HTTP $CODE"
echo "      version $(jq -r .version "$WORK/body" 2>/dev/null)"

# ---- sign in ----
jq -n --arg p "$VESPER_SMOKE_PASSWORD" '{password: $p}' > "$WORK/login.json"
req POST /api/v1/auth/login "$WORK/login.json"
rm -f "$WORK/login.json"
[ "$CODE" = 204 ] && pass "sign in: 204 and a session cookie" || fail "sign in: HTTP $CODE"
req GET /api/v1/auth/me
[ "$CODE" = 200 ] && pass "me: 200 with the cookie" || fail "me: HTTP $CODE"

# ---- catalog ----
req GET /api/v1/catalog
if [ "$CODE" = 200 ]; then
  check "catalog: the keys the panel reads" '(["templates","pages","widgets","posters","dateFormats","clockFormats","temperatureUnits","zones","depths","pagePosters","dwell"] - keys) == []'
  check "catalog: templates { id, name, regions[{ id, x, y, w, h, size }] }" "all(.templates[]; (keys == $K_TEMPLATE) and all(.regions[]; keys == $K_REGION and (.size as \$s | $SIZES | index(\$s)) != null))"
  check "catalog: pages { id, name, template, custom, regions{ kind, options } }" "all(.pages[]; keys == $K_SCREEN and all(.regions[]; keys == [\"kind\",\"options\"]))"
  check "catalog: widgets { kind, name, icon, sizes, options, fits }" "all(.widgets[]; keys == $K_WIDGET)"
  check "catalog: every option has key, type, label, default, affects, and a type the panel draws" "all(.widgets[].options[]; has(\"key\") and has(\"type\") and has(\"label\") and has(\"default\") and has(\"affects\") and (.type as \$t | $TYPES | index(\$t)) != null)"
  check "catalog: fits per size, posters by id" 'all(.widgets[]; (.fits|keys) == (.sizes|sort) and all(.fits[][]; type == "string"))'
  check "catalog: posters { id, day, night }" 'all(.posters[]; keys == ["day","id","night"])'
  check "catalog: no weather or prayer widget has a place option (W1)" '[.widgets[] | select(.kind|test("^(weather|next-prayer|prayer-list)")) | .options[] | select(.type=="place")] == []'
  echo "      $(jq -r '"\(.templates|length) templates, \(.pages|length) pages, \(.widgets|length) widgets"' "$WORK/body")"
else
  fail "catalog: HTTP $CODE"
fi

# ---- place search ----
req GET "/api/v1/search/place?q=L"
[ "$CODE" = 200 ] && check "place search: under two letters is []" '. == []' || fail "place search (1 letter): HTTP $CODE"
req GET "/api/v1/search/place?q=London"
if [ "$CODE" = 200 ]; then
  check "place search: at most 10 { name, country, admin, lat, lon, zone, countryCode? }" "length > 0 and length <= 10 and all(.[]; (keys - [\"countryCode\"]) == $K_PLACE and (.zone|type) == \"string\")"
  jq '.[0]' "$WORK/body" > "$WORK/london.json"
elif [ "$CODE" = 502 ]; then
  skip "place search: the hub could not reach Open-Meteo ($(jq -r .error "$WORK/body" 2>/dev/null))"
else
  fail "place search: HTTP $CODE"
fi
[ -s "$WORK/london.json" ] || echo '{"name":"London","country":"United Kingdom","admin":"England","lat":51.50853,"lon":-0.12574,"zone":"Europe/London"}' > "$WORK/london.json"

# ---- country search (your calendar's holidays) ----
req GET "/api/v1/search/country?q=egy"
[ "$CODE" = 200 ] && check "country search: { code, name, publicHolidays }, Egypt found" 'length >= 1 and all(.[]; keys == ["code","name","publicHolidays"]) and any(.[]; .code == "EG")' || fail "country search: HTTP $CODE"

# ---- symbol search ----
req GET "/api/v1/search/symbol?q=gold"
[ "$CODE" = 200 ] && check "symbol search: { symbol, name, kind, exchange, group, quote }" ".[0].symbol == \"GC=F\" and all(.[]; keys == $K_SYMBOL and (.quote == null or (.quote|keys) == $K_QUOTE))" || fail "symbol search: HTTP $CODE"
req GET "/api/v1/search/symbol?group=egypt"
[ "$CODE" = 200 ] && check "symbol search: a group alone lists the group" 'length > 0 and all(.[]; .group == "egypt")' || fail "symbol search (group): HTTP $CODE"
req GET "/api/v1/search/symbol?group=bogus"
[ "$CODE" = 422 ] && check "symbol search: an unknown group is a 422 at key group" '.key == "group" and (.error|type) == "string"' || fail "symbol search (bad group): HTTP $CODE"

# ---- layouts ----
req GET /api/v1/layouts
[ "$CODE" = 200 ] && check "layouts: { items[{ slug, name, rev, screens, updatedAt }], total }" "(keys == [\"items\",\"total\"]) and all(.items[]; keys == $K_LISTED)" || fail "layouts: HTTP $CODE"
SLUG="$(jq -r '.items[0].slug' "$WORK/body")"
req GET "/api/v1/layouts/$SLUG"
[ "$CODE" = 200 ] && check "layout: { slug, name, rev, layout, screens, updatedAt }, the layout with every v2 key" "keys == $K_DETAIL and (.layout|keys) == $K_LAYOUT" || fail "layout: HTTP $CODE"
cp "$WORK/body" "$WORK/detail.json"
REV0="$(jq -r .rev "$WORK/detail.json")"

# A widget option, with the panel's words as the summary.
jq '{baseRev: .rev, summary: "WEATHER: Rain off", layout: (.layout | .pages.weather.regions.tiles = {kind: "weather-tiles", options: {show: ["humidity","wind","hilo"]}})}' \
  "$WORK/detail.json" > "$WORK/put1.json"
req PUT "/api/v1/layouts/$SLUG" "$WORK/put1.json"
[ "$CODE" = 200 ] && check "save a widget option: { rev, versionId, appliedTo }" "keys == $K_SAVED and .rev == ($REV0 + 1)" || fail "save a widget option: HTTP $CODE"
REV1="$(jq -r .rev "$WORK/body")"

# The layout's place, as the panel writes it: home and the home zone together.
req GET "/api/v1/layouts/$SLUG"; cp "$WORK/body" "$WORK/detail.json"
jq --slurpfile p "$WORK/london.json" '{baseRev: .rev, layout: (.layout | .home = $p[0] | .zones.home = $p[0].zone)}' "$WORK/detail.json" > "$WORK/put2.json"
req PUT "/api/v1/layouts/$SLUG" "$WORK/put2.json"
[ "$CODE" = 200 ] && pass "save the layout's place (home and zones.home)" || fail "save the layout's place: HTTP $CODE"
req GET "/api/v1/layouts/$SLUG"
check "the place reads back, and the option with it" '.layout.home.name == "London" and .layout.zones.home == .layout.home.zone and .layout.pages.weather.regions.tiles.options.show == ["humidity","wind","hilo"]'
cp "$WORK/body" "$WORK/detail.json"

# A weather widget with a place of its own is refused at its dotted key (W1).
jq '{baseRev: .rev, layout: (.layout | .pages.weather.regions.now = {kind: "weather-now", options: {place: .home}})}' "$WORK/detail.json" > "$WORK/put3.json"
req PUT "/api/v1/layouts/$SLUG" "$WORK/put3.json"
[ "$CODE" = 422 ] && check "a weather place option is a 422 at its dotted key" '.key == "layout.pages.weather.regions.now.options.place"' || fail "weather place option: HTTP $CODE (want 422)"

# A stale rev is a 409.
jq '{baseRev: 1, layout: .layout}' "$WORK/detail.json" > "$WORK/put4.json"
req PUT "/api/v1/layouts/$SLUG" "$WORK/put4.json"
[ "$CODE" = 409 ] && pass "a stale rev is a 409" || fail "stale rev: HTTP $CODE (want 409)"

# ---- preview with before= ----
jq '.layout | .pages.weather.regions.tiles.options.show = ["humidity"]' "$WORK/detail.json" > "$WORK/draft.json"
REV2="$(jq -r .rev "$WORK/detail.json")"
req POST "/api/v1/layouts/$SLUG/preview.png?page=weather&before=$REV2" "$WORK/draft.json"
if [ "$CODE" = 200 ]; then
  grep -qi '^content-type: image/png' "$WORK/head" && pass "preview: a PNG" || fail "preview: not image/png"
  CH="$(grep -i '^x-vesper-changed:' "$WORK/head" | cut -d: -f2- | tr -d ' \r')"
  if printf '%s' "$CH" | grep -Eq '^[0-9]+,[0-9]+,[0-9]+,[0-9]+(;[0-9]+,[0-9]+,[0-9]+,[0-9]+)*$'; then
    pass "preview: X-Vesper-Changed $CH"
  else
    fail "preview: X-Vesper-Changed is '$CH'"
  fi
else
  fail "preview: HTTP $CODE"
fi
req POST "/api/v1/layouts/$SLUG/preview.png?page=weather&before=99999" "$WORK/draft.json"
[ "$CODE" = 404 ] && check "preview: an unknown before is a 404 at key before" '.key == "before"' || fail "preview (bad before): HTTP $CODE"

# ---- versions ----
req GET "/api/v1/versions?layout=$SLUG"
[ "$CODE" = 200 ] && check "versions: { items[{ id, layout{slug,name}, rev, summary, createdAt }], total }" "all(.items[]; (keys - [\"snapshot\"]) == $K_VERSION and (.layout|keys) == [\"name\",\"slug\"])" || fail "versions: HTTP $CODE"
check "versions: the panel's words are the version's summary" "any(.items[]; .rev == $REV1 and .summary == \"WEATHER: Rain off\")"
VID="$(jq -r ".items[] | select(.rev == $REV1) | .id" "$WORK/body")"
req GET "/api/v1/versions/$VID/changed"
[ "$CODE" = 200 ] && check "versions/{id}/changed: { rects, page, before }" "keys == $K_CHANGED and (.page|type) == \"string\" and (.before|type) == \"number\" and all(.rects[]; keys == $K_RECT) and (.rects|length) > 0" || fail "changed: HTTP $CODE"
FIRST="$(curl -s -b "$JAR" "$HUB/api/v1/versions?layout=$SLUG" | jq -r '.items | min_by(.rev) | .id')"
req GET "/api/v1/versions/$FIRST/changed"
[ "$CODE" = 200 ] && check "versions/{id}/changed: a layout's first has before null" '.before == null and .rects == []' || fail "changed (first): HTTP $CODE"
req GET "/api/v1/versions/$VID"
[ "$CODE" = 200 ] && check "version: the item and its content" "(keys - [\"snapshot\"]) == ($K_VERSION + [\"content\"] | sort) and (.content|keys) == $K_LAYOUT" || fail "version: HTTP $CODE"

# ---- screens, snapshots, templates, sessions, export and import ----
req GET /api/v1/screens
[ "$CODE" = 200 ] && check "screens: { items, total, pending }" 'keys == ["items","pending","total"]' || fail "screens: HTTP $CODE"
echo '{"name":"Smoke"}' > "$WORK/snap.json"
req POST "/api/v1/versions/$VID/snapshot" "$WORK/snap.json"
case "$CODE" in
  200|201) check "snapshot: { id, name, versionId, layout, rev, createdAt }" 'keys == ["createdAt","id","layout","name","rev","versionId"]' ;;
  *) fail "snapshot: HTTP $CODE" ;;
esac
req GET /api/v1/snapshots
[ "$CODE" = 200 ] && check "snapshots: a list of the same" 'length > 0 and all(.[]; keys == ["createdAt","id","layout","name","rev","versionId"])' || fail "snapshots: HTTP $CODE"
req GET /api/v1/templates
[ "$CODE" = 200 ] && check "templates: { id, slug, name, builtin, createdAt }" 'length > 0 and all(.[]; keys == ["builtin","createdAt","id","name","slug"])' || fail "templates: HTTP $CODE"
req GET /api/v1/auth/sessions
[ "$CODE" = 200 ] && check "sessions: { id, createdAt, lastSeenAt, userAgent, current }" 'any(.[]; .current) and all(.[]; keys == ["createdAt","current","id","lastSeenAt","userAgent"])' || fail "sessions: HTTP $CODE"
CODE="$(curl -s -b "$JAR" -o "$WORK/export.yaml" -w '%{http_code}' "$HUB/api/v1/export")"
[ "$CODE" = 200 ] && grep -q '^layouts:' "$WORK/export.yaml" && pass "export: YAML with the layouts" || fail "export: HTTP $CODE"
CODE="$(curl -s -b "$JAR" -X POST -H 'content-type: application/yaml' --data-binary "@$WORK/export.yaml" -o "$WORK/body" -w '%{http_code}' "$HUB/api/v1/import")"
[ "$CODE" = 200 ] && check "import: the same file again changes nothing, counted as the panel reads it" '(keys == ["layouts","layoutsCreated","layoutsUpdated","snapshots","snapshotsAdded","templates","templatesCreated","templatesUpdated"]) and .layouts == 0' || fail "import: HTTP $CODE"

# ---- display fit: a screen enrolled and claimed here with a TV's report, its settings, its
# calibration, its mirror at the TV's shape; forgotten at the end ----
WKEY="smoke-screen-key-$(date +%s)-display-fit"
jq -n --arg k "$WKEY" '{key: $k, version: "smoke",
  profile: {width: 1920, height: 1080, depth: "rgb", refreshSecs: 1, animated: true},
  display: {kind: "drm", connector: "HDMI-A-1", mode: {width: 1920, height: 1080, refreshHz: 60},
    preferred: {width: 1920, height: 1080, refreshHz: 60},
    modes: [{width: 1920, height: 1080, refreshHz: 60}, {width: 1280, height: 720, refreshHz: 60}],
    sizeMm: {width: 1210, height: 680}}}' > "$WORK/enrol.json"
CODE="$(curl -s -X POST -H 'content-type: application/json' --data-binary "@$WORK/enrol.json" -o "$WORK/body" -w '%{http_code}' "$HUB/api/v1/enrol")"
WCODE="$(jq -r '.code // empty' "$WORK/body")"
if [ "$CODE" = 200 ] && [ -n "$WCODE" ]; then
  jq -n --arg c "$WCODE" --arg l "$SLUG" '{code: $c, name: "Smoke TV", layout: $l}' > "$WORK/claim.json"
  req POST /api/v1/screens/claim "$WORK/claim.json"
  WSLUG="$(jq -r '.slug // empty' "$WORK/body")"
  [ "$CODE" = 201 ] && check "claim: the screen's display, and its settings at their defaults" '.display.connector == "HDMI-A-1" and .display.sizeMm.width == 1210 and .displaySettings == {mode: null, rotate: 0, edges: {top: 0, right: 0, bottom: 0, left: 0}, textScale: 100}' || fail "claim: HTTP $CODE"
  echo '{"display":{"mode":{"width":1280,"height":720,"refreshHz":60},"rotate":180,"edges":{"left":2.5},"textScale":130}}' > "$WORK/fit.json"
  req PATCH "/api/v1/screens/$WSLUG" "$WORK/fit.json"
  [ "$CODE" = 200 ] && check "display settings: merged and kept" '.displaySettings.mode.width == 1280 and .displaySettings.rotate == 180 and .displaySettings.edges.left == 2.5 and .displaySettings.textScale == 130' || fail "display settings: HTTP $CODE"
  echo '{"display":{"edges":{"left":11}}}' > "$WORK/bad.json"
  req PATCH "/api/v1/screens/$WSLUG" "$WORK/bad.json"
  [ "$CODE" = 422 ] && check "display settings: a bad edge is named by its dotted key" '.key == "display.edges.left"' || fail "display settings, bad edge: HTTP $CODE"
  req POST "/api/v1/screens/$WSLUG/calibrate"
  [ "$CODE" = 200 ] && check "calibrate: calibrateUntil set" '(.calibrateUntil|type) == "string"' || fail "calibrate: HTTP $CODE"
  CODE="$(curl -s -o "$WORK/mirror.png" -w '%{http_code}' -b "$JAR" "$HUB/api/v1/screens/$WSLUG/mirror.png")"
  SIZE="$(od -An -tu1 -j16 -N8 "$WORK/mirror.png" | awk 'NR==1{print ($1*16777216+$2*65536+$3*256+$4) "x" ($5*16777216+$6*65536+$7*256+$8)}')"
  [ "$CODE" = 200 ] && [ "$SIZE" = "1280x720" ] && pass "mirror: the calibration card at the TV's shape ($SIZE)" || fail "mirror: HTTP $CODE, $SIZE"
  req DELETE "/api/v1/screens/$WSLUG/calibrate"
  [ "$CODE" = 200 ] && check "calibrate: ended" '.calibrateUntil == null' || fail "end calibrate: HTTP $CODE"
  req DELETE "/api/v1/screens/$WSLUG"
  [ "$CODE" = 204 ] && pass "forget the smoke screen" || fail "forget the smoke screen: HTTP $CODE"
else
  fail "enrol a screen for display fit: HTTP $CODE"
fi

# ---- the screen's data route, which the checks and machines pickers read (the owner's session;
# with the hub on, nobody else but a claimed screen's key) ----
CODE="$(curl -s -o "$WORK/body" -w '%{http_code}' "$HUB/api/v1/widgets")"
[ "$CODE" = 401 ] && pass "widgets: 401 without a session or a screen key" || fail "widgets without a session: HTTP $CODE"
CODE="$(curl -s -b "$JAR" -o "$WORK/body" -w '%{http_code}' "$HUB/api/v1/widgets")"
[ "$CODE" = 200 ] && check "widgets: [{ id, ok, updatedAt, source, stale, payload }]" 'all(.[]; (["id","ok","payload","source","stale","updatedAt"] - keys) == [])' || fail "widgets: HTTP $CODE"
echo "      checks: $(jq '[.[] | select(.id=="homelab") | .payload.checks // [] | length] | add // 0' "$WORK/body"), machines: $(jq '[.[] | select(.id=="cluster") | .payload // {} | ((.nodes // []) | length) + (if .proxmox then 1 else 0 end)] | add // 0' "$WORK/body") (empty when this hub has no Gatus or Prometheus)"

# ---- sign out ----
req POST /api/v1/auth/logout
[ "$CODE" = 204 ] && pass "sign out" || fail "sign out: HTTP $CODE"

echo
if [ "$FAILS" -eq 0 ]; then echo "All checks passed."; else echo "$FAILS check(s) failed."; exit 1; fi
