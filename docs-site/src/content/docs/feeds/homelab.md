---
title: The HOMELAB screen
description: Your machines and service checks on the wall - Gatus for the checks, Prometheus for the machines, pods and alerts, and exactly which series it reads.
---

HOMELAB shows your own servers: a headline, a card per machine, a band of what needs a look, and
every service check as a chip. Its colour is its verdict: green when all is well, amber when
something needs a look, red when something is down. While something is down it comes round after
every other screen, and on every screen the top bar carries the verdict as a chip.

![HOMELAB in green: 14 of 14 services up, 42 of 42 pods running, two nodes and a Proxmox host, nothing needs a look, and the checks grouped as APPS, PLATFORM and WATCHING](../../../assets/wall/day-homelab.webp)

Two sources, both your own and both optional. The picture is from the docs' demo data.

| Source | Config key | Gives |
|---|---|---|
| [Gatus](#gatus) | `widgets.homelab.gatusUrl` | The service checks: the chips, the headline's count of services, what is down |
| [Prometheus](#prometheus) | `widgets.cluster.prometheusUrl` | The machines, the pods, the firing alerts, a Proxmox host |

With neither connected the screen leaves the rotation, and it comes in by itself once one of them
answers: there is nothing to switch on. Until then only one thing brings it up: the machine the hub
runs on going over 80 °C. A wall whose only screen is HOMELAB shows that machine.

## Gatus

```yaml
widgets:
  homelab:
    gatusUrl: http://gatus.example.lan:8080
    show: []        # empty: every check, in Gatus's order; or the keys to show, in this order
```

Every minute the hub reads `GET {gatusUrl}/api/v1/endpoints/statuses`. Each check is **up** when
its latest result succeeded, **down** when it failed, and unknown before it has any. A check left
out of `show` is not shown; a key Gatus did not return is never made up.

The chips are grouped by the Gatus group, which is the part of a check's key before the first
underscore (Gatus keys a check as its group and name joined by `_`):

| Gatus group | On the wall |
|---|---|
| `tools` | APPS |
| `monitoring` | WATCHING |
| anything else | PLATFORM |

The Services widget can leave a group out or pick single checks ([services](/docs/widgets/service-checks/)).

## Prometheus

```yaml
widgets:
  cluster:
    prometheusUrl: http://prometheus.example.lan:9090
```

Every 30 seconds the hub runs these instant queries, one after another, against
`{prometheusUrl}/api/v1/query`. Any one failing fails the whole read, so the wall keeps the last
good figures, marked stale, rather than half-true ones. Built only when the URL is set.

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

A series that does not exist is no reading, never zero: a VM with no temperature sensor shows
none. No kube-state-metrics, no pods: the machines are shown all the same. No Proxmox exporter, no
Proxmox card. The band holds three machines at most; the Machines
widget picks which ([machines](/docs/widgets/machines/)).

## What needs a look

The black band lists, worst first: each check that is down, each firing alert (critical ones count
as down), pods not healthy, a machine's disk, memory or CPU at 90% or more, a Proxmox host's disk or
memory at 90% or more, and a hub machine over 80 °C. Nothing: **Nothing needs a look**.

| Verdict | When | Colour |
|---|---|---|
| Down | A check down, or a critical alert | Red |
| Needs a look | Any other alert, a pod not healthy, a disk over 90%, the hub machine's heat | Amber |
| All good | Data, and none of the above | Green |

The verdict chip in the top bar can be switched off: the top bar's **Alerts**
([date and time](/docs/panel/date-and-time/#the-top-bar)).
