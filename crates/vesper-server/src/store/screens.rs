//! Screens: enrolment (a screen waiting with a code), claim, heartbeat, identify, forget.
//!
//! A screen is known by the sha256 of the key it made on first boot. Until the owner claims it, it
//! sits in `pending_screens` with a six-character code it shows on its screen.

use super::layouts::{layout_by_slug, LayoutRef};
use super::{clean_name, iso, page_bounds, slugify, unique_slug, Result, Store, StoreError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use vesper_types::{
    DisplayInfo, DisplaySettings, Heartbeat, Layout, Profile, ScreenRef, ScreenState,
};

/// A heartbeat within this long means online.
pub const ONLINE_SECS: i64 = 90;
/// A screen still drawing an older revision this long after the change is behind: an installed screen
/// takes a poll to fetch the change and sends a heartbeat as soon as it has it.
pub const CATCH_UP_SECS: i64 = 60;
/// A waiting screen that has not asked for this long is dropped.
pub const PENDING_TTL_SECS: i64 = 24 * 3600;
/// At most this many screens wait at once; more is a flood, not a household.
pub const MAX_PENDING: i64 = 20;
/// When that many wait, one that has not asked for this long gives its place to a new one.
pub const QUIET_SECS: i64 = 5 * 60;
/// A waiting screen asks every few seconds; that it did is written down this often.
const SEEN_EVERY_SECS: i64 = 30;

/// The outcome of an enrolment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Enrolled {
    Pending {
        code: String,
    },
    /// The key already belongs to a screen.
    Claimed,
}

/// Who a screen key belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenAuth {
    Screen(ScreenRef),
    Pending { code: String },
    Unknown,
}

/// A screen waiting to be claimed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingItem {
    pub code: String,
    pub profile: Profile,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    pub first_seen_at: String,
    /// What it read about its display, when it said.
    pub display: Option<DisplayInfo>,
}

/// A screen as the panel lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenSummary {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub layout: LayoutRef,
    /// A heartbeat within the last 90 seconds.
    pub online: bool,
    pub last_seen_at: Option<String>,
    /// What its last heartbeat said it was showing.
    pub page: Option<String>,
    /// When the screen said it switched to that page.
    pub page_since: Option<String>,
    /// That page's dwell in the screen's layout, seconds.
    pub dwell: Option<u32>,
    /// The layout revision the screen last said it was drawing.
    pub rev: Option<u64>,
    /// The layout's live revision: when it differs from `rev` the screen has not caught up.
    pub layout_rev: u64,
    /// Online and still drawing another revision `CATCH_UP_SECS` after the layout changed. A
    /// browser screen never is: the hub draws the live layout for it (its `rev` is the layout's).
    pub behind: bool,
    pub version: String,
    pub profile: Profile,
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identify_until: Option<String>,
    /// What the screen last read about its display (its enrolment, then each heartbeat that says);
    /// `null` for a screen that never said.
    pub display: Option<DisplayInfo>,
    /// How the owner set it to drive that page (`PATCH` with `display`).
    pub display_settings: DisplaySettings,
    /// While the panel fits the display: until when the screen shows the calibration card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibrate_until: Option<String>,
    /// How long its rotation has stood still under messages (W24), for the panel's countdown.
    pub hold: super::Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Online,
    Offline,
}

#[derive(Debug, Clone, Default)]
pub struct ScreenFilter {
    pub q: Option<String>,
    pub status: Option<Status>,
    pub page: Option<usize>,
}

/// What it takes to draw a screen's picture on the hub.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenRender {
    pub id: i64,
    pub name: String,
    pub layout: Layout,
    pub rev: u64,
    pub profile: Profile,
    /// The size its last heartbeat reported.
    pub screen_size: Option<(u32, u32)>,
    /// What it read about its display, and how it is set to drive it.
    pub display: Option<DisplayInfo>,
    pub display_settings: DisplaySettings,
    /// Showing the calibration card now.
    pub calibrating: bool,
}

fn check_profile(p: &Profile) -> Result<()> {
    for (k, v) in [("profile.width", p.width), ("profile.height", p.height)] {
        if !(64..=3840).contains(&v) {
            return Err(StoreError::invalid(k, "must be between 64 and 3840 pixels"));
        }
    }
    if p.refresh_secs == 0 {
        return Err(StoreError::invalid(
            "profile.refreshSecs",
            "must be at least 1 second",
        ));
    }
    Ok(())
}

const SUMMARY_SELECT: &str = "SELECT w.id, w.slug, w.name, l.slug, l.name, w.last_seen_at,
    w.last_heartbeat_json, l.rev, w.version, w.profile_json, w.address, w.identify_until,
    v.layout_json, w.display_json, w.display_settings_json, w.calibrate_until, v.created_at
    FROM screens w JOIN layouts l ON l.id = w.layout_id JOIN versions v ON v.id = l.current_version_id";

fn summary_row(r: &rusqlite::Row, now: i64) -> rusqlite::Result<ScreenSummary> {
    let last_seen: Option<i64> = r.get(5)?;
    let hb: Option<Heartbeat> = r
        .get::<_, Option<String>>(6)?
        .and_then(|j| serde_json::from_str(&j).ok());
    let profile: String = r.get(9)?;
    let identify: Option<i64> = r.get(11)?;
    let layout: Option<Layout> = serde_json::from_str(&r.get::<_, String>(12)?).ok();
    let dwell = hb.as_ref().and_then(|h| {
        layout
            .as_ref()
            .and_then(|l| l.slot(&h.page))
            .map(|s| s.dwell)
    });
    let online = last_seen.is_some_and(|t| now - t <= ONLINE_SECS);
    let layout_rev = r.get::<_, i64>(7)? as u64;
    let display: Option<DisplayInfo> = r
        .get::<_, Option<String>>(13)?
        .and_then(|j| serde_json::from_str(&j).ok());
    // A browser screen shows the hub's pictures of the live layout: it is always on its revision.
    let frame = display
        .as_ref()
        .is_some_and(|d| d.kind == vesper_types::DisplayKind::Browser);
    let rev = hb.as_ref().map(|h| if frame { layout_rev } else { h.rev });
    let changed_at: i64 = r.get(16)?;
    let behind =
        online && rev.is_some_and(|r| r != layout_rev) && now - changed_at >= CATCH_UP_SECS;
    Ok(ScreenSummary {
        id: r.get(0)?,
        slug: r.get(1)?,
        name: r.get(2)?,
        layout: LayoutRef {
            slug: r.get(3)?,
            name: r.get(4)?,
        },
        online,
        last_seen_at: last_seen.map(iso),
        page: hb.as_ref().map(|h| h.page.clone()),
        page_since: hb.as_ref().and_then(|h| h.page_since.clone()),
        dwell,
        rev,
        layout_rev,
        behind,
        version: r.get(8)?,
        profile: serde_json::from_str(&profile).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(9, rusqlite::types::Type::Text, Box::new(e))
        })?,
        address: r.get(10)?,
        identify_until: identify.filter(|t| *t > now).map(iso),
        display,
        display_settings: settings_of(r.get(14)?),
        calibrate_until: r.get::<_, Option<i64>>(15)?.filter(|t| *t > now).map(iso),
        hold: super::Hold::default(),
    })
}

/// A summary with its hold worked out (`summary_row` reads one row and cannot).
fn with_hold(c: &Connection, mut w: ScreenSummary, now: i64) -> Result<ScreenSummary> {
    w.hold = super::messages::hold_of(c, w.id, now)?;
    Ok(w)
}

/// Stored display settings; none (or unreadable) are the defaults.
fn settings_of(json: Option<String>) -> DisplaySettings {
    json.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn screen_by_slug(c: &Connection, slug: &str, now: i64) -> Result<ScreenSummary> {
    let w = c
        .query_row(
            &format!("{SUMMARY_SELECT} WHERE w.slug = ?1"),
            [slug],
            |r| summary_row(r, now),
        )
        .optional()?
        .ok_or_else(|| StoreError::NotFound(format!("no screen called {slug}")))?;
    with_hold(c, w, now)
}

impl Store {
    /// A screen says hello with its key hash. A new key waits with a fresh code; the same key
    /// again keeps its code (and refreshes what it said about itself); a claimed key is told so.
    pub fn enrol(
        &self,
        key_hash: &str,
        profile: &Profile,
        version: &str,
        suggested_name: Option<&str>,
        address: Option<&str>,
        display: Option<&DisplayInfo>,
    ) -> Result<Enrolled> {
        check_profile(profile)?;
        let now = self.now();
        let profile_json = super::to_json(profile);
        let display_json = display.map(super::to_json);
        let suggested = suggested_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(80).collect::<String>());
        self.with(|c| {
            let tx = c.transaction()?;
            if tx
                .query_row("SELECT id FROM screens WHERE key_hash = ?1", [key_hash], |r| r.get::<_, i64>(0))
                .optional()?
                .is_some()
            {
                tx.execute(
                    "UPDATE screens SET profile_json = ?2, version = ?3, display_json = COALESCE(?4, display_json) WHERE key_hash = ?1",
                    params![key_hash, profile_json, version, display_json],
                )?;
                tx.commit()?;
                return Ok(Enrolled::Claimed);
            }
            tx.execute(
                "DELETE FROM pending_screens WHERE last_seen_at < ?1",
                [now - PENDING_TTL_SECS],
            )?;
            let code: Option<String> = tx
                .query_row("SELECT code FROM pending_screens WHERE key_hash = ?1", [key_hash], |r| r.get(0))
                .optional()?;
            let code = match code {
                Some(code) => {
                    tx.execute(
                        "UPDATE pending_screens SET profile_json = ?2, version = ?3, suggested_name = ?4, address = ?5, last_seen_at = ?6, display_json = ?7 WHERE key_hash = ?1",
                        params![key_hash, profile_json, version, suggested, address, now, display_json],
                    )?;
                    code
                }
                None => {
                    let waiting: i64 = tx.query_row("SELECT COUNT(*) FROM pending_screens", [], |r| r.get(0))?;
                    // Anyone on the network can enrol, so made-up screens must not keep a real one
                    // out: the quietest goes. A real one it was would enrol again by itself.
                    if waiting >= MAX_PENDING
                        && tx.execute(
                            "DELETE FROM pending_screens WHERE key_hash = (SELECT key_hash FROM pending_screens WHERE last_seen_at < ?1 ORDER BY last_seen_at, first_seen_at LIMIT 1)",
                            [now - QUIET_SECS],
                        )? == 0
                    {
                        return Err(StoreError::TooMany(format!(
                            "{waiting} screens are already waiting to be claimed; claim or wait for them to expire"
                        )));
                    }
                    let code = loop {
                        let code = crate::keys::claim_code();
                        let used = tx
                            .query_row("SELECT 1 FROM pending_screens WHERE code = ?1", [&code], |r| r.get::<_, i64>(0))
                            .optional()?;
                        if used.is_none() {
                            break code;
                        }
                    };
                    tx.execute(
                        "INSERT INTO pending_screens (key_hash, code, profile_json, version, suggested_name, address, first_seen_at, last_seen_at, display_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)",
                        params![key_hash, code, profile_json, version, suggested, address, now, display_json],
                    )?;
                    code
                }
            };
            tx.commit()?;
            Ok(Enrolled::Pending { code })
        })
    }

    /// Who a screen key (by its hash) belongs to. A waiting screen that asks has been seen.
    pub fn screen_auth(&self, key_hash: &str) -> Result<ScreenAuth> {
        let now = self.now();
        self.with(|c| {
            if let Some(w) = c
                .query_row(
                    "SELECT id, slug, name FROM screens WHERE key_hash = ?1",
                    [key_hash],
                    |r| {
                        Ok(ScreenRef {
                            id: r.get(0)?,
                            slug: r.get(1)?,
                            name: r.get(2)?,
                        })
                    },
                )
                .optional()?
            {
                return Ok(ScreenAuth::Screen(w));
            }
            let waiting: Option<(String, i64)> = c
                .query_row(
                    "SELECT code, last_seen_at FROM pending_screens WHERE key_hash = ?1",
                    [key_hash],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            Ok(match waiting {
                Some((code, seen)) => {
                    if now - seen >= SEEN_EVERY_SECS {
                        c.execute(
                            "UPDATE pending_screens SET last_seen_at = ?2 WHERE key_hash = ?1",
                            params![key_hash, now],
                        )?;
                    }
                    ScreenAuth::Pending { code }
                }
                None => ScreenAuth::Unknown,
            })
        })
    }

    /// The display profile a waiting screen enrolled with (`None` once it is claimed, or for a key
    /// the hub does not know): a picture frame's claim card is drawn at that size and depth.
    pub fn pending_profile(&self, key_hash: &str) -> Result<Option<Profile>> {
        self.with(|c| {
            let p: Option<String> = c
                .query_row(
                    "SELECT profile_json FROM pending_screens WHERE key_hash = ?1",
                    [key_hash],
                    |r| r.get(0),
                )
                .optional()?;
            p.map(|j| {
                serde_json::from_str(&j)
                    .map_err(|e| StoreError::Db(format!("stored profile unreadable: {e}")))
            })
            .transpose()
        })
    }

    /// What a claimed screen should draw. An Identify asked for since its last fetch starts now,
    /// so a screen polling every ten seconds still shows its name for the full time.
    pub fn screen_state(&self, screen_id: i64) -> Result<ScreenState> {
        let now = self.now();
        self.with(|c| {
            c.execute(
                "UPDATE screens SET identify_until = ?2 + identify_requested, identify_requested = NULL WHERE id = ?1 AND identify_requested IS NOT NULL",
                params![screen_id, now],
            )?;
            type StateRow = (ScreenRef, String, Option<i64>, Option<String>, Option<i64>);
            let (screen, layout_slug, identify, settings, calibrate): StateRow = c
                .query_row(
                    "SELECT w.id, w.slug, w.name, l.slug, w.identify_until, w.display_settings_json, w.calibrate_until FROM screens w JOIN layouts l ON l.id = w.layout_id WHERE w.id = ?1",
                    [screen_id],
                    |r| {
                        Ok((
                            ScreenRef {
                                id: r.get(0)?,
                                slug: r.get(1)?,
                                name: r.get(2)?,
                            },
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                        ))
                    },
                )
                .optional()?
                .ok_or_else(|| StoreError::NotFound("this screen was forgotten".into()))?;
            let l = layout_by_slug(c, &layout_slug)?;
            Ok(ScreenState {
                screen,
                layout: l.layout,
                rev: l.rev,
                identify_until: identify.filter(|t| *t > now).map(iso),
                display_settings: settings_of(settings),
                calibrate_until: calibrate.filter(|t| *t > now).map(iso),
            })
        })
    }

    /// A screen's heartbeat: what it shows, at which revision, how big its screen is.
    pub fn heartbeat(&self, screen_id: i64, hb: &Heartbeat, address: Option<&str>) -> Result<()> {
        let now = self.now();
        self.with(|c| {
            c.execute(
                "UPDATE screens SET last_seen_at = ?2, last_heartbeat_json = ?3, version = CASE WHEN ?4 = '' THEN version ELSE ?4 END, address = COALESCE(?5, address), display_json = COALESCE(?6, display_json) WHERE id = ?1",
                params![screen_id, now, super::to_json(hb), hb.version, address, hb.display.as_ref().map(super::to_json)],
            )?;
            Ok(())
        })
    }

    /// Screens waiting to be claimed, oldest first.
    pub fn pending(&self) -> Result<Vec<PendingItem>> {
        let now = self.now();
        self.with(|c| {
            c.execute(
                "DELETE FROM pending_screens WHERE last_seen_at < ?1",
                [now - PENDING_TTL_SECS],
            )?;
            let mut st = c.prepare(
                "SELECT code, profile_json, version, suggested_name, address, first_seen_at, display_json FROM pending_screens ORDER BY first_seen_at, code",
            )?;
            let rows = st
                .query_map([], |r| {
                    let p: String = r.get(1)?;
                    Ok((
                        p,
                        PendingItem {
                            code: r.get(0)?,
                            profile: vesper_types::Profile {
                                width: 0,
                                height: 0,
                                depth: vesper_types::Depth::Rgb,
                                refresh_secs: 0,
                                animated: false,
                            },
                            version: r.get(2)?,
                            suggested_name: r.get(3)?,
                            address: r.get(4)?,
                            first_seen_at: iso(r.get(5)?),
                            display: r
                                .get::<_, Option<String>>(6)?
                                .and_then(|j| serde_json::from_str(&j).ok()),
                        },
                    ))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows.into_iter()
                .map(|(p, mut item)| {
                    item.profile = serde_json::from_str(&p)
                        .map_err(|e| StoreError::Db(format!("stored profile unreadable: {e}")))?;
                    Ok(item)
                })
                .collect()
        })
    }

    /// The owner claims a waiting screen by its code, names it (the installer's suggestion when
    /// left empty) and points it at a layout.
    pub fn claim(
        &self,
        code: &str,
        name: Option<&str>,
        layout_slug: &str,
    ) -> Result<ScreenSummary> {
        let now = self.now();
        let code = code.trim().to_ascii_uppercase();
        self.with(|c| {
            let tx = c.transaction()?;
            type Row = (String, String, String, Option<String>, Option<String>, Option<String>);
            let (key_hash, profile, version, suggested, address, display): Row = tx
                .query_row(
                    "SELECT key_hash, profile_json, version, suggested_name, address, display_json FROM pending_screens WHERE code = ?1",
                    [&code],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                )
                .optional()?
                .ok_or_else(|| StoreError::NotFound(format!("no screen is showing the code {code}")))?;
            let name = match name.map(str::trim).filter(|n| !n.is_empty()) {
                Some(n) => clean_name(n, "name")?,
                None => clean_name(suggested.as_deref().unwrap_or(""), "name")?,
            };
            let layout = layout_by_slug(&tx, layout_slug)
                .map_err(|_| StoreError::invalid("layout", format!("no layout called {layout_slug}")))?;
            // `/api/v1/screens/claim` is a route of its own.
            let base = match slugify(&name, "screen") {
                b if b == "claim" => "claim-screen".to_owned(),
                b => b,
            };
            let slug = unique_slug(&tx, "screens", &base)?;
            tx.execute(
                "INSERT INTO screens (slug, name, key_hash, layout_id, profile_json, version, address, claimed_at, display_json, held_through) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?8)",
                params![slug, name, key_hash, layout.id, profile, version, address, now, display],
            )?;
            tx.execute("DELETE FROM pending_screens WHERE key_hash = ?1", [&key_hash])?;
            let out = screen_by_slug(&tx, &slug, now)?;
            tx.commit()?;
            Ok(out)
        })
    }

    /// Screens by name; `q` matches the name, `status` online or offline.
    pub fn screens(&self, f: &ScreenFilter) -> Result<(Vec<ScreenSummary>, usize)> {
        let now = self.now();
        let (limit, offset) = page_bounds(f.page);
        let like = format!("%{}%", f.q.as_deref().unwrap_or("").trim());
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "{SUMMARY_SELECT} WHERE w.name LIKE ?1 ORDER BY w.name COLLATE NOCASE"
            ))?;
            let all: Vec<ScreenSummary> = st
                .query_map([&like], |r| summary_row(r, now))?
                .collect::<std::result::Result<_, _>>()?;
            let all: Vec<ScreenSummary> = all
                .into_iter()
                .filter(|w| match f.status {
                    None => true,
                    Some(Status::Online) => w.online,
                    Some(Status::Offline) => !w.online,
                })
                .collect();
            let total = all.len();
            let page = all
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|w| with_hold(c, w, now))
                .collect::<Result<_>>()?;
            Ok((page, total))
        })
    }

    /// Every screen, by name (`/metrics`).
    pub fn all_screens(&self) -> Result<Vec<ScreenSummary>> {
        let now = self.now();
        self.with(|c| {
            let mut st = c.prepare(&format!("{SUMMARY_SELECT} ORDER BY w.name COLLATE NOCASE"))?;
            let all: Vec<ScreenSummary> = st
                .query_map([], |r| summary_row(r, now))?
                .collect::<std::result::Result<_, _>>()?;
            all.into_iter().map(|w| with_hold(c, w, now)).collect()
        })
    }

    pub fn screen(&self, slug: &str) -> Result<ScreenSummary> {
        let now = self.now();
        self.with(|c| screen_by_slug(c, slug, now))
    }

    /// Rename a screen or point it at another layout. The slug stays.
    pub fn update_screen(
        &self,
        slug: &str,
        name: Option<&str>,
        layout: Option<&str>,
    ) -> Result<ScreenSummary> {
        let now = self.now();
        let name = name.map(|n| clean_name(n, "name")).transpose()?;
        self.with(|c| {
            let tx = c.transaction()?;
            screen_by_slug(&tx, slug, now)?;
            if let Some(n) = name {
                tx.execute(
                    "UPDATE screens SET name = ?2 WHERE slug = ?1",
                    params![slug, n],
                )?;
            }
            if let Some(l) = layout {
                let info = layout_by_slug(&tx, l)
                    .map_err(|_| StoreError::invalid("layout", format!("no layout called {l}")))?;
                tx.execute(
                    "UPDATE screens SET layout_id = ?2 WHERE slug = ?1",
                    params![slug, info.id],
                )?;
            }
            let out = screen_by_slug(&tx, slug, now)?;
            tx.commit()?;
            Ok(out)
        })
    }

    /// Set how a screen drives its display. `settings` must already be valid for the page the
    /// screen reported (`DisplaySettings::validate`); the screen picks them up within one poll.
    pub fn set_display(&self, slug: &str, settings: &DisplaySettings) -> Result<ScreenSummary> {
        let now = self.now();
        let json = (*settings != DisplaySettings::default()).then(|| super::to_json(settings));
        self.with(|c| {
            if c.execute(
                "UPDATE screens SET display_settings_json = ?2 WHERE slug = ?1",
                params![slug, json],
            )? == 0
            {
                return Err(StoreError::NotFound(format!("no screen called {slug}")));
            }
            screen_by_slug(c, slug, now)
        })
    }

    /// Forget a screen: its key stops working at once.
    pub fn forget(&self, slug: &str) -> Result<()> {
        self.with(|c| {
            if c.execute("DELETE FROM screens WHERE slug = ?1", [slug])? == 0 {
                return Err(StoreError::NotFound(format!("no screen called {slug}")));
            }
            Ok(())
        })
    }

    /// Ask a screen to show its name full screen for `secs`, counted from its next fetch.
    pub fn identify(&self, slug: &str, secs: i64) -> Result<()> {
        self.with(|c| {
            if c.execute(
                "UPDATE screens SET identify_requested = ?2 WHERE slug = ?1",
                params![slug, secs],
            )? == 0
            {
                return Err(StoreError::NotFound(format!("no screen called {slug}")));
            }
            Ok(())
        })
    }

    /// What the hub needs to draw a screen: by slug (the panel) or id (the screen itself).
    pub fn screen_render(&self, slug: Option<&str>, id: Option<i64>) -> Result<ScreenRender> {
        self.with(|c| {
            type RenderRow = (
                i64,
                String,
                String,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<i64>,
            );
            let row: Option<RenderRow> = c
                .query_row(
                    "SELECT w.id, w.name, l.slug, w.profile_json, w.last_heartbeat_json, w.display_json, w.display_settings_json, w.calibrate_until FROM screens w JOIN layouts l ON l.id = w.layout_id WHERE w.slug = ?1 OR w.id = ?2",
                    params![slug, id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
                )
                .optional()?;
            let (id, name, layout_slug, profile, hb, display, settings, calibrate): RenderRow =
                row.ok_or_else(|| StoreError::NotFound("no such screen".into()))?;
            let l = layout_by_slug(c, &layout_slug)?;
            let hb: Option<Heartbeat> = hb.and_then(|j| serde_json::from_str(&j).ok());
            Ok(ScreenRender {
                id,
                name,
                layout: l.layout,
                rev: l.rev,
                profile: serde_json::from_str(&profile)
                    .map_err(|e| StoreError::Db(format!("stored profile unreadable: {e}")))?,
                screen_size: hb
                    .filter(|h| h.width > 0 && h.height > 0)
                    .map(|h| (h.width, h.height)),
                display: display.and_then(|j: String| serde_json::from_str(&j).ok()),
                display_settings: settings_of(settings),
                calibrating: calibrate.is_some_and(|t| t > self.now()),
            })
        })
    }

    /// Show the calibration card on a screen for `secs` from now (calling again starts the time
    /// afresh); `None` ends it, and the screen goes back to its rotation.
    pub fn calibrate(&self, slug: &str, secs: Option<i64>) -> Result<ScreenSummary> {
        let now = self.now();
        self.with(|c| {
            if c.execute(
                "UPDATE screens SET calibrate_until = ?2 WHERE slug = ?1",
                params![slug, secs.map(|s| now + s)],
            )? == 0
            {
                return Err(StoreError::NotFound(format!("no screen called {slug}")));
            }
            screen_by_slug(c, slug, now)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::testing::store;
    use super::*;
    use crate::keys::hash;
    use std::sync::atomic::Ordering;
    use vesper_types::{Depth, ThemeChoice};

    pub fn profile() -> Profile {
        Profile {
            width: 1280,
            height: 800,
            depth: Depth::Rgb,
            refresh_secs: 1,
            animated: true,
        }
    }

    fn code(s: &Store, key: &str) -> String {
        match s
            .enrol(&hash(key), &profile(), "0.4.0", None, None, None)
            .unwrap()
        {
            Enrolled::Pending { code } => code,
            Enrolled::Claimed => panic!("already claimed"),
        }
    }

    /// Enrol `key` and claim it as `name` on `layout`.
    pub fn claimed(s: &Store, key: &str, name: &str, layout: &str) -> ScreenSummary {
        let c = code(s, key);
        s.claim(&c, Some(name), layout).unwrap()
    }

    #[test]
    fn enrolling_twice_keeps_the_code_and_codes_are_unique() {
        let (s, _) = store();
        let a = code(&s, "key-a");
        assert_eq!(code(&s, "key-a"), a);
        let b = code(&s, "key-b");
        assert_ne!(a, b);
        assert_eq!(a.len(), 6);
        assert!(!a.contains(['I', 'O', '0', '1']));
        assert_eq!(s.pending().unwrap().len(), 2);
        assert_eq!(
            s.screen_auth(&hash("key-a")).unwrap(),
            ScreenAuth::Pending { code: a }
        );
        assert_eq!(s.screen_auth(&hash("nobody")).unwrap(), ScreenAuth::Unknown);
    }

    #[test]
    fn a_waiting_screen_keeps_the_profile_it_enrolled_with() {
        let (s, _) = store();
        assert_eq!(s.pending_profile(&hash("key-a")).unwrap(), None);
        code(&s, "key-a");
        assert_eq!(s.pending_profile(&hash("key-a")).unwrap(), Some(profile()));
        let small = Profile {
            width: 800,
            height: 480,
            depth: Depth::Bw,
            refresh_secs: 60,
            animated: false,
        };
        s.enrol(&hash("key-a"), &small, "0.4.0", None, None, None)
            .unwrap();
        assert_eq!(s.pending_profile(&hash("key-a")).unwrap(), Some(small));
        // Claimed: no longer waiting.
        claimed(&s, "key-b", "Hall", "living-room");
        assert_eq!(s.pending_profile(&hash("key-b")).unwrap(), None);
    }

    #[test]
    fn a_suggested_name_waits_with_the_screen_and_fills_an_empty_claim() {
        let (s, _) = store();
        let Enrolled::Pending { code } = s
            .enrol(
                &hash("k"),
                &profile(),
                "0.4.0",
                Some(" Kitchen "),
                Some("192.168.1.40"),
                None,
            )
            .unwrap()
        else {
            panic!()
        };
        let p = &s.pending().unwrap()[0];
        assert_eq!(
            (p.suggested_name.as_deref(), p.address.as_deref()),
            (Some("Kitchen"), Some("192.168.1.40"))
        );
        let w = s.claim(&code.to_lowercase(), None, "living-room").unwrap();
        assert_eq!((w.name.as_str(), w.slug.as_str()), ("Kitchen", "kitchen"));
        assert_eq!(w.address.as_deref(), Some("192.168.1.40"));
    }

    #[test]
    fn a_bad_profile_is_refused_with_its_key() {
        let (s, _) = store();
        let mut p = profile();
        p.width = 10;
        let e = s.enrol(&hash("k"), &p, "", None, None, None).unwrap_err();
        assert!(
            matches!(&e, StoreError::Invalid { key, .. } if key == "profile.width"),
            "{e:?}"
        );
    }

    #[test]
    fn claim_moves_the_screen_out_of_waiting_and_binds_the_key() {
        let (s, _) = store();
        let w = claimed(&s, "key-a", "Kitchen", "living-room");
        assert_eq!(
            (
                w.slug.as_str(),
                w.layout.slug.as_str(),
                w.layout_rev,
                w.online
            ),
            ("kitchen", "living-room", 1, false)
        );
        assert!(s.pending().unwrap().is_empty());
        assert!(
            matches!(s.screen_auth(&hash("key-a")).unwrap(), ScreenAuth::Screen(r) if r.slug == "kitchen")
        );
        assert_eq!(
            s.enrol(&hash("key-a"), &profile(), "0.5.0", None, None, None)
                .unwrap(),
            Enrolled::Claimed
        );
        let st = s.screen_state(w.id).unwrap();
        assert_eq!((st.rev, st.screen.name.as_str()), (1, "Kitchen"));
        // Unknown codes and layouts say so.
        assert!(matches!(
            s.claim("ZZZZZZ", Some("X"), "living-room"),
            Err(StoreError::NotFound(_))
        ));
        let c = code(&s, "key-b");
        let e = s.claim(&c, Some("Desk"), "nope").unwrap_err();
        assert!(matches!(&e, StoreError::Invalid { key, .. } if key == "layout"));
        let e = s.claim(&c, None, "living-room").unwrap_err();
        assert!(matches!(&e, StoreError::Invalid { key, .. } if key == "name"));
        // Same name twice: a unique slug.
        assert_eq!(
            s.claim(&c, Some("Kitchen"), "living-room").unwrap().slug,
            "kitchen-2"
        );
    }

    #[test]
    fn forget_revokes_the_key() {
        let (s, _) = store();
        claimed(&s, "key-a", "Kitchen", "living-room");
        s.forget("kitchen").unwrap();
        assert_eq!(s.screen_auth(&hash("key-a")).unwrap(), ScreenAuth::Unknown);
        assert!(matches!(s.forget("kitchen"), Err(StoreError::NotFound(_))));
    }

    #[test]
    fn heartbeat_marks_the_screen_online_for_ninety_seconds() {
        let (s, t) = store();
        let w = claimed(&s, "key-a", "Kitchen", "living-room");
        assert_eq!(w.last_seen_at, None);
        let hb = Heartbeat {
            version: "0.5.1".into(),
            page: "markets".into(),
            rev: 1,
            width: 1680,
            height: 1050,
            uptime_secs: 60,
            page_since: Some("2027-01-15T07:59:58Z".into()),
            display: None,
        };
        s.heartbeat(w.id, &hb, Some("10.0.0.9")).unwrap();
        let w = s.screen("kitchen").unwrap();
        assert!(w.online);
        assert_eq!(
            (w.page.as_deref(), w.rev, w.version.as_str()),
            (Some("markets"), Some(1), "0.5.1")
        );
        assert_eq!(
            (w.page_since.as_deref(), w.dwell),
            (Some("2027-01-15T07:59:58Z"), Some(14))
        );
        assert_eq!(w.last_seen_at.as_deref(), Some("2027-01-15T08:00:00Z"));
        assert_eq!(
            s.screen_render(Some("kitchen"), None).unwrap().screen_size,
            Some((1680, 1050))
        );
        t.fetch_add(91, Ordering::SeqCst);
        assert!(!s.screen("kitchen").unwrap().online);
        let f = ScreenFilter {
            status: Some(Status::Online),
            ..Default::default()
        };
        assert_eq!(s.screens(&f).unwrap().1, 0);
    }

    /// An installed screen says which revision it draws; it is behind only when it still says an
    /// older one `CATCH_UP_SECS` after the change (a screen takes a poll to catch up). A browser screen
    /// is drawn by the hub from the live layout, so it is never behind.
    #[test]
    fn a_screen_is_behind_only_after_the_catch_up_time_and_a_browser_screen_never() {
        let (s, t) = store();
        let w = claimed(&s, "key-a", "Kitchen", "living-room");
        let beat = |rev: u64, display: Option<DisplayInfo>| Heartbeat {
            page: "now".into(),
            rev,
            display,
            ..Heartbeat::default()
        };
        s.heartbeat(w.id, &beat(1, None), None).unwrap();
        assert!(!s.screen("kitchen").unwrap().behind);
        let l = s.layout("living-room").unwrap();
        let mut next = l.layout.clone();
        next.theme = vesper_types::ThemeChoice::Night;
        s.save_layout("living-room", &next, l.rev, None).unwrap();
        let k = s.screen("kitchen").unwrap();
        assert_eq!(
            (k.rev, k.layout_rev, k.behind),
            (Some(1), 2, false),
            "just changed"
        );
        t.fetch_add(CATCH_UP_SECS - 1, Ordering::SeqCst);
        s.heartbeat(w.id, &beat(1, None), None).unwrap();
        assert!(!s.screen("kitchen").unwrap().behind);
        t.fetch_add(2, Ordering::SeqCst);
        s.heartbeat(w.id, &beat(1, None), None).unwrap();
        assert!(s.screen("kitchen").unwrap().behind, "still on the old one");
        s.heartbeat(w.id, &beat(2, None), None).unwrap();
        assert!(!s.screen("kitchen").unwrap().behind);
        // Offline is said by its own status, not as behind.
        s.heartbeat(w.id, &beat(1, None), None).unwrap();
        t.fetch_add(ONLINE_SECS + 1, Ordering::SeqCst);
        assert!(!s.screen("kitchen").unwrap().behind);
        // A browser screen: the hub draws the live layout for it.
        let browser = DisplayInfo {
            kind: vesper_types::DisplayKind::Browser,
            ..Default::default()
        };
        s.heartbeat(w.id, &beat(0, Some(browser)), None).unwrap();
        let k = s.screen("kitchen").unwrap();
        assert_eq!((k.rev, k.behind), (Some(2), false));
    }

    fn tv(mode: (u32, u32, u32)) -> DisplayInfo {
        use vesper_types::{DisplayKind, DisplayMode, SizeMm};
        DisplayInfo {
            kind: DisplayKind::Drm,
            connector: Some("HDMI-A-1".into()),
            mode: Some(DisplayMode::new(mode.0, mode.1, mode.2)),
            preferred: Some(DisplayMode::new(3840, 2160, 30)),
            modes: vec![
                DisplayMode::new(3840, 2160, 30),
                DisplayMode::new(1920, 1080, 60),
            ],
            size_mm: Some(SizeMm {
                width: 1210,
                height: 680,
            }),
            pixel_ratio: None,
            fallback: None,
            browser: None,
        }
    }

    #[test]
    fn what_a_screen_reads_about_its_page_follows_it_from_enrolment_to_heartbeats() {
        let (s, _) = store();
        let first = tv((3840, 2160, 30));
        let Enrolled::Pending { code } = s
            .enrol(&hash("k"), &profile(), "0.5.0", None, None, Some(&first))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(s.pending().unwrap()[0].display.as_ref(), Some(&first));
        let w = s.claim(&code, Some("Living room"), "living-room").unwrap();
        assert_eq!(w.display.as_ref(), Some(&first), "the claim keeps it");
        // A heartbeat that says replaces it; one that does not (an older screen) leaves it.
        let now = tv((1920, 1080, 60));
        let hb = Heartbeat {
            display: Some(now.clone()),
            ..Heartbeat::default()
        };
        s.heartbeat(w.id, &hb, None).unwrap();
        assert_eq!(s.screen(&w.slug).unwrap().display, Some(now.clone()));
        s.heartbeat(w.id, &Heartbeat::default(), None).unwrap();
        assert_eq!(s.screen(&w.slug).unwrap().display, Some(now));
        let v = serde_json::to_value(s.screen(&w.slug).unwrap()).unwrap();
        assert_eq!(v["display"]["connector"], "HDMI-A-1");
        assert_eq!(v["display"]["sizeMm"]["width"], 1210);
        // A screen that never said has none.
        let quiet = claimed(&s, "key-q", "Desk", "living-room");
        assert_eq!(quiet.display, None);
        assert!(serde_json::to_value(&quiet).unwrap()["display"].is_null());
    }

    #[test]
    fn identify_starts_its_seconds_when_the_screen_next_asks() {
        let (s, t) = store();
        let w = claimed(&s, "key-a", "Kitchen", "living-room");
        s.identify("kitchen", 10).unwrap();
        // The screen polls nine seconds later: it still gets its full ten seconds.
        t.fetch_add(9, Ordering::SeqCst);
        assert_eq!(
            s.screen_state(w.id).unwrap().identify_until.as_deref(),
            Some("2027-01-15T08:00:19Z")
        );
        // Asking again within them does not restart them.
        t.fetch_add(5, Ordering::SeqCst);
        assert_eq!(
            s.screen_state(w.id).unwrap().identify_until.as_deref(),
            Some("2027-01-15T08:00:19Z")
        );
        t.fetch_add(6, Ordering::SeqCst);
        assert_eq!(s.screen_state(w.id).unwrap().identify_until, None);
        assert!(matches!(
            s.identify("nope", 10),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn a_screen_follows_its_layout_and_can_be_moved_and_renamed() {
        let (s, _) = store();
        let w = claimed(&s, "key-a", "Kitchen", "living-room");
        let l = Layout {
            theme: ThemeChoice::Night,
            ..Layout::default()
        };
        let saved = s.save_layout("living-room", &l, 1, None).unwrap();
        assert_eq!(saved.applied_to, 1);
        assert_eq!(
            s.screen_state(w.id).unwrap().layout.theme,
            ThemeChoice::Night
        );
        s.create_layout("Desk", None).unwrap();
        let w2 = s
            .update_screen("kitchen", Some("Fridge"), Some("desk"))
            .unwrap();
        assert_eq!(
            (w2.slug.as_str(), w2.name.as_str(), w2.layout.slug.as_str()),
            ("kitchen", "Fridge", "desk")
        );
        let e = s.update_screen("kitchen", None, Some("nope")).unwrap_err();
        assert!(matches!(&e, StoreError::Invalid { key, .. } if key == "layout"));
    }

    #[test]
    fn waiting_screens_expire_and_are_capped() {
        let (s, t) = store();
        code(&s, "old");
        t.fetch_add(PENDING_TTL_SECS + 1, Ordering::SeqCst);
        assert!(s.pending().unwrap().is_empty());
        for i in 0..MAX_PENDING {
            code(&s, &format!("k{i}"));
        }
        assert!(matches!(
            s.enrol(&hash("one-more"), &profile(), "", None, None, None),
            Err(StoreError::TooMany(_))
        ));
        // A screen already waiting can still enrol again.
        code(&s, "k0");
    }

    /// A flood of made-up screens must not keep a real one out for a day: what has gone quiet
    /// makes room, and a screen that still asks keeps its place and its code.
    #[test]
    fn a_full_waiting_list_gives_up_the_quietest_screen_never_one_still_asking() {
        let (s, t) = store();
        let real = code(&s, "real");
        for i in 1..MAX_PENDING {
            t.fetch_add(1, Ordering::SeqCst);
            code(&s, &format!("junk{i}"));
        }
        let polls = |secs: i64| {
            for _ in 0..secs / 10 {
                t.fetch_add(10, Ordering::SeqCst);
                let a = s.screen_auth(&hash("real")).unwrap();
                assert_eq!(a, ScreenAuth::Pending { code: real.clone() });
            }
        };
        polls(QUIET_SECS + 20);
        code(&s, "new");
        assert_eq!(s.screen_auth(&hash("junk1")).unwrap(), ScreenAuth::Unknown);
        assert!(matches!(
            s.screen_auth(&hash("junk2")).unwrap(),
            ScreenAuth::Pending { .. }
        ));
        assert_eq!(s.pending().unwrap().len() as i64, MAX_PENDING);
        // A screen that only asks for its state is still there after a day.
        polls(PENDING_TTL_SECS + 60);
        let left = s.pending().unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].code, real);
    }

    #[test]
    fn screens_list_searches_and_pages() {
        let (s, _) = store();
        claimed(&s, "a", "Kitchen", "living-room");
        claimed(&s, "b", "Desk", "living-room");
        let (items, total) = s.screens(&ScreenFilter::default()).unwrap();
        assert_eq!(total, 2);
        assert_eq!(items[0].name, "Desk");
        let f = ScreenFilter {
            q: Some("kit".into()),
            ..Default::default()
        };
        assert_eq!(s.screens(&f).unwrap().0[0].slug, "kitchen");
    }
}
