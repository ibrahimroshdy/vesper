---
title: Homelab status from Prometheus and Gatus
description: Put a homelab dashboard on a screen. Gatus service checks, and machines, pods, Proxmox and alerts from Prometheus, with the exact queries.
---

The HOMELAB page shows your own servers: a headline, a card for each machine, a band with what needs a
look, and every service check. Its colour is its verdict: green when all is well, amber when something
needs a look, red when something is down. While something is down, HOMELAB comes round after every
other page. For red and for amber, the top bar of every page says what is wrong.

![HOMELAB in green: 14 of 14 services up, 42 of 42 pods running, two nodes and a Proxmox host, nothing needs a look, and the checks grouped as APPS, PLATFORM and WATCHING](../../../assets/screen/day-homelab.webp)

It has two sources, both your own and both optional. The picture shows demo data.

| Source | Config key | Gives |
|---|---|---|
| [Gatus](#gatus) | `widgets.homelab.gatusUrl` | The service checks, the headline's count of services, what is down |
| [Prometheus](#prometheus) | `widgets.cluster.prometheusUrl` | The machines, the pods, the firing alerts, a Proxmox host |

With neither connected, the page is left out of the rotation. It joins by itself once one of them
answers; there is nothing to switch on. Until then only one thing brings it up: the machine the hub
runs on going over 80 °C. A screen whose only page is HOMELAB shows that machine.

## Gatus

```yaml
widgets:
  homelab:
    gatusUrl: http://gatus.example.lan:8080
    show: []        # empty: every check, in Gatus's order; or the keys to show, in this order
```

Every minute the hub reads `GET {gatusUrl}/api/v1/endpoints/statuses`. A check is **up** when its
latest result succeeded, **down** when it failed, and unknown until it has one. When `show` lists some
checks, only those are shown. A key in `show` that Gatus does not know is left out.

The checks are grouped by their Gatus group. That is the part of a check's key before the first
underscore, as Gatus makes a key from the group and the name joined by `_`:

| Gatus group | Heading on the screen |
|---|---|
| `tools` | APPS |
| `monitoring` | WATCHING |
| anything else | PLATFORM |

The Services widget can leave out a group, or show only the checks you pick ([services](/docs/widgets/service-checks/)).

## Prometheus

```yaml
widgets:
  cluster:
    prometheusUrl: http://prometheus.example.lan:9090
```

Every 30 seconds the hub runs these instant queries, one after another, against
`{prometheusUrl}/api/v1/query`. If one fails, the whole read fails, and the screen keeps the last good
figures, marked stale, rather than half of the new ones. Nothing is read unless the URL is set.

| For | Series | From |
|---|---|---|
| Machine names | `node_uname_info` (its `nodename`, joined to the others by `instance`) | node_exporter |
| CPU | `100 - 100 * avg by (instance) (rate(node_cpu_seconds_total{mode="idle"}[5m]))` | node_exporter |
| Memory | `100 * (1 - node_memory_MemAvailable_bytes / node_memory_MemTotal_bytes)` | node_exporter |
| Disk | The root filesystem's use, from `node_filesystem_size_bytes`, `_free_bytes` and `_avail_bytes` on `mountpoint="/"`, not tmpfs or overlay | node_exporter |
| Temperature | `max by (instance) (node_hwmon_temp_celsius)`, where it exists | node_exporter |
| Uptime, load | `time() - node_boot_time_seconds`, `node_load1` | node_exporter |
| Pods | `kube_pod_status_phase` (running, and every phase but Succeeded), `kube_pod_status_ready` for running pods not ready | kube-state-metrics |
| Alerts | `ALERTS{alertstate="firing"}`, without `Watchdog` and without severity `info` or `none` | Prometheus's own alerting rules |
| A Proxmox host | `pve_up`, `pve_cpu_usage_ratio`, `pve_memory_usage_bytes` and `_size_bytes`, `pve_disk_usage_bytes` and `_size_bytes`, `pve_uptime_seconds`, `pve_guest_info`, on `id="node/..."` | prometheus-pve-exporter |

A series that does not exist is shown as no reading, never as zero: a VM with no temperature sensor
shows no temperature. Without kube-state-metrics there are no pods, but the machines still show.
Without the Proxmox exporter there is no Proxmox card. There is room for three machines at most; the
Machines widget picks which ([machines](/docs/widgets/machines/)).

## What needs a look

The black band lists these, worst first:

- each check that is down;
- each firing alert (critical ones count as down);
- pods that are not healthy;
- a machine's disk, memory or CPU at 90% or more;
- a Proxmox host's disk or memory at 90% or more;
- the machine the hub runs on, when it is over 80 °C.

With none of them it says **Nothing needs a look**.

| Verdict | When | Colour |
|---|---|---|
| Down | A check down, or a critical alert | Red |
| Needs a look | Any other alert, a pod not healthy, a disk over 90%, the hub machine's heat | Amber |
| All good | Data, and none of the above | Green |

You can switch off the verdict in the top bar with the bar's **Alerts** option ([the top
bar](/docs/panel/date-and-time/#the-top-bar)).
