#!/bin/sh
# Runs inside the Debian test container. Expects /mnt = the pi/ folder and $HUB set.
set -u

fail=0
ok() { printf 'ok    %s\n' "$1"; }
bad() { printf 'FAIL  %s\n' "$1"; fail=$((fail + 1)); }
check() { # check "description" command...
  desc=$1
  shift
  if "$@" >/dev/null 2>&1; then ok "$desc"; else bad "$desc"; fi
}
absent() { # absent "description" path
  if [ ! -e "$2" ]; then ok "$1"; else bad "$1"; fi
}
rc_nonzero() { # rc_nonzero "description" rc
  if [ "$2" -ne 0 ]; then ok "$1"; else bad "$1"; fi
}
rc_zero() { # rc_zero "description" rc
  if [ "$2" -eq 0 ]; then ok "$1"; else bad "$1"; cat "$OUT"; fi
}
contains() { # contains "description" file text
  if grep -qF -- "$3" "$2"; then ok "$1"; else bad "$1 (missing: $3)"; fi
}

apt-get update -qq >/dev/null 2>&1
apt-get install -y -qq curl ca-certificates >/dev/null 2>&1 || { echo "cannot install curl"; exit 1; }

I=/mnt/install.sh
OUT=/tmp/out

echo "--- no display"
sh "$I" --hub "$HUB" >"$OUT" 2>&1
rc=$?
rc_nonzero "exits non-zero" "$rc"
contains "says no display was found" "$OUT" "no display was found"
contains "printed step 1" "$OUT" "[1/7]"
if grep -qF "[2/7]" "$OUT"; then bad "stopped before step 2"; else ok "stopped before step 2"; fi
absent "installed nothing" /usr/local/bin/vesper

echo "--- no hub address"
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" >"$OUT" 2>&1
rc=$?
rc_nonzero "refuses an unfilled placeholder" "$rc"
contains "explains the missing address" "$OUT" "has no hub address"

echo "--- https"
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "https://192.168.1.10:7900" >"$OUT" 2>&1
rc=$?
rc_nonzero "refuses an https hub address" "$rc"
contains "says why" "$OUT" "screens speak plain http"

echo "--- a desktop holds the screen"
mkdir -p /tmp/fake
cat >/tmp/fake/systemctl <<'FAKE'
#!/bin/sh
# Only the display manager is running here.
[ "$*" = "is-active --quiet display-manager.service" ]
FAKE
chmod +x /tmp/fake/systemctl
PATH="/tmp/fake:$PATH" sh "$I" --hub "$HUB" >"$OUT" 2>&1
rc=$?
rc_nonzero "stops under a desktop" "$rc"
contains "says a desktop is running" "$OUT" "a desktop is running"
absent "installed nothing" /usr/local/bin/vesper

echo "--- hub answers badly"
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "http://127.0.0.1:9" >"$OUT" 2>&1
rc=$?
rc_nonzero "stops when the hub is unreachable" "$rc"
contains "says the hub did not answer" "$OUT" "did not answer"

echo "--- wrong checksum"
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "$HUB/bad" >"$OUT" 2>&1
rc=$?
rc_nonzero "stops on a checksum mismatch" "$rc"
contains "says the checksum differs" "$OUT" "does not match the hub's checksum"
absent "installed nothing" /usr/local/bin/vesper

echo "--- full install with the test display"
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "$HUB" --name "Kitchen" >"$OUT" 2>&1
rc=$?
rc_zero "exits zero" "$rc"
for n in 1 2 3 4 5 6 7; do contains "printed step $n" "$OUT" "[$n/7]"; done
contains "tells the owner to claim" "$OUT" "Open the panel, Screens, Claim"
contains "prints what it would enable" "$OUT" "would run systemctl enable vesper-screen.service"
# Run at the device's own keyboard, stopping the login prompt takes the installer's terminal
# away: everything that must survive comes first (pi/tests/tty1.sh proves it on a real tty1).
if grep -qF "disable --now getty" "$OUT"; then bad "leaves the login prompt to the screen's own start"; else ok "leaves the login prompt to the screen's own start"; fi
line() { grep -nF "systemctl $1" "$OUT" | head -n 1 | cut -d: -f1; }
for first in "enable vesper-screen.service" "enable --now vesper-screen-update.timer"; do
  check "$first comes before the prompt goes" test "$(line "$first")" -lt "$(line "disable getty@tty1.service")"
done
check "binary runs" /usr/local/bin/vesper version
check "user exists" id vesper
check "state dir is 0700" sh -c "[ \"\$(stat -c %a /var/lib/vesper)\" = 700 ]"
check "state dir owned by vesper" sh -c "[ \"\$(stat -c %U /var/lib/vesper)\" = vesper ]"
U=/etc/systemd/system/vesper-screen.service
contains "unit has hub" "$U" "--hub $HUB"
contains "unit has state" "$U" "--state /var/lib/vesper"
contains "unit has the test display" "$U" "--display png:/tmp/x"
contains "unit has the suggested name" "$U" '--suggest-name "Kitchen"'
contains "unit has a memory ceiling" "$U" "MemoryMax=128M"
contains "unit restarts always" "$U" "Restart=always"
contains "unit's output goes to the journal" "$U" "StandardOutput=journal"
contains "unit's errors go to the journal" "$U" "StandardError=journal"
contains "unit frees tty1" "$U" "Conflicts=getty@tty1.service"
check "update timer written" test -f /etc/systemd/system/vesper-screen-update.timer
check "update helper is current" sh -c '/usr/local/bin/vesper-screen-update | grep -q "already current"'
echo "--- the unit's command reaches the hub"
EXEC=$(sed -n 's/^ExecStart=//p' "$U")
check "enrols against the hub" sh -c "$EXEC | grep -q ABCDEF"

echo "--- second run changes nothing and still passes"
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "$HUB" >"$OUT" 2>&1
rc=$?
rc_zero "idempotent" "$rc"
contains "rewritten unit keeps the display" "$U" "--display png:/tmp/x"
if grep -qF "suggest-name" "$U"; then bad "no stale name"; else ok "no stale name"; fi

echo "--- a run on a device set up before 0.7, when these units were called vesper-wall"
old_units() {
  for f in /etc/systemd/system/vesper-wall.service /etc/systemd/system/vesper-wall-update.service \
    /etc/systemd/system/vesper-wall-update.timer /usr/local/bin/vesper-wall-update; do
    echo old >"$f"
  done
}
old_units
echo a-key >/var/lib/vesper/key
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "$HUB" >"$OUT" 2>&1
rc_zero "exits zero" "$?"
contains "stops the old unit" "$OUT" "would run systemctl disable --now vesper-wall.service"
absent "old unit removed" /etc/systemd/system/vesper-wall.service
absent "old timer removed" /etc/systemd/system/vesper-wall-update.timer
absent "old helper removed" /usr/local/bin/vesper-wall-update
check "keeps the screen's key" grep -q a-key /var/lib/vesper/key

echo "--- a run on a claimed screen"
echo '{}' >/var/lib/vesper/layout.json
VESPER_TEST_DISPLAY=png:/tmp/x sh "$I" --hub "$HUB" >"$OUT" 2>&1
rc_zero "exits zero" "$?"
contains "says it is claimed already" "$OUT" "claimed already"
if grep -qF "shows a claim code" "$OUT"; then bad "promises no claim code"; else ok "promises no claim code"; fi

echo "--- uninstall"
old_units
sh "$I" --uninstall >"$OUT" 2>&1
rc=$?
rc_zero "exits zero" "$rc"
absent "binary removed" /usr/local/bin/vesper
absent "helper removed" /usr/local/bin/vesper-screen-update
absent "unit removed" "$U"
absent "timer removed" /etc/systemd/system/vesper-screen-update.timer
absent "old unit removed" /etc/systemd/system/vesper-wall.service
absent "old helper removed" /usr/local/bin/vesper-wall-update
absent "state removed" /var/lib/vesper
if id vesper >/dev/null 2>&1; then bad "user removed"; else ok "user removed"; fi
contains "gives the console back" "$OUT" "enable getty@tty1.service"
sh "$I" --uninstall >/dev/null 2>&1
rc_zero "uninstall twice is fine" "$?"

echo
if [ "$fail" -eq 0 ]; then echo "ALL PASSED"; else echo "$fail FAILED"; exit 1; fi
