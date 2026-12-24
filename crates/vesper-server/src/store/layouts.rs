//! Layouts, their versions, snapshots and templates.
//!
//! A layout's live state is its newest version: every save, restore and template apply writes a
//! whole copy as a new version and bumps the layout's `rev`, so nothing is ever overwritten and
//! any earlier state is one restore away.

use super::{
    clean_name, iso, layout_from_json, page_bounds, slugify, summarize, to_json, unique_slug,
    Result, Store, StoreError,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use vesper_types::Layout;

/// The template every hub ships with: today's screen.
pub const BUILTIN_TEMPLATE: &str = "vesper-default";

/// A row in the layouts list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutItem {
    pub slug: String,
    pub name: String,
    pub rev: u64,
    /// Names of the screens using it.
    pub screens: Vec<String>,
    pub updated_at: String,
}

/// One layout, whole.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutInfo {
    pub slug: String,
    pub name: String,
    pub rev: u64,
    pub layout: Layout,
    pub screens: Vec<String>,
    pub updated_at: String,
    #[serde(skip)]
    pub id: i64,
    #[serde(skip)]
    pub version_id: i64,
}

/// A change written: the layout's new revision, the version holding it, and how many screens
/// will pick it up on their next poll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub rev: u64,
    pub version_id: i64,
    pub applied_to: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayoutRef {
    pub slug: String,
    pub name: String,
}

/// A row of History: a version, and its snapshot name when it has one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionItem {
    pub id: i64,
    pub layout: LayoutRef,
    pub rev: u64,
    pub summary: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
    /// The agent that made it, by its key's name; absent when the owner did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotItem {
    pub id: i64,
    pub name: String,
    pub version_id: i64,
    pub layout: LayoutRef,
    pub rev: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateItem {
    pub id: i64,
    /// `vesper-default` for the built-in one.
    pub slug: String,
    pub name: String,
    pub builtin: bool,
    pub created_at: String,
}

/// Where a new layout starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutFrom {
    Template(String),
    Layout(String),
    Version(i64),
}

/// What a new template copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateFrom {
    Layout(String),
    Version(i64),
}

#[derive(Debug, Clone, Default)]
pub struct VersionFilter {
    /// A layout slug.
    pub layout: Option<String>,
    /// Words in the summary or the snapshot name.
    pub q: Option<String>,
    pub snapshots_only: bool,
    pub page: Option<usize>,
}

/// The full check (vesper-core's widget registry: the layout's own rules, then every page's
/// widgets, regions, options and posters), its key under `prefix`.
fn validate(layout: &Layout, prefix: &str) -> Result<()> {
    vesper_core::widgets::validate(layout).map_err(|e| {
        StoreError::invalid(
            if prefix.is_empty() {
                e.key
            } else {
                format!("{prefix}.{}", e.key)
            },
            e.message,
        )
    })
}

/// Create a layout with `layout` as its version 1. The slug comes from the name, made unique.
pub(crate) fn insert_layout(
    tx: &Transaction,
    name: &str,
    layout: &Layout,
    summary: &str,
    now: i64,
) -> Result<(i64, String)> {
    let slug = unique_slug(tx, "layouts", &slugify(name, "layout"))?;
    tx.execute(
        "INSERT INTO layouts (slug, name, rev, updated_at) VALUES (?1, ?2, 0, ?3)",
        params![slug, name, now],
    )?;
    let id = tx.last_insert_rowid();
    write_version(tx, id, layout, summary, now)?;
    Ok((id, slug))
}

/// Append a version and make it live: rev + 1.
pub(crate) fn write_version(
    tx: &Transaction,
    layout_id: i64,
    layout: &Layout,
    summary: &str,
    now: i64,
) -> Result<Saved> {
    let rev: i64 = tx.query_row("SELECT rev FROM layouts WHERE id = ?1", [layout_id], |r| {
        r.get(0)
    })?;
    let rev = rev + 1;
    tx.execute(
        "INSERT INTO versions (layout_id, rev, layout_json, summary, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![layout_id, rev, to_json(layout), summary, now],
    )?;
    let version_id = tx.last_insert_rowid();
    tx.execute(
        "UPDATE layouts SET rev = ?2, current_version_id = ?3, updated_at = ?4 WHERE id = ?1",
        params![layout_id, rev, version_id, now],
    )?;
    let applied_to: i64 = tx.query_row(
        "SELECT COUNT(*) FROM screens WHERE layout_id = ?1",
        [layout_id],
        |r| r.get(0),
    )?;
    Ok(Saved {
        rev: rev as u64,
        version_id,
        applied_to: applied_to as usize,
    })
}

fn screen_names(c: &Connection, layout_id: i64) -> Result<Vec<String>> {
    let mut st =
        c.prepare("SELECT name FROM screens WHERE layout_id = ?1 ORDER BY name COLLATE NOCASE")?;
    let rows = st.query_map([layout_id], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub(crate) fn layout_by_slug(c: &Connection, slug: &str) -> Result<LayoutInfo> {
    let row = c
        .query_row(
            "SELECT l.id, l.slug, l.name, l.rev, l.updated_at, v.id, v.layout_json
             FROM layouts l JOIN versions v ON v.id = l.current_version_id WHERE l.slug = ?1",
            [slug],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| StoreError::NotFound(format!("no layout called {slug}")))?;
    Ok(LayoutInfo {
        id: row.0,
        slug: row.1,
        name: row.2,
        rev: row.3 as u64,
        updated_at: iso(row.4),
        version_id: row.5,
        layout: layout_from_json(&row.6)?,
        screens: screen_names(c, row.0)?,
    })
}

fn version_layout(c: &Connection, id: i64) -> Result<(i64, Layout)> {
    let (layout_id, json): (i64, String) = c
        .query_row(
            "SELECT layout_id, layout_json FROM versions WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| StoreError::NotFound(format!("no version {id}")))?;
    Ok((layout_id, layout_from_json(&json)?))
}

/// A template by its number or its slug (`"3"` or `"vesper-default"`).
fn template_layout(c: &Connection, id: &str) -> Result<(TemplateItem, Layout)> {
    let row = c
        .query_row(
            "SELECT id, slug, name, builtin, created_at, layout_json FROM templates WHERE CAST(id AS TEXT) = ?1 OR slug = ?1",
            [id],
            |r| Ok((template_row(r)?, r.get::<_, String>(5)?)),
        )
        .optional()?
        .ok_or_else(|| StoreError::NotFound(format!("no template {id}")))?;
    Ok((row.0, layout_from_json(&row.1)?))
}

fn template_row(r: &rusqlite::Row) -> rusqlite::Result<TemplateItem> {
    Ok(TemplateItem {
        id: r.get(0)?,
        slug: r.get(1)?,
        name: r.get(2)?,
        builtin: r.get::<_, i64>(3)? != 0,
        created_at: iso(r.get(4)?),
    })
}

const VERSION_SELECT: &str = "SELECT v.id, l.slug, l.name, v.rev, v.summary, v.created_at,
    (SELECT s.name FROM snapshots s WHERE s.version_id = v.id ORDER BY s.id DESC LIMIT 1), v.agent
    FROM versions v JOIN layouts l ON l.id = v.layout_id";

fn version_row(r: &rusqlite::Row) -> rusqlite::Result<VersionItem> {
    Ok(VersionItem {
        id: r.get(0)?,
        layout: LayoutRef {
            slug: r.get(1)?,
            name: r.get(2)?,
        },
        rev: r.get::<_, i64>(3)? as u64,
        summary: r.get(4)?,
        created_at: iso(r.get(5)?),
        snapshot: r.get(6)?,
        agent: r.get(7)?,
    })
}

impl Store {
    /// Layouts by name, a page at a time; `q` matches the name.
    pub fn layouts(
        &self,
        q: Option<&str>,
        page: Option<usize>,
    ) -> Result<(Vec<LayoutItem>, usize)> {
        let (limit, offset) = page_bounds(page);
        let like = format!("%{}%", q.unwrap_or("").trim());
        self.with(|c| {
            let total: i64 = c.query_row(
                "SELECT COUNT(*) FROM layouts WHERE name LIKE ?1",
                [&like],
                |r| r.get(0),
            )?;
            let mut st = c.prepare(
                "SELECT id, slug, name, rev, updated_at FROM layouts WHERE name LIKE ?1
                 ORDER BY name COLLATE NOCASE LIMIT ?2 OFFSET ?3",
            )?;
            let rows: Vec<(i64, LayoutItem)> = st
                .query_map(params![like, limit as i64, offset as i64], |r| {
                    Ok((
                        r.get(0)?,
                        LayoutItem {
                            slug: r.get(1)?,
                            name: r.get(2)?,
                            rev: r.get::<_, i64>(3)? as u64,
                            screens: Vec::new(),
                            updated_at: iso(r.get(4)?),
                        },
                    ))
                })?
                .collect::<std::result::Result<_, _>>()?;
            let mut out = Vec::new();
            for (id, mut item) in rows {
                item.screens = screen_names(c, id)?;
                out.push(item);
            }
            Ok((out, total as usize))
        })
    }

    pub fn layout(&self, slug: &str) -> Result<LayoutInfo> {
        self.with(|c| layout_by_slug(c, slug))
    }

    /// A new layout named `name`, starting from a template, another layout or a version
    /// (`Vesper default` when nothing is said).
    pub fn create_layout(&self, name: &str, from: Option<LayoutFrom>) -> Result<LayoutInfo> {
        let name = clean_name(name, "name")?;
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let (layout, summary) =
                match from.unwrap_or(LayoutFrom::Template(BUILTIN_TEMPLATE.into())) {
                    LayoutFrom::Template(id) => {
                        let (t, l) = template_layout(&tx, &id).map_err(|_| {
                            StoreError::invalid("from.template", format!("no template {id}"))
                        })?;
                        (l, format!("Created from the template {}", t.name))
                    }
                    LayoutFrom::Layout(slug) => {
                        let l = layout_by_slug(&tx, &slug).map_err(|_| {
                            StoreError::invalid("from.layout", format!("no layout called {slug}"))
                        })?;
                        (l.layout, format!("Copied from {}", l.name))
                    }
                    LayoutFrom::Version(id) => {
                        let (_, l) = version_layout(&tx, id).map_err(|_| {
                            StoreError::invalid("from.version", format!("no version {id}"))
                        })?;
                        (l, format!("Created from version {id}"))
                    }
                };
            let (_, slug) = insert_layout(&tx, &name, &layout, &summary, now)?;
            let info = layout_by_slug(&tx, &slug)?;
            tx.commit()?;
            Ok(info)
        })
    }

    /// Make `layout` live: validated, checked against the revision the editor started from, and
    /// written as a new version. Saving what is already live writes nothing.
    pub fn save_layout(
        &self,
        slug: &str,
        layout: &Layout,
        base_rev: u64,
        summary: Option<&str>,
    ) -> Result<Saved> {
        validate(layout, "layout")?;
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let cur = layout_by_slug(&tx, slug)?;
            if cur.rev != base_rev {
                return Err(StoreError::Conflict(format!(
                    "{} changed since you opened it (now at revision {}, yours was {base_rev}); reload and try again",
                    cur.name, cur.rev
                )));
            }
            if &cur.layout == layout {
                return Ok(Saved {
                    rev: cur.rev,
                    version_id: cur.version_id,
                    applied_to: cur.screens.len(),
                });
            }
            let line = match summary.map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => one_line(s),
                None => summarize(&cur.layout, layout),
            };
            let saved = write_version(&tx, cur.id, layout, &line, now)?;
            tx.commit()?;
            Ok(saved)
        })
    }

    pub fn rename_layout(&self, slug: &str, name: &str) -> Result<LayoutInfo> {
        let name = clean_name(name, "name")?;
        self.with(|c| {
            let n = c.execute(
                "UPDATE layouts SET name = ?2 WHERE slug = ?1",
                params![slug, name],
            )?;
            if n == 0 {
                return Err(StoreError::NotFound(format!("no layout called {slug}")));
            }
            layout_by_slug(c, slug)
        })
    }

    /// Delete a layout and its history. Refused while a screen uses it.
    pub fn delete_layout(&self, slug: &str) -> Result<()> {
        self.with(|c| {
            let tx = c.transaction()?;
            let info = layout_by_slug(&tx, slug)?;
            if !info.screens.is_empty() {
                return Err(StoreError::Conflict(format!(
                    "{} is in use by {}; point those screens at another layout first",
                    info.name,
                    info.screens.join(", ")
                )));
            }
            tx.execute("DELETE FROM layouts WHERE id = ?1", [info.id])?;
            tx.commit()?;
            Ok(())
        })
    }

    /// History, newest first.
    pub fn versions(&self, f: &VersionFilter) -> Result<(Vec<VersionItem>, usize)> {
        let (limit, offset) = page_bounds(f.page);
        let like = format!("%{}%", f.q.as_deref().unwrap_or("").trim());
        let mut wh = String::from(
            " WHERE (?1 IS NULL OR l.slug = ?1) AND (v.summary LIKE ?2 OR EXISTS (SELECT 1 FROM snapshots s WHERE s.version_id = v.id AND s.name LIKE ?2))",
        );
        if f.snapshots_only {
            wh.push_str(" AND EXISTS (SELECT 1 FROM snapshots s WHERE s.version_id = v.id)");
        }
        self.with(|c| {
            let total: i64 = c.query_row(
                &format!(
                    "SELECT COUNT(*) FROM versions v JOIN layouts l ON l.id = v.layout_id{wh}"
                ),
                params![f.layout, like],
                |r| r.get(0),
            )?;
            let mut st = c.prepare(&format!(
                "{VERSION_SELECT}{wh} ORDER BY v.id DESC LIMIT ?3 OFFSET ?4"
            ))?;
            let items = st
                .query_map(
                    params![f.layout, like, limit as i64, offset as i64],
                    version_row,
                )?
                .collect::<std::result::Result<_, _>>()?;
            Ok((items, total as usize))
        })
    }

    /// One version and the layout it holds.
    pub fn version(&self, id: i64) -> Result<(VersionItem, Layout)> {
        self.with(|c| {
            let item = c
                .query_row(
                    &format!("{VERSION_SELECT} WHERE v.id = ?1"),
                    [id],
                    version_row,
                )
                .optional()?
                .ok_or_else(|| StoreError::NotFound(format!("no version {id}")))?;
            let (_, l) = version_layout(c, id)?;
            Ok((item, l))
        })
    }

    /// Make an earlier version live again, as a new version (so the restore can be undone too).
    pub fn restore(&self, id: i64) -> Result<Saved> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let (layout_id, layout) = version_layout(&tx, id)?;
            let (rev, snap): (i64, Option<String>) = tx.query_row(
                "SELECT rev, (SELECT name FROM snapshots WHERE version_id = ?1 ORDER BY id DESC LIMIT 1) FROM versions WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let line = match snap {
                Some(n) => format!("Restored the snapshot {n}"),
                None => format!("Restored revision {rev}"),
            };
            let saved = write_version(&tx, layout_id, &layout, &line, now)?;
            tx.commit()?;
            Ok(saved)
        })
    }

    /// Name a version so it can be found again.
    pub fn snapshot(&self, version_id: i64, name: &str) -> Result<SnapshotItem> {
        let name = clean_name(name, "name")?;
        let now = self.now();
        self.with(|c| {
            version_layout(c, version_id)?;
            c.execute(
                "INSERT INTO snapshots (version_id, name, created_at) VALUES (?1, ?2, ?3)",
                params![version_id, name, now],
            )?;
            snapshot_by_id(c, c.last_insert_rowid())
        })
    }

    pub fn snapshots(&self, layout: Option<&str>) -> Result<Vec<SnapshotItem>> {
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "{SNAPSHOT_SELECT} WHERE (?1 IS NULL OR l.slug = ?1) ORDER BY s.id DESC"
            ))?;
            let out = st
                .query_map([layout], snapshot_row)?
                .collect::<std::result::Result<_, _>>()?;
            Ok(out)
        })
    }

    pub fn rename_snapshot(&self, id: i64, name: &str) -> Result<SnapshotItem> {
        let name = clean_name(name, "name")?;
        self.with(|c| {
            if c.execute(
                "UPDATE snapshots SET name = ?2 WHERE id = ?1",
                params![id, name],
            )? == 0
            {
                return Err(StoreError::NotFound(format!("no snapshot {id}")));
            }
            snapshot_by_id(c, id)
        })
    }

    /// Forget the name; the version itself stays in History.
    pub fn delete_snapshot(&self, id: i64) -> Result<()> {
        self.with(|c| {
            if c.execute("DELETE FROM snapshots WHERE id = ?1", [id])? == 0 {
                return Err(StoreError::NotFound(format!("no snapshot {id}")));
            }
            Ok(())
        })
    }

    /// Templates, the built-in one first, then by name.
    pub fn templates(&self) -> Result<Vec<TemplateItem>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT id, slug, name, builtin, created_at FROM templates ORDER BY builtin DESC, name COLLATE NOCASE",
            )?;
            let out = st
                .query_map([], template_row)?
                .collect::<std::result::Result<_, _>>()?;
            Ok(out)
        })
    }

    pub fn template(&self, id: &str) -> Result<(TemplateItem, Layout)> {
        self.with(|c| template_layout(c, id))
    }

    /// Save a copy of a layout or a version as a template.
    pub fn create_template(&self, name: &str, from: TemplateFrom) -> Result<TemplateItem> {
        let name = clean_name(name, "name")?;
        let now = self.now();
        self.with(|c| {
            let layout = match from {
                TemplateFrom::Layout(slug) => layout_by_slug(c, &slug)
                    .map_err(|_| StoreError::invalid("from.layout", format!("no layout called {slug}")))?
                    .layout,
                TemplateFrom::Version(id) => {
                    version_layout(c, id)
                        .map_err(|_| StoreError::invalid("from.version", format!("no version {id}")))?
                        .1
                }
            };
            let slug = unique_slug(c, "templates", &slugify(&name, "template"))?;
            c.execute(
                "INSERT INTO templates (slug, name, layout_json, builtin, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
                params![slug, name, to_json(&layout), now],
            )?;
            Ok(template_layout(c, &slug)?.0)
        })
    }

    /// Copy a template into a layout, as a new version.
    pub fn apply_template(&self, id: &str, layout_slug: &str) -> Result<Saved> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let (t, layout) = template_layout(&tx, id)?;
            let cur = layout_by_slug(&tx, layout_slug).map_err(|_| {
                StoreError::invalid("layout", format!("no layout called {layout_slug}"))
            })?;
            let saved = write_version(
                &tx,
                cur.id,
                &layout,
                &format!("Applied the template {}", t.name),
                now,
            )?;
            tx.commit()?;
            Ok(saved)
        })
    }

    pub fn rename_template(&self, id: &str, name: &str) -> Result<TemplateItem> {
        let name = clean_name(name, "name")?;
        self.with(|c| {
            let (t, _) = template_layout(c, id)?;
            if t.builtin {
                return Err(StoreError::Forbidden(format!(
                    "{} is built in and keeps its name",
                    t.name
                )));
            }
            c.execute(
                "UPDATE templates SET name = ?2 WHERE id = ?1",
                params![t.id, name],
            )?;
            Ok(template_layout(c, &t.id.to_string())?.0)
        })
    }

    pub fn delete_template(&self, id: &str) -> Result<()> {
        self.with(|c| {
            let (t, _) = template_layout(c, id)?;
            if t.builtin {
                return Err(StoreError::Forbidden(format!(
                    "{} is built in and cannot be deleted",
                    t.name
                )));
            }
            c.execute("DELETE FROM templates WHERE id = ?1", [t.id])?;
            Ok(())
        })
    }

    /// The live layout of every claimed screen, each layout once: what the hub keeps data for
    /// (plan C5).
    pub fn screen_layouts(&self) -> Result<Vec<Layout>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT v.layout_json FROM layouts l JOIN versions v ON v.id = l.current_version_id
                 WHERE EXISTS (SELECT 1 FROM screens w WHERE w.layout_id = l.id) ORDER BY l.id",
            )?;
            let rows: Vec<String> = st
                .query_map([], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            rows.iter().map(|j| layout_from_json(j)).collect()
        })
    }

    /// A layout as it was at revision `rev`.
    pub fn layout_at_rev(&self, slug: &str, rev: u64) -> Result<Layout> {
        self.with(|c| {
            let json: String = c
                .query_row(
                    "SELECT v.layout_json FROM versions v JOIN layouts l ON l.id = v.layout_id
                     WHERE l.slug = ?1 AND v.rev = ?2",
                    params![slug, rev as i64],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| StoreError::NotFound(format!("there is no rev {rev} of {slug}")))?;
            layout_from_json(&json)
        })
    }

    /// The version of the same layout just before version `id`, and what it holds; `None` for a
    /// layout's first version.
    pub fn previous_version(&self, id: i64) -> Result<Option<(i64, Layout)>> {
        self.with(|c| {
            let (layout_id, rev): (i64, i64) = c
                .query_row(
                    "SELECT layout_id, rev FROM versions WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| StoreError::NotFound(format!("no version {id}")))?;
            let prev: Option<(i64, String)> = c
                .query_row(
                    "SELECT id, layout_json FROM versions WHERE layout_id = ?1 AND rev < ?2
                     ORDER BY rev DESC LIMIT 1",
                    params![layout_id, rev],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            prev.map(|(pid, j)| Ok((pid, layout_from_json(&j)?)))
                .transpose()
        })
    }
}

/// A summary the owner typed, kept to one line.
fn one_line(s: &str) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.chars().take(160).collect()
}

const SNAPSHOT_SELECT: &str =
    "SELECT s.id, s.name, s.version_id, l.slug, l.name, v.rev, s.created_at
    FROM snapshots s JOIN versions v ON v.id = s.version_id JOIN layouts l ON l.id = v.layout_id";

fn snapshot_row(r: &rusqlite::Row) -> rusqlite::Result<SnapshotItem> {
    Ok(SnapshotItem {
        id: r.get(0)?,
        name: r.get(1)?,
        version_id: r.get(2)?,
        layout: LayoutRef {
            slug: r.get(3)?,
            name: r.get(4)?,
        },
        rev: r.get::<_, i64>(5)? as u64,
        created_at: iso(r.get(6)?),
    })
}

fn snapshot_by_id(c: &Connection, id: i64) -> Result<SnapshotItem> {
    c.query_row(
        &format!("{SNAPSHOT_SELECT} WHERE s.id = ?1"),
        [id],
        snapshot_row,
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound(format!("no snapshot {id}")))
}

#[cfg(test)]
mod tests {
    use super::super::testing::store;
    use super::*;
    use vesper_types::{Poster, ThemeChoice};

    fn edited(f: impl FnOnce(&mut Layout)) -> Layout {
        let mut l = Layout::default();
        f(&mut l);
        l
    }

    #[test]
    fn save_writes_a_version_bumps_rev_and_says_what_changed() {
        let (s, _) = store();
        let l = edited(|l| l.theme = ThemeChoice::Night);
        let saved = s.save_layout("living-room", &l, 1, None).unwrap();
        assert_eq!((saved.rev, saved.applied_to), (2, 0));
        let info = s.layout("living-room").unwrap();
        assert_eq!((info.rev, &info.layout), (2, &l));
        let (v, vl) = s.version(saved.version_id).unwrap();
        assert_eq!((v.rev, v.summary.as_str()), (2, "Theme pinned to night"));
        assert_eq!(vl, l);
        // The owner's own words win, kept to one line.
        let l2 = edited(|l| l.theme = ThemeChoice::Day);
        let saved = s
            .save_layout("living-room", &l2, 2, Some("  Brighter\nfor guests "))
            .unwrap();
        assert_eq!(
            s.version(saved.version_id).unwrap().0.summary,
            "Brighter for guests"
        );
    }

    #[test]
    fn a_stale_base_rev_is_a_conflict_and_writes_nothing() {
        let (s, _) = store();
        s.save_layout(
            "living-room",
            &edited(|l| l.theme = ThemeChoice::Day),
            1,
            None,
        )
        .unwrap();
        let e = s
            .save_layout(
                "living-room",
                &edited(|l| l.theme = ThemeChoice::Night),
                1,
                None,
            )
            .unwrap_err();
        assert!(matches!(e, StoreError::Conflict(_)), "{e:?}");
        assert_eq!(s.layout("living-room").unwrap().rev, 2);
    }

    #[test]
    fn an_invalid_layout_is_rejected_with_its_key() {
        let (s, _) = store();
        let e = s
            .save_layout("living-room", &edited(|l| l.rotation[3].dwell = 2), 1, None)
            .unwrap_err();
        assert_eq!(
            e,
            StoreError::invalid(
                "layout.rotation[3].dwell",
                "must be between 8 and 60 seconds"
            )
        );
        let e = s
            .save_layout(
                "living-room",
                &edited(|l| l.rotation[1].colour = Some(Poster::Red)),
                1,
                None,
            )
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, .. } if key == "layout.rotation[1].colour"),
            "{e:?}"
        );
        assert_eq!(s.layout("living-room").unwrap().rev, 1);
    }

    #[test]
    fn saving_what_is_live_writes_no_version() {
        let (s, _) = store();
        let saved = s
            .save_layout("living-room", &Layout::default(), 1, None)
            .unwrap();
        assert_eq!(saved.rev, 1);
        assert_eq!(s.versions(&VersionFilter::default()).unwrap().1, 1);
    }

    #[test]
    fn restore_writes_a_new_version_with_the_old_content() {
        let (s, _) = store();
        let v1 = s.layout("living-room").unwrap().version_id;
        s.save_layout(
            "living-room",
            &edited(|l| l.theme = ThemeChoice::Night),
            1,
            None,
        )
        .unwrap();
        let r = s.restore(v1).unwrap();
        assert_eq!(r.rev, 3);
        assert_ne!(r.version_id, v1);
        assert_eq!(s.layout("living-room").unwrap().layout, Layout::default());
        assert_eq!(
            s.version(r.version_id).unwrap().0.summary,
            "Restored revision 1"
        );
        assert_eq!(
            s.versions(&VersionFilter::default()).unwrap().1,
            3,
            "nothing was lost"
        );
        assert!(matches!(s.restore(999), Err(StoreError::NotFound(_))));
    }

    #[test]
    fn a_snapshot_names_a_version_and_shows_in_history() {
        let (s, _) = store();
        let saved = s
            .save_layout(
                "living-room",
                &edited(|l| l.theme = ThemeChoice::Night),
                1,
                None,
            )
            .unwrap();
        let snap = s.snapshot(saved.version_id, "Ramadan").unwrap();
        assert_eq!(
            (snap.name.as_str(), snap.version_id, snap.rev),
            ("Ramadan", saved.version_id, 2)
        );
        let (items, total) = s
            .versions(&VersionFilter {
                snapshots_only: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(total, 1);
        assert_eq!(items[0].snapshot.as_deref(), Some("Ramadan"));
        let (items, _) = s
            .versions(&VersionFilter {
                q: Some("ramadan".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(items.len(), 1);
        s.save_layout("living-room", &Layout::default(), 2, None)
            .unwrap();
        let r = s.restore(saved.version_id).unwrap();
        assert_eq!(
            s.version(r.version_id).unwrap().0.summary,
            "Restored the snapshot Ramadan"
        );
        assert_eq!(s.rename_snapshot(snap.id, "Eid").unwrap().name, "Eid");
        s.delete_snapshot(snap.id).unwrap();
        assert!(s.snapshots(None).unwrap().is_empty());
        assert!(s.version(saved.version_id).is_ok(), "the version stays");
    }

    #[test]
    fn history_is_newest_first_and_filters_by_layout() {
        let (s, _) = store();
        s.create_layout("Kitchen", None).unwrap();
        s.save_layout(
            "living-room",
            &edited(|l| l.theme = ThemeChoice::Night),
            1,
            None,
        )
        .unwrap();
        let (all, total) = s.versions(&VersionFilter::default()).unwrap();
        assert_eq!(total, 3);
        assert_eq!(all[0].summary, "Theme pinned to night");
        let (k, _) = s
            .versions(&VersionFilter {
                layout: Some("kitchen".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].layout.slug, "kitchen");
        assert_eq!(k[0].summary, "Created from the template Vesper default");
    }

    #[test]
    fn the_builtin_template_cannot_be_renamed_or_deleted() {
        let (s, _) = store();
        assert!(matches!(
            s.rename_template("vesper-default", "Mine"),
            Err(StoreError::Forbidden(_))
        ));
        assert!(matches!(
            s.delete_template("vesper-default"),
            Err(StoreError::Forbidden(_))
        ));
        assert_eq!(s.templates().unwrap()[0].name, "Vesper default");
    }

    #[test]
    fn templates_are_copies_and_apply_writes_a_new_version() {
        let (s, _) = store();
        s.save_layout(
            "living-room",
            &edited(|l| l.theme = ThemeChoice::Night),
            1,
            None,
        )
        .unwrap();
        let t = s
            .create_template("Night screen", TemplateFrom::Layout("living-room".into()))
            .unwrap();
        assert_eq!(
            (t.id, t.slug.as_str(), t.builtin),
            (2, "night-screen", false)
        );
        assert_eq!(
            s.templates().unwrap()[0].slug,
            "vesper-default",
            "built-in first"
        );
        assert_eq!(
            s.template("2").unwrap().0.slug,
            "night-screen",
            "by number too"
        );
        // Later edits to the layout do not reach the template.
        s.save_layout("living-room", &Layout::default(), 2, None)
            .unwrap();
        assert_eq!(
            s.template("night-screen").unwrap().1.theme,
            ThemeChoice::Night
        );
        let saved = s.apply_template("night-screen", "living-room").unwrap();
        assert_eq!(saved.rev, 4);
        assert_eq!(
            s.layout("living-room").unwrap().layout.theme,
            ThemeChoice::Night
        );
        assert_eq!(
            s.version(saved.version_id).unwrap().0.summary,
            "Applied the template Night screen"
        );
        let t2 = s
            .create_template("Night screen", TemplateFrom::Version(saved.version_id))
            .unwrap();
        assert_eq!(t2.slug, "night-screen-2");
        assert_eq!(
            s.rename_template("night-screen", "Dark").unwrap().name,
            "Dark"
        );
        s.delete_template("night-screen").unwrap();
        assert!(matches!(
            s.template("night-screen"),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn new_layouts_start_from_a_template_a_layout_or_a_version() {
        let (s, _) = store();
        let night = edited(|l| l.theme = ThemeChoice::Night);
        let saved = s.save_layout("living-room", &night, 1, None).unwrap();
        let a = s.create_layout("Kitchen", None).unwrap();
        assert_eq!(
            (a.slug.as_str(), a.rev, &a.layout),
            ("kitchen", 1, &Layout::default())
        );
        let b = s
            .create_layout("Kitchen", Some(LayoutFrom::Layout("living-room".into())))
            .unwrap();
        assert_eq!((b.slug.as_str(), &b.layout), ("kitchen-2", &night));
        let c = s
            .create_layout("Desk", Some(LayoutFrom::Version(saved.version_id - 1)))
            .unwrap();
        assert_eq!(c.layout, Layout::default());
        let e = s
            .create_layout("X", Some(LayoutFrom::Template("nope".into())))
            .unwrap_err();
        assert!(matches!(&e, StoreError::Invalid { key, .. } if key == "from.template"));
        assert!(matches!(
            s.create_layout("  ", None),
            Err(StoreError::Invalid { .. })
        ));
    }

    #[test]
    fn slugs_stay_put_when_a_layout_is_renamed() {
        let (s, _) = store();
        let r = s.rename_layout("living-room", "Lounge").unwrap();
        assert_eq!(
            (r.slug.as_str(), r.name.as_str()),
            ("living-room", "Lounge")
        );
        let k = s.create_layout("Living room", None).unwrap();
        assert_eq!(k.slug, "living-room-2");
    }

    #[test]
    fn delete_is_refused_while_a_screen_uses_the_layout() {
        let (s, _) = store();
        s.create_layout("Spare", None).unwrap();
        crate::store::screens::tests::claimed(&s, "key-a", "Kitchen", "living-room");
        let e = s.delete_layout("living-room").unwrap_err();
        assert!(
            matches!(&e, StoreError::Conflict(m) if m.contains("Kitchen")),
            "{e:?}"
        );
        s.delete_layout("spare").unwrap();
        assert!(matches!(s.layout("spare"), Err(StoreError::NotFound(_))));
    }

    #[test]
    fn screen_layouts_are_the_live_layouts_of_claimed_screens_once_each() {
        let (s, _) = store();
        assert!(
            s.screen_layouts().unwrap().is_empty(),
            "no screen, no layout"
        );
        s.create_layout("Desk", None).unwrap();
        s.create_layout("Spare", None).unwrap();
        let desk = edited(|l| l.money = vec!["BTC-USD".into()]);
        s.save_layout("desk", &desk, 1, None).unwrap();
        crate::store::screens::tests::claimed(&s, "key-a", "Kitchen", "living-room");
        crate::store::screens::tests::claimed(&s, "key-b", "Hall", "living-room");
        crate::store::screens::tests::claimed(&s, "key-c", "Study", "desk");
        let all = s.screen_layouts().unwrap();
        assert_eq!(all.len(), 2, "living room once, desk once, spare never");
        assert!(all.contains(&Layout::default()) && all.contains(&desk));
    }

    #[test]
    fn a_layout_at_a_revision_and_the_version_before_one() {
        let (s, _) = store();
        let night = edited(|l| l.theme = ThemeChoice::Night);
        let saved = s.save_layout("living-room", &night, 1, None).unwrap();
        assert_eq!(
            s.layout_at_rev("living-room", 1).unwrap(),
            Layout::default()
        );
        assert_eq!(s.layout_at_rev("living-room", 2).unwrap(), night);
        assert!(matches!(
            s.layout_at_rev("living-room", 3),
            Err(StoreError::NotFound(_))
        ));
        assert!(matches!(
            s.layout_at_rev("nope", 1),
            Err(StoreError::NotFound(_))
        ));
        let (prev_id, prev) = s.previous_version(saved.version_id).unwrap().unwrap();
        assert_eq!((prev_id, prev), (saved.version_id - 1, Layout::default()));
        assert_eq!(s.previous_version(saved.version_id - 1).unwrap(), None);
        // Another layout's versions are never "before" this one.
        let desk = s.create_layout("Desk", None).unwrap();
        assert_eq!(s.previous_version(desk.version_id).unwrap(), None);
        assert!(matches!(
            s.previous_version(999),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn lists_search_by_name_and_count_the_screens() {
        let (s, _) = store();
        s.create_layout("Kitchen", None).unwrap();
        crate::store::screens::tests::claimed(&s, "key-a", "Fridge", "kitchen");
        let (items, total) = s.layouts(Some("kit"), None).unwrap();
        assert_eq!(total, 1);
        assert_eq!(items[0].screens, vec!["Fridge".to_string()]);
        assert_eq!(s.layouts(None, Some(2)).unwrap().0.len(), 0);
    }
}
