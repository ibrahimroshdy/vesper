---
title: Monitoring
description: The health routes and /metrics - what each says, and what to alert on.
---

## Health

| Route | Answers | For |
|---|---|---|
| `GET /api/v1/health` | `{ "ok": true, "version": "vX.Y.Z", "sha": "..." }` | Liveness: the process answers |
| `GET /api/v1/health/ready` | The same | Readiness and startup |

Both are open, need no sign-in, and answer once the hub listens. A bad config never gets that far:
the process stops before it listens, naming the key, so a crash loop with one log line is the
signal. The image has no shell or `wget`, so probe from outside: Kubernetes probes
([Kubernetes](/docs/hub/kubernetes/)), an uptime checker, or `curl`.

## /metrics

Prometheus text, open like the health routes. Hand-written gauges, no client library:

| Metric | What |
|---|---|
| `vesper_build_info{version,sha}` | 1, labelled with the running release |
| `vesper_uptime_seconds` | Seconds since the hub started |
| `vesper_process_resident_memory_bytes` | The hub's resident memory |
| `vesper_widget_up{widget}` | 1 when the widget's last read worked, else 0 |
| `vesper_widget_stale{widget}` | 1 when its data is an older read kept after a failure |
| `vesper_widget_last_success_timestamp_seconds{widget,source}` | When the source last answered |
| `vesper_widget_age_seconds{widget}` | How old the data is (-1: never read) |
| `vesper_backup_last_success_timestamp_seconds` | The last nightly run that wrote both files; absent until one has |
| `vesper_backup_failures_total` | Nightly runs that failed since start; present when `BACKUP_DIR` is set |
| `vesper_messages_sent_total{sender}` | Messages sent since start, `sender="panel"` or `"token"`, with the hub on ([messages](/docs/hub/messages/)) |
| `vesper_homelab_checks{state}` | Gatus checks by state, when Gatus is set ([homelab](/docs/feeds/homelab/)) |
| `vesper_host_*` | The hub machine's readings: load, memory, and its CPU temperature where it has a sensor |

The widget figures are for the hub's default set (the config's sources); a source read for one
layout's own place or markets is not listed.

## What to alert on

| When | Why |
|---|---|
| `/api/v1/health` stops answering | The hub is down; walls draw from their own copy and say OFFLINE after 45 seconds |
| `vesper_widget_up == 0` for a while | A source is failing; walls show its last value, marked stale |
| `time() - vesper_backup_last_success_timestamp_seconds > 2 * 86400`, or the metric absent a day after start | No nightly copy for two days ([backups](/docs/hub/backups/)) |
| `vesper_backup_failures_total` rising | A nightly run failed |

A Prometheus scrape of `/metrics` every 30 or 60 seconds is plenty. With the Prometheus Operator,
a ServiceMonitor on the `vesper` Service's `http` port.
