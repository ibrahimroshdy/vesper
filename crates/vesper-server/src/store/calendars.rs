//! Calendars added from the panel (decisions D48 to D50): link feeds and CalDAV accounts with
//! the calendars chosen from them, beside the config file's feeds.
//!
//! One limit for the hub, [`FEEDS_MAX`], across both sources, and names unique across both, in any
//! case. Secrets (a link, a password) are sealed by the caller's `seal`, given the new row's id so
//! the sealed value is bound to its row (`secret::aad`); the store only ever holds the sealed
//! bytes and never opens them.

use super::{Result, Store, StoreError};
use crate::config::{FEEDS_MAX, FEED_NAME_MAX};
use rusqlite::{params, OptionalExtension, Transaction};
use vesper_types::MarkerColour;

/// Seal a secret for the row with this id.
pub type Seal<'a> = &'a dyn Fn(i64) -> std::result::Result<Vec<u8>, String>;

/// The config file's feeds, as the panel's must fit beside them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigFeeds {
    pub names: Vec<String>,
    pub colours: Vec<MarkerColour>,
}

/// A CalDAV account: where, who, and the password sealed.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountRow {
    pub id: i64,
    /// `icloud` or `caldav`.
    pub provider: String,
    /// The server's address as entered (for iCloud, Apple's).
    pub server: String,
    pub username: String,
    pub password: Vec<u8>,
}

/// Where a panel feed's events come from.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelSource {
    /// A pasted link, sealed.
    Link(Vec<u8>),
    /// A calendar on a CalDAV account: the account and the calendar's address there.
    CalDav {
        account: AccountRow,
        calendar: String,
    },
}

/// A calendar added from the panel.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelFeed {
    pub id: i64,
    pub name: String,
    pub colour: MarkerColour,
    /// The host its events come from: all of the address that is ever shown.
    pub host: String,
    pub source: PanelSource,
}

/// One calendar chosen from an account.
#[derive(Debug, Clone, PartialEq)]
pub struct NewCalendar {
    pub name: String,
    pub colour: Option<MarkerColour>,
    pub host: String,
    pub calendar: String,
}

/// A feed's name, trimmed, checked: 1 to 16 characters, and no other feed's (any case).
fn check_name(
    tx: &Transaction,
    cfg: &ConfigFeeds,
    name: &str,
    except: Option<i64>,
    key: &str,
) -> Result<String> {
    let name = name.trim();
    let n = name.chars().count();
    if n == 0 || n > FEED_NAME_MAX || name.chars().any(char::is_control) {
        return Err(StoreError::invalid(
            key,
            format!("A name is 1 to {FEED_NAME_MAX} characters"),
        ));
    }
    let in_config = cfg
        .names
        .iter()
        .any(|c| c.trim().eq_ignore_ascii_case(name));
    let in_panel: Option<i64> = tx
        .query_row(
            "SELECT id FROM calendar_feeds WHERE name = ?1 COLLATE NOCASE AND id IS NOT ?2",
            params![name, except],
            |r| r.get(0),
        )
        .optional()?;
    if in_config || in_panel.is_some() {
        return Err(StoreError::invalid(
            key,
            format!("Another calendar is called {name}"),
        ));
    }
    Ok(name.to_owned())
}

fn used_colours(tx: &Transaction, cfg: &ConfigFeeds) -> Result<Vec<MarkerColour>> {
    let mut used = cfg.colours.clone();
    let mut st = tx.prepare("SELECT colour FROM calendar_feeds ORDER BY id")?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    for c in rows {
        if let Some(m) = MarkerColour::parse(&c?) {
            used.push(m);
        }
    }
    Ok(used)
}

/// The colour asked for, else the first of the set no feed has, else the next in turn.
fn pick_colour(used: &mut Vec<MarkerColour>, asked: Option<MarkerColour>) -> MarkerColour {
    let c = asked.unwrap_or_else(|| {
        MarkerColour::ALL
            .into_iter()
            .find(|m| !used.contains(m))
            .unwrap_or_else(|| MarkerColour::nth(used.len()))
    });
    used.push(c);
    c
}

fn count(tx: &Transaction) -> Result<usize> {
    let n: i64 = tx.query_row("SELECT COUNT(*) FROM calendar_feeds", [], |r| r.get(0))?;
    Ok(usize::try_from(n).unwrap_or(usize::MAX))
}

/// Room for `more` feeds beside the config's and the panel's.
fn check_room(tx: &Transaction, cfg: &ConfigFeeds, more: usize) -> Result<()> {
    let have = cfg.names.len().saturating_add(count(tx)?);
    if have.saturating_add(more) > FEEDS_MAX {
        let left = FEEDS_MAX.saturating_sub(have);
        let msg = if left == 0 {
            format!("The hub reads {FEEDS_MAX} calendars at most. Remove one first.")
        } else {
            format!("The hub reads {FEEDS_MAX} calendars at most: {left} more fit.")
        };
        return Err(StoreError::invalid("calendars", msg));
    }
    Ok(())
}

fn sealed(r: std::result::Result<Vec<u8>, String>) -> Result<Vec<u8>> {
    r.map_err(StoreError::Db)
}

const SELECT: &str = "SELECT f.id, f.name, f.colour, f.host, f.link, f.calendar,
        a.id, a.provider, a.server, a.username, a.password
    FROM calendar_feeds f LEFT JOIN calendar_accounts a ON a.id = f.account_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<PanelFeed> {
    let colour: String = r.get(2)?;
    let link: Option<Vec<u8>> = r.get(4)?;
    let source = match (link, r.get::<_, Option<i64>>(6)?) {
        (Some(l), _) => PanelSource::Link(l),
        (None, Some(account)) => PanelSource::CalDav {
            account: AccountRow {
                id: account,
                provider: r.get(7)?,
                server: r.get(8)?,
                username: r.get(9)?,
                password: r.get(10)?,
            },
            calendar: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
        },
        (None, None) => PanelSource::Link(Vec::new()),
    };
    Ok(PanelFeed {
        id: r.get(0)?,
        name: r.get(1)?,
        colour: MarkerColour::parse(&colour).unwrap_or(MarkerColour::Blue),
        host: r.get(3)?,
        source,
    })
}

fn one(tx: &Transaction, id: i64) -> Result<PanelFeed> {
    tx.query_row(&format!("{SELECT} WHERE f.id = ?1"), [id], row)
        .optional()?
        .ok_or_else(|| StoreError::NotFound("No such calendar".into()))
}

impl Store {
    /// Whether this hub has ever had a calendar, from the panel or the config file; `now` notes
    /// that it has one.
    pub fn had_calendar(&self, now: bool) -> Result<bool> {
        let at = self.now();
        self.with(|c| {
            let had = c
                .query_row("SELECT 1 FROM had_calendar", [], |_| Ok(()))
                .optional()?
                .is_some();
            if now && !had {
                c.execute(
                    "INSERT OR IGNORE INTO had_calendar (id, since) VALUES (1, ?1)",
                    [at],
                )?;
            }
            Ok(had || now)
        })
    }

    /// Every calendar added from the panel, oldest first.
    pub fn calendar_feeds(&self) -> Result<Vec<PanelFeed>> {
        self.with(|c| {
            let mut st = c.prepare(&format!("{SELECT} ORDER BY f.id"))?;
            let rows = st.query_map([], row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
    }

    /// Add a link feed; `seal` seals its address for the new row.
    pub fn add_link_feed(
        &self,
        cfg: &ConfigFeeds,
        name: &str,
        colour: Option<MarkerColour>,
        host: &str,
        seal: Seal,
    ) -> Result<PanelFeed> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            check_room(&tx, cfg, 1)?;
            let name = check_name(&tx, cfg, name, None, "name")?;
            let colour = pick_colour(&mut used_colours(&tx, cfg)?, colour);
            tx.execute(
                "INSERT INTO calendar_feeds (name, colour, host, link, created_at, updated_at)
                 VALUES (?1, ?2, ?3, x'', ?4, ?4)",
                params![name, colour.id(), host, now],
            )?;
            let id = tx.last_insert_rowid();
            tx.execute(
                "UPDATE calendar_feeds SET link = ?1 WHERE id = ?2",
                params![sealed(seal(id))?, id],
            )?;
            let f = one(&tx, id)?;
            tx.commit()?;
            Ok(f)
        })
    }

    /// Add calendars chosen from a CalDAV account, each a feed; `seal` seals the password for
    /// the account's row. The account is kept once: signing in to one already kept adds to it
    /// and replaces its password. A calendar already on the hub is refused; nothing is saved
    /// unless all of them fit.
    pub fn add_calendar_account(
        &self,
        cfg: &ConfigFeeds,
        provider: &str,
        server: &str,
        username: &str,
        seal: Seal,
        calendars: &[NewCalendar],
    ) -> Result<Vec<PanelFeed>> {
        if calendars.is_empty() {
            return Err(StoreError::invalid(
                "calendars",
                "Choose at least one calendar",
            ));
        }
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            check_room(&tx, cfg, calendars.len())?;
            let kept: Option<i64> = tx
                .query_row(
                    "SELECT id FROM calendar_accounts WHERE provider = ?1 AND server = ?2 AND username = ?3",
                    params![provider, server, username],
                    |r| r.get(0),
                )
                .optional()?;
            let account = match kept {
                Some(id) => id,
                None => {
                    tx.execute(
                        "INSERT INTO calendar_accounts (provider, server, username, password, created_at, updated_at)
                         VALUES (?1, ?2, ?3, x'', ?4, ?4)",
                        params![provider, server, username, now],
                    )?;
                    tx.last_insert_rowid()
                }
            };
            tx.execute(
                "UPDATE calendar_accounts SET password = ?1, updated_at = ?2 WHERE id = ?3",
                params![sealed(seal(account))?, now, account],
            )?;
            let mut used = used_colours(&tx, cfg)?;
            let mut ids = Vec::with_capacity(calendars.len());
            for (i, cal) in calendars.iter().enumerate() {
                let twice = calendars
                    .iter()
                    .take(i)
                    .any(|c| c.calendar == cal.calendar);
                let there: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM calendar_feeds WHERE account_id = ?1 AND calendar = ?2)",
                    params![account, cal.calendar],
                    |r| r.get(0),
                )?;
                if twice || there {
                    return Err(StoreError::invalid(
                        format!("calendars[{i}]"),
                        format!("{} is already on the hub", cal.name.trim()),
                    ));
                }
                let name = check_name(&tx, cfg, &cal.name, None, &format!("calendars[{i}].name"))?;
                let colour = pick_colour(&mut used, cal.colour);
                tx.execute(
                    "INSERT INTO calendar_feeds (name, colour, host, account_id, calendar, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                    params![name, colour.id(), cal.host, account, cal.calendar, now],
                )?;
                ids.push(tx.last_insert_rowid());
            }
            let feeds = ids
                .into_iter()
                .map(|id| one(&tx, id))
                .collect::<Result<Vec<_>>>()?;
            tx.commit()?;
            Ok(feeds)
        })
    }

    /// Rename a panel feed, change its colour, or replace its link (a link feed only: `link` is
    /// its new host and the seal for it).
    pub fn edit_calendar_feed(
        &self,
        cfg: &ConfigFeeds,
        id: i64,
        name: Option<&str>,
        colour: Option<MarkerColour>,
        link: Option<(&str, Seal)>,
    ) -> Result<PanelFeed> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let before = one(&tx, id)?;
            if let Some(n) = name {
                let n = check_name(&tx, cfg, n, Some(id), "name")?;
                tx.execute(
                    "UPDATE calendar_feeds SET name = ?1, updated_at = ?2 WHERE id = ?3",
                    params![n, now, id],
                )?;
            }
            if let Some(c) = colour {
                tx.execute(
                    "UPDATE calendar_feeds SET colour = ?1, updated_at = ?2 WHERE id = ?3",
                    params![c.id(), now, id],
                )?;
            }
            if let Some((host, seal)) = link {
                if !matches!(before.source, PanelSource::Link(_)) {
                    return Err(StoreError::invalid(
                        "url",
                        "This calendar comes from an account: sign in again instead",
                    ));
                }
                tx.execute(
                    "UPDATE calendar_feeds SET link = ?1, host = ?2, updated_at = ?3 WHERE id = ?4",
                    params![sealed(seal(id))?, host, now, id],
                )?;
            }
            let f = one(&tx, id)?;
            tx.commit()?;
            Ok(f)
        })
    }

    /// The account with this id.
    pub fn calendar_account(&self, id: i64) -> Result<AccountRow> {
        self.with(|c| {
            c.query_row(
                "SELECT id, provider, server, username, password FROM calendar_accounts WHERE id = ?1",
                [id],
                |r| {
                    Ok(AccountRow {
                        id: r.get(0)?,
                        provider: r.get(1)?,
                        server: r.get(2)?,
                        username: r.get(3)?,
                        password: r.get(4)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| StoreError::NotFound("No such account".into()))
        })
    }

    /// The calendar addresses already added from the account `provider`/`server`/`username`.
    pub fn account_calendars(
        &self,
        provider: &str,
        server: &str,
        username: &str,
    ) -> Result<Vec<String>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT f.calendar FROM calendar_feeds f JOIN calendar_accounts a ON a.id = f.account_id
                 WHERE a.provider = ?1 AND a.server = ?2 AND a.username = ?3 ORDER BY f.id",
            )?;
            let rows = st.query_map(params![provider, server, username], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<String>>>()?)
        })
    }

    /// Replace an account's password ("Sign in again").
    pub fn set_account_password(&self, id: i64, seal: Seal) -> Result<()> {
        let now = self.now();
        self.with(|c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE calendar_accounts SET password = ?1, updated_at = ?2 WHERE id = ?3",
                params![sealed(seal(id))?, now, id],
            )?;
            if n == 0 {
                return Err(StoreError::NotFound("No such account".into()));
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Remove a panel feed; an account whose last calendar it was goes with it, password and all.
    /// Returns whether an account went.
    pub fn remove_calendar_feed(&self, id: i64) -> Result<bool> {
        self.with(|c| {
            let tx = c.transaction()?;
            let account: Option<Option<i64>> = tx
                .query_row(
                    "SELECT account_id FROM calendar_feeds WHERE id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(account) = account else {
                return Err(StoreError::NotFound("No such calendar".into()));
            };
            tx.execute("DELETE FROM calendar_feeds WHERE id = ?1", [id])?;
            let mut gone = false;
            if let Some(a) = account {
                let left: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM calendar_feeds WHERE account_id = ?1",
                    [a],
                    |r| r.get(0),
                )?;
                if left == 0 {
                    tx.execute("DELETE FROM calendar_accounts WHERE id = ?1", [a])?;
                    gone = true;
                }
            }
            tx.commit()?;
            Ok(gone)
        })
    }

    /// How many accounts are kept (tests, and the account going with its last calendar).
    pub fn calendar_account_count(&self) -> Result<usize> {
        self.with(|c| {
            let n: i64 = c.query_row("SELECT COUNT(*) FROM calendar_accounts", [], |r| r.get(0))?;
            Ok(usize::try_from(n).unwrap_or(0))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(names: &[&str]) -> ConfigFeeds {
        ConfigFeeds {
            names: names.iter().map(|s| (*s).to_owned()).collect(),
            colours: MarkerColour::ALL.into_iter().take(names.len()).collect(),
        }
    }

    fn seal_ok(id: i64) -> std::result::Result<Vec<u8>, String> {
        Ok(format!("sealed-{id}").into_bytes())
    }

    fn cal(name: &str) -> NewCalendar {
        NewCalendar {
            name: name.into(),
            colour: None,
            host: "caldav.example.com".into(),
            calendar: format!("https://caldav.example.com/cal/{}/", name.to_lowercase()),
        }
    }

    #[test]
    fn names_are_unique_across_the_config_and_the_panel_in_any_case() {
        let s = Store::open_memory().unwrap();
        let c = cfg(&["Family"]);
        let e = s
            .add_link_feed(&c, "family", None, "calendar.example.com", &seal_ok)
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, .. } if key == "name"),
            "{e:?}"
        );
        let school = s
            .add_link_feed(&c, " School ", None, "calendar.example.com", &seal_ok)
            .unwrap();
        assert_eq!(school.name, "School");
        // The config's feed has blue: the first free colour is orange.
        assert_eq!(school.colour, MarkerColour::Orange);
        let e = s
            .add_calendar_account(
                &c,
                "caldav",
                "https://caldav.example.com/",
                "user",
                &seal_ok,
                &[cal("SCHOOL")],
            )
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, .. } if key == "calendars[0].name"),
            "{e:?}"
        );
        assert_eq!(s.calendar_account_count().unwrap(), 0, "nothing saved");
        for bad in ["", "   ", "Seventeen letters"] {
            assert!(
                s.add_link_feed(&c, bad, None, "h", &seal_ok).is_err(),
                "{bad:?}"
            );
        }
        // Renaming to its own name in another case is fine; to another's is not.
        s.edit_calendar_feed(&c, school.id, Some("school"), None, None)
            .unwrap();
        let e = s
            .edit_calendar_feed(&c, school.id, Some("FAMILY"), None, None)
            .unwrap_err();
        assert!(matches!(e, StoreError::Invalid { .. }));
    }

    #[test]
    fn eight_feeds_at_most_across_both_sources() {
        let s = Store::open_memory().unwrap();
        let c = cfg(&["Family", "School", "Work"]);
        for i in 0..5 {
            s.add_link_feed(&c, &format!("Link {i}"), None, "h", &seal_ok)
                .unwrap();
        }
        let e = s
            .add_link_feed(&c, "Ninth", None, "h", &seal_ok)
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, message } if key == "calendars" && message.contains('8')),
            "{e:?}"
        );
        // An account's calendars all fit, or none is saved.
        let s = Store::open_memory().unwrap();
        for i in 0..4 {
            s.add_link_feed(&c, &format!("Link {i}"), None, "h", &seal_ok)
                .unwrap();
        }
        let e = s
            .add_calendar_account(
                &c,
                "caldav",
                "https://caldav.example.com/",
                "user",
                &seal_ok,
                &[cal("A"), cal("B")],
            )
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { message, .. } if message.contains("1 more")),
            "{e:?}"
        );
        assert_eq!(s.calendar_feeds().unwrap().len(), 4);
        assert_eq!(s.calendar_account_count().unwrap(), 0);
    }

    #[test]
    fn the_last_calendar_of_an_account_takes_the_account_and_its_password() {
        let s = Store::open_memory().unwrap();
        let c = ConfigFeeds::default();
        let feeds = s
            .add_calendar_account(
                &c,
                "icloud",
                "https://caldav.icloud.com/",
                "someone@example.com",
                &seal_ok,
                &[cal("Home"), cal("Work")],
            )
            .unwrap();
        assert_eq!(feeds.len(), 2);
        let PanelSource::CalDav { account, calendar } = &feeds[0].source else {
            panic!("a CalDAV feed");
        };
        assert_eq!(
            account.password,
            b"sealed-1".to_vec(),
            "sealed for the account's row"
        );
        assert_eq!(calendar, "https://caldav.example.com/cal/home/");
        assert_eq!(
            (feeds[0].colour, feeds[1].colour),
            (MarkerColour::Blue, MarkerColour::Orange)
        );
        assert!(!s.remove_calendar_feed(feeds[0].id).unwrap());
        assert_eq!(s.calendar_account_count().unwrap(), 1);
        assert!(s.remove_calendar_feed(feeds[1].id).unwrap());
        assert_eq!(s.calendar_account_count().unwrap(), 0);
        let left: i64 = s
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM calendar_accounts", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(left, 0);
        assert!(matches!(
            s.remove_calendar_feed(feeds[1].id),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn a_link_is_replaced_only_on_a_link_feed_and_ids_are_never_reused() {
        let s = Store::open_memory().unwrap();
        let c = ConfigFeeds::default();
        let f = s
            .add_link_feed(&c, "Club", None, "a.example.com", &seal_ok)
            .unwrap();
        let g = s
            .edit_calendar_feed(
                &c,
                f.id,
                None,
                Some(MarkerColour::Teal),
                Some(("b.example.com", &|id| Ok(format!("new-{id}").into_bytes()))),
            )
            .unwrap();
        assert_eq!(
            (g.host.as_str(), g.colour),
            ("b.example.com", MarkerColour::Teal)
        );
        assert_eq!(
            g.source,
            PanelSource::Link(format!("new-{}", f.id).into_bytes())
        );
        let acc = s
            .add_calendar_account(
                &c,
                "caldav",
                "https://caldav.example.com/",
                "u",
                &seal_ok,
                &[cal("Team")],
            )
            .unwrap();
        let e = s
            .edit_calendar_feed(&c, acc[0].id, None, None, Some(("x", &seal_ok)))
            .unwrap_err();
        assert!(matches!(e, StoreError::Invalid { .. }));
        s.remove_calendar_feed(f.id).unwrap();
        let h = s
            .add_link_feed(&c, "Club", None, "a.example.com", &seal_ok)
            .unwrap();
        assert!(h.id > acc[0].id, "a new id, never the removed one's");
        // A seal that fails saves nothing.
        let e = s
            .add_link_feed(&c, "Broken", None, "h", &|_| Err("no key".into()))
            .unwrap_err();
        assert_eq!(e, StoreError::Db("no key".into()));
        assert!(s
            .calendar_feeds()
            .unwrap()
            .iter()
            .all(|f| f.name != "Broken"));
    }

    #[test]
    fn one_account_is_kept_once_and_a_calendar_is_added_once() {
        let s = Store::open_memory().unwrap();
        let c = ConfigFeeds::default();
        let srv = "https://caldav.example.com/";
        s.add_calendar_account(&c, "caldav", srv, "u", &seal_ok, &[cal("Home")])
            .unwrap();
        // The same account again: its password replaced, the new calendar added to it.
        let more = s
            .add_calendar_account(
                &c,
                "caldav",
                srv,
                "u",
                &|id| Ok(format!("again-{id}").into_bytes()),
                &[cal("Club")],
            )
            .unwrap();
        assert_eq!(s.calendar_account_count().unwrap(), 1);
        let PanelSource::CalDav { account, .. } = &more[0].source else {
            panic!("a CalDAV feed");
        };
        assert_eq!(account.password, b"again-1".to_vec());
        assert_eq!(
            s.account_calendars("caldav", srv, "u").unwrap(),
            [
                "https://caldav.example.com/cal/home/",
                "https://caldav.example.com/cal/club/"
            ]
        );
        // A calendar already there, or chosen twice, is refused and nothing is saved.
        let e = s
            .add_calendar_account(&c, "caldav", srv, "u", &seal_ok, &[cal("Home")])
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, .. } if key == "calendars[0]"),
            "{e:?}"
        );
        let e = s
            .add_calendar_account(
                &c,
                "caldav",
                srv,
                "u",
                &seal_ok,
                &[cal("Work"), cal("Work")],
            )
            .unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, .. } if key == "calendars[1]"),
            "{e:?}"
        );
        assert_eq!(s.calendar_feeds().unwrap().len(), 2);
        let PanelSource::CalDav { account, .. } = &s.calendar_feeds().unwrap()[0].source else {
            panic!("a CalDAV feed");
        };
        assert_eq!(
            account.password,
            b"again-1".to_vec(),
            "a refused add keeps the password"
        );
        // Another user on the same server is another account.
        s.add_calendar_account(&c, "caldav", srv, "v", &seal_ok, &[cal("Work")])
            .unwrap();
        assert_eq!(s.calendar_account_count().unwrap(), 2);
    }
}
