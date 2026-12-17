//! The widget registry: one cache entry per widget, each refreshed on its own
//! schedule in its own task, so a dead or slow upstream can never blank the
//! page or block a neighbour.
//!
//! Stale-on-error (same contract as the Node server's cache.ts): a failed read
//! keeps the LAST GOOD payload with its ORIGINAL `updatedAt`, flagged
//! `stale: true` with the error. The screen never claims a stale number was
//! just fetched, and never shows a value no upstream returned. A widget that
//! has never read successfully reads "never": epoch timestamp, null payload.
//!
//! A failed read is tried again sooner than the next one due: see [`retry_in`].

use crate::log::{info, warn_};
use chrono::{DateTime, SecondsFormat, Utc};
use chrono_tz::Tz;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use vesper_types::WidgetData;

pub type Clock = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;
pub type FetchFuture = Pin<Box<dyn Future<Output = Result<WidgetData<Value>, String>> + Send>>;
pub type FetchFn = Arc<dyn Fn() -> FetchFuture + Send + Sync>;

pub fn system_clock() -> Clock {
    Arc::new(Utc::now)
}

pub fn iso(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// A widget definition: how to read it and how often.
#[derive(Clone)]
pub struct WidgetDef {
    pub id: String,
    /// Upstream name used when a widget has never read successfully.
    pub source: String,
    /// Re-read interval. Zero = read once and never again.
    pub refresh: Duration,
    /// Where its reading is for one day only: it is read again as soon as a new day starts there.
    pub day: Option<Tz>,
    pub fetch: FetchFn,
}

impl WidgetDef {
    pub fn new<F, Fut>(id: &str, source: &str, refresh: Duration, f: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<WidgetData<Value>, String>> + Send + 'static,
    {
        Self {
            id: id.into(),
            source: source.into(),
            refresh,
            day: None,
            fetch: Arc::new(move || Box::pin(f())),
        }
    }

    /// Its reading is for one day in `tz`.
    pub fn daily(mut self, tz: Tz) -> Self {
        self.day = Some(tz);
        self
    }
}

/// A successful read.
pub fn ok_widget(
    id: &str,
    source: &str,
    updated_at: DateTime<Utc>,
    payload: impl serde::Serialize,
) -> Result<WidgetData<Value>, String> {
    let v = serde_json::to_value(payload).map_err(|e| format!("cannot encode payload: {e}"))?;
    Ok(WidgetData::ok(id, source, &iso(updated_at), v))
}

/// Per-attempt ceiling, so a hung upstream becomes a stale read, not a stuck task.
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a request waits for the first read of every widget.
const PRIME_WAIT: Duration = Duration::from_secs(8);

/// How soon a failed read is tried again, the first time.
const RETRY: Duration = Duration::from_secs(30);

/// How long to wait after the last of `failures` failed reads in a row of something read every
/// `refresh`: half a minute, then twice as long each time, so a moment's error is soon over and
/// a source that is down is not hammered. `None` when nothing failed, or when the wait would be
/// no shorter than `refresh`: its own schedule stands.
pub(crate) fn retry_in(refresh: Duration, failures: u32) -> Option<Duration> {
    let doublings = failures.checked_sub(1)?;
    let wait = RETRY.saturating_mul(2u32.saturating_pow(doublings));
    (wait < refresh).then_some(wait)
}

/// How long until something read every `refresh` is read again, after `failures` failed reads in
/// a row: sooner after a failure, and at the latest a moment into the next day in `day`, for
/// what is true for one day there.
pub(crate) fn next_in(
    refresh: Duration,
    day: Option<Tz>,
    failures: u32,
    now: DateTime<Utc>,
) -> Duration {
    let wait = retry_in(refresh, failures).unwrap_or(refresh);
    let tomorrow = day.and_then(|tz| {
        let next = now.with_timezone(&tz).date_naive().succ_opt()?;
        let starts = crate::ics::resolve(next.and_time(chrono::NaiveTime::MIN), tz);
        (starts - now).to_std().ok()
    });
    tomorrow.map_or(wait, |t| wait.min(t + NEW_DAY))
}

/// How far into a new day its reading is asked for: past the moment it starts by every clock.
const NEW_DAY: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Entry {
    good: Option<WidgetData<Value>>,
    current: Option<WidgetData<Value>>,
}

pub struct Registry {
    defs: Vec<WidgetDef>,
    entries: Mutex<HashMap<String, Entry>>,
    now: Clock,
    started: AtomicBool,
    primed_tx: watch::Sender<usize>,
    primed_rx: watch::Receiver<usize>,
}

impl Registry {
    pub fn new(defs: Vec<WidgetDef>) -> Arc<Self> {
        Self::with_clock(defs, system_clock())
    }

    pub fn with_clock(defs: Vec<WidgetDef>, now: Clock) -> Arc<Self> {
        let (primed_tx, primed_rx) = watch::channel(0);
        Arc::new(Self {
            defs,
            entries: Mutex::new(HashMap::new()),
            now,
            started: AtomicBool::new(false),
            primed_tx,
            primed_rx,
        })
    }

    /// The same registry without the widget `id`, when it has not started and nothing else
    /// holds it (the hub reads its calendar itself, W34); else unchanged.
    pub fn without(self: Arc<Self>, id: &str) -> Arc<Self> {
        if self.started.load(Ordering::Acquire) {
            return self;
        }
        match Arc::try_unwrap(self) {
            Ok(mut r) => {
                r.defs.retain(|d| d.id != id);
                Arc::new(r)
            }
            Err(shared) => shared,
        }
    }

    /// The registered ids, in definition order.
    pub fn ids(&self) -> Vec<String> {
        self.defs.iter().map(|d| d.id.clone()).collect()
    }

    /// Read one widget now, bypassing the schedule, and store the outcome.
    pub async fn refresh(&self, id: &str) -> Option<WidgetData<Value>> {
        let def = self.defs.iter().find(|d| d.id == id)?;
        Some(self.read(def).await)
    }

    async fn read(&self, def: &WidgetDef) -> WidgetData<Value> {
        let outcome = match tokio::time::timeout(FETCH_TIMEOUT, (def.fetch)()).await {
            Ok(r) => r,
            Err(_) => Err("upstream timed out".to_owned()),
        };
        let mut entries = self.entries.lock().unwrap();
        let entry = entries.entry(def.id.clone()).or_default();
        match outcome {
            Ok(data) => {
                // The scheduler owns these facts: a def can never mark a fresh
                // read stale or ship a missing source.
                let updated_ok = DateTime::parse_from_rfc3339(&data.updated_at).is_ok();
                let fresh = WidgetData {
                    id: def.id.clone(),
                    ok: true,
                    stale: false,
                    error: None,
                    source: if data.source.is_empty() {
                        def.source.clone()
                    } else {
                        data.source
                    },
                    updated_at: if updated_ok {
                        data.updated_at
                    } else {
                        iso((self.now)())
                    },
                    payload: data.payload,
                };
                entry.good = Some(fresh.clone());
                entry.current = Some(fresh.clone());
                fresh
            }
            Err(message) => {
                let failed = match &entry.good {
                    // Last good payload, ORIGINAL timestamp, explicit stale marker.
                    Some(g) => WidgetData {
                        id: def.id.clone(),
                        ok: false,
                        updated_at: g.updated_at.clone(),
                        source: g.source.clone(),
                        stale: true,
                        error: Some(message),
                        payload: g.payload.clone(),
                    },
                    None => WidgetData::failed(&def.id, &def.source, None, &message),
                };
                warn_!(
                    "widget {} read failed: {}",
                    def.id,
                    failed.error.as_deref().unwrap_or("")
                );
                entry.current = Some(failed.clone());
                failed
            }
        }
    }

    fn current(&self, def: &WidgetDef) -> WidgetData<Value> {
        let entries = self.entries.lock().unwrap();
        entries
            .get(&def.id)
            .and_then(|e| e.current.clone())
            .unwrap_or_else(|| WidgetData::failed(&def.id, &def.source, None, "not read yet"))
    }

    /// The last read of every widget, in definition order.
    pub fn snapshot(&self) -> Vec<WidgetData<Value>> {
        self.defs.iter().map(|d| self.current(d)).collect()
    }

    /// The last read of one widget; `None` when the id is unknown.
    pub fn one(&self, id: &str) -> Option<WidgetData<Value>> {
        self.defs
            .iter()
            .find(|d| d.id == id)
            .map(|d| self.current(d))
    }

    /// After `start`, wait (bounded) for every widget's first read, so the
    /// first request after boot is not full of "not read yet". A no-op when
    /// the refreshers were never started.
    pub async fn wait_primed(&self) {
        if !self.started.load(Ordering::Acquire) {
            return;
        }
        let total = self.defs.len();
        let mut rx = self.primed_rx.clone();
        let _ = tokio::time::timeout(PRIME_WAIT, rx.wait_for(|n| *n >= total)).await;
    }

    /// Spawn one task per widget: read once, then on its own interval, sooner after a failure
    /// (a widget read once and never again is not tried again either).
    pub fn start(self: &Arc<Self>) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        for def in self.defs.clone() {
            let reg = Arc::clone(self);
            tokio::spawn(async move {
                let mut failures = u32::from(!reg.read(&def).await.ok);
                reg.primed_tx.send_modify(|n| *n += 1);
                if def.refresh.is_zero() {
                    return;
                }
                loop {
                    let wait = next_in(def.refresh, def.day, failures, (reg.now)());
                    tokio::time::sleep(wait).await;
                    let ok = reg.read(&def).await.ok;
                    failures = if ok { 0 } else { failures.saturating_add(1) };
                }
            });
        }
        info!(
            "refreshing {} widgets: {}",
            self.defs.len(),
            self.ids().join(", ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::AtomicUsize;
    use vesper_types::EPOCH;

    /// A widget that succeeds for the first `ok_for` reads, then fails.
    fn flaky(ok_for: usize) -> (WidgetDef, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let def = WidgetDef::new("w", "Upstream", Duration::from_secs(60), move || {
            let n = c.fetch_add(1, Ordering::SeqCst);
            async move {
                if n < ok_for {
                    let at = DateTime::parse_from_rfc3339(&format!("2026-10-18T12:0{n}:00Z"))
                        .unwrap()
                        .with_timezone(&Utc);
                    ok_widget("w", "Upstream", at, json!({ "v": n }))
                } else {
                    Err("upstream timed out".into())
                }
            }
        });
        (def, calls)
    }

    /// What is true for one day (prayer times) is read again as soon as the next one starts.
    #[test]
    fn a_days_reading_is_read_again_when_its_day_ends() {
        let hour = Duration::from_secs(3600);
        let cairo = Some(chrono_tz::Tz::Africa__Cairo);
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
        let secs = |day, failures, now: &str| next_in(hour, day, failures, at(now)).as_secs();
        assert_eq!(secs(None, 0, "2026-12-17T21:50:00Z"), 3600);
        assert_eq!(secs(cairo, 0, "2026-12-17T12:00:00Z"), 3600);
        // 23:50 in Cairo: ten minutes, and a moment more.
        assert_eq!(secs(cairo, 0, "2026-12-17T21:50:00Z"), 600 + 5);
        assert_eq!(
            secs(cairo, 1, "2026-12-17T21:50:00Z"),
            30,
            "a failure is sooner still"
        );
        // The day Cairo's clocks go forward at midnight: the day starts at 01:00.
        assert_eq!(secs(cairo, 0, "2026-04-23T21:30:00Z"), 1800 + 5);
    }

    #[tokio::test]
    async fn unknown_id_is_none() {
        let reg = Registry::new(vec![]);
        assert!(reg.one("nope").is_none());
        assert!(reg.refresh("nope").await.is_none());
    }

    #[tokio::test]
    async fn before_any_read_a_widget_reads_never() {
        let (def, _) = flaky(1);
        let reg = Registry::new(vec![def]);
        let w = &reg.snapshot()[0];
        assert!(!w.ok && w.stale);
        assert_eq!(w.updated_at, EPOCH);
        assert_eq!(w.payload, Value::Null);
    }

    #[tokio::test]
    async fn a_good_read_is_fresh() {
        let (def, _) = flaky(1);
        let reg = Registry::new(vec![def]);
        let w = reg.refresh("w").await.unwrap();
        assert!(w.ok && !w.stale && w.error.is_none());
        assert_eq!(w.updated_at, "2026-10-18T12:00:00.000Z");
        assert_eq!(w.source, "Upstream");
        assert_eq!(w.payload, json!({ "v": 0 }));
        assert_eq!(reg.one("w").unwrap(), w);
    }

    #[tokio::test]
    async fn a_failure_keeps_the_last_good_payload_with_its_original_timestamp() {
        let (def, _) = flaky(1);
        let reg = Registry::new(vec![def]);
        reg.refresh("w").await;
        let w = reg.refresh("w").await.unwrap();
        assert!(!w.ok && w.stale);
        assert_eq!(w.error.as_deref(), Some("upstream timed out"));
        assert_eq!(
            w.updated_at, "2026-10-18T12:00:00.000Z",
            "never the time of the failed attempt"
        );
        assert_eq!(w.payload, json!({ "v": 0 }), "the last good value stays");
        // And it stays that way on every later failure.
        let again = reg.refresh("w").await.unwrap();
        assert_eq!(again.updated_at, w.updated_at);
        assert_eq!(again.payload, w.payload);
    }

    #[tokio::test]
    async fn recovery_clears_the_stale_marker() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let def = WidgetDef::new("w", "U", Duration::ZERO, move || {
            let n = c.fetch_add(1, Ordering::SeqCst);
            async move {
                if n == 1 {
                    Err("boom".into())
                } else {
                    ok_widget("w", "U", Utc::now(), json!({ "n": n }))
                }
            }
        });
        let reg = Registry::new(vec![def]);
        reg.refresh("w").await;
        assert!(reg.refresh("w").await.unwrap().stale);
        let w = reg.refresh("w").await.unwrap();
        assert!(w.ok && !w.stale && w.error.is_none());
        assert_eq!(w.payload, json!({ "n": 2 }));
    }

    #[tokio::test]
    async fn a_failure_before_any_good_read_has_no_payload_and_epoch_time() {
        let (def, _) = flaky(0);
        let reg = Registry::new(vec![def]);
        let w = reg.refresh("w").await.unwrap();
        assert!(!w.ok && w.stale);
        assert_eq!(w.updated_at, EPOCH);
        assert_eq!(w.payload, Value::Null);
        assert_eq!(w.source, "Upstream");
    }

    #[tokio::test]
    async fn the_scheduler_owns_stale_ok_and_the_fallback_source() {
        let def = WidgetDef::new("w", "Fallback", Duration::ZERO, || async {
            let mut d = ok_widget("w", "", Utc::now(), json!(1))?;
            d.stale = true; // a def must not be able to ship this
            d.updated_at = "not a time".into();
            Ok(d)
        });
        let reg = Registry::with_clock(
            vec![def],
            Arc::new(|| {
                DateTime::parse_from_rfc3339("2026-10-18T09:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc)
            }),
        );
        let w = reg.refresh("w").await.unwrap();
        assert!(w.ok && !w.stale);
        assert_eq!(w.source, "Fallback");
        assert_eq!(w.updated_at, "2026-10-18T09:00:00.000Z");
    }

    #[tokio::test]
    async fn one_dead_widget_never_blanks_its_neighbour() {
        let (bad, _) = flaky(0);
        let good = WidgetDef::new("g", "G", Duration::ZERO, || async {
            ok_widget("g", "G", Utc::now(), json!(1))
        });
        let reg = Registry::new(vec![bad, good]);
        reg.refresh("w").await;
        reg.refresh("g").await;
        let snap = reg.snapshot();
        assert_eq!(
            snap.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            ["w", "g"]
        );
        assert!(!snap[0].ok && snap[1].ok);
    }

    #[tokio::test]
    async fn a_hung_upstream_becomes_a_stale_read() {
        tokio::time::pause();
        let def = WidgetDef::new("w", "U", Duration::ZERO, || async {
            tokio::time::sleep(Duration::from_secs(3600)).await;
            ok_widget("w", "U", Utc::now(), json!(1))
        });
        let reg = Registry::new(vec![def]);
        let w = reg.refresh("w").await.unwrap();
        assert!(!w.ok && w.stale);
        assert_eq!(w.error.as_deref(), Some("upstream timed out"));
    }

    #[tokio::test]
    async fn start_primes_every_widget_then_polls_on_each_interval() {
        tokio::time::pause();
        let (def, calls) = flaky(100);
        let once = WidgetDef::new("once", "O", Duration::ZERO, || async {
            ok_widget("once", "O", Utc::now(), json!(1))
        });
        let reg = Registry::new(vec![def, once]);
        reg.start();
        reg.wait_primed().await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(reg.one("once").unwrap().ok);
        tokio::time::sleep(Duration::from_secs(61)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    /// A widget read every ten minutes whose reads fail `fails` times first.
    fn failing_first(fails: usize) -> (WidgetDef, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let def = WidgetDef::new("w", "U", Duration::from_secs(600), move || {
            let n = c.fetch_add(1, Ordering::SeqCst);
            async move {
                if n < fails {
                    Err("upstream responded 503".into())
                } else {
                    ok_widget("w", "U", Utc::now(), json!({ "n": n }))
                }
            }
        });
        (def, calls)
    }

    #[tokio::test]
    async fn a_failed_read_is_tried_again_within_a_minute() {
        tokio::time::pause();
        let (def, calls) = failing_first(1);
        let reg = Registry::new(vec![def]);
        reg.start();
        reg.wait_primed().await;
        assert!(!reg.one("w").unwrap().ok);
        tokio::time::sleep(Duration::from_secs(31)).await;
        assert!(reg.one("w").unwrap().ok);
        // Read well, it is back on its own schedule: ten minutes after the good read.
        tokio::time::sleep(Duration::from_secs(590)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        tokio::time::sleep(Duration::from_secs(20)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn a_source_that_stays_down_is_tried_less_and_less_often() {
        tokio::time::pause();
        let (def, calls) = failing_first(usize::MAX);
        let reg = Registry::new(vec![def]);
        reg.start();
        reg.wait_primed().await;
        let start = tokio::time::Instant::now();
        let mut at = Vec::new();
        for s in 1..=2200u64 {
            let before = calls.load(Ordering::SeqCst);
            tokio::time::sleep_until(start + Duration::from_millis(s * 1000 + 500)).await;
            if calls.load(Ordering::SeqCst) > before {
                at.push(s);
            }
        }
        // 30 s, then twice as long each time, then every ten minutes as if it read well.
        assert_eq!(at, [30, 90, 210, 450, 930, 1530, 2130]);
    }

    #[tokio::test]
    async fn wait_primed_is_a_noop_when_never_started() {
        let (def, calls) = flaky(1);
        let reg = Registry::new(vec![def]);
        reg.wait_primed().await;
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
}
