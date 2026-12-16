//! The nightly backup: at 03:15 in the home zone, a consistent copy of the database
//! (`VACUUM INTO $BACKUP_DIR/vesper-YYYY-MM-DD.db`) and the YAML export beside it
//! (`vesper-YYYY-MM-DD.yaml`), keeping the newest 14 of each. Off when `BACKUP_DIR` is unset.

use crate::log::{info, warn_};
use crate::store::Store;
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};

/// Copies kept of each kind.
pub const KEEP: usize = 14;
/// Local time of the nightly run.
pub const AT: (u32, u32) = (3, 15);

/// What the nightly loop has done since the process started, for `/metrics`.
pub struct Status {
    enabled: AtomicBool,
    /// Unix seconds of the last run that wrote both files; 0 = none yet.
    last_success: AtomicI64,
    failures: AtomicU64,
}

impl Status {
    pub const fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            last_success: AtomicI64::new(0),
            failures: AtomicU64::new(0),
        }
    }
    pub fn enable(&self) {
        self.enabled.store(true, Ordering::Relaxed);
    }
    pub fn succeeded(&self, unix_s: i64) {
        self.last_success.store(unix_s, Ordering::Relaxed);
    }
    pub fn failed(&self) {
        self.failures.fetch_add(1, Ordering::Relaxed);
    }
    /// `None` while the backup is off; else (last success, failures since start).
    pub fn snapshot(&self) -> Option<(Option<i64>, u64)> {
        if !self.enabled.load(Ordering::Relaxed) {
            return None;
        }
        let t = self.last_success.load(Ordering::Relaxed);
        Some(((t > 0).then_some(t), self.failures.load(Ordering::Relaxed)))
    }
}

impl Default for Status {
    fn default() -> Self {
        Self::new()
    }
}

/// The process's one backup status.
pub static STATUS: Status = Status::new();

/// Write tonight's copies for `date` (replacing any from an earlier run that day) and prune.
pub fn run_once(store: &Store, dir: &Path, date: NaiveDate) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = format!("vesper-{}", date.format("%Y-%m-%d"));
    let db = dir.join(format!("{stem}.db"));
    let yaml = dir.join(format!("{stem}.yaml"));
    // Copied to a temporary name, then renamed over the day's copy, so a copy that fails
    // half way leaves the earlier one from that day in place. VACUUM INTO will not write over
    // an existing file, hence the leftover from an interrupted run goes first.
    let db_tmp = dir.join(format!(".{stem}.db.tmp"));
    if db_tmp.is_file() {
        std::fs::remove_file(&db_tmp).map_err(|e| format!("{}: {e}", db_tmp.display()))?;
    }
    store
        .vacuum_into(&db_tmp)
        .map_err(|e| format!("{}: {e}", db_tmp.display()))?;
    std::fs::rename(&db_tmp, &db).map_err(|e| format!("{}: {e}", db.display()))?;
    let text = store.export_yaml().map_err(|e| e.to_string())?;
    // Written whole, then renamed, so a half-written export never replaces a good one.
    let tmp = dir.join(format!(".{stem}.yaml.tmp"));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &yaml).map_err(|e| format!("{}: {e}", yaml.display()))?;
    prune(dir, "db")?;
    prune(dir, "yaml")?;
    Ok(vec![db, yaml])
}

/// Keep the newest `KEEP` `vesper-YYYY-MM-DD.<ext>` files; the dated names sort by age.
fn prune(dir: &Path, ext: &str) -> Result<(), String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.strip_prefix("vesper-")
                .and_then(|r| r.strip_suffix(&format!(".{ext}")))
                .is_some_and(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok())
        })
        .collect();
    names.sort();
    let extra = names.len().saturating_sub(KEEP);
    for n in &names[..extra] {
        let p = dir.join(n);
        std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

/// The next 03:15 in `tz` strictly after `now`. On a night the clocks skip 03:15, the first
/// minute after the gap.
pub fn next_run(now: DateTime<Utc>, tz: Tz) -> DateTime<Utc> {
    let at = NaiveTime::from_hms_opt(AT.0, AT.1, 0).expect("a real time");
    let mut day = now.with_timezone(&tz).date_naive();
    loop {
        let mut local = day.and_time(at);
        let t = loop {
            match tz.from_local_datetime(&local).earliest() {
                Some(t) => break t,
                None => local += Duration::minutes(1),
            }
        };
        let t = t.with_timezone(&Utc);
        if t > now {
            return t;
        }
        day = day.succ_opt().expect("not the end of time");
    }
}

/// Start the nightly loop on the current tokio runtime.
pub fn start(store: Store, dir: PathBuf, tz: Tz) {
    STATUS.enable();
    info!(
        "backup: nightly at {:02}:{:02} {} into {}, keeping {KEEP}",
        AT.0,
        AT.1,
        tz.name(),
        dir.display()
    );
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            let next = next_run(now, tz);
            let wait = (next - now).to_std().unwrap_or_default();
            tokio::time::sleep(wait).await;
            let date = next.with_timezone(&tz).date_naive();
            let (s, d) = (store.clone(), dir.clone());
            match tokio::task::spawn_blocking(move || run_once(&s, &d, date)).await {
                Ok(Ok(files)) => {
                    STATUS.succeeded(Utc::now().timestamp());
                    info!(
                        "backup: wrote {}",
                        files
                            .iter()
                            .map(|f| f.display().to_string())
                            .collect::<Vec<_>>()
                            .join(" and ")
                    )
                }
                Ok(Err(e)) => {
                    STATUS.failed();
                    warn_!("backup failed: {e}")
                }
                Err(e) => {
                    STATUS.failed();
                    warn_!("backup task failed: {e}")
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_types::Layout;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "vesper-backup-{}-{name}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn store() -> Store {
        let s = Store::open_memory().unwrap();
        s.seed(&Layout::default()).unwrap();
        s
    }

    #[test]
    fn the_status_records_successes_and_failures() {
        let st = Status::new();
        assert_eq!(st.snapshot(), None, "off until started");
        st.enable();
        assert_eq!(st.snapshot(), Some((None, 0)));
        st.failed();
        st.succeeded(1_792_600_000);
        st.failed();
        assert_eq!(st.snapshot(), Some((Some(1_792_600_000), 2)));
    }

    #[test]
    fn a_run_writes_a_database_copy_and_the_export_and_keeps_fourteen() {
        let (s, d) = (store(), dir("run"));
        let start = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        for i in 0..16 {
            run_once(&s, &d, start + Duration::days(i)).unwrap();
        }
        // The same night again replaces its own copy.
        run_once(&s, &d, start + Duration::days(15)).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), 28, "{names:?}");
        assert_eq!(names[0], "vesper-2026-11-03.db");
        assert_eq!(names[27], "vesper-2026-11-16.yaml");
        let copy = Store::open(&d.join("vesper-2026-11-16.db")).unwrap();
        assert_eq!(copy.layouts(None, None).unwrap().1, 1);
        let yaml = std::fs::read_to_string(d.join("vesper-2026-11-16.yaml")).unwrap();
        assert!(yaml.contains("Living room"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failed_copy_leaves_that_days_earlier_copy_in_place() {
        let (s, d) = (store(), dir("failed"));
        let date = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();
        run_once(&s, &d, date).unwrap();
        let db = d.join("vesper-2026-11-13.db");
        let before = std::fs::read(&db).unwrap();
        // Something in the way of the new copy: the copy fails.
        std::fs::create_dir_all(d.join(".vesper-2026-11-13.db.tmp").join("x")).unwrap();
        assert!(run_once(&s, &d, date).is_err());
        assert_eq!(
            std::fs::read(&db).unwrap(),
            before,
            "the earlier copy is untouched"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unrelated_files_are_left_alone() {
        let (s, d) = (store(), dir("other"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("notes.txt"), "keep me").unwrap();
        std::fs::write(d.join("vesper-old.db"), "keep me too").unwrap();
        run_once(&s, &d, NaiveDate::from_ymd_opt(2026, 11, 11).unwrap()).unwrap();
        assert!(d.join("notes.txt").exists() && d.join("vesper-old.db").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_next_run_is_the_next_quarter_past_three_at_home() {
        let tz = chrono_tz::Africa::Cairo;
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
        // Cairo is UTC+2 in November: 03:15 local is 01:15 UTC.
        assert_eq!(
            next_run(at("2026-11-11T12:00:00Z"), tz),
            at("2026-11-12T01:15:00Z")
        );
        assert_eq!(
            next_run(at("2026-11-11T00:00:00Z"), tz),
            at("2026-11-11T01:15:00Z")
        );
        assert_eq!(
            next_run(at("2026-11-11T01:15:00Z"), tz),
            at("2026-11-12T01:15:00Z")
        );
        // A zone whose clocks skip 02:00 to 03:00 still runs once (New York, 2027-03-14).
        let ny = chrono_tz::America::New_York;
        assert_eq!(
            next_run(at("2027-03-14T05:00:00Z"), ny),
            at("2027-03-14T07:15:00Z")
        );
    }
}
