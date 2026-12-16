//! The homelab widget: a footnote. With `homelab.gatusUrl` configured the checks
//! are real, read from Gatus; the Proxmox half stays a labelled placeholder
//! (nothing reads Proxmox yet). Without it, the v1 labelled-empty fixture.
//!
//! Gatus: `GET {gatusUrl}/api/v1/endpoints/statuses` returns an array of
//! `{ name, group, key, results: [{ success, duration, status, hostname,
//! timestamp, conditionResults }, …] }`, oldest result first. The shape was
//! read from a live response (gatus.example.lan), not assumed.
//! `duration` is nanoseconds (INFERRED from values: ~58_000_000 for an internet
//! check, ~3_000_000 for in-cluster ones).
//!
//! The rule: never display a value no upstream returned. Gatus has no
//! "degraded"; a check is UP (latest result succeeded), DOWN (it failed) or
//! UNKNOWN (no results yet). A missing check is absent, never "ok".

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::config::HomelabCfg;
use crate::http::Http;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use vesper_types::{HomelabCheck, HomelabPayload, ProxmoxStatus};

pub const FIXTURE_PROVENANCE: &str =
    "FIXTURE — Proxmox/Gatus not wired yet; A100 box API unknown (plan §5, open decision 6)";
pub const LIVE_PROVENANCE: &str =
    "Gatus checks (live); Proxmox not wired: node, CPU, memory and guest figures are placeholders";

#[derive(Deserialize)]
struct GatusResult {
    success: bool,
    /// Nanoseconds.
    #[serde(default)]
    duration: Option<f64>,
}

#[derive(Deserialize)]
struct GatusEndpoint {
    name: String,
    key: String,
    #[serde(default)]
    results: Vec<GatusResult>,
}

pub fn statuses_url(base: &str) -> String {
    format!("{}/api/v1/endpoints/statuses", base.trim_end_matches('/'))
}

pub fn placeholder_proxmox() -> ProxmoxStatus {
    ProxmoxStatus {
        node: "pve".into(),
        cpu_pct: None,
        mem_pct: None,
        running: 0,
        guests: 0,
    }
}

pub fn parse_gatus(body: &str) -> Result<Vec<HomelabCheck>, String> {
    let eps: Vec<GatusEndpoint> =
        serde_json::from_str(body).map_err(|e| format!("Gatus response failed validation: {e}"))?;
    Ok(eps
        .into_iter()
        .map(|e| {
            let last = e.results.last();
            HomelabCheck {
                key: e.key,
                label: e.name,
                status: match last {
                    Some(r) if r.success => "UP",
                    Some(_) => "DOWN",
                    None => "UNKNOWN",
                }
                .into(),
                latency_ms: last.and_then(|r| r.duration).map(|ns| ns / 1_000_000.0),
            }
        })
        .collect())
}

/// Worst-status rollup: DOWN if any check is down, else DEGRADED if any status
/// is not UP (an unrecognised word is not evidence of health), else UP. No
/// checks reports UP vacuously (nothing is reported down).
pub fn summarize(checks: &[HomelabCheck]) -> &'static str {
    let mut worst = "UP";
    for c in checks {
        let s = c.status.to_ascii_uppercase();
        if s == "DOWN" {
            return "DOWN";
        }
        if s != "UP" {
            worst = "DEGRADED";
        }
    }
    worst
}

/// Project onto the configured footnote order. A key the upstream did not
/// return is absent, never invented. Empty `show` = everything.
pub fn project_checks(all: Vec<HomelabCheck>, show: &[String]) -> Vec<HomelabCheck> {
    if show.is_empty() {
        return all;
    }
    show.iter()
        .filter_map(|k| all.iter().find(|c| &c.key == k).cloned())
        .collect()
}

fn payload(provenance: &str, is_fixture: bool, checks: Vec<HomelabCheck>) -> HomelabPayload {
    HomelabPayload {
        provenance: provenance.to_owned(),
        is_fixture,
        // Never drawn; still sent for walls one release behind (see `HomelabPayload::proxmox`).
        proxmox: Some(placeholder_proxmox()),
        summary: summarize(&checks).to_owned(),
        checks,
    }
}

pub fn widget(cfg: HomelabCfg, http: Arc<dyn Http>, now: Clock) -> WidgetDef {
    match cfg.gatus_url.clone() {
        None => WidgetDef::new("homelab", "fixture", Duration::ZERO, move || {
            let r = ok_widget(
                "homelab",
                "fixture",
                now(),
                payload(FIXTURE_PROVENANCE, true, Vec::new()),
            );
            async move { r }
        }),
        Some(base) => {
            let url = statuses_url(&base);
            // 60 s is plenty for a footnote.
            WidgetDef::new("homelab", "Gatus", Duration::from_secs(60), move || {
                let (url, http, now, show) =
                    (url.clone(), http.clone(), now.clone(), cfg.show.clone());
                async move {
                    let res = http.get(&url).await?;
                    if !(200..300).contains(&res.status) {
                        return Err(format!("Gatus responded {}", res.status));
                    }
                    let checks = project_checks(parse_gatus(&res.body)?, &show);
                    ok_widget(
                        "homelab",
                        "Gatus",
                        now(),
                        payload(LIVE_PROVENANCE, false, checks),
                    )
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::system_clock;
    use crate::http::fake::FakeHttp;

    const GATUS: &str = include_str!("../../fixtures/gatus-statuses.json");

    fn check(key: &str, status: &str) -> HomelabCheck {
        HomelabCheck {
            key: key.into(),
            label: key.into(),
            status: status.into(),
            latency_ms: None,
        }
    }

    #[test]
    fn parses_a_recorded_gatus_response_using_the_latest_result() {
        let checks = parse_gatus(GATUS).unwrap();
        assert_eq!(checks.len(), 5);
        let adguard = checks
            .iter()
            .find(|c| c.key == "infrastructure_adguard")
            .unwrap();
        assert_eq!(
            (adguard.label.as_str(), adguard.status.as_str()),
            ("adguard", "UP")
        );
        // duration is ns: the last recorded adguard result is 3_067_702 ns.
        assert!((adguard.latency_ms.unwrap() - 3.067702).abs() < 1e-9);
        // A check with no status code (a raw TCP/ICMP check) is still UP and still timed.
        assert_eq!(
            checks
                .iter()
                .find(|c| c.key == "nodes_node-01")
                .unwrap()
                .status,
            "UP"
        );
    }

    #[test]
    fn failed_latest_result_is_down_and_no_results_is_unknown() {
        let body = r#"[
          {"name":"a","group":"g","key":"g_a","results":[{"success":true,"duration":1000000},{"success":false,"duration":2000000}]},
          {"name":"b","group":"g","key":"g_b","results":[]},
          {"name":"c","group":"g","key":"g_c"}
        ]"#;
        let c = parse_gatus(body).unwrap();
        assert_eq!((c[0].status.as_str(), c[0].latency_ms), ("DOWN", Some(2.0)));
        assert_eq!((c[1].status.as_str(), c[1].latency_ms), ("UNKNOWN", None));
        assert_eq!(c[2].status, "UNKNOWN");
    }

    #[test]
    fn a_response_of_the_wrong_shape_is_an_error() {
        assert!(parse_gatus(r#"{"error":"nope"}"#)
            .unwrap_err()
            .starts_with("Gatus response failed validation"));
    }

    #[test]
    fn summary_is_the_worst_status_and_unknown_words_are_not_health() {
        assert_eq!(summarize(&[]), "UP");
        assert_eq!(summarize(&[check("a", "UP"), check("b", "up")]), "UP");
        assert_eq!(
            summarize(&[check("a", "UP"), check("b", "UNKNOWN")]),
            "DEGRADED"
        );
        assert_eq!(
            summarize(&[check("a", "DEGRADED"), check("b", "DOWN")]),
            "DOWN"
        );
        assert_eq!(
            summarize(&[check("a", "DOWN"), check("b", "UNKNOWN")]),
            "DOWN"
        );
    }

    #[test]
    fn show_projects_in_configured_order_and_drops_unknown_keys() {
        let all = vec![check("a", "UP"), check("b", "UP"), check("c", "DOWN")];
        assert_eq!(project_checks(all.clone(), &[]).len(), 3);
        let p = project_checks(all, &["c".into(), "zzz".into(), "a".into()]);
        assert_eq!(
            p.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
            ["c", "a"]
        );
    }

    #[test]
    fn statuses_url_tolerates_a_trailing_slash() {
        assert_eq!(
            statuses_url("http://gatus:8080/"),
            "http://gatus:8080/api/v1/endpoints/statuses"
        );
        assert_eq!(
            statuses_url("https://status.example.dev"),
            "https://status.example.dev/api/v1/endpoints/statuses"
        );
    }

    #[tokio::test]
    async fn without_a_gatus_url_it_is_the_v1_labelled_empty_fixture() {
        let def = widget(
            HomelabCfg::default(),
            Arc::new(FakeHttp::status(500)),
            system_clock(),
        );
        assert_eq!(
            (def.source.as_str(), def.refresh),
            ("fixture", Duration::ZERO)
        );
        let d = (def.fetch)().await.unwrap();
        assert_eq!(d.source, "fixture");
        assert_eq!(d.payload["isFixture"], true);
        assert_eq!(d.payload["checks"], serde_json::json!([]));
        assert_eq!(d.payload["summary"], "UP");
        assert_eq!(d.payload["provenance"], FIXTURE_PROVENANCE);
        assert_eq!(
            d.payload["proxmox"],
            serde_json::json!({"node":"pve","cpuPct":null,"memPct":null,"running":0,"guests":0})
        );
    }

    #[tokio::test]
    async fn with_a_gatus_url_it_reads_real_checks_and_keeps_proxmox_a_placeholder() {
        let http = FakeHttp::ok(GATUS);
        let cfg = HomelabCfg {
            show: vec![],
            gatus_url: Some("http://gatus.gatus.svc.cluster.local:8080".into()),
        };
        let def = widget(cfg, Arc::new(http.clone()), system_clock());
        assert_eq!(
            (def.source.as_str(), def.refresh),
            ("Gatus", Duration::from_secs(60))
        );
        let d = (def.fetch)().await.unwrap();
        assert_eq!(
            http.requested(),
            ["http://gatus.gatus.svc.cluster.local:8080/api/v1/endpoints/statuses"]
        );
        assert_eq!(d.source, "Gatus");
        assert_eq!(d.payload["isFixture"], false);
        assert_eq!(d.payload["summary"], "UP");
        assert_eq!(d.payload["checks"].as_array().unwrap().len(), 5);
        assert_eq!(d.payload["checks"][0]["key"], "infrastructure_adguard");
        let prov = d.payload["provenance"].as_str().unwrap();
        assert!(
            prov.contains("Proxmox not wired") && prov.contains("placeholders"),
            "{prov}"
        );
        assert_eq!(d.payload["proxmox"]["node"], "pve");
        assert_eq!(d.payload["proxmox"]["guests"], 0);
        assert!(d.payload["proxmox"]["cpuPct"].is_null());
    }

    #[tokio::test]
    async fn show_filters_the_live_checks() {
        let cfg = HomelabCfg {
            show: vec!["tools_kept".into()],
            gatus_url: Some("http://g".into()),
        };
        let d = (widget(cfg, Arc::new(FakeHttp::ok(GATUS)), system_clock()).fetch)()
            .await
            .unwrap();
        assert_eq!(d.payload["checks"].as_array().unwrap().len(), 1);
        assert_eq!(d.payload["checks"][0]["label"], "kept");
    }

    #[tokio::test]
    async fn a_down_check_makes_the_summary_down() {
        let body = r#"[{"name":"a","key":"a","results":[{"success":false,"duration":1}]}]"#;
        let cfg = HomelabCfg {
            show: vec![],
            gatus_url: Some("http://g".into()),
        };
        let d = (widget(cfg, Arc::new(FakeHttp::ok(body)), system_clock()).fetch)()
            .await
            .unwrap();
        assert_eq!(d.payload["summary"], "DOWN");
    }

    #[tokio::test]
    async fn gatus_errors_are_errors_the_cache_marks_stale() {
        let cfg = HomelabCfg {
            show: vec![],
            gatus_url: Some("http://g".into()),
        };
        let def = widget(cfg, Arc::new(FakeHttp::status(502)), system_clock());
        assert_eq!((def.fetch)().await.unwrap_err(), "Gatus responded 502");
    }
}
