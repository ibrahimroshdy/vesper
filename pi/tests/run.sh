#!/bin/sh
# Tests for pi/install.sh: shellcheck, then the installer in a Debian container
# against a fake hub. Needs Docker and python3. Run from anywhere:
#   sh pi/tests/run.sh
#
# If a Docker pull hangs on this Mac, pull once with an empty config:
#   DOCKER_CONFIG=$(mktemp -d) docker pull koalaman/shellcheck:v0.10.0
set -eu

SHELLCHECK_IMAGE=koalaman/shellcheck:v0.10.0
DEBIAN_IMAGE=debian:12-slim

HERE=$(cd "$(dirname "$0")" && pwd)
PI=$(dirname "$HERE")

echo "== shellcheck"
docker run --rm -v "$PI:/mnt:ro" "$SHELLCHECK_IMAGE" \
  /mnt/install.sh /mnt/tests/run.sh /mnt/tests/container.sh /mnt/tests/tty1.sh
echo "shellcheck clean"

echo "== installer in $DEBIAN_IMAGE against a fake hub"
WORK=$(mktemp -d)
python3 -I "$HERE/fake_hub.py" "$WORK/port" 2>"$WORK/hub.log" &
HUB_PID=$!
trap 'kill "$HUB_PID" 2>/dev/null || true; rm -rf "$WORK"' EXIT INT TERM
n=0
while [ ! -s "$WORK/port" ]; do
  n=$((n + 1))
  [ "$n" -lt 50 ] || { echo "the fake hub did not start" >&2; exit 1; }
  sleep 0.1
done
PORT=$(cat "$WORK/port")

docker run --rm --add-host host.docker.internal:host-gateway \
  -e "HUB=http://host.docker.internal:$PORT" \
  -v "$PI:/mnt:ro" "$DEBIAN_IMAGE" sh /mnt/tests/container.sh
