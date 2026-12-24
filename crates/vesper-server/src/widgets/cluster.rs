//! The cluster widget: node, pod, alert and Proxmox figures read from the
//! homelab's Prometheus (`widgets.cluster.prometheusUrl`). Built only when
//! that URL is configured.
//!
//! One `GET {url}/api/v1/query?query=<promql>` per query, run sequentially (the
//! server shares a Raspberry Pi 3). Every metric and label below was read out of
//! a live response from the homelab Prometheus on 2026-10-22, not assumed:
//!
//! * Node figures join on the `instance` label (`192.168.1.21:9100`); the
//!   Kubernetes node name comes from `node_uname_info{nodename}`
//!   (`k3s-node-01`). `instance` is never shown.
//! * `node_hwmon_temp_celsius` exists only on the Pi: the VM has no sensor, so
//!   its `tempC` is `None`. A series that does not exist is `None`, never 0.
//! * Pods: `kube_pod_status_phase` (kube-state-metrics). `podsTotal` excludes
//!   `Succeeded` pods (finished Job pods are history, not workload).
//!   `podsUnhealthy` = pods Pending/Failed/Unknown + Running pods with an unready
//!   container (`kube_pod_status_ready{condition="false"} == 1`).
//! * Alerts: `ALERTS{alertstate="firing"}`, minus `Watchdog` and severity
//!   `info`/`none`, de-duplicated by (name, severity).
//! * Proxmox: `pve_*` series from prometheus-pve-exporter, keyed by
//!   `id="node/<name>"`; absent exporter = `proxmox: None`.
//!
//! Any failed query fails the whole read, so the cache keeps the last good
//! payload, marked stale, instead of showing a half-true one.

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::config::ClusterCfg;
use crate::http::{pct, Http};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use vesper_types::{AlertFiring, ClusterPayload, HostStat, NodeStat};

pub const SOURCE: &str = "Prometheus";

pub const Q_NODE_NAME: &str = "node_uname_info";
pub const Q_CPU: &str =
    r#"100 - 100 * avg by (instance) (rate(node_cpu_seconds_total{mode="idle"}[5m]))"#;
pub const Q_MEM: &str = "100 * (1 - node_memory_MemAvailable_bytes / node_memory_MemTotal_bytes)";
pub const Q_DISK: &str = r#"100 * max by (instance) ((node_filesystem_size_bytes{mountpoint="/",fstype!~"tmpfs|overlay"} - node_filesystem_free_bytes{mountpoint="/",fstype!~"tmpfs|overlay"}) / (node_filesystem_size_bytes{mountpoint="/",fstype!~"tmpfs|overlay"} - node_filesystem_free_bytes{mountpoint="/",fstype!~"tmpfs|overlay"} + node_filesystem_avail_bytes{mountpoint="/",fstype!~"tmpfs|overlay"}))"#;
pub const Q_TEMP: &str = "max by (instance) (node_hwmon_temp_celsius)";
pub const Q_UPTIME: &str = "time() - node_boot_time_seconds";
pub const Q_LOAD1: &str = "node_load1";
pub const Q_PODS_TOTAL: &str = r#"count(kube_pod_status_phase{phase!="Succeeded"} == 1)"#;
pub const Q_PODS_RUNNING: &str = r#"count(kube_pod_status_phase{phase="Running"} == 1)"#;
pub const Q_PODS_BAD_PHASE: &str =
    r#"count(kube_pod_status_phase{phase=~"Pending|Failed|Unknown"} == 1)"#;
pub const Q_PODS_UNREADY: &str = r#"count(kube_pod_status_ready{condition="false"} == 1 and on(namespace, pod) kube_pod_status_phase{phase="Running"} == 1)"#;
pub const Q_ALERTS: &str = r#"ALERTS{alertstate="firing"}"#;
pub const Q_PVE_UP: &str = r#"pve_up{id=~"node/.*"}"#;
pub const Q_PVE_CPU: &str = r#"100 * pve_cpu_usage_ratio{id=~"node/.*"}"#;
pub const Q_PVE_MEM: &str =
    r#"100 * pve_memory_usage_bytes{id=~"node/.*"} / pve_memory_size_bytes{id=~"node/.*"}"#;
pub const Q_PVE_DISK: &str =
    r#"100 * pve_disk_usage_bytes{id=~"node/.*"} / pve_disk_size_bytes{id=~"node/.*"}"#;
pub const Q_PVE_UPTIME: &str = r#"pve_uptime_seconds{id=~"node/.*"}"#;
pub const Q_PVE_GUESTS_TOTAL: &str = r#"count(pve_guest_info{template="0"})"#;
pub const Q_PVE_GUESTS_RUNNING: &str = r#"count(pve_up{id=~"qemu/.*|lxc/.*"} * on(id) group_left() pve_guest_info{template="0"} == 1)"#;

pub fn query_url(base: &str, promql: &str) -> String {
    format!(
        "{}/api/v1/query?query={}",
        base.trim_end_matches('/'),
        pct(promql)
    )
}

/// One element of an instant vector.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub labels: BTreeMap<String, String>,
    /// `None` for NaN/Inf: no reading.
    pub value: Option<f64>,
}

impl Sample {
    fn label(&self, k: &str) -> Option<&str> {
        self.labels.get(k).map(String::as_str)
    }
}

#[derive(Deserialize)]
struct Resp {
    status: String,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default, rename = "errorType")]
    error_type: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct Data {
    #[serde(rename = "resultType")]
    result_type: String,
    result: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    metric: BTreeMap<String, String>,
    value: (f64, String),
}

/// Parse a Prometheus instant-query response body into its vector.
pub fn parse_vector(body: &str) -> Result<Vec<Sample>, String> {
    let r: Resp = serde_json::from_str(body)
        .map_err(|e| format!("Prometheus response failed validation: {e}"))?;
    if r.status != "success" {
        return Err(format!(
            "Prometheus query failed: {}: {}",
            r.error_type.unwrap_or_else(|| "error".into()),
            r.error.unwrap_or_default()
        ));
    }
    let d = r
        .data
        .ok_or("Prometheus response failed validation: no data")?;
    if d.result_type != "vector" {
        return Err(format!(
            "Prometheus returned a {} where a vector was expected",
            d.result_type
        ));
    }
    Ok(d.result
        .into_iter()
        .map(|i| Sample {
            labels: i.metric,
            value: i.value.1.parse::<f64>().ok().filter(|v| v.is_finite()),
        })
        .collect())
}

struct Prom<'a> {
    http: &'a dyn Http,
    base: &'a str,
}

impl Prom<'_> {
    async fn vector(&self, promql: &str) -> Result<Vec<Sample>, String> {
        let res = self
            .http
            .get(&query_url(self.base, promql))
            .await
            .map_err(|e| format!("Prometheus request failed: {e}"))?;
        if !(200..300).contains(&res.status) {
            return Err(format!("Prometheus responded {}", res.status));
        }
        parse_vector(&res.body)
    }

    /// Values keyed by their `instance` label.
    async fn by_instance(&self, promql: &str) -> Result<BTreeMap<String, f64>, String> {
        Ok(self
            .vector(promql)
            .await?
            .into_iter()
            .filter_map(|s| Some((s.label("instance")?.to_owned(), s.value?)))
            .collect())
    }

    /// The single number of a `count(...)`: `None` when the vector is empty
    /// (Prometheus returns nothing for the count of nothing).
    async fn count(&self, promql: &str) -> Result<Option<u32>, String> {
        Ok(self
            .vector(promql)
            .await?
            .first()
            .and_then(|s| s.value)
            .map(|v| v.round().max(0.0) as u32))
    }
}

fn round(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k).round() / k
}

fn pct_of(v: Option<&f64>) -> Option<f64> {
    v.map(|v| round(v.clamp(0.0, 100.0), 1))
}

/// Alerts worth a glance: not the always-firing `Watchdog`, not `info`/`none`
/// severity (inhibitors and notices). A firing alert with no severity label is
/// kept as "unknown" rather than hidden. De-duplicated, worst first.
pub fn firing_alerts(samples: &[Sample]) -> Vec<AlertFiring> {
    let mut out: Vec<AlertFiring> = Vec::new();
    for s in samples {
        let Some(name) = s.label("alertname") else {
            continue;
        };
        if s.label("alertstate").is_some_and(|st| st != "firing")
            || name.eq_ignore_ascii_case("watchdog")
        {
            continue;
        }
        let sev = s
            .label("severity")
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("unknown")
            .to_ascii_lowercase();
        if sev == "info" || sev == "none" {
            continue;
        }
        if !out.iter().any(|a| a.name == name && a.severity == sev) {
            out.push(AlertFiring {
                name: name.to_owned(),
                severity: sev,
            });
        }
    }
    let rank = |s: &str| match s {
        "critical" => 0,
        "warning" => 1,
        _ => 2,
    };
    out.sort_by(|a, b| {
        rank(&a.severity)
            .cmp(&rank(&b.severity))
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

async fn read_nodes(p: &Prom<'_>) -> Result<Vec<NodeStat>, String> {
    let names = p.vector(Q_NODE_NAME).await?;
    let cpu = p.by_instance(Q_CPU).await?;
    let mem = p.by_instance(Q_MEM).await?;
    let disk = p.by_instance(Q_DISK).await?;
    let temp = p.by_instance(Q_TEMP).await?;
    let uptime = p.by_instance(Q_UPTIME).await?;
    let load = p.by_instance(Q_LOAD1).await?;
    let mut nodes: Vec<NodeStat> = names
        .iter()
        .filter_map(|s| {
            let (name, inst) = (s.label("nodename")?, s.label("instance")?);
            Some(NodeStat {
                name: name.to_owned(),
                cpu_pct: pct_of(cpu.get(inst)),
                mem_pct: pct_of(mem.get(inst)),
                disk_pct: pct_of(disk.get(inst)),
                temp_c: temp.get(inst).map(|v| round(*v, 1)),
                uptime_s: uptime.get(inst).map(|v| v.max(0.0).round()),
                load1: load.get(inst).map(|v| round(*v, 2)),
            })
        })
        .collect();
    nodes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(nodes)
}

async fn read_proxmox(p: &Prom<'_>) -> Result<Option<HostStat>, String> {
    let up = p.vector(Q_PVE_UP).await?;
    let mut ids: Vec<&str> = up.iter().filter_map(|s| s.label("id")).collect();
    ids.sort_unstable();
    let Some(id) = ids.first().copied() else {
        return Ok(None);
    };
    let pick = |v: Vec<Sample>| {
        v.into_iter()
            .find(|s| s.label("id") == Some(id))
            .and_then(|s| s.value)
    };
    let cpu = pick(p.vector(Q_PVE_CPU).await?);
    let mem = pick(p.vector(Q_PVE_MEM).await?);
    let disk = pick(p.vector(Q_PVE_DISK).await?);
    let uptime = pick(p.vector(Q_PVE_UPTIME).await?);
    let total = p.count(Q_PVE_GUESTS_TOTAL).await?;
    // Zero running guests is an empty vector too, but only if guests exist.
    let running = match total {
        Some(_) => Some(p.count(Q_PVE_GUESTS_RUNNING).await?.unwrap_or(0)),
        None => None,
    };
    Ok(Some(HostStat {
        name: id.strip_prefix("node/").unwrap_or(id).to_owned(),
        cpu_pct: pct_of(cpu.as_ref()),
        mem_pct: pct_of(mem.as_ref()),
        disk_pct: pct_of(disk.as_ref()),
        guests_running: running,
        guests_total: total,
        uptime_s: uptime.map(|v| v.max(0.0).round()),
    }))
}

pub async fn read_cluster(http: &dyn Http, base: &str) -> Result<ClusterPayload, String> {
    let p = Prom { http, base };
    let nodes = read_nodes(&p).await?;
    // None at all: no Kubernetes here, or no kube-state-metrics. The screen then shows no pods.
    let pods_total = p.count(Q_PODS_TOTAL).await?.unwrap_or(0);
    let pods_running = p.count(Q_PODS_RUNNING).await?.unwrap_or(0);
    let bad_phase = p.count(Q_PODS_BAD_PHASE).await?.unwrap_or(0);
    let unready = p.count(Q_PODS_UNREADY).await?.unwrap_or(0);
    let alerts = firing_alerts(&p.vector(Q_ALERTS).await?);
    let proxmox = read_proxmox(&p).await?;
    Ok(ClusterPayload {
        nodes,
        pods_running,
        pods_total,
        pods_unhealthy: bad_phase + unready,
        alerts,
        proxmox,
    })
}

pub fn widget(cfg: ClusterCfg, http: Arc<dyn Http>, now: Clock) -> Option<WidgetDef> {
    let base = cfg.prometheus_url?;
    Some(WidgetDef::new(
        "cluster",
        SOURCE,
        Duration::from_secs(30),
        move || {
            let (base, http, now) = (base.clone(), http.clone(), now.clone());
            async move {
                let payload = read_cluster(http.as_ref(), &base).await?;
                ok_widget("cluster", SOURCE, now(), payload)
            }
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::system_clock;
    use crate::http::fake::FakeHttp;
    use crate::http::HttpResponse;

    const BASE: &str = "http://prom.monitoring.svc:9090";

    /// Recorded responses from the live homelab Prometheus (2026-10-22), keyed by query.
    fn recorded(q: &str) -> Option<&'static str> {
        Some(match q {
            Q_NODE_NAME => include_str!("../../fixtures/prom/node_name.json"),
            Q_CPU => include_str!("../../fixtures/prom/cpu.json"),
            Q_MEM => include_str!("../../fixtures/prom/mem.json"),
            Q_DISK => include_str!("../../fixtures/prom/disk.json"),
            Q_TEMP => include_str!("../../fixtures/prom/temp.json"),
            Q_UPTIME => include_str!("../../fixtures/prom/uptime.json"),
            Q_LOAD1 => include_str!("../../fixtures/prom/load1.json"),
            Q_PODS_TOTAL => include_str!("../../fixtures/prom/pods_total.json"),
            Q_PODS_RUNNING => include_str!("../../fixtures/prom/pods_running.json"),
            Q_PODS_BAD_PHASE => include_str!("../../fixtures/prom/pods_bad_phase.json"),
            Q_PODS_UNREADY => include_str!("../../fixtures/prom/pods_unready.json"),
            Q_ALERTS => include_str!("../../fixtures/prom/alerts.json"),
            Q_PVE_UP => include_str!("../../fixtures/prom/pve_up.json"),
            Q_PVE_CPU => include_str!("../../fixtures/prom/pve_cpu.json"),
            Q_PVE_MEM => include_str!("../../fixtures/prom/pve_mem.json"),
            Q_PVE_DISK => include_str!("../../fixtures/prom/pve_disk.json"),
            Q_PVE_UPTIME => include_str!("../../fixtures/prom/pve_uptime.json"),
            Q_PVE_GUESTS_TOTAL => include_str!("../../fixtures/prom/pve_guests_total.json"),
            Q_PVE_GUESTS_RUNNING => include_str!("../../fixtures/prom/pve_guests_running.json"),
            _ => return None,
        })
    }

    fn decode_query(url: &str) -> String {
        let enc = url.split_once("?query=").expect("a query url").1;
        let b = enc.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                out.push(u8::from_str_radix(&enc[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    const EMPTY: &str = r#"{"status":"success","data":{"resultType":"vector","result":[]}}"#;

    /// Every recorded response, with per-query overrides (`None` = empty vector).
    fn fake(
        over: impl Fn(&str) -> Option<Result<HttpResponse, String>> + Send + Sync + 'static,
    ) -> FakeHttp {
        FakeHttp::new(move |url| {
            let q = decode_query(url);
            if let Some(r) = over(&q) {
                return r;
            }
            match recorded(&q) {
                Some(b) => Ok(HttpResponse {
                    status: 200,
                    body: b.to_owned(),
                }),
                None => Ok(HttpResponse {
                    status: 404,
                    body: format!("unrecorded query: {q}"),
                }),
            }
        })
    }

    fn body(b: &str) -> Option<Result<HttpResponse, String>> {
        Some(Ok(HttpResponse {
            status: 200,
            body: b.to_owned(),
        }))
    }

    fn vec_body(results: &str) -> String {
        format!(r#"{{"status":"success","data":{{"resultType":"vector","result":[{results}]}}}}"#)
    }

    #[tokio::test]
    async fn reads_the_recorded_homelab_into_a_cluster_payload() {
        let http = fake(|_| None);
        let c = read_cluster(&http, BASE).await.unwrap();
        assert_eq!(
            c.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(),
            ["k3s-node-01", "k3s-node-02"]
        );
        let (vm, pi) = (&c.nodes[0], &c.nodes[1]);
        assert_eq!(
            (vm.cpu_pct, vm.mem_pct, vm.disk_pct),
            (Some(29.4), Some(80.8), Some(23.3))
        );
        assert_eq!((vm.uptime_s, vm.load1), (Some(116975.0), Some(1.1)));
        assert_eq!(
            (pi.cpu_pct, pi.mem_pct, pi.disk_pct),
            (Some(55.9), Some(57.9), Some(25.0))
        );
        assert_eq!((pi.temp_c, pi.load1), (Some(71.4), Some(4.72)));
        assert_eq!(
            (c.pods_running, c.pods_total, c.pods_unhealthy),
            (55, 55, 0)
        );
        assert_eq!(
            c.alerts,
            vec![
                AlertFiring {
                    name: "KubeMemoryOvercommit".into(),
                    severity: "warning".into()
                },
                AlertFiring {
                    name: "TargetDown".into(),
                    severity: "warning".into()
                },
            ]
        );
        let px = c.proxmox.unwrap();
        assert_eq!(px.name, "pve");
        assert_eq!(
            (px.cpu_pct, px.mem_pct, px.disk_pct),
            (Some(21.3), Some(80.7), Some(10.0))
        );
        assert_eq!(
            (px.guests_running, px.guests_total, px.uptime_s),
            (Some(1), Some(1), Some(116969.0))
        );
    }

    #[tokio::test]
    async fn a_series_that_does_not_exist_is_none_never_zero() {
        // The VM has no temperature sensor: the recorded temp query only has the Pi.
        let c = read_cluster(&fake(|_| None), BASE).await.unwrap();
        assert_eq!(c.nodes[0].name, "k3s-node-01");
        assert_eq!(c.nodes[0].temp_c, None);
        // And an upstream that returns nothing for a query leaves every node figure None.
        let http = fake(|q| (q == Q_CPU || q == Q_LOAD1).then(|| body(EMPTY)).flatten());
        let c = read_cluster(&http, BASE).await.unwrap();
        assert!(c
            .nodes
            .iter()
            .all(|n| n.cpu_pct.is_none() && n.load1.is_none()));
        assert!(c.nodes.iter().all(|n| n.mem_pct.is_some()));
    }

    /// Prometheus with node_exporter and no kube-state-metrics: the machines, and a total of
    /// none, which a screen takes for no pods to speak of (never "0 of 0").
    #[tokio::test]
    async fn without_kubernetes_the_machines_are_still_read() {
        let http = fake(|q| q.contains("kube_").then(|| body(EMPTY)).flatten());
        let c = read_cluster(&http, BASE).await.unwrap();
        assert_eq!(c.nodes.len(), 2);
        assert_eq!((c.pods_total, c.pods_running, c.pods_unhealthy), (0, 0, 0));
    }

    #[tokio::test]
    async fn nan_is_no_reading() {
        let nan =
            vec_body(r#"{"metric":{"instance":"192.168.1.21:9100"},"value":[1792630811.3,"NaN"]}"#);
        let http = fake(move |q| (q == Q_MEM).then(|| body(&nan)).flatten());
        let c = read_cluster(&http, BASE).await.unwrap();
        assert_eq!(c.nodes[0].mem_pct, None);
    }

    #[tokio::test]
    async fn the_node_name_is_the_kubernetes_node_not_the_instance() {
        let c = read_cluster(&fake(|_| None), BASE).await.unwrap();
        assert!(c
            .nodes
            .iter()
            .all(|n| !n.name.contains(':') && n.name.starts_with("k3s-node-")));
        // The Pi's figures land on the Pi's name via the shared instance label.
        assert_eq!(c.nodes[1].name, "k3s-node-02");
        assert_eq!(c.nodes[1].temp_c, Some(71.4));
    }

    #[tokio::test]
    async fn an_instance_without_a_node_name_is_dropped_not_shown_as_an_address() {
        let only = vec_body(r#"{"metric":{"instance":"10.0.0.9:9100"},"value":[1,"1"]}"#);
        let http = fake(move |q| (q == Q_NODE_NAME).then(|| body(&only)).flatten());
        assert!(read_cluster(&http, BASE).await.unwrap().nodes.is_empty());
    }

    fn alert(name: &str, sev: Option<&str>) -> Sample {
        let mut labels = BTreeMap::from([
            ("alertname".to_owned(), name.to_owned()),
            ("alertstate".to_owned(), "firing".to_owned()),
        ]);
        if let Some(s) = sev {
            labels.insert("severity".into(), s.into());
        }
        Sample {
            labels,
            value: Some(1.0),
        }
    }

    #[test]
    fn watchdog_and_info_and_none_are_excluded_and_the_rest_sorted_worst_first() {
        let got = firing_alerts(&[
            alert("Watchdog", Some("none")),
            alert("watchdog", Some("critical")),
            alert("InfoInhibitor", Some("none")),
            alert("BrokenLinksFound", Some("info")),
            alert("Zed", Some("warning")),
            alert("Zed", Some("warning")),
            alert("Disk", Some("critical")),
            alert("Odd", None),
            alert("Alpha", Some("WARNING")),
        ]);
        let names: Vec<_> = got
            .iter()
            .map(|a| (a.name.as_str(), a.severity.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Disk", "critical"),
                ("Alpha", "warning"),
                ("Zed", "warning"),
                ("Odd", "unknown")
            ]
        );
    }

    #[test]
    fn a_pending_alert_is_not_firing() {
        let mut a = alert("Soon", Some("warning"));
        a.labels.insert("alertstate".into(), "pending".into());
        assert!(firing_alerts(&[a]).is_empty());
    }

    #[tokio::test]
    async fn unhealthy_pods_are_bad_phase_plus_running_but_unready() {
        let count = |n: u32| {
            vec_body(&format!(
                r#"{{"metric":{{}},"value":[1792630811.3,"{n}"]}}"#
            ))
        };
        let (bad, unready, total, running) = (count(2), count(1), count(58), count(55));
        let http = fake(move |q| match q {
            Q_PODS_BAD_PHASE => body(&bad),
            Q_PODS_UNREADY => body(&unready),
            Q_PODS_TOTAL => body(&total),
            Q_PODS_RUNNING => body(&running),
            _ => None,
        });
        let c = read_cluster(&http, BASE).await.unwrap();
        assert_eq!(
            (c.pods_running, c.pods_total, c.pods_unhealthy),
            (55, 58, 3)
        );
    }

    #[tokio::test]
    async fn proxmox_is_none_when_its_metrics_do_not_exist() {
        let http = fake(|q| q.contains("pve_").then(|| body(EMPTY)).flatten());
        // Only the presence query matters; the rest must not even be asked.
        let c = read_cluster(&http, BASE).await.unwrap();
        assert!(c.proxmox.is_none());
        let asked: Vec<String> = http.requested().iter().map(|u| decode_query(u)).collect();
        assert!(
            asked.iter().filter(|q| q.contains("pve_")).count() == 1,
            "{asked:?}"
        );
    }

    #[tokio::test]
    async fn proxmox_guest_figures_are_none_without_guests_and_zero_running_is_real() {
        let none = fake(|q| {
            (q == Q_PVE_GUESTS_TOTAL || q == Q_PVE_GUESTS_RUNNING)
                .then(|| body(EMPTY))
                .flatten()
        });
        let px = read_cluster(&none, BASE).await.unwrap().proxmox.unwrap();
        assert_eq!((px.guests_total, px.guests_running), (None, None));
        let stopped = fake(|q| (q == Q_PVE_GUESTS_RUNNING).then(|| body(EMPTY)).flatten());
        let px = read_cluster(&stopped, BASE).await.unwrap().proxmox.unwrap();
        assert_eq!((px.guests_total, px.guests_running), (Some(1), Some(0)));
    }

    #[tokio::test]
    async fn any_failed_query_fails_the_whole_read() {
        for failing in [
            Q_CPU,
            Q_PODS_RUNNING,
            Q_ALERTS,
            Q_PVE_CPU,
            Q_PVE_GUESTS_RUNNING,
        ] {
            let http = fake(move |q| {
                (q == failing)
                    .then(|| {
                        Some(Ok(HttpResponse {
                            status: 503,
                            body: "down".into(),
                        }))
                    })
                    .flatten()
            });
            assert_eq!(
                read_cluster(&http, BASE).await.unwrap_err(),
                "Prometheus responded 503",
                "{failing}"
            );
        }
        let http = fake(|q| {
            (q == Q_MEM)
                .then(|| Some(Err("connection refused".to_owned())))
                .flatten()
        });
        assert_eq!(
            read_cluster(&http, BASE).await.unwrap_err(),
            "Prometheus request failed: connection refused"
        );
        let http = fake(|q| {
            (q == Q_LOAD1)
                .then(|| body(r#"{"status":"error","errorType":"bad_data","error":"parse error"}"#))
                .flatten()
        });
        assert_eq!(
            read_cluster(&http, BASE).await.unwrap_err(),
            "Prometheus query failed: bad_data: parse error"
        );
        let http = fake(|q| (q == Q_UPTIME).then(|| body("<html>")).flatten());
        assert!(read_cluster(&http, BASE)
            .await
            .unwrap_err()
            .starts_with("Prometheus response failed validation"));
        let http = fake(|q| {
            (q == Q_UPTIME)
                .then(|| body(r#"{"status":"success","data":{"resultType":"matrix","result":[]}}"#))
                .flatten()
        });
        assert!(read_cluster(&http, BASE)
            .await
            .unwrap_err()
            .contains("matrix"));
    }

    #[test]
    fn query_url_encodes_promql_and_tolerates_a_trailing_slash() {
        let u = query_url("http://p:9090/", r#"up{job="x"} == 1"#);
        assert_eq!(
            u,
            "http://p:9090/api/v1/query?query=up%7Bjob%3D%22x%22%7D%20%3D%3D%201"
        );
        assert_eq!(decode_query(&u), r#"up{job="x"} == 1"#);
    }

    #[test]
    fn every_query_has_a_recorded_response() {
        for q in [
            Q_NODE_NAME,
            Q_CPU,
            Q_MEM,
            Q_DISK,
            Q_TEMP,
            Q_UPTIME,
            Q_LOAD1,
            Q_PODS_TOTAL,
            Q_PODS_RUNNING,
            Q_PODS_BAD_PHASE,
            Q_PODS_UNREADY,
            Q_ALERTS,
            Q_PVE_UP,
            Q_PVE_CPU,
            Q_PVE_MEM,
            Q_PVE_DISK,
            Q_PVE_UPTIME,
            Q_PVE_GUESTS_TOTAL,
            Q_PVE_GUESTS_RUNNING,
        ] {
            assert!(recorded(q).is_some(), "{q}");
        }
    }

    #[tokio::test]
    async fn the_widget_exists_only_with_a_url_and_refreshes_every_30_seconds() {
        assert!(widget(
            ClusterCfg::default(),
            Arc::new(FakeHttp::status(500)),
            system_clock()
        )
        .is_none());
        let http = fake(|_| None);
        let def = widget(
            ClusterCfg {
                prometheus_url: Some(BASE.into()),
            },
            Arc::new(http.clone()),
            system_clock(),
        )
        .unwrap();
        assert_eq!(
            (def.id.as_str(), def.source.as_str(), def.refresh),
            ("cluster", "Prometheus", Duration::from_secs(30))
        );
        let d = (def.fetch)().await.unwrap();
        assert_eq!(
            (d.id.as_str(), d.source.as_str(), d.ok, d.stale),
            ("cluster", "Prometheus", true, false)
        );
        assert_eq!(d.payload["nodes"][0]["name"], "k3s-node-01");
        assert!(d.payload["nodes"][0]["tempC"].is_null());
        assert_eq!(d.payload["podsRunning"], 55);
        assert!(http
            .requested()
            .iter()
            .all(|u| u.starts_with("http://prom.monitoring.svc:9090/api/v1/query?query=")));
        assert_eq!(http.requested().len(), 19);
    }

    #[tokio::test]
    async fn a_failed_read_is_an_error_the_cache_keeps_stale() {
        let def = widget(
            ClusterCfg {
                prometheus_url: Some(BASE.into()),
            },
            Arc::new(FakeHttp::status(502)),
            system_clock(),
        )
        .unwrap();
        assert_eq!((def.fetch)().await.unwrap_err(), "Prometheus responded 502");
    }

    #[tokio::test]
    async fn the_cache_keeps_the_last_good_payload_stale_when_prometheus_goes_away() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let down = Arc::new(AtomicBool::new(false));
        let d2 = down.clone();
        let http = FakeHttp::new(move |url| {
            if d2.load(Ordering::SeqCst) {
                return Ok(HttpResponse {
                    status: 503,
                    body: "down".into(),
                });
            }
            let q = decode_query(url);
            Ok(HttpResponse {
                status: 200,
                body: recorded(&q).unwrap().to_owned(),
            })
        });
        let def = widget(
            ClusterCfg {
                prometheus_url: Some(BASE.into()),
            },
            Arc::new(http),
            system_clock(),
        )
        .unwrap();
        let reg = crate::cache::Registry::new(vec![def]);
        reg.refresh("cluster").await;
        let good = serde_json::to_value(reg.snapshot()).unwrap()[0].clone();
        assert_eq!(
            (good["ok"].clone(), good["stale"].clone()),
            (true.into(), false.into())
        );
        down.store(true, Ordering::SeqCst);
        reg.refresh("cluster").await;
        let after = serde_json::to_value(reg.snapshot()).unwrap()[0].clone();
        assert_eq!(after["stale"], true);
        assert_eq!(after["updatedAt"], good["updatedAt"]);
        assert_eq!(after["payload"], good["payload"]);
        assert_eq!(after["error"], "Prometheus responded 503");
    }
}
