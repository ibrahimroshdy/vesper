//! Export and Import: every layout, snapshot and template as one YAML file. The nightly backup
//! writes the same file beside the database copy.
//!
//! Import merges by name: a layout with a known name gets a new version (when it differs), an
//! unknown one is created; templates likewise (the built-in one is left alone); a snapshot is
//! added unless its layout already has one by that name. Everything is validated before
//! anything is written, and it is written in one transaction.

use super::layouts::{insert_layout, layout_by_slug, write_version, BUILTIN_TEMPLATE};
use super::{clean_name, iso, layout_from_json, slugify, summarize, to_json, unique_slug};
use super::{Result, Store, StoreError};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use vesper_types::Layout;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    /// The file's own format version.
    pub vesper: u32,
    #[serde(default)]
    pub exported_at: String,
    #[serde(default)]
    pub layouts: Vec<ExportLayout>,
    #[serde(default)]
    pub snapshots: Vec<ExportSnapshot>,
    #[serde(default)]
    pub templates: Vec<ExportTemplate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportLayout {
    pub name: String,
    pub layout: Layout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportSnapshot {
    pub name: String,
    /// The name of the layout it belongs to.
    pub layout: String,
    pub content: Layout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportTemplate {
    pub name: String,
    #[serde(default)]
    pub builtin: bool,
    pub layout: Layout,
}

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// Layouts created or given a new version.
    pub layouts: usize,
    /// Snapshots added.
    pub snapshots: usize,
    /// Templates created or updated.
    pub templates: usize,
    pub layouts_created: usize,
    pub layouts_updated: usize,
    pub snapshots_added: usize,
    pub templates_created: usize,
    pub templates_updated: usize,
}

/// The full check (vesper-core's widget registry), its key under `key`.
fn checked(l: &Layout, key: &str) -> Result<()> {
    vesper_core::widgets::validate(l)
        .map_err(|e| StoreError::invalid(format!("{key}.{}", e.key), e.message))
}

impl Store {
    pub fn export(&self) -> Result<ExportFile> {
        let now = self.now();
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT l.name, v.layout_json FROM layouts l JOIN versions v ON v.id = l.current_version_id ORDER BY l.name COLLATE NOCASE",
            )?;
            let layouts = st
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?
                .into_iter()
                .map(|(name, j)| Ok(ExportLayout { name, layout: layout_from_json(&j)? }))
                .collect::<Result<Vec<_>>>()?;
            let mut st = c.prepare(
                "SELECT s.name, l.name, v.layout_json FROM snapshots s JOIN versions v ON v.id = s.version_id JOIN layouts l ON l.id = v.layout_id ORDER BY s.id",
            )?;
            let snapshots = st
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?
                .into_iter()
                .map(|(name, layout, j)| Ok(ExportSnapshot { name, layout, content: layout_from_json(&j)? }))
                .collect::<Result<Vec<_>>>()?;
            let mut st = c.prepare(
                "SELECT name, builtin, layout_json FROM templates ORDER BY builtin DESC, name COLLATE NOCASE",
            )?;
            let templates = st
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?
                .into_iter()
                .map(|(name, b, j)| Ok(ExportTemplate { name, builtin: b != 0, layout: layout_from_json(&j)? }))
                .collect::<Result<Vec<_>>>()?;
            Ok(ExportFile {
                vesper: 1,
                exported_at: iso(now),
                layouts,
                snapshots,
                templates,
            })
        })
    }

    pub fn export_yaml(&self) -> Result<String> {
        serde_yaml::to_string(&self.export()?)
            .map_err(|e| StoreError::Db(format!("cannot write the export: {e}")))
    }

    /// Merge an export file in (see the module docs).
    pub fn import_yaml(&self, text: &str) -> Result<ImportReport> {
        let file: ExportFile = serde_yaml::from_str(text)
            .map_err(|e| StoreError::invalid("file", format!("not a Vesper export: {e}")))?;
        if file.vesper != 1 {
            return Err(StoreError::invalid(
                "vesper",
                format!("this hub reads format 1, the file is {}", file.vesper),
            ));
        }
        // Everything is checked before anything is written.
        for (i, l) in file.layouts.iter().enumerate() {
            clean_name(&l.name, &format!("layouts[{i}].name"))?;
            checked(&l.layout, &format!("layouts[{i}].layout"))?;
        }
        for (i, s) in file.snapshots.iter().enumerate() {
            clean_name(&s.name, &format!("snapshots[{i}].name"))?;
            checked(&s.content, &format!("snapshots[{i}].content"))?;
        }
        for (i, t) in file.templates.iter().enumerate() {
            clean_name(&t.name, &format!("templates[{i}].name"))?;
            checked(&t.layout, &format!("templates[{i}].layout"))?;
        }
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let mut rep = ImportReport::default();
            let slug_of = |tx: &rusqlite::Transaction, name: &str| -> Result<Option<String>> {
                Ok(tx
                    .query_row("SELECT slug FROM layouts WHERE name = ?1", [name.trim()], |r| r.get(0))
                    .optional()?)
            };
            for l in &file.layouts {
                let name = l.name.trim();
                match slug_of(&tx, name)? {
                    Some(slug) => {
                        let cur = layout_by_slug(&tx, &slug)?;
                        if cur.layout != l.layout {
                            let line = format!("Imported: {}", summarize(&cur.layout, &l.layout));
                            write_version(&tx, cur.id, &l.layout, &line, now)?;
                            rep.layouts_updated += 1;
                        }
                    }
                    None => {
                        insert_layout(&tx, name, &l.layout, "Imported", now)?;
                        rep.layouts_created += 1;
                    }
                }
            }
            for (i, s) in file.snapshots.iter().enumerate() {
                let slug = slug_of(&tx, &s.layout)?.ok_or_else(|| {
                    StoreError::invalid(format!("snapshots[{i}].layout"), format!("no layout called {}", s.layout))
                })?;
                let cur = layout_by_slug(&tx, &slug)?;
                let exists = tx
                    .query_row(
                        "SELECT 1 FROM snapshots s JOIN versions v ON v.id = s.version_id WHERE v.layout_id = ?1 AND s.name = ?2",
                        params![cur.id, s.name.trim()],
                        |r| r.get::<_, i64>(0),
                    )
                    .optional()?
                    .is_some();
                if exists {
                    continue;
                }
                // Kept in History beside the live version, without becoming live.
                tx.execute(
                    "INSERT INTO versions (layout_id, rev, layout_json, summary, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![cur.id, cur.rev as i64, to_json(&s.content), format!("Imported snapshot {}", s.name.trim()), now],
                )?;
                let vid = tx.last_insert_rowid();
                tx.execute(
                    "INSERT INTO snapshots (version_id, name, created_at) VALUES (?1, ?2, ?3)",
                    params![vid, s.name.trim(), now],
                )?;
                rep.snapshots_added += 1;
            }
            for t in &file.templates {
                let name = t.name.trim();
                let row: Option<(String, i64)> = tx
                    .query_row("SELECT slug, builtin FROM templates WHERE name = ?1", [name], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                match row {
                    Some((slug, b)) if b != 0 || slug == BUILTIN_TEMPLATE => {}
                    Some((slug, _)) => {
                        if tx.execute(
                            "UPDATE templates SET layout_json = ?2 WHERE slug = ?1 AND layout_json != ?2",
                            params![slug, to_json(&t.layout)],
                        )? > 0
                        {
                            rep.templates_updated += 1;
                        }
                    }
                    None if t.builtin => {}
                    None => {
                        let slug = unique_slug(&tx, "templates", &slugify(name, "template"))?;
                        tx.execute(
                            "INSERT INTO templates (slug, name, layout_json, builtin, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
                            params![slug, name, to_json(&t.layout), now],
                        )?;
                        rep.templates_created += 1;
                    }
                }
            }
            tx.commit()?;
            rep.layouts = rep.layouts_created + rep.layouts_updated;
            rep.snapshots = rep.snapshots_added;
            rep.templates = rep.templates_created + rep.templates_updated;
            Ok(rep)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::store;
    use super::super::{TemplateFrom, VersionFilter};
    use super::*;
    use vesper_types::ThemeChoice;

    #[test]
    fn an_export_imports_into_an_empty_hub_as_the_same_state() {
        let (a, _) = store();
        let night = Layout {
            theme: ThemeChoice::Night,
            ..Layout::default()
        };
        let saved = a.save_layout("living-room", &night, 1, None).unwrap();
        a.snapshot(saved.version_id, "Ramadan").unwrap();
        a.create_template("Night wall", TemplateFrom::Layout("living-room".into()))
            .unwrap();
        a.create_layout("Desk", None).unwrap();
        let yaml = a.export_yaml().unwrap();
        assert!(yaml.contains("vesper: 1") && yaml.contains("name: Living room"));

        let b = Store::open_memory().unwrap();
        let rep = b.import_yaml(&yaml).unwrap();
        assert_eq!(
            rep,
            ImportReport {
                layouts: 2,
                snapshots: 1,
                templates: 1,
                layouts_created: 2,
                snapshots_added: 1,
                templates_created: 1,
                ..Default::default()
            }
        );
        assert_eq!(b.layout("living-room").unwrap().layout, night);
        assert_eq!(b.snapshots(None).unwrap()[0].name, "Ramadan");
        assert_eq!(
            b.template("night-wall").unwrap().1.theme,
            ThemeChoice::Night
        );
        // The same file again changes nothing.
        assert_eq!(b.import_yaml(&yaml).unwrap(), ImportReport::default());
    }

    #[test]
    fn import_merges_by_name_with_a_new_version() {
        let (s, _) = store();
        let mut file = s.export().unwrap();
        file.layouts[0].layout.theme = ThemeChoice::Day;
        let rep = s
            .import_yaml(&serde_yaml::to_string(&file).unwrap())
            .unwrap();
        assert_eq!(rep.layouts_updated, 1);
        let info = s.layout("living-room").unwrap();
        assert_eq!((info.rev, info.layout.theme), (2, ThemeChoice::Day));
        let (v, _) = s.versions(&VersionFilter::default()).unwrap();
        assert_eq!(v[0].summary, "Imported: Theme pinned to day");
    }

    #[test]
    fn an_invalid_file_writes_nothing_and_names_the_key() {
        let (s, _) = store();
        let mut file = s.export().unwrap();
        file.layouts.push(ExportLayout {
            name: "New".into(),
            layout: Layout::default(),
        });
        let mut bad = Layout::default();
        bad.rotation[2].dwell = 1;
        file.templates.push(ExportTemplate {
            name: "Bad".into(),
            builtin: false,
            layout: bad,
        });
        let e = s
            .import_yaml(&serde_yaml::to_string(&file).unwrap())
            .unwrap_err();
        assert_eq!(
            e,
            StoreError::invalid(
                "templates[1].layout.rotation[2].dwell",
                "must be between 8 and 60 seconds"
            )
        );
        assert_eq!(s.layouts(None, None).unwrap().1, 1, "nothing written");
        assert!(matches!(
            s.import_yaml("not: [yaml"),
            Err(StoreError::Invalid { .. })
        ));
    }
}
