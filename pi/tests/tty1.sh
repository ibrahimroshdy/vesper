#!/bin/sh
# The installer typed at the device's own keyboard: an Ubuntu 24.04 container with systemd,
# a login on a real tty1, and the fake hub. The login's terminal goes away in step 7, and the
# screen has to come up all the same, now and after a reboot. Run by hand (it is privileged and
# takes the Docker machine's tty1, so CI does not run it). Needs Docker and python3:
#   sh pi/tests/tty1.sh
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
PI=$(dirname "$HERE")
NAME=vesper-tty1-test

WORK=$(mktemp -d)
python3 -I "$HERE/fake_hub.py" "$WORK/port" 2>"$WORK/hub.log" &
HUB_PID=$!
trap 'kill "$HUB_PID" 2>/dev/null || true; docker rm -f "$NAME" >/dev/null 2>&1 || true; docker rmi "$NAME" >/dev/null 2>&1 || true; rm -rf "$WORK"' EXIT INT TERM
n=0
while [ ! -s "$WORK/port" ]; do
  n=$((n + 1))
  [ "$n" -lt 50 ] || { echo "the fake hub did not start" >&2; exit 1; }
  sleep 0.1
done
HUB="http://host.docker.internal:$(cat "$WORK/port")"

echo "== an Ubuntu 24.04 image with systemd and a login on tty1"
mkdir "$WORK/image"
cat >"$WORK/image/autologin.conf" <<'UNIT'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin pat --noclear %I linux
UNIT
cat >"$WORK/image/Dockerfile" <<'IMAGE'
FROM ubuntu:24.04
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
    systemd systemd-sysv libpam-systemd dbus udev curl ca-certificates sudo login >/dev/null
RUN useradd -m -s /bin/bash pat && echo 'pat ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/pat
COPY autologin.conf /etc/systemd/system/getty@tty1.service.d/autologin.conf
CMD ["/sbin/init"]
IMAGE
docker build -q -t "$NAME" "$WORK/image" >/dev/null
docker run -d --name "$NAME" --privileged --cgroupns=private \
  --add-host host.docker.internal:host-gateway -v "$PI:/mnt:ro" "$NAME" >/dev/null
sleep 6

echo "== curl | sudo sh, typed at tty1"
docker exec -i "$NAME" sh -c 'cat >/home/pat/.bash_profile; chown pat /home/pat/.bash_profile' <<PROFILE
[ -e /tmp/typed ] && return
touch /tmp/typed
cat /mnt/install.sh | sudo VESPER_TEST_DISPLAY=png:/tmp/x sh -s -- --hub $HUB
PROFILE
docker exec "$NAME" systemctl restart getty@tty1
sleep 25

fail=0
is() { # is "when" unit "active enabled"
  got="$(docker exec "$NAME" systemctl is-active "$2" || true) $(docker exec "$NAME" systemctl is-enabled "$2" || true)"
  if [ "$got" = "$3" ]; then echo "ok    $1: $2 is $3"; else echo "FAIL  $1: $2 is $got, not $3"; fail=1; fi
}
look() {
  is "$1" vesper-screen.service "active enabled"
  is "$1" vesper-screen-update.timer "active enabled"
  is "$1" getty@tty1.service "inactive disabled"
}
look "after the install"
if docker exec "$NAME" journalctl -u vesper-screen --no-pager | grep -qF ABCDEF; then
  echo "ok    the screen's output is in the journal"
else
  echo "FAIL  the screen's output is in the journal"
  fail=1
fi
docker restart "$NAME" >/dev/null
sleep 8
look "after a reboot"
[ "$fail" = 0 ] && echo "ALL PASSED"
exit "$fail"
