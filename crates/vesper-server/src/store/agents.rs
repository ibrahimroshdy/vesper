//! Agent keys: made in the panel (or by `vesper key add`), shown once, kept as their hash.

use super::sessions::TOUCH_SECS;
use super::{clean_name, iso, Result, Store, StoreError};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

/// At most this many keys at once: one per agent, not one per question.
pub const MAX_AGENT_KEYS: i64 = 20;

/// A key as the panel lists it. The key itself is not kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentKey {
    pub id: i64,
    pub name: String,
    /// False: it may look at everything an agent may, and change nothing.
    pub can_change: bool,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

/// Who a key belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub can_change: bool,
}

impl Store {
    pub fn add_agent_key(&self, name: &str, can_change: bool, key_hash: &str) -> Result<AgentKey> {
        let name = clean_name(name, "name")?;
        let now = self.now();
        self.with(|c| {
            let n: i64 = c.query_row("SELECT count(*) FROM agent_keys", [], |r| r.get(0))?;
            if n >= MAX_AGENT_KEYS {
                return Err(StoreError::TooMany(format!(
                    "at most {MAX_AGENT_KEYS} agent keys; remove one first"
                )));
            }
            c.execute(
                "INSERT INTO agent_keys (name, key_hash, can_change, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![name, key_hash, can_change, now],
            )?;
            Ok(AgentKey {
                id: c.last_insert_rowid(),
                name,
                can_change,
                created_at: iso(now),
                last_used_at: None,
            })
        })
    }

    /// Every key, the newest first.
    pub fn agent_keys(&self) -> Result<Vec<AgentKey>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT id, name, can_change, created_at, last_used_at FROM agent_keys ORDER BY id DESC",
            )?;
            let out = st
                .query_map([], |r| {
                    Ok(AgentKey {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        can_change: r.get(2)?,
                        created_at: iso(r.get(3)?),
                        last_used_at: r.get::<_, Option<i64>>(4)?.map(iso),
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
            Ok(out)
        })
    }

    /// The agent stops working with its next request.
    pub fn remove_agent_key(&self, id: i64) -> Result<()> {
        self.with(|c| {
            if c.execute("DELETE FROM agent_keys WHERE id = ?1", [id])? == 0 {
                return Err(StoreError::NotFound(format!("no agent key {id}")));
            }
            Ok(())
        })
    }

    /// Whose key this is, noting its use at most once a minute.
    pub fn agent(&self, key_hash: &str) -> Result<Option<Agent>> {
        let now = self.now();
        self.with(|c| {
            let row: Option<(i64, Agent, Option<i64>)> = c
                .query_row(
                    "SELECT id, name, can_change, last_used_at FROM agent_keys WHERE key_hash = ?1",
                    [key_hash],
                    |r| {
                        Ok((
                            r.get(0)?,
                            Agent {
                                name: r.get(1)?,
                                can_change: r.get(2)?,
                            },
                            r.get(3)?,
                        ))
                    },
                )
                .optional()?;
            let Some((id, agent, used)) = row else {
                return Ok(None);
            };
            if used.is_none_or(|u| now - u >= TOUCH_SECS) {
                c.execute(
                    "UPDATE agent_keys SET last_used_at = ?2 WHERE id = ?1",
                    params![id, now],
                )?;
            }
            Ok(Some(agent))
        })
    }

    /// Say in History that an agent made this version.
    pub fn sign_version(&self, id: i64, agent: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE versions SET agent = ?2 WHERE id = ?1",
                params![id, agent],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::VersionFilter;
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::Arc;
    use vesper_types::Layout;

    fn store() -> (Store, Arc<AtomicI64>) {
        let clock = Arc::new(AtomicI64::new(1_800_000_000));
        let c = clock.clone();
        let s = Store::open_memory()
            .unwrap()
            .with_clock(Arc::new(move || c.load(Ordering::SeqCst)));
        s.seed(&Layout::default()).unwrap();
        (s, clock)
    }

    #[test]
    fn a_key_names_its_agent_until_it_is_removed() {
        let (s, clock) = store();
        let k = s.add_agent_key(" Desk agent ", false, "h1").unwrap();
        assert_eq!((k.name.as_str(), k.can_change), ("Desk agent", false));
        assert_eq!(k.last_used_at, None);
        let a = s.agent("h1").unwrap().unwrap();
        assert_eq!((a.name.as_str(), a.can_change), ("Desk agent", false));
        let used = s.agent_keys().unwrap()[0].last_used_at.clone();
        assert!(used.is_some());
        clock.fetch_add(TOUCH_SECS - 1, Ordering::SeqCst);
        s.agent("h1").unwrap();
        assert_eq!(s.agent_keys().unwrap()[0].last_used_at, used);
        clock.fetch_add(1, Ordering::SeqCst);
        s.agent("h1").unwrap();
        assert_ne!(s.agent_keys().unwrap()[0].last_used_at, used);

        assert_eq!(s.agent("h2").unwrap(), None);
        s.remove_agent_key(k.id).unwrap();
        assert_eq!(s.agent("h1").unwrap(), None);
        assert!(matches!(
            s.remove_agent_key(k.id),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn a_key_needs_a_name_and_there_is_an_end_to_them() {
        let (s, _) = store();
        assert!(matches!(
            s.add_agent_key("  ", true, "h"),
            Err(StoreError::Invalid { .. })
        ));
        for i in 0..MAX_AGENT_KEYS {
            s.add_agent_key("Agent", true, &format!("h{i}")).unwrap();
        }
        assert!(matches!(
            s.add_agent_key("Agent", true, "one more"),
            Err(StoreError::TooMany(_))
        ));
    }

    #[test]
    fn history_says_which_agent_made_a_change() {
        let (s, _) = store();
        let v = s.layout("living-room").unwrap().version_id;
        let all = |s: &Store| s.versions(&VersionFilter::default()).unwrap().0;
        assert_eq!(all(&s)[0].agent, None);
        s.sign_version(v, "Desk agent").unwrap();
        assert_eq!(all(&s)[0].agent.as_deref(), Some("Desk agent"));
    }
}
