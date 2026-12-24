//! The host widget: the machine running the process (with the hub on, the hub's
//! machine, never a screen's; HOMELAB calls it "Hub"). Everything is read from /proc and /sys,
//! never a library. A missing source is `null`, never a guess: on macOS or in a CI
//! container they are simply absent and the payload degrades to nulls.

use crate::cache::{ok_widget, Clock, WidgetDef};
use std::path::{Path, PathBuf};
use std::time::Duration;
use vesper_types::HostPayload;

/// Where the readings come from. Injectable so every branch is testable anywhere.
#[derive(Debug, Clone)]
pub struct HostSources {
    /// Kernel thermal zone, millidegrees Celsius.
    pub thermal_path: PathBuf,
    pub proc_dir: PathBuf,
}

impl Default for HostSources {
    fn default() -> Self {
        Self {
            thermal_path: "/sys/class/thermal/thermal_zone0/temp".into(),
            proc_dir: "/proc".into(),
        }
    }
}

/// Physically impossible temperatures are a broken sensor, not a hot day.
const TEMP_MIN_C: f64 = -50.0;
const TEMP_MAX_C: f64 = 150.0;

/// CPU temperature in °C, or `None` when there is no sensor or it reports garbage.
pub fn read_cpu_temp_c(path: &Path) -> Option<f64> {
    let text = std::fs::read_to_string(path).ok()?;
    let milli: f64 = text.trim().parse().ok()?;
    let c = milli / 1000.0;
    (c.is_finite() && (TEMP_MIN_C..=TEMP_MAX_C).contains(&c)).then_some(c)
}

fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

fn meminfo_kb(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        let rest = l.strip_prefix(key)?.strip_prefix(':')?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

/// (used, total) bytes from /proc/meminfo. Used = total - available, the same
/// figure `free` reports.
fn read_mem(proc_dir: &Path) -> Option<(u64, u64)> {
    let text = read(&proc_dir.join("meminfo"))?;
    let total = meminfo_kb(&text, "MemTotal")? * 1024;
    let avail = meminfo_kb(&text, "MemAvailable").or_else(|| meminfo_kb(&text, "MemFree"))? * 1024;
    (total > 0 && avail <= total).then(|| (total - avail, total))
}

fn read_first_f64(p: &Path) -> Option<f64> {
    read(p)?
        .split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x >= 0.0)
}

fn read_cores(proc_dir: &Path) -> Option<u32> {
    let n = read(&proc_dir.join("cpuinfo")).map_or(0, |t| {
        t.lines().filter(|l| l.starts_with("processor")).count()
    });
    if n > 0 {
        return Some(n as u32);
    }
    // No /proc/cpuinfo (macOS): the runtime's own count is still a real reading.
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get() as u32)
}

/// The machine's name: the kernel's (the pod name in a pod), then /etc/hostname,
/// $HOSTNAME, the `hostname` command (macOS), else "unknown".
pub fn read_hostname(proc_dir: &Path) -> String {
    let clean = |s: String| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
    read(&proc_dir.join("sys/kernel/hostname"))
        .and_then(clean)
        .or_else(|| read(Path::new("/etc/hostname")).and_then(clean))
        .or_else(|| std::env::var("HOSTNAME").ok().and_then(clean))
        .or_else(|| {
            let out = std::process::Command::new("hostname").output().ok()?;
            clean(String::from_utf8_lossy(&out.stdout).into_owned())
        })
        .unwrap_or_else(|| "unknown".into())
}

pub fn read_host(src: &HostSources, hostname: &str) -> HostPayload {
    let mem = read_mem(&src.proc_dir);
    HostPayload {
        hostname: hostname.to_owned(),
        cpu_temp_c: read_cpu_temp_c(&src.thermal_path),
        load1: read_first_f64(&src.proc_dir.join("loadavg")),
        mem_used_bytes: mem.map(|m| m.0),
        mem_total_bytes: mem.map(|m| m.1),
        uptime_s: read_first_f64(&src.proc_dir.join("uptime")),
        core_count: read_cores(&src.proc_dir),
    }
}

pub fn widget(src: HostSources, now: Clock) -> WidgetDef {
    let hostname = read_hostname(&src.proc_dir);
    // 30 s: load and memory never need to twitch on a screen.
    WidgetDef::new("host", "system", Duration::from_secs(30), move || {
        let r = ok_widget("host", "system", now(), read_host(&src, &hostname));
        async move { r }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    /// A unique scratch directory; removed on drop.
    struct Tmp(PathBuf);
    impl Tmp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "vesper-host-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn file(&self, name: &str, body: &str) -> PathBuf {
            let p = self.0.join(name);
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).unwrap();
            }
            std::fs::write(&p, body).unwrap();
            p
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn cpu_temp_converts_millidegrees() {
        let t = Tmp::new();
        assert_eq!(read_cpu_temp_c(&t.file("a", "42500\n")), Some(42.5));
        assert_eq!(read_cpu_temp_c(&t.file("b", "0")), Some(0.0));
    }

    #[test]
    fn cpu_temp_is_none_without_a_sensor() {
        assert_eq!(
            read_cpu_temp_c(&std::env::temp_dir().join("vesper-definitely-missing")),
            None
        );
    }

    #[test]
    fn cpu_temp_rejects_values_no_sensor_could_report() {
        let t = Tmp::new();
        assert_eq!(read_cpu_temp_c(&t.file("a", "999999")), None);
        assert_eq!(read_cpu_temp_c(&t.file("b", "-999999")), None);
        assert_eq!(read_cpu_temp_c(&t.file("c", "")), None);
        assert_eq!(read_cpu_temp_c(&t.file("d", "hot\n")), None);
        assert_eq!(read_cpu_temp_c(&t.file("e", "inf")), None);
    }

    #[test]
    fn reads_proc_the_way_linux_exposes_it() {
        let t = Tmp::new();
        t.file("proc/loadavg", "3.70 3.10 2.80 2/321 9999\n");
        t.file("proc/uptime", "104275.09 400000.00\n");
        t.file("proc/meminfo", "MemTotal:         926824 kB\nMemFree:           10000 kB\nMemAvailable:     372000 kB\n");
        t.file(
            "proc/cpuinfo",
            "processor\t: 0\nmodel\t: x\n\nprocessor\t: 1\n\nprocessor\t: 2\n\nprocessor\t: 3\n",
        );
        t.file("proc/sys/kernel/hostname", "web-57b8dfcc6c-pblfg\n");
        t.file("thermal", "70908\n");
        let src = HostSources {
            thermal_path: t.0.join("thermal"),
            proc_dir: t.0.join("proc"),
        };
        let name = read_hostname(&src.proc_dir);
        assert_eq!(name, "web-57b8dfcc6c-pblfg");
        let p = read_host(&src, &name);
        assert_eq!(p.load1, Some(3.7));
        assert_eq!(p.uptime_s, Some(104275.09));
        assert_eq!(p.mem_total_bytes, Some(926_824 * 1024));
        assert_eq!(p.mem_used_bytes, Some((926_824 - 372_000) * 1024));
        assert_eq!(p.core_count, Some(4));
        assert_eq!(p.cpu_temp_c, Some(70.908));
    }

    #[test]
    fn degrades_to_nulls_where_nothing_exists() {
        // macOS / a bare container: no /proc, no /sys. Not a crash.
        let t = Tmp::new();
        let src = HostSources {
            thermal_path: t.0.join("x"),
            proc_dir: t.0.join("z"),
        };
        let p = read_host(&src, "box");
        assert_eq!(p.hostname, "box");
        assert_eq!(p.cpu_temp_c, None);
        assert_eq!(
            (p.load1, p.mem_used_bytes, p.mem_total_bytes, p.uptime_s),
            (None, None, None, None)
        );
        assert!(p.core_count.is_some_and(|n| n >= 1));
    }

    #[test]
    fn mem_falls_back_to_memfree_and_rejects_nonsense() {
        let t = Tmp::new();
        t.file("m1/meminfo", "MemTotal: 1000 kB\nMemFree: 400 kB\n");
        assert_eq!(read_mem(&t.0.join("m1")), Some((600 * 1024, 1000 * 1024)));
        t.file("m2/meminfo", "MemTotal: 1000 kB\nMemAvailable: 2000 kB\n");
        assert_eq!(read_mem(&t.0.join("m2")), None);
    }

    #[tokio::test]
    async fn widget_identity_and_a_real_read_on_this_machine() {
        let def = widget(HostSources::default(), crate::cache::system_clock());
        assert_eq!(
            (def.id.as_str(), def.source.as_str(), def.refresh),
            ("host", "system", Duration::from_secs(30))
        );
        let d = (def.fetch)().await.unwrap();
        assert!(d.ok);
        assert!(!d.payload["hostname"].as_str().unwrap().is_empty());
        // Only invariants: another machine's load or temperature is not this suite's business.
        let (used, total) = (&d.payload["memUsedBytes"], &d.payload["memTotalBytes"]);
        if let (Some(u), Some(t)) = (used.as_u64(), total.as_u64()) {
            assert!(u <= t && t > 0);
        }
        if let Some(c) = d.payload["cpuTempC"].as_f64() {
            assert!((-50.0..=150.0).contains(&c));
        }
    }
}
