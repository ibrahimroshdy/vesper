//! Owner sessions (the token's hash only) and the login throttle.

use super::{iso, Result, Store, StoreError};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// A session lasts this long from sign-in, like its cookie.
pub const SESSION_SECS: i64 = 30 * 24 * 3600;
/// `last_seen_at` is written at most this often.
pub const TOUCH_SECS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionItem {
    pub id: i64,
    pub created_at: String,
    pub last_seen_at: String,
    pub user_agent: String,
    /// The session making this request.
    pub current: bool,
}

impl Store {
    /// The hash of the password chosen in the panel, if one was.
    pub fn password(&self) -> Result<Option<String>> {
        self.with(|c| {
            Ok(c.query_row("SELECT hash FROM password", [], |r| r.get(0))
                .optional()?)
        })
    }

    /// Keep the first password; false when there is one already.
    pub fn first_password(&self, hash: &str) -> Result<bool> {
        let now = self.now();
        self.with(|c| {
            let sql = "INSERT OR IGNORE INTO password (id, hash, set_at) VALUES (1, ?1, ?2)";
            Ok(c.execute(sql, params![hash, now])? == 1)
        })
    }

    /// A new password in the old one's place; every session ends.
    pub fn replace_password(&self, hash: &str) -> Result<()> {
        let now = self.now();
        self.with(|c| {
            let sql = "INSERT OR REPLACE INTO password (id, hash, set_at) VALUES (1, ?1, ?2)";
            c.execute(sql, params![hash, now])?;
            c.execute("DELETE FROM sessions", [])?;
            Ok(())
        })
    }

    pub fn create_session(&self, token_hash: &str, user_agent: &str) -> Result<i64> {
        let now = self.now();
        let ua: String = user_agent.chars().take(200).collect();
        self.with(|c| {
            c.execute(
                "INSERT INTO sessions (token_hash, created_at, last_seen_at, user_agent) VALUES (?1, ?2, ?2, ?3)",
                params![token_hash, now, ua],
            )?;
            Ok(c.last_insert_rowid())
        })
    }

    /// The live session for a token hash, refreshing its `last_seen_at` at most once a minute.
    /// Expired sessions are deleted on the way.
    pub fn session(&self, token_hash: &str) -> Result<Option<i64>> {
        let now = self.now();
        self.with(|c| {
            c.execute(
                "DELETE FROM sessions WHERE created_at < ?1",
                [now - SESSION_SECS],
            )?;
            let row: Option<(i64, i64)> = c
                .query_row(
                    "SELECT id, last_seen_at FROM sessions WHERE token_hash = ?1",
                    [token_hash],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((id, seen)) = row {
                if now - seen >= TOUCH_SECS {
                    c.execute(
                        "UPDATE sessions SET last_seen_at = ?2 WHERE id = ?1",
                        params![id, now],
                    )?;
                }
            }
            Ok(row.map(|r| r.0))
        })
    }

    /// Every live session, most recently used first.
    pub fn sessions(&self, current: i64) -> Result<Vec<SessionItem>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT id, created_at, last_seen_at, user_agent FROM sessions ORDER BY last_seen_at DESC, id DESC",
            )?;
            let out = st
                .query_map([], |r| {
                    let id: i64 = r.get(0)?;
                    Ok(SessionItem {
                        id,
                        created_at: iso(r.get(1)?),
                        last_seen_at: iso(r.get(2)?),
                        user_agent: r.get(3)?,
                        current: id == current,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
            Ok(out)
        })
    }

    pub fn delete_session(&self, id: i64) -> Result<()> {
        self.with(|c| {
            if c.execute("DELETE FROM sessions WHERE id = ?1", [id])? == 0 {
                return Err(StoreError::NotFound(format!("no session {id}")));
            }
            Ok(())
        })
    }
}

/// Sign-in attempts per client in the last minute, right ones taken back off. In memory: a restart forgets it, which costs
/// an attacker a restart they cannot cause.
pub struct Throttle {
    per_client: usize,
    overall: usize,
    window: i64,
    seen: Mutex<HashMap<String, VecDeque<i64>>>,
}

impl Default for Throttle {
    fn default() -> Self {
        Self::new(5, 30, 60)
    }
}

impl Throttle {
    /// At most `per_client` failures per client and `overall` across all clients in `window`
    /// seconds. The overall cap holds even if a client lies about its address.
    pub fn new(per_client: usize, overall: usize, window: i64) -> Self {
        Self {
            per_client,
            overall,
            window,
            seen: Mutex::new(HashMap::new()),
        }
    }

    fn prune(&self, m: &mut HashMap<String, VecDeque<i64>>, now: i64) {
        for q in m.values_mut() {
            while q.front().is_some_and(|t| now - t >= self.window) {
                q.pop_front();
            }
        }
        m.retain(|_, q| !q.is_empty());
    }

    /// Count an attempt by `client` now, before its password is checked, so requests sent all
    /// at once meet the same limit as requests sent one after another. False, counting nothing,
    /// when the client or the hub is already at its limit.
    pub fn attempt(&self, client: &str, now: i64) -> bool {
        let mut m = self.seen.lock().unwrap();
        self.prune(&mut m, now);
        let total: usize = m.values().map(VecDeque::len).sum();
        if m.get(client).map_or(0, VecDeque::len) >= self.per_client || total >= self.overall {
            return false;
        }
        m.entry(client.to_owned()).or_default().push_back(now);
        true
    }

    /// The password was right: the attempt `client` made at `at` does not count against it.
    pub fn succeeded(&self, client: &str, at: i64) {
        let mut m = self.seen.lock().unwrap();
        if let Some(q) = m.get_mut(client) {
            if let Some(i) = q.iter().rposition(|t| *t == at) {
                q.remove(i);
            }
            if q.is_empty() {
                m.remove(client);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::store;
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn a_session_is_found_by_its_hash_and_touched_once_a_minute() {
        let (s, t) = store();
        let id = s.create_session("h1", "Safari").unwrap();
        assert_eq!(s.session("h1").unwrap(), Some(id));
        assert_eq!(s.session("nope").unwrap(), None);
        t.fetch_add(30, Ordering::SeqCst);
        s.session("h1").unwrap();
        assert_eq!(
            s.sessions(id).unwrap()[0].last_seen_at,
            "2027-01-15T08:00:00Z"
        );
        t.fetch_add(31, Ordering::SeqCst);
        s.session("h1").unwrap();
        let list = s.sessions(id).unwrap();
        assert_eq!(list[0].last_seen_at, "2027-01-15T08:01:01Z");
        assert!(list[0].current);
        assert_eq!(list[0].user_agent, "Safari");
    }

    #[test]
    fn sessions_expire_after_thirty_days_and_can_be_revoked() {
        let (s, t) = store();
        let a = s.create_session("a", "").unwrap();
        let b = s.create_session("b", "").unwrap();
        s.delete_session(b).unwrap();
        assert_eq!(s.session("b").unwrap(), None);
        assert!(matches!(s.delete_session(b), Err(StoreError::NotFound(_))));
        t.fetch_add(SESSION_SECS + 1, Ordering::SeqCst);
        assert_eq!(s.session("a").unwrap(), None);
        assert!(s.sessions(a).unwrap().is_empty());
    }

    #[test]
    fn five_attempts_a_minute_per_client_then_wait() {
        let th = Throttle::default();
        for i in 0..5 {
            assert!(th.attempt("1.2.3.4", 100 + i));
        }
        assert!(!th.attempt("1.2.3.4", 110));
        assert!(th.attempt("5.6.7.8", 110), "others are not locked out");
        assert!(th.attempt("1.2.3.4", 161), "a minute later");
    }

    #[test]
    fn a_right_password_takes_its_attempt_back() {
        let th = Throttle::default();
        for i in 0..4 {
            assert!(th.attempt("1.2.3.4", 100 + i));
        }
        assert!(th.attempt("1.2.3.4", 104));
        th.succeeded("1.2.3.4", 104);
        assert!(
            th.attempt("1.2.3.4", 105),
            "four wrong ones so far, not five"
        );
        assert!(!th.attempt("1.2.3.4", 106));
    }

    #[test]
    fn the_overall_cap_holds_whatever_address_is_claimed() {
        let th = Throttle::new(5, 3, 60);
        for i in 0..3 {
            assert!(th.attempt(&format!("10.0.0.{i}"), 0));
        }
        assert!(!th.attempt("10.0.0.99", 1));
    }
}
