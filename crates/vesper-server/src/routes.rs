//! The HTTP surface. Handlers only read the registry's cache; every upstream
//! call happens in the background refreshers.

use crate::cache::{system_clock, Clock, Registry};
use crate::config::{public_json, Config};
use crate::data::{Data, Sources};
use crate::http::{Http, NoNetwork};
use crate::widgets::build_widgets;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;
use vesper_types::WidgetData;

#[derive(Clone)]
pub struct AppState {
    pub registry: Arc<Registry>,
    pub config: Arc<Config>,
    /// Release label: `APP_VERSION` at run time, else the one baked in at build time, else
    /// `v<version>-dev` ([`vesper_types::release_label`]).
    pub version: Arc<str>,
    /// Commit sha: `GIT_SHA` (CI build-arg), else "dev".
    pub sha: Arc<str>,
    /// The hub (screens, layouts, sign-in): on when `DATA_DIR` is set, off otherwise.
    pub hub: Option<crate::hub_routes::Hub>,
    /// What layouts read beyond the registry's default set, one read per key (plan C5), and
    /// the place search.
    pub data: Arc<Data>,
    /// The installer and the screen binaries (`VESPER_HUB_URL`, `VESPER_KIOSK_DIR`).
    pub install: Arc<crate::install::Install>,
}

impl AppState {
    /// The real thing: widgets built from the config, reading the live network.
    pub fn from_config(config: Config) -> Self {
        let http = crate::real_http();
        let defs = build_widgets(&config, http.clone(), system_clock());
        Self::new(config, Registry::new(defs)).with_http(http, system_clock())
    }

    /// Read layouts' own data (and search places) through `http` on `now`. A state made with
    /// [`AppState::new`] has no network until this is called.
    pub fn with_http(mut self, http: Arc<dyn Http>, now: Clock) -> Self {
        self.data = Arc::new(Data::new(Sources::from_config(&self.config, http, now)));
        self
    }

    /// Inject a ready registry (tests, previews). Version and sha come from the environment.
    /// Layouts' own data cannot be read until [`AppState::with_http`] gives it a network.
    pub fn new(config: Config, registry: Arc<Registry>) -> Self {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let data = Arc::new(Data::new(Sources::from_config(
            &config,
            Arc::new(NoNetwork),
            system_clock(),
        )));
        Self {
            registry,
            config: Arc::new(config),
            version: env("APP_VERSION")
                .unwrap_or_else(|| vesper_types::release_label().into())
                .into(),
            sha: env("GIT_SHA").unwrap_or_else(|| "dev".into()).into(),
            hub: None,
            data,
            install: Arc::new(crate::install::Install::from_env()),
        }
    }

    pub fn with_install(mut self, install: crate::install::Install) -> Self {
        self.install = Arc::new(install);
        self
    }

    /// Switch the hub on. A hub that reads the calendars itself (config and panel feeds, W34)
    /// takes the registry's calendar widget's place.
    pub fn with_hub(mut self, hub: crate::hub_routes::Hub) -> Self {
        if hub.calendars.is_some() {
            self.registry = self.registry.without("calendar");
        }
        self.hub = Some(hub);
        self
    }

    /// The hub's own calendars, when it reads them.
    pub fn calendars(&self) -> Option<&Arc<crate::widgets::calendar::Live>> {
        self.hub.as_ref().and_then(|h| h.calendars.as_ref())
    }

    /// Every widget of the default set as it stands: the registry's, and the hub's calendar
    /// when it has one (none while there is no feed of any kind).
    pub fn snapshot(&self) -> Vec<WidgetData<Value>> {
        let mut list = self.registry.snapshot();
        if let Some(live) = self.calendars() {
            list.retain(|w| w.id != "calendar");
            list.extend(live.widget());
        }
        list
    }

    /// Wait (bounded) for the first reads after start: the registry's and the calendars'.
    pub async fn wait_primed(&self) {
        self.registry.wait_primed().await;
        if let Some(live) = self.calendars() {
            live.wait_primed().await;
        }
    }

    pub fn with_version(mut self, version: &str, sha: &str) -> Self {
        self.version = version.into();
        self.sha = sha.into();
        self
    }
}

async fn health(State(s): State<AppState>) -> Json<Value> {
    Json(json!({ "ok": true, "version": &*s.version, "sha": &*s.sha }))
}

/// The data a caller draws from: a claimed screen (its key as a bearer token) gets its own
/// layout's; anyone else allowed (the hub's owner, or anyone when the hub is off) the default
/// set.
async fn caller_widgets(s: &AppState, headers: &HeaderMap) -> Vec<WidgetData<Value>> {
    s.wait_primed().await;
    let base = s.snapshot();
    match crate::hub_routes::caller_screen(s, headers).await {
        Some((id, layout)) => {
            let mut list = s.data.widgets_for(base, &layout).await;
            // The screen's messages (W25), every poll, even none: an empty list is how the last
            // one going reaches a screen still showing it.
            if let Some(v) = crate::hub_routes::screen_messages(s, id)
                .await
                .ok()
                .and_then(|m| serde_json::from_value(serde_json::to_value(m).ok()?).ok())
            {
                list.push(v);
            }
            // And that there is no calendar any more, for the same reason (W34).
            if list.iter().all(|w| w.id != "calendar") {
                list.extend(s.calendars().and_then(|l| l.screen_widget()));
            }
            list.extend(crate::hub_routes::photos_widget(s));
            list
        }
        None => {
            let mut list = base;
            list.extend(crate::hub_routes::photos_widget(s));
            list
        }
    }
}

/// With the hub on: 401 unless the caller is a claimed screen (its key) or the owner (a session).
async fn guard(s: &AppState, headers: &HeaderMap) -> Result<(), Response> {
    if crate::hub_routes::may_read_screen_data(s, headers).await {
        return Ok(());
    }
    Err((
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "sign in first, or send a claimed screen's key as a bearer token" })),
    )
        .into_response())
}

async fn widgets(State(s): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = guard(&s, &headers).await {
        return r;
    }
    Json(caller_widgets(&s, &headers).await).into_response()
}

async fn widget(State(s): State<AppState>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    if let Err(r) = guard(&s, &headers).await {
        return r;
    }
    match caller_widgets(&s, &headers)
        .await
        .into_iter()
        .find(|w| w.id == id)
    {
        Some(w) => Json(w).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "unknown widget", "id": id })),
        )
            .into_response(),
    }
}

/// Resolved, non-secret config for the client. No credential ever reaches it. With the hub on,
/// for its screens and its owner only.
async fn config(State(s): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = guard(&s, &headers).await {
        return r;
    }
    Json(public_json(&s.config)).into_response()
}

/// The API router, state applied. Merge extra routes into it. The hub's routes are mounted
/// only when the state carries a hub.
pub fn router(state: AppState) -> Router {
    let mut r = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/health/ready", get(health))
        .route("/api/v1/widgets", get(widgets))
        .route("/api/v1/widgets/{id}", get(widget))
        .route("/api/v1/config", get(config))
        .merge(crate::install::routes());
    if state.hub.is_some() {
        r = r.merge(crate::hub_routes::routes());
    }
    r.with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::{ok_widget, WidgetDef};
    use crate::config::parse_config;
    use axum::body::Body;
    use axum::http::Request;
    use chrono::Utc;
    use http_body_util::BodyExt;
    use std::time::Duration;
    use tower::ServiceExt;

    fn cfg() -> Config {
        parse_config(
            "timezone: Africa/Cairo\nzones: {home: Africa/Cairo, strip: [America/New_York]}\nwidgets:\n  homelab: {show: []}\n",
        )
        .unwrap()
    }

    fn ok_def(id: &'static str, source: &'static str) -> WidgetDef {
        WidgetDef::new(id, source, Duration::ZERO, move || async move {
            ok_widget(
                id,
                source,
                chrono::DateTime::parse_from_rfc3339("2026-10-18T12:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                json!({ "v": 1 }),
            )
        })
    }

    fn bad_def(id: &'static str) -> WidgetDef {
        WidgetDef::new(id, "Fixture", Duration::ZERO, || async {
            Err("upstream timed out".into())
        })
    }

    async fn state_with(defs: Vec<WidgetDef>) -> AppState {
        let reg = Registry::new(defs);
        for id in reg.ids() {
            reg.refresh(&id).await;
        }
        AppState::new(cfg(), reg).with_version("v9.9.9", "abc1234")
    }

    async fn get_json(state: AppState, uri: &str) -> (StatusCode, Value) {
        let res = router(state)
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let ct = res
            .headers()
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_owned());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        if status != StatusCode::NOT_FOUND || ct.is_some() {
            assert_eq!(ct.as_deref(), Some("application/json"));
        }
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn health_reports_the_version_and_sha_that_are_running() {
        let (s, v) = get_json(state_with(vec![]).await, "/api/v1/health").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            v,
            json!({ "ok": true, "version": "v9.9.9", "sha": "abc1234" })
        );
    }

    #[tokio::test]
    async fn ready_answers_ok() {
        let (s, v) = get_json(state_with(vec![]).await, "/api/v1/health/ready").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["ok"], true);
    }

    #[tokio::test]
    async fn widgets_returns_every_widget_with_updated_at_source_and_stale() {
        let (s, v) = get_json(
            state_with(vec![ok_def("a", "Fixture")]).await,
            "/api/v1/widgets",
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            v[0],
            json!({ "id": "a", "ok": true, "updatedAt": "2026-10-18T12:00:00.000Z", "source": "Fixture", "stale": false, "payload": { "v": 1 } })
        );
    }

    #[tokio::test]
    async fn a_failing_widget_is_stale_and_leaves_neighbours_intact() {
        let (_, v) = get_json(
            state_with(vec![ok_def("good", "Fixture"), bad_def("bad")]).await,
            "/api/v1/widgets",
        )
        .await;
        assert_eq!(v[0]["ok"], true);
        assert_eq!(
            (v[1]["ok"].clone(), v[1]["stale"].clone()),
            (json!(false), json!(true))
        );
        assert_eq!(v[1]["error"], "upstream timed out");
        assert_eq!(v[1]["updatedAt"], "1970-01-01T00:00:00.000Z");
    }

    #[tokio::test]
    async fn widgets_keep_definition_order() {
        let (_, v) = get_json(
            state_with(vec![ok_def("b", "x"), ok_def("a", "x")]).await,
            "/api/v1/widgets",
        )
        .await;
        assert_eq!(
            v.as_array()
                .unwrap()
                .iter()
                .map(|w| w["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
    }

    #[tokio::test]
    async fn one_widget_by_id() {
        let (s, v) = get_json(
            state_with(vec![ok_def("a", "Fixture")]).await,
            "/api/v1/widgets/a",
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            (v["id"].clone(), v["ok"].clone(), v["source"].clone()),
            (json!("a"), json!(true), json!("Fixture"))
        );
    }

    #[tokio::test]
    async fn unknown_widget_is_a_json_404() {
        let (s, v) = get_json(
            state_with(vec![ok_def("a", "Fixture")]).await,
            "/api/v1/widgets/nope",
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert_eq!(v, json!({ "error": "unknown widget", "id": "nope" }));
    }

    #[tokio::test]
    async fn config_serves_the_resolved_non_secret_config() {
        let (s, v) = get_json(state_with(vec![]).await, "/api/v1/config").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["timezone"], "Africa/Cairo");
        assert_eq!(
            v["zones"],
            json!({ "home": "Africa/Cairo", "strip": ["America/New_York"] })
        );
        assert_eq!(v["widgets"]["homelab"]["show"], json!([]));
    }

    #[tokio::test]
    async fn router_merges_with_extra_routes() {
        let extra = Router::new().route("/frame.png", get(|| async { "png" }));
        let app = router(state_with(vec![]).await).merge(extra);
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/frame.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn after_start_a_request_waits_for_the_first_read_not_a_never_read_placeholder() {
        let reg = Registry::new(vec![ok_def("a", "Fixture")]);
        let state = AppState::new(cfg(), reg);
        crate::start_refreshers(&state).await;
        let (_, v) = get_json(state, "/api/v1/widgets").await;
        assert_eq!(v[0]["ok"], true);
    }

    #[tokio::test]
    async fn version_defaults_to_the_build_label_when_not_stamped() {
        // Env is process-global; only assert the shape when nothing is stamped.
        if std::env::var("APP_VERSION").is_err() && std::env::var("GIT_SHA").is_err() {
            let s = AppState::new(cfg(), Registry::new(vec![]));
            assert_eq!(
                (&*s.version, &*s.sha),
                (vesper_types::release_label(), "dev")
            );
        }
    }
}
