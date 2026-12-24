//! The hub's HTTP API: the owner's routes (behind a session cookie) and the screens' routes
//! (behind a screen key). Mounted only when the hub is on (`DATA_DIR` set).
//!
//! Every answer is JSON in camelCase; every error is `{ "error": "<plain words>", "key"?:
//! "<dotted path>" }`. Handlers call the store inside `spawn_blocking`.

use crate::auth::{self, Editor, Owner, Reader, Screen};
use crate::keys;
use crate::render::{self, CardText, Rect, Shot};
use crate::routes::AppState;
use crate::store::{
    self, LayoutFrom, ScreenFilter, Status, Store, StoreError, TemplateFrom, Throttle,
    VersionFilter,
};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Digest;
use std::sync::Arc;
use vesper_core::panel::Fit;
use vesper_core::scene::{self, Model, Page};
use vesper_types::{
    DataKey, Depth, DisplaySettings, Enrol, EnrolReply, Heartbeat, Layout, LayoutError, WidgetSet,
};

pub mod agents;
mod before_0_7;
mod calendars;
mod mcp;
mod messages;
pub mod password;
mod photos;
mod tools;
pub use messages::{parse_message_token, Limiter, Sent, TOKEN_MIN, TOKEN_SENDS_PER_MINUTE};

#[cfg(test)]
mod calendars_tests;
#[cfg(test)]
mod messages_tests;
#[cfg(test)]
mod password_tests;
#[cfg(test)]
mod photos_tests;
#[cfg(test)]
pub(crate) mod tests;

/// How long Identify shows a screen's name.
pub const IDENTIFY_SECS: i64 = 10;
/// How long a calibration session lasts unless it is ended sooner.
pub const CALIBRATE_SECS: i64 = 300;

/// Everything the hub adds to the server.
#[derive(Clone)]
pub struct Hub {
    pub store: Store,
    /// `VESPER_PASSWORD_HASH`, an argon2id PHC string; `None`: the password chosen in the panel.
    pub password_hash: Option<Arc<str>>,
    /// Add `Secure` to the session cookie (behind TLS).
    pub cookie_secure: bool,
    pub throttle: Arc<Throttle>,
    /// One password check at a time: argon2 takes about 19 MiB for each, and a burst of them at
    /// once would run the hub out of memory.
    pub password_checks: Arc<tokio::sync::Semaphore>,
    /// `VESPER_TRUSTED_PROXIES`: whose `X-Forwarded-For` names the client (see `auth::client_ip`).
    pub trusted_proxies: Arc<[ipnet::IpNet]>,
    /// Renderers for mirrors, previews and frames.
    pub frames: Arc<render::Frames>,
    /// `VESPER_PANEL_URL`: the owner's panel, for the claim card's QR and address. `None`: the
    /// card shows the code alone.
    pub panel_url: Option<Arc<str>>,
    /// The SHA-256 of `VESPER_MESSAGE_TOKEN` (the token itself is not kept); `None`: messages
    /// come from the panel only.
    pub message_token: Option<Arc<[u8; 32]>>,
    /// The hash of the key in `DATA_DIR/local-key`, new at every start: the `vesper` command on
    /// this machine (in the container) is the owner with it, and needs no key of its own.
    pub local_key: Option<Arc<str>>,
    /// Sends with the message token in the last minute.
    pub message_limit: Arc<Limiter>,
    /// Messages sent since start, by sender (`/metrics`).
    pub messages_sent: Arc<Sent>,
    /// `widgets.photos`: the sources, the order and the prepared pictures (D41); `None` when
    /// the config has no photos.
    pub photos: Option<Arc<crate::photos::Photos>>,
    /// Every calendar feed, the config's and the panel's, read by the hub itself (W34, D48);
    /// `None` leaves the config's to the registry (tests, and a hub made without one).
    pub calendars: Option<Arc<crate::widgets::calendar::Live>>,
}

/// The most characters `VESPER_PANEL_URL` may have: the claim link must fit a QR that scans
/// from across a room.
pub const MAX_PANEL_URL: usize = 100;

/// `VESPER_PANEL_URL` as the owner typed it (`https://vesper.example.com`), checked: empty is
/// `None`; anything else is an `http://` or `https://` address with a host, no spaces, at most
/// [`MAX_PANEL_URL`] characters, its trailing slash dropped. The error names the variable.
pub fn parse_panel_url(v: &str) -> Result<Option<String>, String> {
    let v = v.trim().trim_end_matches('/');
    if v.is_empty() {
        return Ok(None);
    }
    let bad = |why: &str| {
        Err(format!(
            "VESPER_PANEL_URL {v:?}: {why}, like https://vesper.example.com"
        ))
    };
    let Some(rest) = v
        .strip_prefix("https://")
        .or_else(|| v.strip_prefix("http://"))
    else {
        return bad("the panel's address starts with https:// or http://");
    };
    if rest.is_empty() || rest.starts_with('/') {
        return bad("the address has no host");
    }
    if v.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return bad("an address has no spaces");
    }
    if v.chars().count() > MAX_PANEL_URL {
        return bad(&format!("at most {MAX_PANEL_URL} characters"));
    }
    Ok(Some(v.to_owned()))
}

/// The panel's address for the claim card: `VESPER_PANEL_URL`, else the screens' own address
/// (`VESPER_HUB_URL`), where the panel is too. Not when the session cookie is `Secure` and that
/// address is plain HTTP: a browser would not keep the sign-in there.
pub fn panel_url_from(panel: &str, screen: &str, secure: bool) -> Result<Option<String>, String> {
    if let Some(p) = parse_panel_url(panel)? {
        return Ok(Some(p));
    }
    Ok(parse_panel_url(screen)
        .unwrap_or(None)
        .filter(|w| !secure || w.starts_with("https://")))
}

impl Hub {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            password_hash: None,
            cookie_secure: false,
            throttle: Arc::new(Throttle::default()),
            password_checks: Arc::new(tokio::sync::Semaphore::new(1)),
            trusted_proxies: Arc::new([]),
            frames: Arc::new(render::Frames::default()),
            panel_url: None,
            message_token: None,
            local_key: None,
            message_limit: Arc::new(Limiter::default()),
            messages_sent: Arc::new(Sent::default()),
            photos: None,
            calendars: None,
        }
    }

    /// Read the calendars here: the config's feeds and the panel's.
    pub fn with_calendars(mut self, c: Option<Arc<crate::widgets::calendar::Live>>) -> Self {
        self.calendars = c;
        self
    }

    /// Show photos from these sources.
    pub fn with_photos(mut self, photos: Option<Arc<crate::photos::Photos>>) -> Self {
        self.photos = photos;
        self
    }

    /// The message token, already checked by [`parse_message_token`]; `None` turns it off.
    pub fn with_message_token(mut self, token: Option<String>) -> Self {
        self.message_token = token
            .filter(|t| !t.is_empty())
            .map(|t| Arc::new(messages::token_digest(&t)));
        self
    }

    /// This machine's own key (see `local_key`).
    pub fn with_local_key(mut self, key: &str) -> Self {
        self.local_key = Some(keys::hash(key).into());
        self
    }

    /// The owner's panel, already checked by [`parse_panel_url`].
    pub fn with_panel_url(mut self, url: Option<String>) -> Self {
        self.panel_url = url.filter(|u| !u.is_empty()).map(Into::into);
        self
    }

    pub fn with_trusted_proxies(mut self, proxies: Vec<ipnet::IpNet>) -> Self {
        self.trusted_proxies = proxies.into();
        self
    }

    pub fn with_password_hash(mut self, hash: Option<String>) -> Self {
        self.password_hash = hash.filter(|h| !h.is_empty()).map(Into::into);
        self
    }

    pub fn with_cookie_secure(mut self, on: bool) -> Self {
        self.cookie_secure = on;
        self
    }
}

/// An error answer: a status and `{ error, key? }`.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub body: Value,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            body: json!({ "error": message.into() }),
        }
    }

    pub fn keyed(status: StatusCode, key: &str, message: impl Into<String>) -> Self {
        Self {
            status,
            body: json!({ "error": message.into(), "key": key }),
        }
    }

    pub fn sign_in() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "sign in first")
    }

    /// A screen that is not claimed yet: 403 with the code it should be showing, and the panel's
    /// address for its claim card when the hub knows it, and the hub's zone for the card's clock.
    pub fn pending(code: &str, panel: Option<&str>, zone: &str) -> Self {
        let mut body = json!({ "state": "pending", "code": code, "zone": zone });
        if let Some(p) = panel {
            body["panelUrl"] = json!(p);
        }
        Self {
            status: StatusCode::FORBIDDEN,
            body,
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound(m) => Self::new(StatusCode::NOT_FOUND, m),
            StoreError::Conflict(m) => Self::new(StatusCode::CONFLICT, m),
            StoreError::Forbidden(m) => Self::new(StatusCode::FORBIDDEN, m),
            StoreError::Invalid { key, message } => {
                Self::keyed(StatusCode::UNPROCESSABLE_ENTITY, &key, message)
            }
            StoreError::TooMany(m) => Self::new(StatusCode::TOO_MANY_REQUESTS, m),
            StoreError::Db(m) => Self::new(StatusCode::INTERNAL_SERVER_ERROR, m),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

/// Keep reading what every claimed screen's layout needs beyond the default set (plan C5). A key
/// new to the hub is read straight away, so a place or a ticker just saved has data on the
/// screen's next poll. Call after anything that can change what a screen shows; the hub also runs
/// it every ten minutes, so a screen switched off for a while keeps its data warm.
pub async fn sync_data(s: &AppState) -> ApiResult<()> {
    let layouts = blocking(&hub(s)?.store, |st| st.screen_layouts()).await?;
    s.data.keep(&layouts);
    Ok(())
}

/// The claimed screen whose key `headers` carries: its id and its live layout. `None` for no key,
/// a key still waiting to be claimed or one the hub does not know, and when the hub is off: those
/// callers read the default set (with the hub on, only its owner gets that far, see
/// [`may_read_screen_data`]).
pub async fn caller_screen(s: &AppState, headers: &HeaderMap) -> Option<(i64, Layout)> {
    let hub = s.hub.as_ref()?;
    let h = keys::hash(&auth::bearer(headers)?);
    blocking(&hub.store, move |st| {
        Ok(match st.screen_auth(&h)? {
            store::ScreenAuth::Screen(w) => {
                Some((w.id, st.screen_render(None, Some(w.id))?.layout))
            }
            _ => None,
        })
    })
    .await
    .ok()
    .flatten()
}

/// The `messages` widget for the claimed screen `id` (W25): with its data every poll, even empty.
pub async fn screen_messages(
    s: &AppState,
    id: i64,
) -> ApiResult<vesper_types::WidgetData<vesper_types::MessagesPayload>> {
    messages::screen_widget(s, id).await
}

/// Whether a request may read the screens' data and the config: always without the hub (the
/// plain widget API, as before); with it, a claimed screen's key or a signed-in owner's session.
pub async fn may_read_screen_data(s: &AppState, headers: &HeaderMap) -> bool {
    let Some(hub) = s.hub.as_ref() else {
        return true;
    };
    if let Some(key) = auth::bearer(headers) {
        let h = keys::hash(&key);
        if let Ok(store::ScreenAuth::Screen(_)) =
            blocking(&hub.store, move |st| st.screen_auth(&h)).await
        {
            return true;
        }
    }
    match auth::cookie_token(headers) {
        Some(t) => {
            let h = keys::hash(&t);
            matches!(
                blocking(&hub.store, move |st| st.session(&h)).await,
                Ok(Some(_))
            )
        }
        None => false,
    }
}

/// Run a store call off the async threads.
pub async fn blocking<T, F>(store: &Store, f: F) -> ApiResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Store) -> store::Result<T> + Send + 'static,
{
    let s = store.clone();
    tokio::task::spawn_blocking(move || f(&s))
        .await
        .map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("store task failed: {e}"),
            )
        })?
        .map_err(ApiError::from)
}

/// A JSON body whose errors name the field: 415 when it is not JSON, 422 `{ error, key }` when
/// a value does not fit (`layout.rotation[3].colour`).
pub struct JsonBody<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> ApiResult<Self> {
        let json = req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim_start().starts_with("application/json"));
        if !json {
            return Err(ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "send JSON with Content-Type: application/json",
            ));
        }
        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, e.body_text()))?;
        let de = &mut serde_json::Deserializer::from_slice(&bytes);
        serde_path_to_error::deserialize(de)
            .map(JsonBody)
            .map_err(|e| {
                let key = e.path().to_string();
                let msg = e.inner().to_string();
                if key == "." || key.is_empty() {
                    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, msg)
                } else {
                    ApiError::keyed(StatusCode::UNPROCESSABLE_ENTITY, &key, msg)
                }
            })
    }
}

/// The caller's address (see `auth::client_ip`).
pub struct ClientIp(pub Option<String>);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<Self, Self::Rejection> {
        let proxies = s.hub.as_ref().map_or(&[][..], |h| &h.trusted_proxies[..]);
        Ok(ClientIp(auth::client_ip(parts, proxies)))
    }
}

fn hub(s: &AppState) -> ApiResult<&Hub> {
    auth::hub_of(s)
}

/// List parameters, all optional; a page that is not a number is page 1.
#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    q: Option<String>,
    status: Option<String>,
    page: Option<String>,
    layout: Option<String>,
    kind: Option<String>,
}

impl ListQuery {
    fn page(&self) -> Option<usize> {
        self.page.as_deref().and_then(|p| p.parse().ok())
    }
    fn q(&self) -> Option<String> {
        self.q.clone().filter(|q| !q.trim().is_empty())
    }
}

/// The routes, to merge into the server's router.
pub fn routes() -> Router<AppState> {
    Router::new()
        // Sign-in.
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/auth/sessions", get(sessions))
        .route("/api/v1/auth/sessions/{id}", delete(delete_session))
        // Screens, owner side.
        .route("/api/v1/screens", get(screens))
        .route("/api/v1/screens/claim", post(claim))
        .route(
            "/api/v1/screens/{slug}",
            get(screen).patch(patch_screen).delete(forget_screen),
        )
        .route("/api/v1/screens/{slug}/identify", post(identify))
        .route(
            "/api/v1/screens/{slug}/calibrate",
            post(calibrate).delete(stop_calibrate),
        )
        .route("/api/v1/screens/{slug}/mirror.png", get(mirror))
        // Layouts.
        .route("/api/v1/layouts", get(layouts).post(create_layout))
        .route(
            "/api/v1/layouts/{slug}",
            get(layout)
                .put(save_layout)
                .patch(rename_layout)
                .delete(delete_layout),
        )
        .route("/api/v1/layouts/{slug}/turns", get(layout_turns))
        .route("/api/v1/layouts/{slug}/preview.png", post(preview_draft))
        // History.
        .route("/api/v1/versions", get(versions))
        .route("/api/v1/versions/{id}", get(version))
        .route("/api/v1/versions/{id}/preview.png", get(preview_version))
        .route("/api/v1/versions/{id}/restore", post(restore))
        .route("/api/v1/versions/{id}/snapshot", post(snapshot))
        .route("/api/v1/snapshots", get(snapshots))
        .route(
            "/api/v1/snapshots/{id}",
            axum::routing::patch(rename_snapshot).delete(delete_snapshot),
        )
        // Templates.
        .route("/api/v1/templates", get(templates).post(create_template))
        .route(
            "/api/v1/templates/{id}",
            get(template).patch(rename_template).delete(delete_template),
        )
        .route("/api/v1/templates/{id}/apply", post(apply_template))
        .route("/api/v1/templates/{id}/preview.png", get(preview_template))
        .route("/api/v1/versions/{id}/changed", get(version_changed))
        // Choices for the editor; the whole configuration in and out.
        .route("/api/v1/catalog", get(catalog))
        .route("/api/v1/search/place", get(search_place))
        .route("/api/v1/search/symbol", get(search_symbol))
        .route("/api/v1/search/country", get(search_country))
        .route("/api/v1/export", get(export))
        .route(
            "/api/v1/import",
            post(import).layer(DefaultBodyLimit::max(IMPORT_MAX)),
        )
        // Screens, screen side.
        .route("/api/v1/enrol", post(enrol))
        .route("/api/v1/screen", get(screen_state))
        .route("/api/v1/screen/heartbeat", post(heartbeat))
        .route("/api/v1/screen/frame", get(frame))
        .route("/api/v1/screen/photo", get(photos::screen_photo))
        .merge(before_0_7::routes())
        // Messages: the owner's session or the message token.
        .merge(messages::routes())
        // Calendars added from the panel, beside the config's.
        .merge(calendars::routes())
        // The first password, chosen in the panel.
        .merge(password::routes())
        // The keys agents sign in with.
        .merge(agents::routes())
        // The same hub for agents, over MCP.
        .merge(mcp::routes())
        // The browser screen's own page, beside the panel and not part of it.
        .merge(crate::display_page::routes())
}

// ── sign-in ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct LoginBody {
    password: String,
}

async fn login(
    State(s): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    JsonBody(body): JsonBody<LoginBody>,
) -> ApiResult<Response> {
    let hub = hub(&s)?;
    let Some(hash) = hub.password().await? else {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "This hub has no password yet; open the panel and choose one",
        ));
    };
    https_only(hub, &headers)?;
    let client = ip.unwrap_or_else(|| "unknown".into());
    let now = hub.store.now();
    // Counted before the check, so a burst sent at once is held to the same limit.
    if !hub.throttle.attempt(&client, now) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too many wrong passwords; wait a minute and try again",
        ));
    }
    if !argon2(hub, move || auth::verify_password(&hash, &body.password)).await? {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "that password is not right",
        ));
    }
    hub.throttle.succeeded(&client, now);
    sign_in(hub, &headers).await
}

/// The right password over plain HTTP on a secure hub would answer a cookie the browser drops,
/// and an empty form again: say why instead.
fn https_only(hub: &Hub, headers: &HeaderMap) -> ApiResult<()> {
    if hub.cookie_secure && auth::over_plain_http(headers) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "This hub accepts sign-in over HTTPS only",
        ));
    }
    Ok(())
}

/// A password's hashing or check, off the async threads and one at a time (`password_checks`).
/// The permit goes into the work itself, so a caller that hangs up does not free it while argon2
/// is still running.
async fn argon2<T: Send + 'static>(
    hub: &Hub,
    work: impl FnOnce() -> T + Send + 'static,
) -> ApiResult<T> {
    let gone = |e: String| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, e);
    let permit = hub.password_checks.clone().acquire_owned();
    let permit = permit.await.map_err(|e| gone(e.to_string()))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|e| gone(e.to_string()))
}

/// A new session for the browser asking, and its cookie.
async fn sign_in(hub: &Hub, headers: &HeaderMap) -> ApiResult<Response> {
    let token = keys::random_token();
    let h = keys::hash(&token);
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    blocking(&hub.store, move |st| st.create_session(&h, &ua)).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(
            header::SET_COOKIE,
            auth::session_cookie(&token, hub.cookie_secure),
        )],
    )
        .into_response())
}

async fn logout(State(s): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let hub = hub(&s)?;
    if let Some(t) = auth::cookie_token(&headers) {
        let h = keys::hash(&t);
        if let Some(id) = blocking(&hub.store, move |st| st.session(&h)).await? {
            blocking(&hub.store, move |st| st.delete_session(id)).await?;
        }
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, auth::clear_cookie(hub.cookie_secure))],
    )
        .into_response())
}

async fn me(_: Owner) -> Json<Value> {
    Json(json!({ "ok": true }))
}

async fn sessions(State(s): State<AppState>, o: Owner) -> ApiResult<Json<Value>> {
    let items = blocking(&hub(&s)?.store, move |st| st.sessions(o.session_id)).await?;
    Ok(Json(json!(items)))
}

async fn delete_session(
    State(s): State<AppState>,
    _: Owner,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.delete_session(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── screens, owner side ───────────────────────────────────────────────────────

async fn screens(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let f = ScreenFilter {
        q: q.q(),
        status: match q.status.as_deref() {
            Some("online") => Some(Status::Online),
            Some("offline") => Some(Status::Offline),
            _ => None,
        },
        page: q.page(),
    };
    let ((items, total), pending) = blocking(&hub(&s)?.store, move |st| {
        Ok((st.screens(&f)?, st.pending()?))
    })
    .await?;
    Ok(Json(
        json!({ "items": items, "total": total, "pending": pending }),
    ))
}

#[derive(Deserialize)]
struct ClaimBody {
    code: String,
    #[serde(default)]
    name: Option<String>,
    layout: String,
}

async fn claim(
    State(s): State<AppState>,
    _: Editor,
    JsonBody(b): JsonBody<ClaimBody>,
) -> ApiResult<Response> {
    let w = blocking(&hub(&s)?.store, move |st| {
        st.claim(&b.code, b.name.as_deref(), &b.layout)
    })
    .await?;
    sync_data(&s).await?;
    Ok((StatusCode::CREATED, Json(w)).into_response())
}

async fn screen(
    State(s): State<AppState>,
    _: Reader,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let w = blocking(&hub(&s)?.store, move |st| st.screen(&slug)).await?;
    Ok(Json(w).into_response())
}

#[derive(Deserialize)]
struct PatchScreen {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    layout: Option<String>,
    /// Some of the display settings, merged over the screen's own (`merge_display`).
    #[serde(default)]
    display: Option<Value>,
}

/// `display` from a `PATCH` over the screen's settings: only the keys it names change (`edges`
/// key by key). A value of the wrong type is named by its dotted key, as `validate` names one
/// out of range.
pub fn merge_display(cur: &DisplaySettings, patch: &Value) -> Result<DisplaySettings, LayoutError> {
    let e = |k: &str, m: &str| LayoutError::new(k, m);
    let obj = patch.as_object().ok_or_else(|| {
        e(
            "display",
            "an object: mode, rotate, edges, textScale, renderSize",
        )
    })?;
    let mut out = *cur;
    let small = |v: &Value| v.as_u64().and_then(|n| u16::try_from(n).ok());
    for (k, v) in obj {
        match k.as_str() {
            "mode" if v.is_null() => out.mode = None,
            "mode" => {
                out.mode = Some(serde_json::from_value(v.clone()).map_err(|_| {
                    e(
                        "display.mode",
                        "a mode {width, height, refreshHz}, or null for the screen's best",
                    )
                })?)
            }
            "rotate" => out.rotate = small(v).ok_or_else(|| e("display.rotate", "0 or 180"))?,
            "textScale" => {
                out.text_scale =
                    small(v).ok_or_else(|| e("display.textScale", "100, 115 or 130"))?
            }
            "renderSize" => {
                out.render_size = serde_json::from_value(v.clone())
                    .map_err(|_| e("display.renderSize", "match, half, 1280x720 or 1920x1080"))?
            }
            "edges" => {
                let edges = v
                    .as_object()
                    .ok_or_else(|| e("display.edges", "{top, right, bottom, left}, percent"))?;
                for (ek, ev) in edges {
                    let at = format!("display.edges.{ek}");
                    let n = ev
                        .as_f64()
                        .ok_or_else(|| e(&at, "a number of percent, 0 to 10"))?
                        as f32;
                    match ek.as_str() {
                        "top" => out.edges.top = n,
                        "right" => out.edges.right = n,
                        "bottom" => out.edges.bottom = n,
                        "left" => out.edges.left = n,
                        _ => return Err(e(&at, "top, right, bottom or left")),
                    }
                }
            }
            other => {
                return Err(e(
                    &format!("display.{other}"),
                    "not a display setting: mode, rotate, edges, textScale or renderSize",
                ))
            }
        }
    }
    Ok(out)
}

async fn patch_screen(
    State(s): State<AppState>,
    _: Editor,
    Path(slug): Path<String>,
    JsonBody(b): JsonBody<PatchScreen>,
) -> ApiResult<Response> {
    let w = blocking(&hub(&s)?.store, move |st| {
        // Settings first: a bad one changes nothing, not even the name.
        let display = match &b.display {
            None => None,
            Some(d) => {
                let w = st.screen(&slug)?;
                let next = merge_display(&w.display_settings, d)
                    .and_then(|n| n.validate(w.display.as_ref()).map(|_| n))
                    .map_err(|e| StoreError::invalid(&e.key, e.message))?;
                Some(next)
            }
        };
        let mut w = st.update_screen(&slug, b.name.as_deref(), b.layout.as_deref())?;
        if let Some(d) = display {
            w = st.set_display(&slug, &d)?;
        }
        Ok(w)
    })
    .await?;
    sync_data(&s).await?;
    Ok(Json(w).into_response())
}

async fn forget_screen(
    State(s): State<AppState>,
    _: Owner,
    Path(slug): Path<String>,
) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.forget(&slug)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn identify(
    State(s): State<AppState>,
    _: Editor,
    Path(slug): Path<String>,
) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.identify(&slug, IDENTIFY_SECS)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Start fitting a screen's display: it shows the calibration card for five minutes (asking again
/// starts the five minutes afresh) and polls every second meanwhile.
async fn calibrate(
    State(s): State<AppState>,
    _: Editor,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let w = blocking(&hub(&s)?.store, move |st| {
        st.calibrate(&slug, Some(CALIBRATE_SECS))
    })
    .await?;
    Ok(Json(w).into_response())
}

/// Done fitting: the screen goes back to its rotation on its next poll.
async fn stop_calibrate(
    State(s): State<AppState>,
    _: Editor,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let w = blocking(&hub(&s)?.store, move |st| st.calibrate(&slug, None)).await?;
    Ok(Json(w).into_response())
}

// ── layouts ─────────────────────────────────────────────────────────────────

async fn layouts(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let (qq, page) = (q.q(), q.page());
    let (items, total) =
        blocking(&hub(&s)?.store, move |st| st.layouts(qq.as_deref(), page)).await?;
    Ok(Json(json!({ "items": items, "total": total })))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct FromBody {
    /// A template's number (or its slug).
    template: Option<Value>,
    layout: Option<String>,
    version: Option<i64>,
}

#[derive(Deserialize)]
struct CreateLayout {
    name: String,
    #[serde(default)]
    from: Option<FromBody>,
}

async fn create_layout(
    State(s): State<AppState>,
    by: Editor,
    JsonBody(b): JsonBody<CreateLayout>,
) -> ApiResult<Response> {
    let from = match b.from.unwrap_or_default() {
        FromBody {
            template: Some(t),
            layout: None,
            version: None,
        } => Some(LayoutFrom::Template(match t {
            Value::String(s) => s,
            other => other.to_string(),
        })),
        FromBody {
            template: None,
            layout: Some(l),
            version: None,
        } => Some(LayoutFrom::Layout(l)),
        FromBody {
            template: None,
            layout: None,
            version: Some(v),
        } => Some(LayoutFrom::Version(v)),
        FromBody {
            template: None,
            layout: None,
            version: None,
        } => None,
        _ => {
            return Err(ApiError::keyed(
                StatusCode::UNPROCESSABLE_ENTITY,
                "from",
                "start from one template, layout or version, not several",
            ))
        }
    };
    let info = blocking(&hub(&s)?.store, move |st| st.create_layout(&b.name, from)).await?;
    sign(&s, &by, info.version_id).await?;
    sync_data(&s).await?;
    Ok((StatusCode::CREATED, Json(info)).into_response())
}

/// Say in History that an agent made this version; the owner's own go unsigned.
async fn sign(s: &AppState, by: &Editor, version: i64) -> ApiResult<()> {
    let Some(agent) = by.agent.clone() else {
        return Ok(());
    };
    blocking(&hub(s)?.store, move |st| st.sign_version(version, &agent)).await
}

async fn layout(
    State(s): State<AppState>,
    _: Reader,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let info = blocking(&hub(&s)?.store, move |st| st.layout(&slug)).await?;
    Ok(Json(info).into_response())
}

/// `{ turns }`: the pages that come round on a screen with this layout now, in order, with the
/// data there is: one with nothing to show is not among them, and while the homelab has a problem
/// HOMELAB comes after every other. The panel counts down by it.
async fn layout_turns(
    State(s): State<AppState>,
    _: Reader,
    Path(slug): Path<String>,
) -> ApiResult<Json<Value>> {
    let info = blocking(&hub(&s)?.store, move |st| st.layout(&slug)).await?;
    let widgets = data_for(&s, &info.layout).await;
    let m = Model::new(unix_now(), &info.layout, &widgets);
    let turns: Vec<_> = scene::turns(&m).into_iter().map(Page::id).collect();
    Ok(Json(json!({ "turns": turns })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveLayout {
    layout: Layout,
    base_rev: u64,
    #[serde(default)]
    summary: Option<String>,
}

async fn save_layout(
    State(s): State<AppState>,
    by: Editor,
    Path(slug): Path<String>,
    JsonBody(b): JsonBody<SaveLayout>,
) -> ApiResult<Response> {
    let saved = blocking(&hub(&s)?.store, move |st| {
        st.save_layout(&slug, &b.layout, b.base_rev, b.summary.as_deref())
    })
    .await?;
    // Nothing changed: the version is still whoever made it's.
    if saved.rev != b.base_rev {
        sign(&s, &by, saved.version_id).await?;
    }
    sync_data(&s).await?;
    Ok(Json(saved).into_response())
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

async fn rename_layout(
    State(s): State<AppState>,
    _: Editor,
    Path(slug): Path<String>,
    JsonBody(b): JsonBody<NameBody>,
) -> ApiResult<Response> {
    let info = blocking(&hub(&s)?.store, move |st| st.rename_layout(&slug, &b.name)).await?;
    Ok(Json(info).into_response())
}

async fn delete_layout(
    State(s): State<AppState>,
    _: Owner,
    Path(slug): Path<String>,
) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.delete_layout(&slug)).await?;
    sync_data(&s).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── history ─────────────────────────────────────────────────────────────────

async fn versions(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let f = VersionFilter {
        layout: q.layout.clone().filter(|l| !l.is_empty()),
        q: q.q(),
        snapshots_only: q.kind.as_deref() == Some("snapshot"),
        page: q.page(),
    };
    let (items, total) = blocking(&hub(&s)?.store, move |st| st.versions(&f)).await?;
    Ok(Json(json!({ "items": items, "total": total })))
}

async fn version(
    State(s): State<AppState>,
    _: Reader,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let (item, content) = blocking(&hub(&s)?.store, move |st| st.version(id)).await?;
    let mut v = serde_json::to_value(item).unwrap_or_default();
    v["content"] = serde_json::to_value(content).unwrap_or_default();
    Ok(Json(v))
}

async fn restore(
    State(s): State<AppState>,
    by: Editor,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let saved = blocking(&hub(&s)?.store, move |st| st.restore(id)).await?;
    sign(&s, &by, saved.version_id).await?;
    sync_data(&s).await?;
    Ok(Json(saved).into_response())
}

async fn snapshot(
    State(s): State<AppState>,
    _: Editor,
    Path(id): Path<i64>,
    JsonBody(b): JsonBody<NameBody>,
) -> ApiResult<Response> {
    let snap = blocking(&hub(&s)?.store, move |st| st.snapshot(id, &b.name)).await?;
    Ok((StatusCode::CREATED, Json(snap)).into_response())
}

async fn snapshots(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let layout = q.layout.clone().filter(|l| !l.is_empty());
    let items = blocking(&hub(&s)?.store, move |st| st.snapshots(layout.as_deref())).await?;
    Ok(Json(json!(items)))
}

async fn rename_snapshot(
    State(s): State<AppState>,
    _: Editor,
    Path(id): Path<i64>,
    JsonBody(b): JsonBody<NameBody>,
) -> ApiResult<Response> {
    let snap = blocking(&hub(&s)?.store, move |st| st.rename_snapshot(id, &b.name)).await?;
    Ok(Json(snap).into_response())
}

async fn delete_snapshot(
    State(s): State<AppState>,
    _: Owner,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.delete_snapshot(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── templates ───────────────────────────────────────────────────────────────

async fn templates(State(s): State<AppState>, _: Reader) -> ApiResult<Json<Value>> {
    let items = blocking(&hub(&s)?.store, |st| st.templates()).await?;
    Ok(Json(json!(items)))
}

#[derive(Deserialize)]
struct CreateTemplate {
    name: String,
    from: FromBody,
}

async fn create_template(
    State(s): State<AppState>,
    _: Editor,
    JsonBody(b): JsonBody<CreateTemplate>,
) -> ApiResult<Response> {
    let from = match b.from {
        FromBody {
            layout: Some(l),
            version: None,
            template: None,
        } => TemplateFrom::Layout(l),
        FromBody {
            layout: None,
            version: Some(v),
            template: None,
        } => TemplateFrom::Version(v),
        _ => {
            return Err(ApiError::keyed(
                StatusCode::UNPROCESSABLE_ENTITY,
                "from",
                "save a template from one layout or one version",
            ))
        }
    };
    let t = blocking(&hub(&s)?.store, move |st| st.create_template(&b.name, from)).await?;
    Ok((StatusCode::CREATED, Json(t)).into_response())
}

async fn template(
    State(s): State<AppState>,
    _: Reader,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let (item, content) = blocking(&hub(&s)?.store, move |st| st.template(&id)).await?;
    let mut v = serde_json::to_value(item).unwrap_or_default();
    v["content"] = serde_json::to_value(content).unwrap_or_default();
    Ok(Json(v))
}

async fn rename_template(
    State(s): State<AppState>,
    _: Editor,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<NameBody>,
) -> ApiResult<Response> {
    let t = blocking(&hub(&s)?.store, move |st| st.rename_template(&id, &b.name)).await?;
    Ok(Json(t).into_response())
}

async fn delete_template(
    State(s): State<AppState>,
    _: Owner,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.delete_template(&id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ApplyBody {
    layout: String,
}

async fn apply_template(
    State(s): State<AppState>,
    by: Editor,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<ApplyBody>,
) -> ApiResult<Response> {
    let saved = blocking(&hub(&s)?.store, move |st| st.apply_template(&id, &b.layout)).await?;
    sign(&s, &by, saved.version_id).await?;
    sync_data(&s).await?;
    Ok(Json(saved).into_response())
}

// ── catalog, export, import ─────────────────────────────────────────────────

/// The registry's choices, and what this hub knows about itself: `hub.hubUrl`, the address
/// screens reach it at (`VESPER_HUB_URL`), `null` when it is not set, so the panel's Add a screen
/// says how to set it instead of showing an install command that cannot work.
async fn catalog(State(s): State<AppState>, _: Reader) -> Json<Value> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let mut v = crate::catalog::catalog(now, s.config.zones.home.0);
    v["hub"] = json!({ "hubUrl": s.install.hub_url });
    Json(v)
}

async fn export(State(s): State<AppState>, _: Owner) -> ApiResult<Response> {
    let hub = hub(&s)?;
    let date = chrono::DateTime::from_timestamp(hub.store.now(), 0)
        .unwrap_or_default()
        .format("%Y-%m-%d")
        .to_string();
    let yaml = blocking(&hub.store, |st| st.export_yaml()).await?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "application/yaml; charset=utf-8".to_owned(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"vesper-export-{date}.yaml\""),
            ),
        ],
        yaml,
    )
        .into_response())
}

/// The largest export taken in. It holds every layout and snapshot whole, so it outgrows the two
/// megabytes a body may have elsewhere.
const IMPORT_MAX: usize = 32 << 20;

async fn import(State(s): State<AppState>, _: Owner, body: String) -> ApiResult<Response> {
    let rep = blocking(&hub(&s)?.store, move |st| st.import_yaml(&body)).await?;
    sync_data(&s).await?;
    Ok(Json(rep).into_response())
}

// ── search (plan C6) ────────────────────────────────────────────────────────

#[derive(Debug, Default, Deserialize)]
pub struct SearchQuery {
    q: Option<String>,
    group: Option<String>,
}

/// Places by name, from two characters (shorter: `[]`): `[{ name, country, admin, lat, lon,
/// zone }]`, best first.
async fn search_place(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<Value>> {
    let places = s
        .data
        .places
        .search(q.q.as_deref().unwrap_or(""))
        .await
        .map_err(|e| {
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                format!("place search is not answering: {e}"),
            )
        })?;
    Ok(Json(json!(places)))
}

/// Countries by name or code (none: every country), name order: `[{ code, name,
/// publicHolidays }]`. `publicHolidays` says whether Nager.Date has the country's public
/// holidays, `null` when the hub could not read that.
async fn search_country(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<Value>> {
    let covered = s.data.coverage.covered().await;
    let hits = crate::search::search_countries(q.q.as_deref().unwrap_or(""), covered.as_ref());
    Ok(Json(json!(hits)))
}

/// Curated symbols by words and group (both optional; no words: the whole catalogue or the
/// group's): `[{ symbol, name, kind, exchange, group, quote }]`. `quote` is the hub's last
/// reading of it, `{ price, changePct, at, source }` (`at`: when the upstream struck the price,
/// else when the hub read it), or `null` when it has none.
async fn search_symbol(
    State(s): State<AppState>,
    _: Reader,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<Value>> {
    let group = q.group.as_deref().filter(|g| !g.is_empty());
    if let Some(g) = group {
        if !crate::search::GROUPS.contains(&g) {
            return Err(ApiError::keyed(
                StatusCode::UNPROCESSABLE_ENTITY,
                "group",
                format!("one of {}", crate::search::GROUPS.join(", ")),
            ));
        }
    }
    let board = s.registry.one("markets");
    let reading = |symbol: &str| -> Value {
        let from = |w: &vesper_types::WidgetData<Value>, q: &Value| -> Value {
            let at = q["asOf"]
                .as_f64()
                .and_then(|t| chrono::DateTime::from_timestamp(t as i64, 0))
                .map(crate::cache::iso)
                .unwrap_or_else(|| w.updated_at.clone());
            json!({ "price": q["last"], "changePct": q["changePct"], "at": at, "source": w.source })
        };
        if let Some(w) = &board {
            if let Some(q) = w.payload["quotes"]
                .as_array()
                .and_then(|a| a.iter().find(|q| q["symbol"] == symbol))
            {
                return from(w, q);
            }
        }
        let key = DataKey::Quote {
            symbol: symbol.to_owned(),
        };
        match s.data.keyed.current(&key) {
            Some(w) if !w.payload.is_null() => from(&w, &w.payload),
            _ => Value::Null,
        }
    };
    let hits: Vec<Value> = crate::search::search_symbols(q.q.as_deref().unwrap_or(""), group)
        .into_iter()
        .map(|e| {
            let mut v = json!(e);
            v["quote"] = reading(&e.symbol);
            v
        })
        .collect();
    Ok(Json(Value::Array(hits)))
}

// ── screens, screen side ────────────────────────────────────────────────────────

async fn enrol(
    State(s): State<AppState>,
    ClientIp(ip): ClientIp,
    JsonBody(mut b): JsonBody<Enrol>,
) -> ApiResult<Json<EnrolReply>> {
    b.tidy();
    if !(16..=256).contains(&b.key.len()) {
        return Err(ApiError::keyed(
            StatusCode::UNPROCESSABLE_ENTITY,
            "key",
            "a screen key is 16 to 256 characters",
        ));
    }
    let h = keys::hash(&b.key);
    let panel_url = hub(&s)?.panel_url.as_deref().map(String::from);
    let out = blocking(&hub(&s)?.store, move |st| {
        st.enrol(
            &h,
            &b.profile,
            &b.version,
            b.suggested_name.as_deref(),
            ip.as_deref(),
            b.display.as_ref(),
        )
    })
    .await?;
    Ok(Json(match out {
        store::Enrolled::Pending { code } => EnrolReply {
            code: Some(code),
            claimed: false,
            panel_url,
            zone: Some(s.config.zones.home.0.name().into()),
        },
        store::Enrolled::Claimed => EnrolReply {
            code: None,
            claimed: true,
            panel_url: None,
            zone: None,
        },
    }))
}

async fn screen_state(State(s): State<AppState>, Screen(w): Screen) -> ApiResult<Response> {
    Ok(Json(screen_state_of(&s, w.id).await?).into_response())
}

async fn screen_state_of(s: &AppState, id: i64) -> ApiResult<vesper_types::ScreenState> {
    blocking(&hub(s)?.store, move |st| st.screen_state(id))
        .await
        .map_err(|e| {
            if e.status == StatusCode::NOT_FOUND {
                ApiError::new(StatusCode::UNAUTHORIZED, "this screen was forgotten")
            } else {
                e
            }
        })
}

async fn heartbeat(
    State(s): State<AppState>,
    Screen(w): Screen,
    ClientIp(ip): ClientIp,
    JsonBody(mut hb): JsonBody<Heartbeat>,
) -> ApiResult<StatusCode> {
    hb.tidy();
    blocking(&hub(&s)?.store, move |st| {
        st.heartbeat(w.id, &hb, ip.as_deref())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── pictures ────────────────────────────────────────────────────────────────

#[derive(Debug, Default, Deserialize)]
pub struct PicQuery {
    /// Draw at this screen's display: its shape, safe area and text size (previews).
    screen: Option<String>,
    page: Option<String>,
    at: Option<String>,
    /// A revision of the layout to compare the picture with (`X-Vesper-Changed`).
    before: Option<String>,
}

impl PicQuery {
    fn before(&self) -> ApiResult<Option<u64>> {
        match self.before.as_deref().filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(b) => b.parse().map(Some).map_err(|_| {
                ApiError::keyed(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "before",
                    "a revision number of this layout",
                )
            }),
        }
    }

    fn pin(&self) -> ApiResult<Option<Page>> {
        match self.page.as_deref().filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(s) => Page::parse(s).map(Some).ok_or_else(|| {
                ApiError::keyed(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "page",
                    format!("unknown page {s:?}"),
                )
            }),
        }
    }

    fn at(&self) -> ApiResult<f64> {
        match self.at.as_deref().filter(|s| !s.is_empty()) {
            None => Ok(unix_now()),
            Some(a) => vesper_core::timez::parse_iso(a).ok_or_else(|| {
                ApiError::keyed(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "at",
                    "a time in RFC 3339, like 2026-11-11T14:05:00Z",
                )
            }),
        }
    }
}

fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

struct Pic {
    layout: Layout,
    size: (u32, u32),
    pin: Option<Page>,
    now: f64,
    animated: bool,
    depth: Depth,
    card: Option<CardText>,
    fit: Fit,
    /// The screen's name, for a top bar that shows it.
    screen: Option<String>,
    /// The photos its photo pages draw (`photos::fill`).
    photos: Vec<vesper_core::photo::Photo>,
    /// Whether drawing it deals photos (a picture frame, a mirror of a screen: what a room sees) or
    /// only looks them up (the panel's previews, which no screen shows: D46).
    deals: bool,
}

/// A screen's display as the hub draws it for the panel: its shape (its mode, else its last
/// heartbeat's size, else its profile) fitted into `max`, its edges and text size, never
/// turned (the panel shows the picture the way the room sees it). While the panel fits the
/// page it is the calibration card, its ruler scaled to the picture.
struct ScreenView {
    size: (u32, u32),
    fit: Fit,
    card: Option<CardText>,
    screen: String,
}

/// The pixels a screen says its screen has: its mode (a browser's window in device pixels, from its
/// last heartbeat that said), else its last heartbeat's size, else its profile.
fn reported_size(w: &store::ScreenRender) -> (u32, u32) {
    w.display
        .as_ref()
        .and_then(|d| d.mode)
        .map(|m| (m.width, m.height))
        .or(w.screen_size)
        .unwrap_or((w.profile.width, w.profile.height))
}

fn screen_view(w: &store::ScreenRender, max: (u32, u32)) -> ScreenView {
    let full = reported_size(w);
    let size = render::fit(full, max);
    let fit = Fit {
        upside_down: false,
        ..Fit::from(&w.display_settings)
    };
    let card = w.calibrating.then(|| CardText::Calibrate {
        mode: vesper_core::scene::calibration_mode(w.display.as_ref(), full),
        text_scale: w.display_settings.text_scale,
        ruler_px: vesper_core::scene::ruler_px(w.display.as_ref())
            .map(|px| (px as f64 * size.0 as f64 / full.0.max(1) as f64).round() as u32),
    });
    ScreenView {
        size,
        fit,
        card,
        screen: w.name.clone(),
    }
}

impl PicQuery {
    /// The screen a preview is drawn for (`?screen=`), its view at most `max`; `None` draws the
    /// layout at the design canvas.
    async fn view(&self, s: &AppState, max: (u32, u32)) -> ApiResult<Option<ScreenView>> {
        let Some(slug) = self.screen.clone().filter(|w| !w.is_empty()) else {
            return Ok(None);
        };
        let w = blocking(&hub(s)?.store, move |st| {
            st.screen_render(Some(&slug), None)
        })
        .await
        .map_err(|e| match e.status {
            StatusCode::NOT_FOUND => ApiError::keyed(
                StatusCode::NOT_FOUND,
                "screen",
                e.body["error"].as_str().unwrap_or_default(),
            ),
            _ => e,
        })?;
        let mut v = screen_view(&w, max);
        // A preview is of the layout, not of the card.
        v.card = None;
        Ok(Some(v))
    }
}

impl Pic {
    fn shot<'a>(&'a self, widgets: &'a WidgetSet, version: &'a str) -> Shot<'a> {
        Shot {
            layout: &self.layout,
            widgets,
            size: self.size,
            now: self.now,
            pin: self.pin,
            animated: self.animated,
            depth: self.depth,
            version,
            card: self.card.as_ref().map(CardText::card),
            fit: self.fit,
            screen: self.screen.as_deref(),
            photos: &self.photos,
        }
    }
}

/// The data `layout` draws from: the default set with the layout's own reads in (plan C5), so
/// a screen's mirror, a draft's preview and a picture frame's picture show that layout's place.
async fn data_for(s: &AppState, layout: &Layout) -> WidgetSet {
    let mut list = s.data.widgets_for(s.snapshot(), layout).await;
    list.extend(photos::widget(s));
    render::widget_set_of(&list)
}

/// The `photos` widget, when the hub shows photos (D41).
pub(crate) fn photos_widget(s: &AppState) -> Option<vesper_types::WidgetData<Value>> {
    photos::widget(s)
}

fn blocking_failed(e: tokio::task::JoinError) -> ApiError {
    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// Draw on a blocking thread with the layout's own data.
async fn draw(s: &AppState, p: Pic) -> ApiResult<Vec<u8>> {
    let widgets = data_for(s, &p.layout).await;
    draw_with(s, p, widgets).await
}

/// Draw on a blocking thread with `widgets`, with the photos its photo pages show.
async fn draw_with(s: &AppState, mut p: Pic, widgets: WidgetSet) -> ApiResult<Vec<u8>> {
    photos::fill(s, &mut p, &widgets).await;
    let frames = hub(s)?.frames.clone();
    let version = s.version.clone();
    tokio::task::spawn_blocking(move || frames.png(&p.shot(&widgets, &version)))
        .await
        .map_err(blocking_failed)?
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// Draw `p`, and `before` at the same instant, size and page (each with its own data): the
/// picture of `p` and where the two differ, in design units.
async fn draw_compared(
    s: &AppState,
    mut p: Pic,
    before: Layout,
) -> ApiResult<(Vec<u8>, Vec<Rect>)> {
    let frames = hub(s)?.frames.clone();
    let (now_set, before_set) = (data_for(s, &p.layout).await, data_for(s, &before).await);
    photos::fill(s, &mut p, &now_set).await;
    let version = s.version.clone();
    tokio::task::spawn_blocking(move || {
        let after = frames.rgba(&p.shot(&now_set, &version));
        let mut was = p.shot(&before_set, &version);
        was.layout = &before;
        let was = frames.rgba(&was);
        let rects = render::changed_rects(&was, &after, p.size);
        render::encode(&after, p.size.0, p.size.1, p.depth).map(|png| (png, rects))
    })
    .await
    .map_err(blocking_failed)?
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))
}

fn png(bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        bytes,
    )
        .into_response()
}

/// What a screen is drawing now, at its screen's shape and with its own edges and text size
/// (`screen_view`), fitted to the design canvas: the calibration card while the panel fits it.
async fn mirror(
    State(s): State<AppState>,
    _: Reader,
    Path(slug): Path<String>,
    Query(q): Query<PicQuery>,
) -> ApiResult<Response> {
    let pin = q.pin()?;
    let w = blocking(&hub(&s)?.store, move |st| {
        st.screen_render(Some(&slug), None)
    })
    .await?;
    let v = screen_view(&w, render::MIRROR_MAX);
    let mut widgets = data_for(&s, &w.layout).await;
    // The screen's messages over its pages, as it shows them; a page asked for by name is
    // that page.
    if pin.is_none() {
        widgets.messages = Some(screen_messages(&s, w.id).await?);
    }
    let bytes = draw_with(
        &s,
        Pic {
            layout: w.layout,
            size: v.size,
            pin,
            now: unix_now(),
            animated: true,
            depth: Depth::Rgb,
            card: v.card,
            fit: v.fit,
            screen: Some(v.screen),
            photos: Vec::new(),
            deals: true,
        },
        widgets,
    )
    .await?;
    Ok(png(bytes))
}

/// The header naming the changed areas of a picture (plan C6).
pub const CHANGED_HEADER: &str = "x-vesper-changed";

/// An unsaved draft, drawn as the editor has it. With `before=<rev>` the answer also names
/// what changed against that revision of the layout, drawn at the same instant:
/// `X-Vesper-Changed: x,y,w,h;...` in design units (empty when nothing did).
async fn preview_draft(
    State(s): State<AppState>,
    _: Reader,
    Path(slug): Path<String>,
    Query(q): Query<PicQuery>,
    JsonBody(layout): JsonBody<Layout>,
) -> ApiResult<Response> {
    let (pin, now, before) = (q.pin()?, q.at()?, q.before()?);
    vesper_core::widgets::validate(&layout)
        .map_err(|e| ApiError::keyed(StatusCode::UNPROCESSABLE_ENTITY, &e.key, e.message))?;
    let store = &hub(&s)?.store;
    let sl = slug.clone();
    blocking(store, move |st| st.layout(&sl)).await?;
    let was = match before {
        None => None,
        Some(rev) => Some(
            blocking(store, move |st| st.layout_at_rev(&slug, rev))
                .await
                .map_err(|e| match e.status {
                    StatusCode::NOT_FOUND => ApiError::keyed(
                        StatusCode::NOT_FOUND,
                        "before",
                        e.body["error"].as_str().unwrap_or_default(),
                    ),
                    _ => e,
                })?,
        ),
    };
    let view = q.view(&s, render::MIRROR_MAX).await?;
    let pic = Pic {
        layout,
        size: view.as_ref().map_or(render::MIRROR_MAX, |v| v.size),
        pin,
        now,
        animated: true,
        depth: Depth::Rgb,
        card: None,
        fit: view.as_ref().map_or(Fit::default(), |v| v.fit),
        screen: view.as_ref().map(|v| v.screen.clone()),
        photos: Vec::new(),
        deals: false,
    };
    let Some(was) = was else {
        return Ok(png(draw(&s, pic).await?));
    };
    let (bytes, rects) = draw_compared(&s, pic, was).await?;
    let mut res = png(bytes);
    if let Ok(v) = header::HeaderValue::from_str(&render::changed_header(&rects)) {
        res.headers_mut().insert(CHANGED_HEADER, v);
    }
    Ok(res)
}

/// What changed in a version against the one before it: `{ rects, page, before }`. `page`
/// is the one asked for, else the first page whose picture changed (the page that moved,
/// or the first switched on, when none did); `before` is the previous version's id, `null` for
/// a layout's first. Both are drawn at the same instant (`at`, else now).
async fn version_changed(
    State(s): State<AppState>,
    _: Reader,
    Path(id): Path<i64>,
    Query(q): Query<PicQuery>,
) -> ApiResult<Json<Value>> {
    let (asked, now) = (q.pin()?, q.at()?);
    let (layout, prev) = blocking(&hub(&s)?.store, move |st| {
        Ok((st.version(id)?.1, st.previous_version(id)?))
    })
    .await?;
    let fallback = |l: &Layout, before: Option<&Layout>| -> String {
        let moved = before.and_then(|b| {
            l.rotation
                .iter()
                .zip(b.rotation.iter())
                .find(|(n, o)| n.page != o.page)
                .map(|(n, _)| n.page.clone())
        });
        moved
            .or_else(|| {
                l.rotation
                    .iter()
                    .find(|s| s.enabled)
                    .map(|s| s.page.clone())
            })
            .unwrap_or_else(|| "now".into())
    };
    let Some((before_id, before)) = prev else {
        let page = asked
            .map(|p| p.id().into_owned())
            .unwrap_or_else(|| fallback(&layout, None));
        return Ok(Json(json!({ "rects": [], "page": page, "before": null })));
    };
    let candidates: Vec<Page> = match asked {
        Some(p) => vec![p],
        None => {
            let mut ids: Vec<&str> = Vec::new();
            for slot in before.rotation.iter().chain(layout.rotation.iter()) {
                if !ids.contains(&slot.page.as_str()) {
                    ids.push(&slot.page);
                }
            }
            ids.into_iter().filter_map(Page::from_id).collect()
        }
    };
    let (after_set, before_set) = (data_for(&s, &layout).await, data_for(&s, &before).await);
    let frames = hub(&s)?.frames.clone();
    let version = s.version.clone();
    let found = tokio::task::spawn_blocking({
        let (layout, before) = (layout.clone(), before.clone());
        move || {
            for page in candidates {
                let shot = |l: &'_ Layout, w: &'_ WidgetSet| {
                    frames.rgba(&Shot {
                        layout: l,
                        widgets: w,
                        size: render::MIRROR_MAX,
                        now,
                        pin: Some(page),
                        animated: true,
                        depth: Depth::Rgb,
                        version: &version,
                        card: None,
                        fit: Fit::default(),
                        screen: None,
                        photos: &[],
                    })
                };
                let rects = render::changed_rects(
                    &shot(&before, &before_set),
                    &shot(&layout, &after_set),
                    render::MIRROR_MAX,
                );
                if asked.is_some() || !rects.is_empty() {
                    return Some((page, rects));
                }
            }
            None
        }
    })
    .await
    .map_err(blocking_failed)?;
    let (page, rects) = match found {
        Some((page, rects)) => (page.id().into_owned(), rects),
        None => (fallback(&layout, Some(&before)), Vec::new()),
    };
    Ok(Json(
        json!({ "rects": rects, "page": page, "before": before_id }),
    ))
}

async fn preview_version(
    State(s): State<AppState>,
    _: Reader,
    Path(id): Path<i64>,
    Query(q): Query<PicQuery>,
) -> ApiResult<Response> {
    let (pin, now) = (q.pin()?, q.at()?);
    let (_, layout) = blocking(&hub(&s)?.store, move |st| st.version(id)).await?;
    let view = q.view(&s, render::MIRROR_MAX).await?;
    let bytes = draw(
        &s,
        Pic {
            layout,
            size: view.as_ref().map_or(render::MIRROR_MAX, |v| v.size),
            pin,
            now,
            animated: true,
            depth: Depth::Rgb,
            card: None,
            fit: view.as_ref().map_or(Fit::default(), |v| v.fit),
            screen: view.as_ref().map(|v| v.screen.clone()),
            photos: Vec::new(),
            deals: false,
        },
    )
    .await?;
    Ok(png(bytes))
}

async fn preview_template(
    State(s): State<AppState>,
    _: Reader,
    Path(id): Path<String>,
    Query(q): Query<PicQuery>,
) -> ApiResult<Response> {
    let (pin, now) = (q.pin()?, q.at()?);
    let (_, layout) = blocking(&hub(&s)?.store, move |st| st.template(&id)).await?;
    let view = q.view(&s, render::MIRROR_MAX).await?;
    let bytes = draw(
        &s,
        Pic {
            layout,
            size: view.as_ref().map_or(render::MIRROR_MAX, |v| v.size),
            pin,
            now,
            animated: true,
            depth: Depth::Rgb,
            card: None,
            fit: view.as_ref().map_or(Fit::default(), |v| v.fit),
            screen: view.as_ref().map(|v| v.screen.clone()),
            photos: Vec::new(),
            deals: false,
        },
    )
    .await?;
    Ok(png(bytes))
}

/// A picture frame's picture: its profile's size (fitted to the frame cap) and depth. Answered
/// with an ETag; the same picture again is a 304 with no body, and for a still display (a
/// browser screen) the tag is worked out before drawing, so an unchanged picture costs no render. The hub draws the cards too, so a
/// picture frame needs no drawing code of its own: while it waits to be claimed it gets the claim
/// card with its code (at the size and depth it enrolled with), and while the panel's Identify
/// lasts it gets its name. Asking for a frame starts a pending Identify's ten seconds, as asking
/// for the screen's state does.
async fn frame(State(s): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let store = hub(&s)?.store.clone();
    let key = auth::bearer(&headers).ok_or_else(|| {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "send the screen key as a bearer token",
        )
    })?;
    let h = keys::hash(&key);
    let panel = hub(&s)?.panel_url.as_deref().map(String::from);
    let zone = s.config.zones.home.0.name().to_owned();
    let (layout, profile, size, card, fit, screen, id) = blocking(&store, move |st| {
        Ok(match st.screen_auth(&h)? {
            store::ScreenAuth::Screen(w) => {
                let state = st.screen_state(w.id)?;
                let r = st.screen_render(None, Some(w.id))?;
                // At the size it last reported (a browser screen follows its window as it turns
                // and resizes), at the owner's picture size, within the cap.
                let size = render::frame_size(reported_size(&r), r.display_settings.render_size);
                // Identify for its ten seconds, else the calibration card while the panel fits
                // the page. A picture frame's picture is turned for it when it hangs upside down.
                let card = match state.identify_until {
                    Some(_) => Some(CardText::Identify(state.screen.name.clone())),
                    None => screen_view(&r, size).card,
                };
                let fit = Fit::from(&r.display_settings);
                Some((
                    r.layout,
                    r.profile,
                    size,
                    card,
                    fit,
                    Some(r.name),
                    Some(w.id),
                ))
            }
            // It has no layout yet: the card's clock and its day or night are the hub's own.
            store::ScreenAuth::Pending { code } => st.pending_profile(&h)?.map(|p| {
                let mut l = Layout::default();
                l.zones.home = zone;
                (
                    l,
                    p,
                    render::frame_size((p.width, p.height), Default::default()),
                    Some(CardText::Claim { code, panel }),
                    Fit::default(),
                    None,
                    None,
                )
            }),
            store::ScreenAuth::Unknown => None,
        })
    })
    .await?
    .ok_or_else(|| {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "this screen key is not known here; enrol again",
        )
    })?;
    let mut pic = Pic {
        layout,
        size,
        pin: None,
        now: unix_now(),
        animated: profile.animated,
        depth: profile.depth,
        card,
        fit,
        screen,
        photos: Vec::new(),
        deals: true,
    };
    let mut widgets = data_for(&s, &pic.layout).await;
    if let Some(id) = id {
        widgets.messages = Some(screen_messages(&s, id).await?);
    }
    // The photo up now, prepared at this picture's field, and the next one made ready.
    photos::fill(&s, &mut pic, &widgets).await;
    photos::warm_next(&s, &pic, &widgets);
    let version = s.version.clone();
    // A still picture's tag comes from what it is drawn from: the same tag again is a 304 that
    // draws nothing. An animated one is tagged by its bytes, as it changes every second anyway.
    let tag = render::still_etag(&pic.shot(&widgets, &version));
    let same = |etag: &str| {
        headers
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.split(',').any(|t| t.trim() == etag || t.trim() == "*"))
    };
    let head = |etag: String| {
        [
            (header::ETAG, etag),
            (header::CACHE_CONTROL, "no-cache".to_owned()),
        ]
    };
    if let Some(t) = tag.as_ref().filter(|t| same(t)) {
        return Ok((StatusCode::NOT_MODIFIED, head(t.clone())).into_response());
    }
    let frames = hub(&s)?.frames.clone();
    let bytes = tokio::task::spawn_blocking(move || frames.png(&pic.shot(&widgets, &version)))
        .await
        .map_err(blocking_failed)?
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let etag =
        tag.unwrap_or_else(|| format!("\"{}\"", &keys::hex(&sha2::Sha256::digest(&bytes))[..16]));
    if same(&etag) {
        return Ok((StatusCode::NOT_MODIFIED, head(etag)).into_response());
    }
    Ok((head(etag), [(header::CONTENT_TYPE, "image/png")], bytes).into_response())
}
