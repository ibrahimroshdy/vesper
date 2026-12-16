//! The hub's store: walls, layouts, versions, snapshots, templates and sessions in one SQLite
//! file (`$DATA_DIR/vesper.db`).
//!
//! One connection behind a mutex, WAL, foreign keys on. Every call is synchronous and short;
//! async handlers call it inside `spawn_blocking`. Every change to a layout writes a whole copy
//! of it as a new version, so undo, history and restore all read one table.

mod calendars;
mod layouts;
mod messages;
mod sessions;
mod summary;
mod transfer;
mod walls;

pub use calendars::{AccountRow, ConfigFeeds, NewCalendar, PanelFeed, PanelSource, Seal};
pub use layouts::{
    LayoutFrom, LayoutInfo, LayoutItem, LayoutRef, Saved, SnapshotItem, TemplateFrom, TemplateItem,
    VersionFilter, VersionItem, BUILTIN_TEMPLATE,
};
pub use messages::{check_message, Hold, MessageInfo, NewMessage, Sender, Target};
pub use sessions::{SessionItem, Throttle};
pub use summary::summarize;
pub use transfer::ExportFile;
pub use transfer::ImportReport;
pub use walls::{
    Enrolled, PendingItem, Status, WallAuth, WallFilter, WallRender, WallSummary, MAX_PENDING,
};

use rusqlite::{Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use vesper_types::Layout;

/// Lists come a page at a time.
pub const PAGE_SIZE: usize = 20;

/// What went wrong, in the words the panel shows. Each maps to one HTTP status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// 404.
    NotFound(String),
    /// 409: the request is fine but the state is not (stale revision, layout in use).
    Conflict(String),
    /// 403: never allowed (the built-in template).
    Forbidden(String),
    /// 422: a value that cannot be used, and its dotted key.
    Invalid { key: String, message: String },
    /// 429.
    TooMany(String),
    /// 500.
    Db(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NotFound(m)
            | StoreError::Conflict(m)
            | StoreError::Forbidden(m)
            | StoreError::TooMany(m)
            | StoreError::Db(m) => f.write_str(m),
            StoreError::Invalid { key, message } => write!(f, "{key}: {message}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Db(format!("database error: {e}"))
    }
}

impl StoreError {
    pub(crate) fn invalid(key: impl Into<String>, message: impl Into<String>) -> Self {
        StoreError::Invalid {
            key: key.into(),
            message: message.into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

pub type Now = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The store. Cheap to clone: every clone shares the one connection.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    now: Now,
}

const SCHEMA: &str = include_str!("schema.sql");

/// The migrations in `schema.sql`, in order: the lines after each `-- migration N` line.
fn migrations() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in SCHEMA.lines() {
        let header = line
            .strip_prefix("-- migration ")
            .is_some_and(|n| n.trim().parse::<u32>().is_ok());
        if header {
            out.push(String::new());
        } else if let Some(m) = out.last_mut() {
            m.push_str(line);
            m.push('\n');
        }
    }
    out
}

fn system_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Unix seconds as RFC 3339 UTC: `2026-11-11T12:00:00Z`.
pub fn iso(secs: i64) -> String {
    chrono::DateTime::from_timestamp(secs, 0)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

impl Store {
    /// Open (creating it) the database at `path` and bring it to the latest schema.
    pub fn open(path: &Path) -> Result<Store> {
        Self::setup(Connection::open(path)?)
    }

    /// A private database in memory (tests, previews).
    pub fn open_memory() -> Result<Store> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(conn: Connection) -> Result<Store> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // In memory there is no WAL; the pragma answers "memory" and that is fine.
        let _: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL;")?;
        let store = Store {
            conn: Arc::new(Mutex::new(conn)),
            now: Arc::new(system_now),
        };
        store.migrate()?;
        Ok(store)
    }

    /// The same store reading time from `now` (unix seconds).
    pub fn with_clock(mut self, now: Now) -> Store {
        self.now = now;
        self
    }

    pub fn now(&self) -> i64 {
        (self.now)()
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut c = self
            .conn
            .lock()
            .map_err(|_| StoreError::Db("database lock poisoned".into()))?;
        f(&mut c)
    }

    fn migrate(&self) -> Result<()> {
        self.with(|c| {
            let have: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            for (i, sql) in migrations().into_iter().enumerate() {
                let n = i as i64 + 1;
                if n <= have {
                    continue;
                }
                let tx = c.transaction()?;
                tx.execute_batch(&sql)?;
                tx.execute_batch(&format!("PRAGMA user_version = {n}"))?;
                tx.commit()?;
            }
            Ok(())
        })
    }

    /// The schema version the database is at.
    pub fn user_version(&self) -> Result<i64> {
        self.with(|c| Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?))
    }

    /// On an empty database only: the built-in template "Vesper default" (today's wall) and the
    /// layout "Living room" made from the config. Returns whether it seeded.
    pub fn seed(&self, living_room: &Layout) -> Result<bool> {
        self.seed_with(&Layout::default(), living_room)
    }

    /// `seed`, with `template` as the built-in template (a new hub's: the neutral layout from
    /// its config; `seed` keeps today's default for the tests that build on it).
    pub fn seed_with(&self, template: &Layout, living_room: &Layout) -> Result<bool> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let any: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM layouts UNION ALL SELECT 1 FROM templates LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            if any.is_some() {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO templates (slug, name, layout_json, builtin, created_at) VALUES (?1, ?2, ?3, 1, ?4)",
                (
                    layouts::BUILTIN_TEMPLATE,
                    "Vesper default",
                    to_json(template),
                    now,
                ),
            )?;
            layouts::insert_layout(&tx, "Living room", living_room, "Imported from dashboard.yaml", now)?;
            tx.commit()?;
            Ok(true)
        })
    }

    /// A consistent copy of the whole database at `path` (which must not exist).
    pub fn vacuum_into(&self, path: &Path) -> Result<()> {
        let p = path
            .to_str()
            .ok_or_else(|| StoreError::Db("backup path is not UTF-8".into()))?;
        self.with(|c| {
            c.execute("VACUUM INTO ?1", [p])?;
            Ok(())
        })
    }
}

pub(crate) fn to_json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("layouts always serialise")
}

pub(crate) fn layout_from_json(s: &str) -> Result<Layout> {
    serde_json::from_str(s).map_err(|e| StoreError::Db(format!("stored layout unreadable: {e}")))
}

/// A slug from a free-text name: lowercase ASCII letters and digits joined by single hyphens.
/// "Mum's wall" is `mum-s-wall`; a name with nothing usable falls back to `fallback`.
pub fn slugify(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    let out: String = out.chars().take(48).collect();
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        fallback.to_owned()
    } else {
        out.to_owned()
    }
}

/// `base`, or `base-2`, `base-3`... whichever `table` does not have yet.
pub(crate) fn unique_slug(c: &Connection, table: &str, base: &str) -> Result<String> {
    let taken = |s: &str| -> Result<bool> {
        Ok(c.query_row(
            &format!("SELECT 1 FROM {table} WHERE slug = ?1"),
            [s],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .is_some())
    };
    if !taken(base)? {
        return Ok(base.to_owned());
    }
    for n in 2.. {
        let s = format!("{base}-{n}");
        if !taken(&s)? {
            return Ok(s);
        }
    }
    unreachable!()
}

/// A name the owner typed: trimmed, not empty, not absurdly long.
pub(crate) fn clean_name(name: &str, key: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(StoreError::invalid(key, "give it a name"));
    }
    if n.chars().count() > 80 {
        return Err(StoreError::invalid(
            key,
            "keep the name under 80 characters",
        ));
    }
    Ok(n.to_owned())
}

/// 1-based page to (limit, offset).
pub(crate) fn page_bounds(page: Option<usize>) -> (usize, usize) {
    let p = page.unwrap_or(1).max(1);
    (PAGE_SIZE, (p - 1) * PAGE_SIZE)
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    /// A store on a clock the test moves.
    pub fn store() -> (Store, Arc<AtomicI64>) {
        let t = Arc::new(AtomicI64::new(1_800_000_000));
        let tc = t.clone();
        let s = Store::open_memory()
            .unwrap()
            .with_clock(Arc::new(move || tc.load(Ordering::SeqCst)));
        s.seed(&Layout::default()).unwrap();
        (s, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vesper-store-{}-{}-{name}",
            std::process::id(),
            system_now()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("vesper.db")
    }

    #[test]
    fn migrations_are_read_in_order_from_schema_sql() {
        let m = migrations();
        assert_eq!(m.len(), 4);
        assert!(m[0].contains("CREATE TABLE layouts"));
        assert!(m[1].contains("display_settings_json"));
        assert!(m[2].contains("CREATE TABLE messages"));
        assert!(m[3].contains("CREATE TABLE calendar_feeds"));
    }

    #[test]
    fn a_hub_from_before_the_panel_calendars_keeps_its_data_and_gains_their_tables() {
        let path = temp_db("from-3");
        let s = Store::open(&path).unwrap();
        s.seed(&Layout::default()).unwrap();
        // Back to what 0.4.0 left: version 3, no calendar tables.
        s.with(|c| {
            Ok(c.execute_batch(
                "DROP TABLE calendar_feeds; DROP TABLE calendar_accounts; DROP TABLE had_calendar; PRAGMA user_version = 3;",
            )?)
        })
        .unwrap();
        drop(s);
        let s = Store::open(&path).unwrap();
        assert_eq!(s.user_version().unwrap(), 4);
        assert_eq!(s.layouts(None, None).unwrap().1, 1, "the data survived");
        assert!(s.calendar_feeds().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn open_migrates_once_and_reopening_is_a_no_op() {
        let path = temp_db("migrate");
        let s = Store::open(&path).unwrap();
        assert_eq!(s.user_version().unwrap(), migrations().len() as i64);
        let mode: String = s
            .with(|c| Ok(c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(mode, "wal");
        let fk: i64 = s
            .with(|c| Ok(c.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(fk, 1);
        assert!(s.seed(&Layout::default()).unwrap());
        drop(s);
        let s = Store::open(&path).unwrap();
        assert_eq!(s.user_version().unwrap(), migrations().len() as i64);
        assert_eq!(s.layouts(None, None).unwrap().1, 1, "the data survived");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn seed_runs_on_an_empty_database_only() {
        let s = Store::open_memory().unwrap();
        let mut lr = Layout::default();
        lr.zones.strip = vec!["Europe/London".into()];
        assert!(s.seed(&lr).unwrap());
        assert!(!s.seed(&Layout::default()).unwrap());
        let (items, total) = s.layouts(None, None).unwrap();
        assert_eq!(total, 1);
        assert_eq!(
            (items[0].slug.as_str(), items[0].name.as_str(), items[0].rev),
            ("living-room", "Living room", 1)
        );
        assert_eq!(s.layout("living-room").unwrap().layout, lr);
        let t = s.templates().unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].slug.as_str(), t[0].name.as_str(), t[0].builtin),
            ("vesper-default", "Vesper default", true)
        );
        assert_eq!(s.template("vesper-default").unwrap().1, Layout::default());
    }

    /// A new hub's built-in template is its neutral first layout, so a layout made from it later
    /// (Add layout, with nothing to copy) starts neutral too.
    #[test]
    fn a_new_hubs_template_is_its_neutral_first_layout() {
        let s = Store::open_memory().unwrap();
        let fresh = vesper_core::widgets::fresh_layout(None, "Europe/Lisbon");
        assert!(s.seed_with(&fresh, &fresh).unwrap());
        assert_eq!(s.template("vesper-default").unwrap().1, fresh);
        let made = s.create_layout("Hall", None).unwrap();
        assert_eq!(s.layout(&made.slug).unwrap().layout, fresh);
    }

    #[test]
    fn slugs_are_lowercase_words_joined_by_hyphens() {
        assert_eq!(slugify("Kitchen", "wall"), "kitchen");
        assert_eq!(slugify("Mum's wall", "wall"), "mum-s-wall");
        assert_eq!(slugify("  Desk 2!! ", "wall"), "desk-2");
        assert_eq!(slugify("Küche", "wall"), "k-che");
        assert_eq!(slugify("!!!", "wall"), "wall");
    }

    #[test]
    fn vacuum_into_writes_a_readable_copy() {
        let (s, _) = testing::store();
        let path = temp_db("vacuum");
        let copy = path.with_file_name("copy.db");
        s.vacuum_into(&copy).unwrap();
        let c = Store::open(&copy).unwrap();
        assert_eq!(c.layouts(None, None).unwrap().1, 1);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
