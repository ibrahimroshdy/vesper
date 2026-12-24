//! Messages (decisions W23 to W27): a short notice sent to some screens or every screen for a while,
//! by the signed-in owner or by an automation holding the hub's message token.
//!
//! A screen gets the messages meant for it with its data, every poll, as the `messages` widget; it
//! draws the newest over its pages and lets each go on its own clock. While messages are up
//! the screen's rotation stands still (W24): each screen keeps `held_secs`, the time it has stood
//! still under messages, counted up to `held_through`, so the rotation resumes exactly where it
//! stopped. Overlapping messages hold it once: their times are merged into runs.
//!
//! The table holds the messages up and nothing more for long (W27). As soon as any message has
//! ended (its time, the cap or an end), `settle` counts every screen up to now, the run still up
//! included, remembering when that run began (`held_since`), and deletes every ended message. So
//! a run that never ends (a 12-hour message sent every minute) keeps at most the 20 up, and what
//! `settle` reads is bounded by them, never by history. `MESSAGE_ROWS_MAX` is a ceiling under it.

use super::{iso, Result, Store, StoreError};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::BTreeSet;
use vesper_types::{
    MessageItem, MessagesPayload, WidgetData, MESSAGE_ACTIVE_MAX, MESSAGE_SECS_MAX,
    MESSAGE_SECS_MIN, MESSAGE_TEXT_MAX, MESSAGE_TITLE_MAX,
};

/// The most message rows the table ever holds (W27). Ended messages are deleted as soon as they
/// are counted, so there are at most `MESSAGE_ACTIVE_MAX` and those that ended this second; this
/// is a ceiling under that, the oldest-ending rows going first.
pub const MESSAGE_ROWS_MAX: i64 = 200;

/// Who sent a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Sender {
    /// The signed-in owner, from the panel (or anything holding the panel's session).
    Panel,
    /// An automation with `VESPER_MESSAGE_TOKEN`.
    Token,
}

impl Sender {
    pub fn as_str(self) -> &'static str {
        match self {
            Sender::Panel => "panel",
            Sender::Token => "token",
        }
    }

    fn parse(s: &str) -> Sender {
        if s == "token" {
            Sender::Token
        } else {
            Sender::Panel
        }
    }
}

/// One screen a message names: by slug, by name (any case) or by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Name(String),
    Id(i64),
}

/// A message to send, already checked by [`check_message`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    pub text: String,
    pub title: Option<String>,
    /// `None` or empty: every screen.
    pub screens: Option<Vec<Target>>,
    pub secs: u64,
    pub sender: Sender,
}

/// A screen a message is shown on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MessageScreen {
    pub slug: String,
    pub name: String,
}

/// A message as the API lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageInfo {
    pub id: i64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Shown on every screen (one claimed while it is up too).
    pub every_screen: bool,
    /// The screens it names, by name; empty when it is for every screen.
    pub screens: Vec<MessageScreen>,
    pub sender: Sender,
    pub since: String,
    pub until: String,
    /// Messages ended to make room for this one (only in the answer to sending it): at most
    /// `MESSAGE_ACTIVE_MAX` are up at once, and the oldest goes first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ended: Vec<i64>,
}

/// How long a screen's rotation has stood still under messages, for the panel's countdown (which
/// works the screen's page out from the clock, as the screen does): the seconds held under
/// messages that have ended, and the run of messages up now, from its start to when its last
/// message ends.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hold {
    pub secs: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}

/// Plain text as the screen draws it: trimmed, every run of spaces, tabs and line breaks one space.
fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A character as an error names it: itself, or its code point when it cannot be seen.
fn named(c: char) -> String {
    if c.is_control() || c.is_whitespace() || vesper_core::font::invisible(c) {
        format!("U+{:04X}", c as u32)
    } else {
        c.to_string()
    }
}

/// The characters of `s` the screen cannot draw, for an error: "it cannot draw 🚪 or ✓".
fn undrawable(key: &str, s: &str, what: &str) -> Result<()> {
    let missing = vesper_core::font::missing(s);
    if missing.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = missing.into_iter().map(named).collect();
    let list = match names.len() {
        1 => names[0].clone(),
        n => format!("{} or {}", names[..n - 1].join(", "), names[n - 1]),
    };
    Err(StoreError::invalid(
        key,
        format!(
            "the screen's font cannot draw {list} in {what}: it has Western European letters, digits \
             and punctuation"
        ),
    ))
}

/// Check a message as sent: text required, at most `MESSAGE_TEXT_MAX` characters once trimmed
/// and its spaces squeezed, only characters the screen draws; a title of at most
/// `MESSAGE_TITLE_MAX` (empty is none) whose capitals the screen draws too; seconds from
/// `MESSAGE_SECS_MIN` to `MESSAGE_SECS_MAX` (60 when not given). The error names the field.
pub fn check_message(
    text: &str,
    title: Option<&str>,
    secs: Option<u64>,
) -> Result<(String, Option<String>, u64)> {
    let text = squeeze(text);
    if text.is_empty() {
        return Err(StoreError::invalid("text", "write the message"));
    }
    let n = text.chars().count();
    if n > MESSAGE_TEXT_MAX {
        return Err(StoreError::invalid(
            "text",
            format!("at most {MESSAGE_TEXT_MAX} characters; this is {n}"),
        ));
    }
    undrawable("text", &text, "the text")?;
    let title = title.map(squeeze).filter(|t| !t.is_empty());
    if let Some(t) = &title {
        let n = t.chars().count();
        if n > MESSAGE_TITLE_MAX {
            return Err(StoreError::invalid(
                "title",
                format!("at most {MESSAGE_TITLE_MAX} characters; this is {n}"),
            ));
        }
        undrawable("title", t, "the title")?;
        // The screen draws the title in capitals.
        undrawable("title", &t.to_uppercase(), "the title's capitals")?;
    }
    let secs = secs.unwrap_or(vesper_types::MESSAGE_SECS_DEFAULT);
    if !(MESSAGE_SECS_MIN..=MESSAGE_SECS_MAX).contains(&secs) {
        return Err(StoreError::invalid(
            "seconds",
            format!("from {MESSAGE_SECS_MIN} seconds to 12 hours ({MESSAGE_SECS_MAX})"),
        ));
    }
    Ok((text, title, secs))
}

/// A screen's message times that end after `through`, each from no earlier than `through`, by
/// start: `[start, end)` in unix seconds.
fn intervals(c: &Connection, screen: i64, through: i64) -> Result<Vec<(i64, i64)>> {
    let mut st = c.prepare_cached(
        "SELECT m.created_at, m.until FROM messages m
         WHERE m.until > ?2 AND (m.every_screen = 1 OR EXISTS (
             SELECT 1 FROM message_screens mw WHERE mw.message_id = m.id AND mw.screen_id = ?1))
         ORDER BY m.created_at, m.id",
    )?;
    let rows = st.query_map(params![screen, through], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
    })?;
    let mut out = Vec::new();
    for r in rows {
        let (a, b) = r?;
        let a = a.max(through);
        if b > a {
            out.push((a, b));
        }
    }
    out.sort_unstable();
    Ok(out)
}

/// The run of messages up on a screen now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    /// When it began (the first of its messages came).
    since: i64,
    /// Where its part not yet in `Fold::secs` starts: `since`, or `held_through` when `settle`
    /// has counted it that far.
    from: i64,
    /// When it ends: the last of its messages goes.
    until: i64,
}

/// A screen's hold worked out at `now`: the seconds counted up to `through` (runs that have ended,
/// and the run up now from `since` to `from`), and the run up now, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fold {
    secs: i64,
    through: i64,
    run: Option<Run>,
}

impl Fold {
    /// Seconds held before the run up now, as the screen's sum wants them (`heldSecs`).
    fn before_run(&self) -> i64 {
        self.secs - self.run.map_or(0, |r| r.from - r.since)
    }
}

/// Merge `iv` (sorted by start, none before `through`) into runs; count the runs that have ended
/// by `now`. `since` is when the run going on at `through` began, when `settle` counted part of it.
fn fold(iv: &[(i64, i64)], secs: i64, through: i64, since: Option<i64>, now: i64) -> Fold {
    let mut f = Fold {
        secs,
        through,
        run: None,
    };
    let mut runs: Vec<(i64, i64)> = Vec::new();
    for &(a, b) in iv {
        match runs.last_mut() {
            Some(r) if a <= r.1 => r.1 = r.1.max(b),
            _ => runs.push((a, b)),
        }
    }
    for (a, b) in runs {
        if b <= now {
            f.secs += b - a;
            f.through = f.through.max(b);
        } else if a <= now {
            // A run that goes on from where the count stopped began when that count says.
            let began = match since {
                Some(s) if a == through => s,
                _ => a,
            };
            f.run = Some(Run {
                since: began,
                from: a,
                until: b,
            });
        }
    }
    f
}

fn held(c: &Connection, screen: i64) -> Result<(i64, i64, Option<i64>)> {
    Ok(c.query_row(
        "SELECT held_secs, held_through, held_since FROM screens WHERE id = ?1",
        [screen],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?)
}

fn fold_of(c: &Connection, screen: i64, now: i64) -> Result<Fold> {
    let (secs, through, since) = held(c, screen)?;
    Ok(fold(
        &intervals(c, screen, through)?,
        secs,
        through,
        since,
        now,
    ))
}

/// A screen's hold at `now` (the panel's countdown).
pub(crate) fn hold_of(c: &Connection, screen: i64, now: i64) -> Result<Hold> {
    let f = fold_of(c, screen, now)?;
    Ok(Hold {
        secs: f.before_run(),
        since: f.run.map(|r| iso(r.since)),
        until: f.run.map(|r| iso(r.until)),
    })
}

/// When any message has ended: count every screen's hold up to `now` (the run up now too, from
/// where it was counted to, remembering when it began), then delete every ended message, and
/// any row past `MESSAGE_ROWS_MAX`. With nothing ended a poll costs one indexed count and two
/// deletes that find nothing; otherwise it reads the messages up and the ones that just ended,
/// never older ones, since those are gone.
fn settle(c: &Connection, now: i64) -> Result<()> {
    let ended: i64 = c.query_row(
        "SELECT COUNT(*) FROM messages WHERE until <= ?1",
        [now],
        |r| r.get(0),
    )?;
    if ended > 0 {
        let screens: Vec<i64> = {
            let mut st = c.prepare_cached("SELECT id FROM screens")?;
            let rows = st.query_map([], |r| r.get(0))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        for w in screens {
            let (secs, through, since) = held(c, w)?;
            let f = fold(&intervals(c, w, through)?, secs, through, since, now);
            let (secs2, through2, since2) = match f.run {
                Some(r) => (f.secs + (now - r.from), now, Some(r.since)),
                None => (f.secs, f.through, None),
            };
            if (secs2, through2, since2) != (secs, through, since) {
                c.execute(
                    "UPDATE screens SET held_secs = ?2, held_through = ?3, held_since = ?4 WHERE id = ?1",
                    params![w, secs2, through2, since2],
                )?;
            }
        }
        // Every screen has counted every ended message: none is needed again.
        c.execute("DELETE FROM messages WHERE until <= ?1", [now])?;
    }
    c.execute(
        "DELETE FROM messages WHERE every_screen = 0 AND NOT EXISTS (
             SELECT 1 FROM message_screens mw WHERE mw.message_id = messages.id)",
        [],
    )?;
    c.execute(
        "DELETE FROM messages WHERE id IN (
             SELECT id FROM messages ORDER BY until DESC, id DESC LIMIT -1 OFFSET ?1)",
        [MESSAGE_ROWS_MAX],
    )?;
    Ok(())
}

/// The screens a slug, name or id names: names are not unique, so a name is every screen called that.
fn screens_of(c: &Connection, t: &Target) -> Result<Vec<i64>> {
    let of = |sql: &str, p: &dyn rusqlite::ToSql| -> Result<Vec<i64>> {
        let mut st = c.prepare_cached(sql)?;
        let rows = st.query_map([p], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    match t {
        Target::Id(id) => of("SELECT id FROM screens WHERE id = ?1", id),
        Target::Name(n) => {
            let n = n.trim();
            let slug = of("SELECT id FROM screens WHERE slug = ?1", &n)?;
            if !slug.is_empty() {
                return Ok(slug);
            }
            of("SELECT id FROM screens WHERE name = ?1 COLLATE NOCASE", &n)
        }
    }
}

const INFO_SELECT: &str =
    "SELECT id, text, title, every_screen, sender, created_at, until FROM messages";

fn info_row(c: &Connection, r: &rusqlite::Row) -> rusqlite::Result<MessageInfo> {
    let id: i64 = r.get(0)?;
    let every: bool = r.get::<_, i64>(3)? != 0;
    let screens = if every {
        Vec::new()
    } else {
        let mut st = c.prepare_cached(
            "SELECT w.slug, w.name FROM message_screens mw JOIN screens w ON w.id = mw.screen_id
             WHERE mw.message_id = ?1 ORDER BY w.name COLLATE NOCASE",
        )?;
        let rows = st.query_map([id], |r| {
            Ok(MessageScreen {
                slug: r.get(0)?,
                name: r.get(1)?,
            })
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    Ok(MessageInfo {
        id,
        text: r.get(1)?,
        title: r.get(2)?,
        every_screen: every,
        screens,
        sender: Sender::parse(&r.get::<_, String>(4)?),
        since: iso(r.get(5)?),
        until: iso(r.get(6)?),
        ended: Vec::new(),
    })
}

fn active(c: &Connection, now: i64) -> Result<Vec<MessageInfo>> {
    let mut st = c.prepare(&format!(
        "{INFO_SELECT} WHERE until > ?1 ORDER BY created_at DESC, id DESC"
    ))?;
    let rows = st.query_map([now], |r| info_row(c, r))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl Store {
    /// Send a message. Names that match no screen are refused, naming the first (`screens[2]`); none
    /// is every screen. At most `MESSAGE_ACTIVE_MAX` are up at once: the oldest ends to make room.
    pub fn send_message(&self, m: &NewMessage) -> Result<MessageInfo> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            settle(&tx, now)?;
            let mut ids: BTreeSet<i64> = BTreeSet::new();
            for (i, t) in m.screens.iter().flatten().enumerate() {
                let what = match t {
                    Target::Name(n) => format!("{n:?}"),
                    Target::Id(id) => format!("{id}"),
                };
                let of = screens_of(&tx, t)?;
                if of.is_empty() {
                    return Err(StoreError::invalid(
                        format!("screens[{i}]"),
                        format!("no screen called {what}"),
                    ));
                }
                ids.extend(of);
            }
            let up: Vec<i64> = {
                let mut st = tx.prepare(
                    "SELECT id FROM messages WHERE until > ?1 ORDER BY created_at, id",
                )?;
                let rows = st.query_map([now], |r| r.get(0))?;
                rows.collect::<std::result::Result<_, _>>()?
            };
            let over = (up.len() + 1).saturating_sub(MESSAGE_ACTIVE_MAX);
            let ended: Vec<i64> = up.into_iter().take(over).collect();
            for id in &ended {
                tx.execute(
                    "UPDATE messages SET until = ?2 WHERE id = ?1",
                    params![id, now],
                )?;
            }
            tx.execute(
                "INSERT INTO messages (text, title, every_screen, sender, created_at, until) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    m.text,
                    m.title,
                    ids.is_empty() as i64,
                    m.sender.as_str(),
                    now,
                    now + m.secs as i64
                ],
            )?;
            let id = tx.last_insert_rowid();
            for w in &ids {
                tx.execute(
                    "INSERT INTO message_screens (message_id, screen_id) VALUES (?1, ?2)",
                    params![id, w],
                )?;
            }
            // The ones the cap ended are counted and gone now, not at the next poll.
            settle(&tx, now)?;
            let mut out = tx.query_row(&format!("{INFO_SELECT} WHERE id = ?1"), [id], |r| {
                info_row(&tx, r)
            })?;
            out.ended = ended;
            tx.commit()?;
            Ok(out)
        })
    }

    /// The messages up now, newest first.
    pub fn messages(&self) -> Result<Vec<MessageInfo>> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            settle(&tx, now)?;
            let out = active(&tx, now)?;
            tx.commit()?;
            Ok(out)
        })
    }

    /// End one message now. 404 when no message `id` is up.
    pub fn end_message(&self, id: i64) -> Result<()> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            if tx.execute(
                "UPDATE messages SET until = ?2 WHERE id = ?1 AND until > ?2",
                params![id, now],
            )? == 0
            {
                return Err(StoreError::NotFound(format!("no message {id} is up")));
            }
            settle(&tx, now)?;
            tx.commit()?;
            Ok(())
        })
    }

    /// End every message now; how many there were.
    pub fn end_messages(&self) -> Result<usize> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE messages SET until = ?1 WHERE until > ?1",
                params![now],
            )?;
            settle(&tx, now)?;
            tx.commit()?;
            Ok(n)
        })
    }

    /// The `messages` widget for a claimed screen: the messages up on it now, newest first, and its
    /// hold. Sent with the screen's data every poll, even empty (an empty list is how the last
    /// message going reaches a screen that is still showing it).
    pub fn screen_messages(&self, screen: i64) -> Result<WidgetData<MessagesPayload>> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            settle(&tx, now)?;
            let f = fold_of(&tx, screen, now)?;
            let items: Vec<MessageItem> = {
                let mut st = tx.prepare_cached(
                    "SELECT m.id, m.text, m.title, m.created_at, m.until FROM messages m
                     WHERE m.until > ?2 AND (m.every_screen = 1 OR EXISTS (
                         SELECT 1 FROM message_screens mw WHERE mw.message_id = m.id AND mw.screen_id = ?1))
                     ORDER BY m.created_at DESC, m.id DESC",
                )?;
                let rows = st.query_map(params![screen, now], |r| {
                    Ok(MessageItem {
                        id: r.get(0)?,
                        text: r.get(1)?,
                        title: r.get(2)?,
                        since: iso(r.get(3)?),
                        until: iso(r.get(4)?),
                    })
                })?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            tx.commit()?;
            // Stable while nothing changes, so a still screen's picture keeps its tag.
            let newest = items
                .first()
                .and_then(|i| vesper_core::timez::parse_iso(&i.since))
                .map_or(0, |t| t as i64);
            Ok(WidgetData::ok(
                "messages",
                "Vesper",
                &iso(f.through.max(newest)),
                MessagesPayload {
                    items,
                    held_secs: f.before_run(),
                    held_since: f.run.map(|r| iso(r.since)),
                },
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::screens::tests::claimed;
    use crate::store::testing;
    use std::sync::atomic::Ordering;

    fn send(s: &Store, text: &str, screens: Option<Vec<&str>>, secs: u64) -> MessageInfo {
        s.send_message(&NewMessage {
            text: text.into(),
            title: None,
            screens: screens.map(|w| w.into_iter().map(|n| Target::Name(n.into())).collect()),
            secs,
            sender: Sender::Panel,
        })
        .unwrap()
    }

    #[test]
    fn a_message_is_checked_and_its_spaces_squeezed() {
        let ok = check_message("  Dinner's\n\n ready\t now ", Some("  "), None).unwrap();
        assert_eq!(ok, ("Dinner's ready now".into(), None, 60));
        let e = |r: Result<(String, Option<String>, u64)>| match r {
            Err(StoreError::Invalid { key, message }) => (key, message),
            other => panic!("{other:?}"),
        };
        assert_eq!(e(check_message(" \n ", None, None)).0, "text");
        let long = "a".repeat(MESSAGE_TEXT_MAX + 1);
        let (k, m) = e(check_message(&long, None, None));
        assert_eq!((k.as_str(), m.contains("141")), ("text", true));
        assert!(check_message(&"a".repeat(MESSAGE_TEXT_MAX), None, None).is_ok());
        let (k, m) = e(check_message("Door 🚪 open ✓", None, None));
        assert_eq!(k, "text");
        assert!(m.contains('🚪') && m.contains('✓'), "{m}");
        let (k, m) = e(check_message("a\u{200B}b", None, None));
        assert_eq!(k, "text");
        assert!(m.contains("U+200B"), "{m}");
        let (k, _) = e(check_message(
            "Hi",
            Some(&"T".repeat(MESSAGE_TITLE_MAX + 1)),
            None,
        ));
        assert_eq!(k, "title");
        assert!(check_message("Hi", Some(&"T".repeat(MESSAGE_TITLE_MAX)), None).is_ok());
        assert_eq!(e(check_message("Hi", Some("Café ☕"), None)).0, "title");
        assert_eq!(e(check_message("Hi", None, Some(4))).0, "seconds");
        assert_eq!(
            e(check_message("Hi", None, Some(MESSAGE_SECS_MAX + 1))).0,
            "seconds"
        );
        assert_eq!(check_message("Hi", None, Some(5)).unwrap().2, 5);
        assert_eq!(
            check_message("Hi", None, Some(MESSAGE_SECS_MAX)).unwrap().2,
            MESSAGE_SECS_MAX
        );
        assert_eq!(
            check_message("Hi", Some(" Straße "), None)
                .unwrap()
                .1
                .as_deref(),
            Some("Straße")
        );
    }

    #[test]
    fn runs_merge_and_count_once_they_end() {
        let f = fold(&[(10, 20), (15, 30), (40, 50)], 5, 0, None, 35);
        assert_eq!(
            f,
            Fold {
                secs: 25,
                through: 30,
                run: None
            }
        );
        let f = fold(&[(10, 20), (15, 30), (40, 50)], 5, 0, None, 45);
        let run = Run {
            since: 40,
            from: 40,
            until: 50,
        };
        assert_eq!(
            f,
            Fold {
                secs: 25,
                through: 30,
                run: Some(run)
            }
        );
        assert_eq!(f.before_run(), 25);
        // Touching runs are one.
        let f = fold(&[(10, 20), (20, 30)], 0, 0, None, 25);
        assert_eq!(f.run.map(|r| (r.since, r.until)), Some((10, 30)));
        // A run counted up to 100 that began at 70 still began at 70, and what was counted of it
        // is not "before" it.
        let f = fold(&[(100, 160)], 130, 100, Some(70), 120);
        assert_eq!(
            f.run,
            Some(Run {
                since: 70,
                from: 100,
                until: 160
            })
        );
        assert_eq!(f.before_run(), 100);
        // Once it ends, all of it is counted, and the next run is a run of its own.
        let f = fold(&[(100, 160), (200, 260)], 130, 100, Some(70), 210);
        assert_eq!((f.secs, f.through), (190, 160));
        assert_eq!(f.run.map(|r| r.since), Some(200));
        // A gap at `through` ends the counted run there.
        let f = fold(&[(105, 160)], 130, 100, Some(70), 120);
        assert_eq!(f.run.map(|r| r.since), Some(105));
    }

    fn rows(s: &Store) -> i64 {
        s.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?))
            .unwrap()
    }

    /// The screen's rotation clock from its payload at `at`, as the screen works it out.
    fn rotation(p: &MessagesPayload, at: i64) -> i64 {
        vesper_core::scene::message::rotation_now_of(p, at as f64) as i64
    }

    /// The rotation clock by its definition: the clock less every second some message was up.
    fn by_definition(iv: &[(i64, i64)], at: i64) -> i64 {
        let mut cut: Vec<(i64, i64)> = iv
            .iter()
            .map(|&(a, b)| (a, b.min(at)))
            .filter(|(a, b)| b > a)
            .collect();
        cut.sort_unstable();
        let (mut held, mut end) = (0, i64::MIN);
        for (a, b) in cut {
            let a = a.max(end);
            if b > a {
                held += b - a;
                end = b;
            }
        }
        at - held
    }

    /// A token at its limit for a day: a 12-hour message every 2 seconds, so the run never ends
    /// and the cap ends one each time. The table never holds more than the 20 up and the one the
    /// cap just ended (it goes in the same send), polls cost what 20 rows cost, and the rotation
    /// stands exactly where it stopped all day, then goes on from there.
    #[test]
    fn a_day_at_the_rate_limit_keeps_the_table_small_and_the_hold_exact() {
        let (s, t) = testing::store();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        let start = t.load(Ordering::SeqCst);
        let mut most = 0;
        for i in 0..43_200 {
            send(&s, "Build finished", None, MESSAGE_SECS_MAX);
            most = most.max(rows(&s));
            if i % 5 == 0 {
                let p = s.screen_messages(k.id).unwrap().payload;
                let now = t.load(Ordering::SeqCst);
                assert_eq!(rotation(&p, now), start, "standing still at {now}");
                assert_eq!(p.held_since, Some(iso(start)));
                assert_eq!(p.held_secs, 0);
                assert_eq!(p.items.len(), MESSAGE_ACTIVE_MAX.min(i + 1));
            }
            t.fetch_add(2, Ordering::SeqCst);
        }
        assert!(most <= MESSAGE_ACTIVE_MAX as i64, "{most} rows");
        assert!(most <= MESSAGE_ROWS_MAX);
        // Ending them all: the day is counted once, and the rotation goes on from where it was.
        let end = t.load(Ordering::SeqCst);
        assert_eq!(s.end_messages().unwrap(), MESSAGE_ACTIVE_MAX);
        assert_eq!(rows(&s), 0);
        let p = s.screen_messages(k.id).unwrap().payload;
        assert_eq!((p.held_secs, p.held_since.clone()), (end - start, None));
        t.fetch_add(30, Ordering::SeqCst);
        assert_eq!(rotation(&p, t.load(Ordering::SeqCst)), start + 30);
    }

    /// Messages of every length, overlapping or not, for one screen or both, some ended early or
    /// by the cap, read at random moments: the screen's sum always equals the definition, on the
    /// hub's clock and on the screen's own clock running past the last poll, nothing ended stays,
    /// and no id is given twice.
    #[test]
    fn the_hold_is_the_definition_whatever_comes_and_goes() {
        let (s, t) = testing::store();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        let h = claimed(&s, "kh", "Hall", "living-room");
        // Every message by id: since, until (cut short when ended early), for the kitchen only.
        let mut times: std::collections::HashMap<i64, (i64, i64, bool)> = Default::default();
        let mut seed: u64 = 0x5eed;
        let mut next = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for _ in 0..3_000 {
            let now = t.load(Ordering::SeqCst);
            match next(10) {
                0..=4 => {
                    let secs = 5 + next(900);
                    let only = next(3) == 0;
                    let m = send(&s, "Hi", only.then(|| vec!["kitchen"]), secs);
                    for e in &m.ended {
                        times.get_mut(e).unwrap().1 = now;
                    }
                    // Ended ones are deleted at once; their ids never come back.
                    let again = times.insert(m.id, (now, now + secs as i64, only));
                    assert!(again.is_none(), "id {} came back", m.id);
                }
                5 => {
                    let up = s.messages().unwrap();
                    if let Some(m) = up.get(next(up.len().max(1) as u64) as usize) {
                        s.end_message(m.id).unwrap();
                        times.get_mut(&m.id).unwrap().1 = now;
                    }
                }
                _ => {}
            }
            for (screen, kitchen) in [(k.id, true), (h.id, false)] {
                let iv: Vec<(i64, i64)> = times
                    .values()
                    .filter(|m| kitchen || !m.2)
                    .map(|m| (m.0, m.1))
                    .collect();
                let p = s.screen_messages(screen).unwrap().payload;
                for ahead in [0, 7, 400, 2_000] {
                    let at = now + ahead;
                    assert_eq!(
                        rotation(&p, at),
                        by_definition(&iv, at),
                        "screen {screen} at {now} + {ahead}"
                    );
                }
            }
            let up = times.values().filter(|m| m.1 > now).count() as i64;
            assert_eq!(rows(&s), up, "only the messages up are kept");
            t.fetch_add(1 + next(120) as i64, Ordering::SeqCst);
        }
        assert!(times.len() > 1_000);
    }

    #[test]
    fn a_screen_gets_the_messages_for_it_and_its_hold() {
        let (s, t) = testing::store();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        let o = claimed(&s, "ko", "Office", "living-room");
        let start = t.load(Ordering::SeqCst);
        let every = send(&s, "Everyone", None, 60);
        assert!(every.every_screen && every.screens.is_empty());
        t.fetch_add(10, Ordering::SeqCst);
        let one = send(&s, "Just the office", Some(vec!["office"]), 30);
        assert_eq!(
            one.screens,
            vec![MessageScreen {
                slug: "office".into(),
                name: "Office".into()
            }]
        );
        let ids = |w: &WidgetData<MessagesPayload>| -> Vec<i64> {
            w.payload.items.iter().map(|i| i.id).collect()
        };
        assert_eq!(
            ids(&s.screen_messages(o.id).unwrap()),
            vec![one.id, every.id]
        );
        let kw = s.screen_messages(k.id).unwrap();
        assert_eq!(ids(&kw), vec![every.id]);
        assert_eq!(kw.payload.held_since, Some(iso(start)));
        assert_eq!(kw.payload.held_secs, 0);
        // A minute on, both have ended: each screen counts its own run, once.
        t.fetch_add(60, Ordering::SeqCst);
        let kw = s.screen_messages(k.id).unwrap();
        assert!(kw.payload.items.is_empty());
        assert_eq!(
            (kw.payload.held_secs, kw.payload.held_since.clone()),
            (60, None)
        );
        assert_eq!(s.screen_messages(o.id).unwrap().payload.held_secs, 60);
        // Every screen has counted them: they are gone.
        let left: i64 = s
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(left, 0);
        assert_eq!(
            s.screen(&k.slug).unwrap().hold,
            Hold {
                secs: 60,
                since: None,
                until: None
            }
        );
    }

    #[test]
    fn ending_early_counts_only_the_time_it_was_up() {
        let (s, t) = testing::store();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        let m = send(&s, "Hi", None, 600);
        t.fetch_add(15, Ordering::SeqCst);
        let hold = s.screen(&k.slug).unwrap().hold;
        assert_eq!(hold.until, Some(iso(t.load(Ordering::SeqCst) + 585)));
        s.end_message(m.id).unwrap();
        assert!(matches!(s.end_message(m.id), Err(StoreError::NotFound(_))));
        assert!(s.messages().unwrap().is_empty());
        assert_eq!(s.screen_messages(k.id).unwrap().payload.held_secs, 15);
        send(&s, "One", None, 60);
        send(&s, "Two", Some(vec!["kitchen"]), 60);
        assert_eq!(s.end_messages().unwrap(), 2);
        assert_eq!(s.end_messages().unwrap(), 0);
    }

    #[test]
    fn screens_are_named_by_slug_name_or_id_and_an_unknown_one_is_refused() {
        let (s, _) = testing::store();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        claimed(&s, "kh", "Front hall", "living-room");
        let m = s
            .send_message(&NewMessage {
                text: "Hi".into(),
                title: Some("Hello".into()),
                screens: Some(vec![
                    Target::Name("FRONT HALL".into()),
                    Target::Id(k.id),
                    Target::Name("kitchen".into()),
                ]),
                secs: 60,
                sender: Sender::Token,
            })
            .unwrap();
        let names: Vec<&str> = m.screens.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["Front hall", "Kitchen"]);
        assert_eq!(m.sender, Sender::Token);
        let err = s
            .send_message(&NewMessage {
                text: "Hi".into(),
                title: None,
                screens: Some(vec![
                    Target::Name("kitchen".into()),
                    Target::Name("garage".into()),
                ]),
                secs: 60,
                sender: Sender::Panel,
            })
            .unwrap_err();
        match err {
            StoreError::Invalid { key, message } => {
                assert_eq!(key, "screens[1]");
                assert!(message.contains("garage"), "{message}");
            }
            e => panic!("{e:?}"),
        }
        assert_eq!(s.messages().unwrap().len(), 1, "nothing sent on a refusal");
    }

    /// Names are not unique: "Kitchen" is every screen called that, its slug only the one.
    #[test]
    fn a_name_two_screens_share_reaches_both() {
        let (s, _) = testing::store();
        claimed(&s, "ka", "Kitchen", "living-room");
        claimed(&s, "kb", "Kitchen", "living-room");
        let slugs = |n: &str| -> Vec<String> {
            let m = send(&s, "Dinner", Some(vec![n]), 60);
            m.screens.into_iter().map(|w| w.slug).collect()
        };
        assert_eq!(slugs("Kitchen"), ["kitchen", "kitchen-2"]);
        assert_eq!(slugs("kitchen-2"), ["kitchen-2"]);
    }

    #[test]
    fn past_the_cap_the_oldest_ends() {
        let (s, t) = testing::store();
        claimed(&s, "ka", "Kitchen", "living-room");
        let first = send(&s, "0", None, 3600);
        for i in 1..MESSAGE_ACTIVE_MAX {
            t.fetch_add(1, Ordering::SeqCst);
            send(&s, &i.to_string(), None, 3600);
        }
        assert_eq!(s.messages().unwrap().len(), MESSAGE_ACTIVE_MAX);
        t.fetch_add(1, Ordering::SeqCst);
        let more = send(&s, "one more", None, 3600);
        assert_eq!(more.ended, vec![first.id]);
        let up = s.messages().unwrap();
        assert_eq!(up.len(), MESSAGE_ACTIVE_MAX);
        assert_eq!(up[0].id, more.id);
        assert!(up.iter().all(|m| m.id != first.id));
    }

    #[test]
    fn a_forgotten_screen_takes_its_own_messages_with_it() {
        let (s, t) = testing::store();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        send(&s, "Only here", Some(vec!["kitchen"]), 60);
        s.forget(&k.slug).unwrap();
        // A message for no screen at all goes as soon as any message has ended.
        send(&s, "Brief", None, 5);
        t.fetch_add(5, Ordering::SeqCst);
        assert!(s.messages().unwrap().is_empty());
        let left: i64 = s
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(left, 0);
    }

    /// Messages and holds are in the database: they survive the hub restarting.
    #[test]
    fn messages_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("vesper-msg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vesper.db");
        let _ = std::fs::remove_file(&path);
        let clock = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(1_800_000_000));
        let open = || {
            let c = clock.clone();
            Store::open(&path)
                .unwrap()
                .with_clock(std::sync::Arc::new(move || c.load(Ordering::SeqCst)))
        };
        let s = open();
        s.seed(&vesper_types::Layout::default()).unwrap();
        let k = claimed(&s, "ka", "Kitchen", "living-room");
        let m = send(&s, "Still here", None, 300);
        drop(s);
        clock.fetch_add(20, Ordering::SeqCst);
        let s = open();
        let up = s.messages().unwrap();
        assert_eq!(up.iter().map(|m| m.id).collect::<Vec<_>>(), vec![m.id]);
        assert_eq!(
            s.screen_messages(k.id).unwrap().payload.items[0].text,
            "Still here"
        );
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
