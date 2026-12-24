//! `/api/v1/calendars` (decisions D48 to D50, W34): the calendar feeds the screens show, and the
//! owner adding, changing and removing them from the panel.
//!
//! Two sources share one list: the config file's feeds (read-only here, changed in the file)
//! and the panel's, kept in the hub's database. A panel feed is a pasted link (an ICS or webcal
//! address) or a calendar on a CalDAV account (iCloud, or a server the owner names). Links and
//! passwords are sealed before they are stored (`crate::secret`) and never come back out: an
//! answer shows a link as its host and an account as its provider, username and server host.
//!
//! Every route is the owner's (the session cookie, and a JSON body for every write, as every
//! other panel write). A failed read of a link or a server is a 422 `{ error, key }`, never a
//! 401: a server refusing the password is not the panel's sign-in running out.

use super::{blocking, hub, ApiError, ApiResult, JsonBody};
use crate::auth::Owner;
use crate::caldav::{self, Account, DavError, Found, Provider};
use crate::routes::AppState;
use crate::secret::{aad, Hidden};
use crate::store::{ConfigFeeds, NewCalendar, PanelFeed, PanelSource};
use crate::widgets::calendar::{panel_key, Live, Mode, OVER_LIMIT};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Digest;
use std::sync::Arc;
use std::time::Duration;
use vesper_types::{FeedStatus, MarkerColour};

/// The largest request body: a few short fields, or a list of chosen calendars.
pub const BODY_MAX: usize = 32 * 1024;
/// The longest username.
pub const USERNAME_MAX: usize = 254;
/// The longest password.
pub const PASSWORD_MAX: usize = 256;
/// The longest link or server address.
pub const URL_MAX: usize = caldav::MAX_URL;
/// How long a change waits for the hub's read of what it added before answering; past it the
/// read goes on and the screens get the feed at a later poll.
const SETTLE: Duration = Duration::from_secs(10);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/calendars", get(list))
        .route("/api/v1/calendars/link", post(add_link))
        .route("/api/v1/calendars/discover", post(discover))
        .route("/api/v1/calendars/accounts", post(add_account))
        .route(
            "/api/v1/calendars/accounts/{id}/sign-in",
            post(sign_in_again),
        )
        .route("/api/v1/calendars/{id}", patch(edit).delete(remove))
        .layer(DefaultBodyLimit::max(BODY_MAX))
}

fn live(s: &AppState) -> ApiResult<&Arc<Live>> {
    hub(s)?.calendars.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "this hub does not keep calendars from the panel",
        )
    })
}

fn invalid(key: &str, message: impl Into<String>) -> ApiError {
    ApiError::keyed(StatusCode::UNPROCESSABLE_ENTITY, key, message)
}

/// The config's feeds, as the panel's must fit beside them.
fn config_feeds(l: &Live) -> ConfigFeeds {
    let feeds = &l.config().feeds;
    ConfigFeeds {
        names: feeds.iter().map(|f| f.name.clone()).collect(),
        colours: feeds.iter().map(|f| f.colour).collect(),
    }
}

fn colour_of(v: Option<&str>, key: &str) -> ApiResult<Option<MarkerColour>> {
    match v.map(str::trim).filter(|c| !c.is_empty()) {
        None => Ok(None),
        Some(c) => MarkerColour::parse(c).map(Some).ok_or_else(|| {
            invalid(
                key,
                "Pick one of the eight colours: blue, orange, green, pink, yellow, purple, teal or red",
            )
        }),
    }
}

/// A pasted link, checked: `http(s)://`, or `webcal(s)://` read as `https://`; with a host; at
/// most [`URL_MAX`] characters. The address to read, and its host as shown.
pub fn parse_link(s: &str) -> ApiResult<(String, String)> {
    let s = s.trim();
    let paste = || {
        invalid(
            "url",
            "Paste the calendar's link: it starts with https:// or webcal://",
        )
    };
    if s.is_empty() {
        return Err(paste());
    }
    if s.chars().count() > URL_MAX {
        return Err(invalid("url", "That link is too long"));
    }
    let (scheme, rest) = s.split_once("://").ok_or_else(paste)?;
    let text = match scheme.to_ascii_lowercase().as_str() {
        "webcal" | "webcals" => format!("https://{rest}"),
        "http" | "https" => s.to_owned(),
        _ => return Err(paste()),
    };
    let u = url::Url::parse(&text).map_err(|_| paste())?;
    if !matches!(u.scheme(), "http" | "https") || u.host().is_none() {
        return Err(paste());
    }
    Ok((u.to_string(), caldav::host_of(&u)))
}

/// A read error in plain words for the panel. The words never hold the link.
fn link_error(e: &str) -> String {
    if !crate::widgets::calendar::wrong_link(e) {
        return format!("Can't read that link: {e}");
    }
    let mut said = e.to_owned();
    if let Some(first) = said.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    format!("{said}. Copy the calendar's own ICS or webcal link")
}

/// The id the panel uses for a calendar found on an account: not its address, which stays on
/// the hub.
fn found_id(u: &url::Url) -> String {
    let d = sha2::Sha256::digest(u.as_str().as_bytes());
    crate::keys::hex(d.get(..12).unwrap_or(&d))
}

fn dav_error(provider: Provider, e: DavError) -> ApiError {
    match e {
        DavError::Server(m) => invalid("server", m),
        DavError::Refused(m) => invalid("password", m),
        DavError::Forbidden(m) | DavError::Other(m) => invalid(
            match provider {
                Provider::Icloud => "provider",
                Provider::Caldav => "server",
            },
            m,
        ),
    }
}

// ── the list ────────────────────────────────────────────────────────────────

fn status_json(s: Option<&FeedStatus>) -> Value {
    match s {
        None => Value::Null,
        Some(s) => json!({
            "updatedAt": s.updated_at,
            "events": s.events,
            "upcoming": s.upcoming,
            "skipped": s.skipped,
            "firstOnly": s.first_only,
            "stale": s.stale,
            "error": s.error,
        }),
    }
}

fn panel_json(f: &PanelFeed, status: Option<&FeedStatus>) -> Value {
    let (kind, account) = match &f.source {
        PanelSource::Link(_) => ("link", Value::Null),
        PanelSource::CalDav { account, .. } => (
            "caldav",
            json!({
                "id": account.id,
                "provider": account.provider,
                "username": account.username,
                "server": url::Url::parse(&account.server)
                    .map(|u| caldav::host_of(&u))
                    .unwrap_or_default(),
            }),
        ),
    };
    json!({
        "id": f.id,
        "source": "panel",
        "kind": kind,
        "name": f.name,
        "colour": f.colour,
        "host": f.host,
        "account": account,
        "status": status_json(status),
    })
}

async fn list(State(s): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    let l = live(&s)?;
    let statuses = l.statuses();
    let mut feeds: Vec<Value> = l
        .config()
        .feeds
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let host = url::Url::parse(&f.url)
                .map(|u| caldav::host_of(&u))
                .unwrap_or_default();
            json!({
                "id": Value::Null,
                "source": "config",
                "kind": "link",
                "name": f.name,
                "colour": f.colour,
                "host": host,
                "account": Value::Null,
                "status": status_json(statuses.get(&format!("config:{i}"))),
            })
        })
        .collect();
    let panel = blocking(&hub(&s)?.store, |st| st.calendar_feeds()).await?;
    let room = l.room();
    feeds.extend(panel.iter().enumerate().map(|(i, f)| {
        // One that fits now that another went is waiting to be read, not over the limit.
        let status = statuses
            .get(&panel_key(f.id))
            .filter(|s| i >= room || s.error.as_deref() != Some(OVER_LIMIT));
        panel_json(f, status)
    }));
    Ok(Json(json!({
        "feeds": feeds,
        "max": crate::config::FEEDS_MAX,
        "homeZone": l.config().home_zone.name(),
        "horizonDays": l.config().horizon_days,
        "icloudHelp": caldav::ICLOUD_HELP,
    })))
}

/// After a change: a round reading what is new, waited for a little so the answer and the next
/// list show it.
async fn settle(l: &Arc<Live>) {
    let me = l.clone();
    let round = tokio::spawn(async move { me.refresh(Mode::Due).await });
    let _ = tokio::time::timeout(SETTLE, round).await;
}

// ── a link ──────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkBody {
    url: String,
    name: String,
    #[serde(default)]
    colour: Option<String>,
}

async fn add_link(
    State(s): State<AppState>,
    _: Owner,
    JsonBody(body): JsonBody<LinkBody>,
) -> ApiResult<Response> {
    let l = live(&s)?;
    let colour = colour_of(body.colour.as_deref(), "colour")?;
    let (url, host) = parse_link(&body.url)?;
    let secrets = l
        .panel()
        .map(|p| p.secrets.clone())
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "this hub keeps no calendars"))?;
    // Read once with every feed's limits; nothing is saved unless it reads.
    let (cal, upcoming) = l
        .test_link(&url)
        .await
        .map_err(|e| invalid("url", link_error(&e)))?;
    let events = cal.event_count();
    let cfg = config_feeds(l);
    let (name, sealed_url) = (body.name, url);
    let feed = blocking(&hub(&s)?.store, move |st| {
        st.add_link_feed(&cfg, &name, colour, &host, &|id| {
            secrets.seal(&aad("calendar_feeds", id, "link"), &sealed_url)
        })
    })
    .await?;
    l.seed(&panel_key(feed.id), cal, l.now());
    settle(l).await;
    let status = l.statuses().get(&panel_key(feed.id)).cloned();
    let mut out = panel_json(&feed, status.as_ref());
    out["test"] = json!({ "events": events, "upcoming": upcoming });
    Ok((StatusCode::CREATED, Json(out)).into_response())
}

// ── an account ──────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignInBody {
    provider: String,
    #[serde(default)]
    server: Option<String>,
    username: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chosen {
    id: String,
    name: String,
    #[serde(default)]
    colour: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountBody {
    provider: String,
    #[serde(default)]
    server: Option<String>,
    username: String,
    password: String,
    calendars: Vec<Chosen>,
}

/// The account a sign-in names, checked; nothing is sent yet.
fn account_of(
    provider: &str,
    server: Option<&str>,
    username: &str,
    password: &str,
) -> ApiResult<Account> {
    let provider = Provider::parse(provider)
        .ok_or_else(|| invalid("provider", "Choose iCloud or Other server"))?;
    let username = username.trim();
    if username.is_empty() {
        return Err(invalid(
            "username",
            match provider {
                Provider::Icloud => "Enter your Apple ID",
                Provider::Caldav => "Enter your username",
            },
        ));
    }
    if username.chars().count() > USERNAME_MAX || username.chars().any(char::is_control) {
        return Err(invalid(
            "username",
            format!("A username is at most {USERNAME_MAX} characters, on one line"),
        ));
    }
    let password = password.trim();
    if password.is_empty() {
        return Err(invalid(
            "password",
            match provider {
                Provider::Icloud => "Enter an app-specific password",
                Provider::Caldav => "Enter your password",
            },
        ));
    }
    if password.chars().count() > PASSWORD_MAX || password.chars().any(char::is_control) {
        return Err(invalid(
            "password",
            format!("A password is at most {PASSWORD_MAX} characters, on one line"),
        ));
    }
    let server = server.unwrap_or_default();
    if provider == Provider::Caldav && server.chars().count() > URL_MAX {
        return Err(invalid("server", "That address is too long"));
    }
    Account::new(provider, server, username, Hidden::new(password))
        .map_err(|e| dav_error(provider, e))
}

async fn found_on(l: &Live, a: &Account) -> ApiResult<Vec<Found>> {
    a.discover(&*l.http())
        .await
        .map_err(|e| dav_error(a.provider, e))
}

async fn discover(
    State(s): State<AppState>,
    _: Owner,
    JsonBody(body): JsonBody<SignInBody>,
) -> ApiResult<Json<Value>> {
    let l = live(&s)?;
    let a = account_of(
        &body.provider,
        body.server.as_deref(),
        &body.username,
        &body.password,
    )?;
    let found = found_on(l, &a).await?;
    let (provider, server, username) = (
        a.provider.id().to_owned(),
        a.server.to_string(),
        a.username.clone(),
    );
    let added = blocking(&hub(&s)?.store, move |st| {
        st.account_calendars(&provider, &server, &username)
    })
    .await?;
    let calendars: Vec<Value> = found
        .iter()
        .map(|f| {
            json!({
                "id": found_id(&f.url),
                "name": f.name,
                "colour": f.colour,
                "host": f.host,
                "added": added.iter().any(|u| u == f.url.as_str()),
            })
        })
        .collect();
    Ok(Json(json!({
        "account": {
            "provider": a.provider.id(),
            "username": a.username,
            "server": a.host(),
        },
        "calendars": calendars,
    })))
}

async fn add_account(
    State(s): State<AppState>,
    _: Owner,
    JsonBody(body): JsonBody<AccountBody>,
) -> ApiResult<Response> {
    let l = live(&s)?;
    if body.calendars.is_empty() {
        return Err(invalid("calendars", "Choose at least one calendar"));
    }
    if body.calendars.len() > caldav::MAX_CALENDARS {
        return Err(invalid(
            "calendars",
            format!("At most {} calendars at once", caldav::MAX_CALENDARS),
        ));
    }
    let mut colours = Vec::with_capacity(body.calendars.len());
    for (i, c) in body.calendars.iter().enumerate() {
        colours.push(colour_of(
            c.colour.as_deref(),
            &format!("calendars[{i}].colour"),
        )?);
    }
    let a = account_of(
        &body.provider,
        body.server.as_deref(),
        &body.username,
        &body.password,
    )?;
    let secrets = l
        .panel()
        .map(|p| p.secrets.clone())
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "this hub keeps no calendars"))?;
    // Found again, so only a calendar the server lists is read with the password.
    let found = found_on(l, &a).await?;
    let mut news = Vec::with_capacity(body.calendars.len());
    for (i, (c, colour)) in body.calendars.iter().zip(colours).enumerate() {
        let f = found
            .iter()
            .find(|f| found_id(&f.url) == c.id)
            .ok_or_else(|| {
                invalid(
                    &format!("calendars[{i}]"),
                    "That calendar is not on the account any more: find calendars again",
                )
            })?;
        news.push(NewCalendar {
            name: c.name.clone(),
            colour: colour.or(f.colour),
            host: f.host.clone(),
            calendar: f.url.to_string(),
        });
    }
    let cfg = config_feeds(l);
    let (provider, server, username, password) = (
        a.provider.id().to_owned(),
        a.server.to_string(),
        a.username.clone(),
        a.password.clone(),
    );
    let feeds = blocking(&hub(&s)?.store, move |st| {
        st.add_calendar_account(
            &cfg,
            &provider,
            &server,
            &username,
            &|id| secrets.seal(&aad("calendar_accounts", id, "password"), password.expose()),
            &news,
        )
    })
    .await?;
    // The account's other calendars read with the new password too.
    let all = blocking(&hub(&s)?.store, |st| st.calendar_feeds()).await?;
    let account = feeds.first().and_then(|f| match &f.source {
        PanelSource::CalDav { account, .. } => Some(account.id),
        PanelSource::Link(_) => None,
    });
    l.mark_due(all.iter().filter_map(|f| match &f.source {
        PanelSource::CalDav { account: a, .. } if Some(a.id) == account => Some(panel_key(f.id)),
        _ => None,
    }));
    settle(l).await;
    let statuses = l.statuses();
    let out: Vec<Value> = feeds
        .iter()
        .map(|f| panel_json(f, statuses.get(&panel_key(f.id))))
        .collect();
    Ok((StatusCode::CREATED, Json(json!({ "feeds": out }))).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordBody {
    password: String,
}

fn id_of(id: &str, what: &str) -> ApiResult<i64> {
    id.parse::<i64>().map_err(|_| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            format!("No such {what}. A calendar from the config file is changed in the file"),
        )
    })
}

async fn sign_in_again(
    State(s): State<AppState>,
    _: Owner,
    Path(id): Path<String>,
    JsonBody(body): JsonBody<PasswordBody>,
) -> ApiResult<StatusCode> {
    let l = live(&s)?;
    let id = id_of(&id, "account")?;
    let row = blocking(&hub(&s)?.store, move |st| st.calendar_account(id)).await?;
    let a = account_of(
        &row.provider,
        Some(&row.server),
        &row.username,
        &body.password,
    )?;
    let secrets = l
        .panel()
        .map(|p| p.secrets.clone())
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "this hub keeps no calendars"))?;
    // Checked by finding the calendars before anything is saved.
    found_on(l, &a).await?;
    let password = a.password.clone();
    blocking(&hub(&s)?.store, move |st| {
        st.set_account_password(id, &|row| {
            secrets.seal(
                &aad("calendar_accounts", row, "password"),
                password.expose(),
            )
        })
    })
    .await?;
    let all = blocking(&hub(&s)?.store, |st| st.calendar_feeds()).await?;
    l.mark_due(all.iter().filter_map(|f| match &f.source {
        PanelSource::CalDav { account, .. } if account.id == id => Some(panel_key(f.id)),
        _ => None,
    }));
    settle(l).await;
    Ok(StatusCode::NO_CONTENT)
}

// ── one feed ────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    colour: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

async fn edit(
    State(s): State<AppState>,
    _: Owner,
    Path(id): Path<String>,
    JsonBody(body): JsonBody<EditBody>,
) -> ApiResult<Json<Value>> {
    let l = live(&s)?;
    let id = id_of(&id, "calendar")?;
    let colour = colour_of(body.colour.as_deref(), "colour")?;
    let secrets = l
        .panel()
        .map(|p| p.secrets.clone())
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "this hub keeps no calendars"))?;
    // A new link is read first, as an added one is; the feed must be a link feed.
    let link = match body.url.as_deref() {
        None => None,
        Some(u) => {
            let feeds = blocking(&hub(&s)?.store, |st| st.calendar_feeds()).await?;
            match feeds.iter().find(|f| f.id == id) {
                None => {
                    return Err(ApiError::new(StatusCode::NOT_FOUND, "No such calendar"));
                }
                Some(f) if !matches!(f.source, PanelSource::Link(_)) => {
                    return Err(invalid(
                        "url",
                        "This calendar comes from an account: sign in again instead",
                    ));
                }
                Some(_) => {}
            }
            let (url, host) = parse_link(u)?;
            let (cal, _) = l
                .test_link(&url)
                .await
                .map_err(|e| invalid("url", link_error(&e)))?;
            Some((url, host, cal))
        }
    };
    let cfg = config_feeds(l);
    let name = body.name;
    let sealed = link.as_ref().map(|(u, h, _)| (u.clone(), h.clone()));
    let feed = blocking(&hub(&s)?.store, move |st| {
        let seal = |row: i64| match &sealed {
            Some((u, _)) => secrets.seal(&aad("calendar_feeds", row, "link"), u),
            None => Err("no link".to_owned()),
        };
        st.edit_calendar_feed(
            &cfg,
            id,
            name.as_deref(),
            colour,
            sealed
                .as_ref()
                .map(|(_, h)| (h.as_str(), &seal as crate::store::Seal)),
        )
    })
    .await?;
    if let Some((_, _, cal)) = link {
        l.seed(&panel_key(id), cal, l.now());
    }
    settle(l).await;
    let status = l.statuses().get(&panel_key(id)).cloned();
    Ok(Json(panel_json(&feed, status.as_ref())))
}

async fn remove(
    State(s): State<AppState>,
    _: Owner,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let l = live(&s)?;
    let id = id_of(&id, "calendar")?;
    let account_removed = blocking(&hub(&s)?.store, move |st| st.remove_calendar_feed(id)).await?;
    l.forget(&panel_key(id));
    settle(l).await;
    Ok(Json(json!({ "accountRemoved": account_removed })))
}
