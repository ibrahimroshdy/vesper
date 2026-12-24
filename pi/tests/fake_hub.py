"""A tiny stand-in for the Vesper hub, for testing pi/install.sh.

Run: python3 -I fake_hub.py PORT_FILE
Listens on a free port and writes it to PORT_FILE. Serves:
  GET  /api/v1/health
  GET  /kiosk/vesper?arch=...         a stub program (a shell script)
  GET  /kiosk/vesper.sha256?arch=...  "<hex>  vesper"
  POST /api/v1/enrol                  {"code": "ABCDEF"}
A path prefix /bad makes the checksum wrong, to test the mismatch error.
"""

import hashlib
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import urlparse, parse_qs

STUB = b"""#!/bin/sh
# Stand-in for the vesper binary.
case "$1" in
  version) echo "vesper 0.0.0-test" ;;
  kiosk)
    shift
    hub=
    while [ $# -gt 0 ]; do
      [ "$1" = --hub ] && hub=$2
      shift
    done
    curl -fsS -X POST -H 'content-type: application/json' \\
      -d '{"key":"test","profile":{},"version":"0.0.0-test"}' "$hub/api/v1/enrol"
    echo
    # On a console (the unit on tty1) stay up, as a screen does.
    if [ -t 0 ]; then exec sleep 100000; fi
    ;;
  *) echo "stub: unknown command $1" >&2; exit 2 ;;
esac
"""
SHA = hashlib.sha256(STUB).hexdigest()


class Handler(BaseHTTPRequestHandler):
    def _send(self, body, ctype="text/plain", status=200):
        self.send_response(status)
        self.send_header("content-type", ctype)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _route(self):
        url = urlparse(self.path)
        path, bad = url.path, False
        if path.startswith("/bad/"):
            path, bad = path[4:], True
        return path, parse_qs(url.query), bad

    def do_GET(self):
        path, query, bad = self._route()
        arch = query.get("arch", [""])[0]
        if path == "/api/v1/health":
            self._send(b'{"ok":true}', "application/json")
        elif path in ("/kiosk/vesper", "/kiosk/vesper.sha256") and arch not in (
            "aarch64",
            "x86_64",
        ):
            self._send(b"unknown arch\n", status=400)
        elif path == "/kiosk/vesper":
            self._send(STUB, "application/octet-stream")
        elif path == "/kiosk/vesper.sha256":
            digest = ("0" * 64) if bad else SHA
            self._send(f"{digest}  vesper\n".encode())
        else:
            self._send(b"not found\n", status=404)

    def do_POST(self):
        path, _, _ = self._route()
        length = int(self.headers.get("content-length", 0))
        self.rfile.read(length)
        if path == "/api/v1/enrol":
            self._send(json.dumps({"code": "ABCDEF"}).encode(), "application/json")
        else:
            self._send(b"not found\n", status=404)

    def log_message(self, fmt, *args):
        sys.stderr.write("fake_hub: " + fmt % args + "\n")


def main():
    server = HTTPServer(("0.0.0.0", 0), Handler)
    with open(sys.argv[1], "w") as f:
        f.write(str(server.server_address[1]))
    server.serve_forever()


if __name__ == "__main__":
    main()
