//! Prometheus text exposition for `GET /metrics`. Hand-written (no client crate):
//! a dozen gauges do not justify a dependency on a 3 MB binary.
//!
//! Per widget: whether the last read worked, whether the payload is stale, when
//! the upstream was last read successfully. Plus the hub machine's own vitals taken
//! from the `host` widget. With the hub on, per screen (by its slug): seen lately or not,
//! seconds since, and the revision it draws against its layout's; the pictures the hub drew
//! and the time that took; and the messages sent to the screens, by who sent them (the panel or
//! the message token).

use serde_json::Value;
use std::fmt::Write;
use vesper_types::{HostPayload, WidgetData};

pub struct Inputs<'a> {
    pub widgets: &'a [WidgetData<Value>],
    pub version: &'a str,
    pub sha: &'a str,
    pub uptime_s: f64,
    pub rss_bytes: Option<u64>,
    /// Unix seconds.
    pub now: f64,
    /// The nightly backup, when it is switched on (`BACKUP_DIR` set); `None` = off.
    pub backup: Option<BackupInputs>,
    /// Every screen, with the hub on; `None` = no hub.
    pub screens: Option<&'a [ScreenInputs<'a>]>,
    /// The hub's pictures, with the hub on.
    pub frames: Option<FrameInputs>,
    /// Messages sent since start, (panel, token), with the hub on.
    pub messages: Option<(u64, u64)>,
}

/// One screen as `/metrics` tells it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenInputs<'a> {
    pub slug: &'a str,
    /// A heartbeat within the hub's online window (90 seconds).
    pub online: bool,
    /// Unix seconds of its last heartbeat; `None` = never.
    pub last_seen: Option<f64>,
    /// The revision it says it draws (a browser screen's is its layout's); `None` = not said yet.
    pub rev: Option<u64>,
    pub layout_rev: u64,
    /// Online and still on another revision a minute after the change.
    pub behind: bool,
}

/// The hub's pictures since it started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameInputs {
    pub drawn: u64,
    pub draw_seconds: f64,
}

/// What the backup loop has recorded since the process started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupInputs {
    /// Unix seconds of the last run that wrote both files; `None` until one has.
    pub last_success: Option<i64>,
    pub failures: u64,
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn family(out: &mut String, name: &str, help: &str, kind: &str) {
    let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
}

pub fn render(i: &Inputs) -> String {
    let mut o = String::new();
    family(&mut o, "vesper_build_info", "Running build.", "gauge");
    let _ = writeln!(
        o,
        "vesper_build_info{{version=\"{}\",sha=\"{}\"}} 1",
        esc(i.version),
        esc(i.sha)
    );
    family(
        &mut o,
        "vesper_uptime_seconds",
        "Seconds since the server started.",
        "gauge",
    );
    let _ = writeln!(o, "vesper_uptime_seconds {:.0}", i.uptime_s);
    if let Some(b) = i.backup {
        // Absent until the first success: a 0 would read as a backup 56 years ago and hide
        // "never ran", which `absent()` in the alert rule catches instead.
        if let Some(t) = b.last_success {
            family(
                &mut o,
                "vesper_backup_last_success_timestamp_seconds",
                "Unix time of the last nightly backup that wrote both files.",
                "gauge",
            );
            let _ = writeln!(o, "vesper_backup_last_success_timestamp_seconds {t}");
        }
        family(
            &mut o,
            "vesper_backup_failures_total",
            "Nightly backup runs that failed since the server started.",
            "counter",
        );
        let _ = writeln!(o, "vesper_backup_failures_total {}", b.failures);
    }
    if let Some(r) = i.rss_bytes {
        family(
            &mut o,
            "vesper_process_resident_memory_bytes",
            "Resident set size of the server.",
            "gauge",
        );
        let _ = writeln!(o, "vesper_process_resident_memory_bytes {r}");
    }

    if let Some(screens) = i.screens {
        render_screens(&mut o, screens, i.now);
    }
    if let Some(f) = i.frames {
        family(
            &mut o,
            "vesper_frames_drawn_total",
            "Pictures the hub drew (mirrors, previews, picture frames) since it started.",
            "counter",
        );
        let _ = writeln!(o, "vesper_frames_drawn_total {}", f.drawn);
        family(
            &mut o,
            "vesper_frame_draw_seconds_total",
            "Seconds the hub spent drawing pictures since it started.",
            "counter",
        );
        let _ = writeln!(o, "vesper_frame_draw_seconds_total {:.3}", f.draw_seconds);
    }
    if let Some((panel, token)) = i.messages {
        family(
            &mut o,
            "vesper_messages_sent_total",
            "Messages sent to the screens since the hub started, by sender (panel or token).",
            "counter",
        );
        let _ = writeln!(o, "vesper_messages_sent_total{{sender=\"panel\"}} {panel}");
        let _ = writeln!(o, "vesper_messages_sent_total{{sender=\"token\"}} {token}");
    }

    family(
        &mut o,
        "vesper_widget_up",
        "1 when the widget's last read succeeded and its data is fresh.",
        "gauge",
    );
    for w in i.widgets {
        let _ = writeln!(
            o,
            "vesper_widget_up{{widget=\"{}\"}} {}",
            esc(&w.id),
            (w.ok && !w.stale) as u8
        );
    }
    family(
        &mut o,
        "vesper_widget_stale",
        "1 when the screen is showing a last-good payload because the upstream failed.",
        "gauge",
    );
    for w in i.widgets {
        let _ = writeln!(
            o,
            "vesper_widget_stale{{widget=\"{}\"}} {}",
            esc(&w.id),
            w.stale as u8
        );
    }
    family(
        &mut o,
        "vesper_widget_last_success_timestamp_seconds",
        "Unix time the upstream was last read successfully; 0 = never.",
        "gauge",
    );
    for w in i.widgets {
        let t = vesper_core::timez::parse_iso(&w.updated_at)
            .filter(|t| *t > 86400.0)
            .unwrap_or(0.0);
        let _ = writeln!(
            o,
            "vesper_widget_last_success_timestamp_seconds{{widget=\"{}\",source=\"{}\"}} {:.0}",
            esc(&w.id),
            esc(&w.source),
            t
        );
    }
    family(
        &mut o,
        "vesper_widget_age_seconds",
        "Seconds since the upstream was last read successfully (-1 = never).",
        "gauge",
    );
    for w in i.widgets {
        let age = vesper_core::timez::parse_iso(&w.updated_at)
            .filter(|t| *t > 86400.0)
            .map(|t| i.now - t)
            .unwrap_or(-1.0);
        let _ = writeln!(
            o,
            "vesper_widget_age_seconds{{widget=\"{}\"}} {:.0}",
            esc(&w.id),
            age
        );
    }

    if let Some(h) = i.widgets.iter().find(|w| w.id == "host").filter(|w| w.ok) {
        if let Ok(p) = serde_json::from_value::<HostPayload>(h.payload.clone()) {
            let mut gauge = |name: &str, help: &str, v: Option<f64>| {
                if let Some(v) = v {
                    family(&mut o, name, help, "gauge");
                    let _ = writeln!(o, "{name} {v}");
                }
            };
            gauge(
                "vesper_host_cpu_temperature_celsius",
                "CPU temperature of the machine the hub runs on.",
                p.cpu_temp_c,
            );
            gauge("vesper_host_load1", "1-minute load average.", p.load1);
            gauge(
                "vesper_host_memory_used_bytes",
                "Node memory in use.",
                p.mem_used_bytes.map(|v| v as f64),
            );
            gauge(
                "vesper_host_memory_total_bytes",
                "Node memory total.",
                p.mem_total_bytes.map(|v| v as f64),
            );
        }
    }

    if let Some(h) = i
        .widgets
        .iter()
        .find(|w| w.id == "homelab")
        .filter(|w| w.ok)
    {
        if let Ok(p) = serde_json::from_value::<vesper_types::HomelabPayload>(h.payload.clone()) {
            if !p.is_fixture {
                let up = p
                    .checks
                    .iter()
                    .filter(|c| c.status.eq_ignore_ascii_case("up"))
                    .count();
                family(
                    &mut o,
                    "vesper_homelab_checks",
                    "Gatus checks the screen's footnote summarises, by state.",
                    "gauge",
                );
                let _ = writeln!(o, "vesper_homelab_checks{{state=\"up\"}} {up}");
                let _ = writeln!(
                    o,
                    "vesper_homelab_checks{{state=\"down\"}} {}",
                    p.checks.len() - up
                );
            }
        }
    }
    o
}

fn render_screens(o: &mut String, screens: &[ScreenInputs], now: f64) {
    family(
        o,
        "vesper_screen_up",
        "1 when the screen sent a heartbeat within the last 90 seconds.",
        "gauge",
    );
    for w in screens {
        let _ = writeln!(
            o,
            "vesper_screen_up{{screen=\"{}\"}} {}",
            esc(w.slug),
            w.online as u8
        );
    }
    family(
        o,
        "vesper_screen_last_seen_seconds",
        "Seconds since the screen's last heartbeat (-1 = never).",
        "gauge",
    );
    for w in screens {
        let age = w.last_seen.map_or(-1.0, |t| (now - t).max(0.0));
        let _ = writeln!(
            o,
            "vesper_screen_last_seen_seconds{{screen=\"{}\"}} {age:.0}",
            esc(w.slug)
        );
    }
    family(
        o,
        "vesper_screen_rev",
        "The layout revision the screen says it draws.",
        "gauge",
    );
    for w in screens {
        if let Some(r) = w.rev {
            let _ = writeln!(o, "vesper_screen_rev{{screen=\"{}\"}} {r}", esc(w.slug));
        }
    }
    family(
        o,
        "vesper_screen_layout_rev",
        "The live revision of the screen's layout.",
        "gauge",
    );
    for w in screens {
        let _ = writeln!(
            o,
            "vesper_screen_layout_rev{{screen=\"{}\"}} {}",
            esc(w.slug),
            w.layout_rev
        );
    }
    family(
        o,
        "vesper_screen_behind",
        "1 when the screen is online and still on another revision a minute after its layout changed.",
        "gauge",
    );
    for w in screens {
        let _ = writeln!(
            o,
            "vesper_screen_behind{{screen=\"{}\"}} {}",
            esc(w.slug),
            w.behind as u8
        );
    }
}

static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Start the uptime clock (call once at boot).
pub fn boot() {
    START.get_or_init(std::time::Instant::now);
}

pub fn uptime_s() -> f64 {
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

/// Resident set size from /proc/self/statm. Pages are 4 KiB on every kernel this
/// runs on (Pi 3 arm64, x86_64); a 16 KiB-page kernel would read 4x low.
pub fn rss_bytes() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn w(id: &str, ok: bool, stale: bool, updated: &str, payload: Value) -> WidgetData<Value> {
        WidgetData {
            id: id.into(),
            ok,
            updated_at: updated.into(),
            source: "src \"q\"".into(),
            stale,
            error: None,
            payload,
        }
    }

    fn inputs(ws: &[WidgetData<Value>]) -> Inputs<'_> {
        Inputs {
            widgets: ws,
            version: "v0.2.0",
            sha: "abc",
            uptime_s: 12.4,
            rss_bytes: Some(3_000_000),
            now: 1_792_620_000.0,
            backup: None,
            screens: None,
            frames: None,
            messages: None,
        }
    }

    /// With the hub on, each screen by its slug: whether it was seen lately, how long ago, and
    /// the revision it draws against its layout's; and how many pictures the hub drew and how
    /// long that took.
    #[test]
    fn screens_and_frames_are_series_of_their_own() {
        let screens = [
            ScreenInputs {
                slug: "kitchen",
                online: true,
                last_seen: Some(1_792_619_990.0),
                rev: Some(7),
                layout_rev: 8,
                behind: true,
            },
            ScreenInputs {
                slug: "hall",
                online: false,
                last_seen: None,
                rev: None,
                layout_rev: 3,
                behind: false,
            },
        ];
        let mut i = inputs(&[]);
        i.screens = Some(&screens);
        i.frames = Some(FrameInputs {
            drawn: 42,
            draw_seconds: 3.5,
        });
        i.messages = Some((5, 2));
        let out = render(&i);
        for want in [
            "# TYPE vesper_screen_up gauge",
            "\nvesper_screen_up{screen=\"kitchen\"} 1\n",
            "\nvesper_screen_up{screen=\"hall\"} 0\n",
            "\nvesper_screen_last_seen_seconds{screen=\"kitchen\"} 10\n",
            "\nvesper_screen_last_seen_seconds{screen=\"hall\"} -1\n",
            "\nvesper_screen_rev{screen=\"kitchen\"} 7\n",
            "\nvesper_screen_layout_rev{screen=\"kitchen\"} 8\n",
            "\nvesper_screen_layout_rev{screen=\"hall\"} 3\n",
            "\nvesper_screen_behind{screen=\"kitchen\"} 1\n",
            "# TYPE vesper_frames_drawn_total counter",
            "\nvesper_frames_drawn_total 42\n",
            "# TYPE vesper_frame_draw_seconds_total counter",
            "\nvesper_frame_draw_seconds_total 3.500\n",
            "# TYPE vesper_messages_sent_total counter",
            "\nvesper_messages_sent_total{sender=\"panel\"} 5\n",
            "\nvesper_messages_sent_total{sender=\"token\"} 2\n",
        ] {
            assert!(out.contains(want), "{want:?} not in {out}");
        }
        // A screen that never said which revision it draws has no rev line.
        assert!(!out.contains("vesper_screen_rev{screen=\"hall\"}"), "{out}");
        // Without the hub, none of them.
        let out = render(&inputs(&[]));
        assert!(
            !out.contains("vesper_screen_")
                && !out.contains("vesper_frame")
                && !out.contains("vesper_messages"),
            "{out}"
        );
    }

    #[test]
    fn backup_off_exports_no_backup_families() {
        let out = render(&inputs(&[]));
        assert!(!out.contains("vesper_backup_"), "{out}");
    }

    #[test]
    fn backup_before_its_first_success_has_failures_but_no_timestamp() {
        let mut i = inputs(&[]);
        i.backup = Some(BackupInputs {
            last_success: None,
            failures: 2,
        });
        let out = render(&i);
        assert!(
            out.contains("# TYPE vesper_backup_failures_total counter"),
            "{out}"
        );
        assert!(out.contains("\nvesper_backup_failures_total 2\n"), "{out}");
        // Absent, not 0: a 0 timestamp reads as "last backup 56 years ago" and hides "never ran".
        assert!(
            !out.contains("vesper_backup_last_success_timestamp_seconds "),
            "{out}"
        );
    }

    #[test]
    fn backup_success_exports_its_timestamp() {
        let mut i = inputs(&[]);
        i.backup = Some(BackupInputs {
            last_success: Some(1_792_600_000),
            failures: 0,
        });
        let out = render(&i);
        assert!(
            out.contains("# TYPE vesper_backup_last_success_timestamp_seconds gauge"),
            "{out}"
        );
        assert!(
            out.contains("\nvesper_backup_last_success_timestamp_seconds 1792600000\n"),
            "{out}"
        );
        assert!(out.contains("\nvesper_backup_failures_total 0\n"), "{out}");
    }

    #[test]
    fn per_widget_gauges_and_label_escaping() {
        let ws = vec![
            w(
                "weather",
                true,
                false,
                "2026-10-21T21:51:31.335Z",
                Value::Null,
            ),
            w(
                "prayer",
                false,
                true,
                "1970-01-01T00:00:00.000Z",
                Value::Null,
            ),
        ];
        let t = render(&inputs(&ws));
        assert!(t.contains("vesper_build_info{version=\"v0.2.0\",sha=\"abc\"} 1"));
        assert!(t.contains("vesper_widget_up{widget=\"weather\"} 1"));
        assert!(t.contains("vesper_widget_up{widget=\"prayer\"} 0"));
        assert!(t.contains("vesper_widget_stale{widget=\"prayer\"} 1"));
        assert!(
            t.contains("vesper_widget_age_seconds{widget=\"prayer\"} -1"),
            "never read = -1"
        );
        assert!(
            t.contains("vesper_widget_age_seconds{widget=\"weather\"} 509"),
            "{t}"
        );
        assert!(t.contains("source=\"src \\\"q\\\"\""), "quotes escaped");
        assert!(t.contains("vesper_process_resident_memory_bytes 3000000"));
    }

    #[test]
    fn the_hub_machines_vitals_come_from_the_host_widget() {
        let host = json!({"hostname":"h","cpuTempC":70.9,"load1":3.7,"memUsedBytes":567123968u64,"memTotalBytes":949071872u64,"uptimeS":1.0,"coreCount":4});
        let t = render(&inputs(&[w(
            "host",
            true,
            false,
            "2026-10-21T21:58:02.465Z",
            host,
        )]));
        assert!(t.contains("vesper_host_cpu_temperature_celsius 70.9"));
        assert!(t.contains("vesper_host_load1 3.7"));
        assert!(t.contains("vesper_host_memory_used_bytes 567123968"));
    }

    #[test]
    fn a_failed_host_read_exports_no_vitals_rather_than_zeros() {
        let t = render(&inputs(&[w(
            "host",
            false,
            true,
            "1970-01-01T00:00:00.000Z",
            Value::Null,
        )]));
        assert!(!t.contains("vesper_host_cpu_temperature_celsius"));
        assert!(!t.contains("vesper_host_load1"));
    }

    #[test]
    fn fixture_homelab_exports_nothing() {
        let hl = json!({"provenance":"FIXTURE","isFixture":true,"proxmox":{"node":"pve","cpuPct":null,"memPct":null,"running":0,"guests":0},"checks":[],"summary":"UP"});
        assert!(!render(&inputs(&[w(
            "homelab",
            true,
            false,
            "2026-10-20T17:01:28.282Z",
            hl
        )]))
        .contains("vesper_homelab_checks"));
    }
}
