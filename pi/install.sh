#!/bin/sh
# Vesper screen installer: turns a fresh Linux device with a screen into a screen.
#
#   curl -fsSL http://<hub>:<port>/install | sudo sh
#   curl -fsSL http://<hub>:<port>/install | sudo sh -s -- --name "Kitchen"
#   sudo sh install.sh --uninstall
#
# The hub fills in its own address on the VESPER_HUB_URL line below when it serves
# this script. For a manual run, pass --hub URL or set VESPER_HUB.
#
# Idempotent: run it again to repair or update a screen. It never reboots.
# Test hook: VESPER_TEST_DISPLAY=png:/tmp/x skips the display check, draws to that
# display, and, when systemd is not PID 1 (a container), prints the systemctl
# commands instead of running them.
set -eu

VESPER_HUB_URL='@@VESPER_HUB_URL@@'

BIN=/usr/local/bin/vesper
UPDATER=/usr/local/bin/vesper-screen-update
STATE=/var/lib/vesper
SCREEN_USER=vesper
UNIT_DIR=/etc/systemd/system
TOTAL=7

die() {
  printf 'Error: %s\n' "$*" >&2
  exit 1
}

# Never fails: at the device's own keyboard, step 7 takes this terminal away, and the rest of
# the step has to run all the same.
say() {
  printf '%s\n' "$*" 2>/dev/null || true
}

usage() {
  cat <<'USAGE'
Usage: install.sh [--name "Kitchen"] [--hub URL]
       install.sh --uninstall

  --name NAME   suggest a name for this screen (you can rename it in the panel)
  --hub URL     the hub's screen address, for a manual run
  --uninstall   remove the screen from this device and give the console back
USAGE
}

HUB=${VESPER_HUB:-}
NAME=
UNINSTALL=0
while [ $# -gt 0 ]; do
  case $1 in
    --uninstall) UNINSTALL=1 ;;
    --name)
      [ $# -ge 2 ] || die "--name needs a value, for example --name \"Kitchen\"."
      NAME=$2
      shift
      ;;
    --hub)
      [ $# -ge 2 ] || die "--hub needs a value, for example --hub http://192.168.1.10:7900."
      HUB=$2
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *) die "unknown option $1. Run with --help to see the options." ;;
  esac
  shift
done

TEST_DISPLAY=${VESPER_TEST_DISPLAY:-}

# systemd is PID 1 on a real device. In a container with the test hook it is not.
if [ "$(cat /proc/1/comm 2>/dev/null || true)" = systemd ]; then
  HAVE_SYSTEMD=1
else
  HAVE_SYSTEMD=0
fi

sd() {
  if [ "$HAVE_SYSTEMD" = 1 ]; then
    systemctl "$@"
  else
    say "      (test: would run systemctl $*)"
  fi
}

# A device set up before 0.7 has these units under the name vesper-wall. They keep working and
# updating; a run of this script takes them away and writes its own.
remove_old_units() {
  if [ ! -e "$UNIT_DIR/vesper-wall.service" ] && [ ! -e /usr/local/bin/vesper-wall-update ]; then
    return 0
  fi
  sd disable --now vesper-wall-update.timer 2>/dev/null || true
  sd disable --now vesper-wall.service 2>/dev/null || true
  rm -f "$UNIT_DIR/vesper-wall.service" "$UNIT_DIR/vesper-wall-update.service" \
    "$UNIT_DIR/vesper-wall-update.timer" /usr/local/bin/vesper-wall-update
}

[ "$(id -u)" = 0 ] || die "this needs root. Run it with sudo, for example: curl -fsSL <hub>/install | sudo sh"

# ---------------------------------------------------------------- uninstall

if [ "$UNINSTALL" = 1 ]; then
  say "[1/4] Stopping the screen."
  sd disable --now vesper-screen-update.timer 2>/dev/null || true
  sd disable --now vesper-screen.service 2>/dev/null || true

  say "[2/4] Removing the units and the update helper."
  rm -f "$UNIT_DIR/vesper-screen.service" "$UNIT_DIR/vesper-screen-update.service" \
    "$UNIT_DIR/vesper-screen-update.timer" "$UPDATER"
  remove_old_units
  sd daemon-reload

  say "[3/4] Removing the binary, the screen's key and its user."
  rm -f "$BIN" "$BIN.new" "$BIN.prev"
  rm -rf "$STATE"
  if id "$SCREEN_USER" >/dev/null 2>&1; then
    userdel "$SCREEN_USER" 2>/dev/null || say "      could not remove the user $SCREEN_USER, remove it by hand with: userdel $SCREEN_USER"
  fi

  say "[4/4] Giving the console back."
  sd enable getty@tty1.service
  sd start getty@tty1.service 2>/dev/null || true

  say ""
  say "The screen is removed from this device. In the panel, open Screens and forget this screen"
  say "so its entry goes away."
  exit 0
fi

# ---------------------------------------------------------------- the hub

case $HUB in
  '') HUB=$VESPER_HUB_URL ;;
esac
case $HUB in
  @@*) die "this script has no hub address. Download it from your hub (curl -fsSL http://<hub>/install) or pass --hub http://<hub>:<port>." ;;
  http://*) ;;
  https://*) die "the hub address '$HUB' starts with https://, and screens speak plain http to the hub. Use the hub's screen address, for example http://192.168.1.10:7900 (VESPER_HUB_URL on the hub)." ;;
  *) die "the hub address '$HUB' must start with http://, for example http://192.168.1.10:7900." ;;
esac
HUB=${HUB%/}

if [ -n "$NAME" ]; then
  case $NAME in
    *'"'* | *\\* | *\$* | *%* | *\`*)
      die "the name cannot contain a quote, backslash, dollar, percent or backtick. Choose a plainer name."
      ;;
  esac
  # A newline would break the unit file.
  case $NAME in
    *"
"*) die "the name must be on one line." ;;
  esac
fi

# ---------------------------------------------------------------- 1 checks

say "[1/$TOTAL] Checking this device and the hub."

[ "$(uname -s)" = Linux ] || die "this installer runs on Linux, and this is $(uname -s). Use the browser screen instead: open $HUB/display."

case $(uname -m) in
  aarch64 | arm64) ARCH=aarch64 ;;
  x86_64 | amd64) ARCH=x86_64 ;;
  *) die "this device has the processor type $(uname -m), and screens run on aarch64 or x86_64. Use the browser screen instead: open $HUB/display." ;;
esac

if [ -n "$TEST_DISPLAY" ]; then
  DISPLAY_ARG=$TEST_DISPLAY
  say "      test display: $DISPLAY_ARG"
else
  DISPLAY_ARG=auto
  # A desktop holds the screen: the screen would draw where nobody sees it.
  if systemctl is-active --quiet display-manager.service 2>/dev/null; then
    die "a desktop is running on this device and holds its screen, so a screen cannot draw there. Use the browser screen instead: open $HUB/display in a browser on it. Or start without the desktop: sudo systemctl set-default multi-user.target, then reboot and run this again."
  fi
  FOUND=
  for node in /dev/dri/card* /dev/fb0; do
    if [ -e "$node" ]; then
      FOUND=$node
      break
    fi
  done
  [ -n "$FOUND" ] || die "no display was found (no /dev/dri/card* and no /dev/fb0). Connect a screen and reboot, then run this again, or use the browser screen: open $HUB/display."
  say "      display: $FOUND"
fi

if [ "$HAVE_SYSTEMD" != 1 ] && [ -z "$TEST_DISPLAY" ]; then
  die "systemd is not running on this device, and the screen runs as a systemd service. Use Raspberry Pi OS Lite or Debian, or use the browser screen: open $HUB/display."
fi

command -v curl >/dev/null 2>&1 || die "curl is missing. Install it with: apt-get install -y curl ca-certificates"
command -v sha256sum >/dev/null 2>&1 || die "sha256sum is missing. Install it with: apt-get install -y coreutils"

curl -fsS -m 10 -o /dev/null "$HUB/api/v1/health" \
  || die "the hub at $HUB did not answer. Check that this device can reach it (try: curl $HUB/api/v1/health) and run this again."
say "      arch: $ARCH, hub: $HUB"

# ---------------------------------------------------------------- 2 binary

say "[2/$TOTAL] Downloading the screen program from the hub."

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT INT TERM

curl -fsSL -m 120 -o "$TMP/vesper" "$HUB/kiosk/vesper?arch=$ARCH" \
  || die "could not download the screen program from $HUB/kiosk/vesper?arch=$ARCH. Check the hub is running the latest release."
curl -fsSL -m 20 -o "$TMP/vesper.sha256" "$HUB/kiosk/vesper.sha256?arch=$ARCH" \
  || die "could not download the checksum from $HUB/kiosk/vesper.sha256?arch=$ARCH. Check the hub is running the latest release."

WANT=$(awk 'NR == 1 { print $1 }' "$TMP/vesper.sha256")
case $WANT in
  *[!0-9a-f]* | '') die "the hub sent a checksum that is not a sha256 value. Check the hub is running the latest release." ;;
esac
[ "${#WANT}" = 64 ] || die "the hub sent a checksum that is not a sha256 value. Check the hub is running the latest release."
GOT=$(sha256sum "$TMP/vesper" | awk '{ print $1 }')
[ "$GOT" = "$WANT" ] || die "the downloaded program does not match the hub's checksum, so the download was damaged. Run this again."

chmod 0755 "$TMP/vesper"
VERSION=$("$TMP/vesper" version) || die "the downloaded program does not run on this device. Check it is a $ARCH Linux device."
install -m 0755 "$TMP/vesper" "$BIN.new"
mv -f "$BIN.new" "$BIN"
say "      installed $BIN ($VERSION)"

# ---------------------------------------------------------------- 3 user

say "[3/$TOTAL] Creating the screen's user and its folder."

if ! id "$SCREEN_USER" >/dev/null 2>&1; then
  useradd --system --home-dir "$STATE" --no-create-home --shell /usr/sbin/nologin "$SCREEN_USER"
fi
# video and render open the display, tty lets the program switch the console to graphics.
GROUPS_WANTED=
for g in video render tty; do
  if getent group "$g" >/dev/null 2>&1; then
    GROUPS_WANTED=${GROUPS_WANTED:+$GROUPS_WANTED,}$g
  fi
done
[ -z "$GROUPS_WANTED" ] || usermod -aG "$GROUPS_WANTED" "$SCREEN_USER"
mkdir -p "$STATE"
chown "$SCREEN_USER:$SCREEN_USER" "$STATE"
chmod 0700 "$STATE"
say "      user $SCREEN_USER in $GROUPS_WANTED, folder $STATE"

# ---------------------------------------------------------------- 4 service

say "[4/$TOTAL] Writing the screen service."

EXEC="$BIN kiosk --hub $HUB --state $STATE --display $DISPLAY_ARG"
if [ -n "$NAME" ]; then
  EXEC="$EXEC --suggest-name \"$NAME\""
fi

# StandardInput=tty would send the screen's own words to the screen it draws over, so its output
# goes to the journal by name.
#
# MemoryMax is a ceiling for a leak, not a budget. DRM master: the first opener of the
# card node becomes master when nothing else holds it. If the log says set_crtc was
# refused, step 7 switches User= to root, the one documented fallback.
cat > "$UNIT_DIR/vesper-screen.service" <<UNIT_FILE
[Unit]
Description=Vesper screen
After=network-online.target
Wants=network-online.target
Conflicts=getty@tty1.service

[Service]
Type=simple
User=$SCREEN_USER
SupplementaryGroups=video render tty
ExecStartPre=+/usr/bin/chown $SCREEN_USER:tty /dev/tty1
ExecStartPre=+/usr/bin/chmod 660 /dev/tty1
ExecStart=$EXEC
StandardInput=tty
StandardOutput=journal
StandardError=journal
TTYPath=/dev/tty1
TTYReset=yes
TTYVHangup=yes
Restart=always
RestartSec=3
MemoryMax=128M
Nice=5

[Install]
WantedBy=multi-user.target
UNIT_FILE
chmod 0644 "$UNIT_DIR/vesper-screen.service"
say "      $UNIT_DIR/vesper-screen.service"

# ---------------------------------------------------------------- 5 updates

say "[5/$TOTAL] Setting up automatic updates."

# Every 10 minutes: ask the hub for the checksum of its binary. Only when it differs
# from the installed one is the program downloaded, checked, swapped in and restarted.
cat > "$UPDATER" <<UPDATE_SCRIPT
#!/bin/sh
set -eu
HUB='$HUB'
ARCH='$ARCH'
BIN='$BIN'
TMP=\$(mktemp -d)
trap 'rm -rf "\$TMP"' EXIT
curl -fsS -m 20 -o "\$TMP/want" "\$HUB/kiosk/vesper.sha256?arch=\$ARCH"
WANT=\$(awk 'NR == 1 { print \$1 }' "\$TMP/want")
case \$WANT in
  *[!0-9a-f]* | '') echo "vesper-screen: the hub sent no checksum, nothing changed"; exit 1 ;;
esac
HAVE=\$(sha256sum "\$BIN" | awk '{ print \$1 }')
if [ "\$WANT" = "\$HAVE" ]; then
  echo "vesper-screen: already current"
  exit 0
fi
curl -fsS -m 120 -o "\$TMP/vesper" "\$HUB/kiosk/vesper?arch=\$ARCH"
GOT=\$(sha256sum "\$TMP/vesper" | awk '{ print \$1 }')
if [ "\$GOT" != "\$WANT" ]; then
  echo "vesper-screen: the download does not match the hub's checksum, nothing changed"
  exit 1
fi
chmod 0755 "\$TMP/vesper"
"\$TMP/vesper" version >/dev/null
cp -f "\$BIN" "\$BIN.prev"
install -m 0755 "\$TMP/vesper" "\$BIN.new"
mv -f "\$BIN.new" "\$BIN"
systemctl restart vesper-screen.service
sleep 8
if ! systemctl is-active --quiet vesper-screen.service; then
  echo "vesper-screen: the new program did not stay up, putting the previous one back"
  mv -f "\$BIN.prev" "\$BIN"
  systemctl restart vesper-screen.service
  exit 1
fi
echo "vesper-screen: updated"
UPDATE_SCRIPT
chmod 0755 "$UPDATER"

cat > "$UNIT_DIR/vesper-screen-update.service" <<'UNIT_FILE'
[Unit]
Description=Update the Vesper screen program from the hub
After=network-online.target

[Service]
Type=oneshot
ExecStart=/usr/local/bin/vesper-screen-update
UNIT_FILE

cat > "$UNIT_DIR/vesper-screen-update.timer" <<'UNIT_FILE'
[Unit]
Description=Check the hub for a new Vesper screen program

[Timer]
OnBootSec=3min
OnUnitActiveSec=10min
RandomizedDelaySec=60

[Install]
WantedBy=timers.target
UNIT_FILE
say "      $UPDATER and vesper-screen-update.timer"

# ---------------------------------------------------------------- 6 name

say "[6/$TOTAL] Naming this screen."
if [ -n "$NAME" ]; then
  say "      suggested name: $NAME (you can rename it in the panel)"
else
  say "      no name given, you will name it when you claim it"
fi

# ---------------------------------------------------------------- 7 start

say "[7/$TOTAL] Starting the screen."

remove_old_units
sd daemon-reload
# The screen takes the first console, so the login prompt there has to go. Run at that console,
# this script loses its terminal the moment the prompt stops: so the screen and its updates are
# enabled first, the hang-up is ignored, and the prompt is only disabled here. The screen's own
# start stops it (Conflicts= in its unit).
sd enable vesper-screen.service
sd enable --now vesper-screen-update.timer
trap '' HUP
sd disable getty@tty1.service
say "      this screen's login prompt goes away now, so get in over SSH from here on."
say "      If the prompt comes back instead of the screen, log in there and run:"
say "      journalctl -u vesper-screen -n 30 --no-pager"
sd restart --no-block vesper-screen.service

if [ "$HAVE_SYSTEMD" = 1 ]; then
  sleep 8
  if ! systemctl is-active --quiet vesper-screen.service; then
    say "      the screen did not stay up as $SCREEN_USER, trying once as root (the display may need DRM master)"
    journalctl -u vesper-screen -n 8 --no-pager || true
    sed -i "s/^User=$SCREEN_USER\$/User=root/" "$UNIT_DIR/vesper-screen.service"
    sd daemon-reload
    sd restart --no-block vesper-screen.service
    sleep 8
  fi
  if ! systemctl is-active --quiet vesper-screen.service; then
    journalctl -u vesper-screen -n 12 --no-pager || true
    sd disable --now vesper-screen.service vesper-screen-update.timer || true
    sd enable --now getty@tty1.service || true
    die "the screen would not start, even as root. Its last log lines are above. $HUB/docs/screens/troubleshooting/ says what they mean. Fix the cause and run this again; the login prompt is back on the screen."
  fi
else
  say "      (test: the screen would be running now)"
fi

say ""
# The screen keeps its layout only while the hub knows it.
if [ -s "$STATE/layout.json" ]; then
  say "Done. This screen is claimed already, and this screen shows its layout."
else
  say "Done. This screen now shows a claim code. Open the panel, Screens, Claim, and type it."
fi
