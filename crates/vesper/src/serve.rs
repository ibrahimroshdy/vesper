//! `vesper serve`: the widget API (and the hub, the installer and `/kiosk/vesper`, all in
//! vesper-server) plus `/`, `/mirror`, `/metrics`, `/frame.png`, `/licence.txt` and
//! `/notices.txt`.
//!
//! `/` depends on the hub: with `DATA_DIR` set it is the panel (embedded, see [`crate::panel`]),
//! with every other non-API path falling back to it; without, it is the live screen in a browser,
//! as before, also at `/mirror`, its pictures from `/frame.png`, drawn off the async thread. With
//! the hub on, `/mirror` sends the browser to the browser screen at `/display` and `/frame.png` is
//! gone: every picture the hub draws goes through its own renderers. The documentation is at
//! `/docs` either way (embedded, see [`crate::docs`]), and so are the licence and the notices
//! (see [`crate::notices`]).

use anyhow::Result;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vesper_core::scene::{Link, Model, Renderer};
use vesper_server::{load_config, router, start_refreshers, AppState};
use vesper_types::WidgetSet;

#[derive(Clone)]
struct Extra {
    state: AppState,
    /// Built on the first /frame.png request: two 1680x1050 buffers are 14 MB nobody should pay for at boot.
    frame: Arc<Mutex<Option<Renderer>>>,
}

pub fn run(config: PathBuf, port: u16) -> Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let cfg = load_config(&config)?;
        let version =
            std::env::var("APP_VERSION").unwrap_or_else(|_| vesper_types::release_label().into());
        let sha = std::env::var("GIT_SHA").unwrap_or_else(|_| "dev".into());
        let hub = vesper_server::hub_from_env(&cfg)?;
        let home = cfg.zones.home.0;
        let mut state = AppState::from_config(cfg).with_version(&version, &sha);
        if let Some(h) = hub {
            eprintln!("vesper serve: hub on (DATA_DIR)");
            if let Some(dir) = std::env::var_os("BACKUP_DIR").filter(|d| !d.is_empty()) {
                vesper_server::backup::start(h.store.clone(), dir.into(), home);
            }
            state = state.with_hub(h);
        }
        start_refreshers(&state).await;
        crate::metrics::boot();
        let app = app(state, crate::panel::PANEL, crate::docs::DOCS);
        let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into());
        let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
        eprintln!(
            "vesper serve: listening on {} (version {version})",
            listener.local_addr()?
        );
        // The peer address feeds the login throttle and a screen's address in the panel.
        let app = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
        let stop = std::sync::Arc::new(tokio::sync::Notify::new());
        let told = stop.clone();
        let serve =
            axum::serve(listener, app).with_graceful_shutdown(async move { told.notified().await });
        tokio::select! {
            r = std::future::IntoFuture::into_future(serve) => r?,
            name = stopped(stop) => eprintln!("vesper serve: stopped ({name})"),
        }
        Ok(())
    })
}

/// How long the answers under way have to finish once the hub is told to stop. Nothing waits to
/// be saved: what the hub keeps is written as it changes.
const LAST_ANSWERS: std::time::Duration = std::time::Duration::from_secs(2);

/// Until the hub is told to stop (`docker stop` and a rollout send SIGTERM, Ctrl-C SIGINT) and
/// its last answers had their time. Handled by name: the hub is process 1 in its container,
/// where a signal with no handler does nothing at all.
async fn stopped(stop: std::sync::Arc<tokio::sync::Notify>) -> &'static str {
    use tokio::signal::unix::{signal, SignalKind};
    let (Ok(mut term), Ok(mut int)) = (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) else {
        eprintln!("vesper serve: cannot listen for a stop signal");
        return std::future::pending().await;
    };
    let name = tokio::select! {
        _ = term.recv() => "SIGTERM",
        _ = int.recv() => "SIGINT",
    };
    stop.notify_one();
    tokio::time::sleep(LAST_ANSWERS).await;
    name
}

/// The whole router: the server's routes, the extras here, the docs, and the panel when the hub
/// is on.
pub fn app(
    state: AppState,
    panel: &'static [crate::panel::File],
    docs: &'static [crate::docs::File],
) -> Router {
    let hub_on = state.hub.is_some();
    let extra = Extra {
        state: state.clone(),
        frame: Arc::new(Mutex::new(None)),
    };
    let mut own = Router::new()
        .route("/metrics", get(metrics))
        .route("/favicon.svg", get(favicon))
        .route("/licence.txt", get(crate::notices::licence_txt))
        .route("/notices.txt", get(crate::notices::notices_txt));
    own = if hub_on {
        own.route("/mirror", get(to_display))
            .route("/frame.png", get(frame_gone))
    } else {
        own.route("/mirror", get(index))
            .route("/frame.png", get(frame_png))
    };
    let at_docs = move |uri: axum::http::Uri| async move { crate::docs::serve(docs, uri.path()) };
    own = own
        .route("/docs", get(at_docs))
        .route("/docs/", get(at_docs))
        .route("/docs/{*rest}", get(at_docs));
    own = if hub_on {
        let at = move |uri: axum::http::Uri| async move { crate::panel::serve(panel, uri.path()) };
        own.route("/", get(at)).fallback(at)
    } else {
        own.route("/", get(index))
    };
    router(state)
        .merge(own.with_state(extra))
        .layer(axum::middleware::map_response(no_sniff))
}

/// Every answer is the type it says it is, so a browser must not guess another. Framing is left
/// open on purpose: people put `/display` inside other dashboards, and the session cookie is
/// `SameSite=Strict`, so a page of another site never frames the panel signed in.
async fn no_sniff(mut r: Response) -> Response {
    r.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    r
}

/// Prometheus exposition: per-widget health and the Pi's vitals.
async fn metrics(State(x): State<Extra>) -> Response {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let widgets = x.state.snapshot();
    let sha = std::env::var("GIT_SHA").unwrap_or_else(|_| "dev".into());
    // With the hub on: every screen, and the hub's pictures.
    let (screens, frames, messages) = match &x.state.hub {
        Some(h) => {
            let screens = vesper_server::hub_routes::blocking(&h.store, |st| st.all_screens())
                .await
                .unwrap_or_default();
            let frames = crate::metrics::FrameInputs {
                drawn: h.frames.drawn() as u64,
                draw_seconds: h.frames.draw_seconds(),
            };
            (Some(screens), Some(frames), Some(h.messages_sent.totals()))
        }
        None => (None, None, None),
    };
    let screen_inputs: Option<Vec<crate::metrics::ScreenInputs>> = screens.as_ref().map(|ws| {
        ws.iter()
            .map(|w| crate::metrics::ScreenInputs {
                slug: &w.slug,
                online: w.online,
                last_seen: w
                    .last_seen_at
                    .as_deref()
                    .and_then(vesper_core::timez::parse_iso),
                rev: w.rev,
                layout_rev: w.layout_rev,
                behind: w.behind,
            })
            .collect()
    });
    let body = crate::metrics::render(&crate::metrics::Inputs {
        widgets: &widgets,
        version: &x.state.version,
        sha: &sha,
        uptime_s: crate::metrics::uptime_s(),
        rss_bytes: crate::metrics::rss_bytes(),
        now,
        backup: vesper_server::backup::STATUS
            .snapshot()
            .map(|(last_success, failures)| crate::metrics::BackupInputs {
                last_success,
                failures,
            }),
        screens: screen_inputs.as_deref(),
        frames,
        messages,
    });
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response()
}

/// A browser view of the screen: the live frame, swapped in once a second (`/mirror`, and `/`
/// without the hub).
async fn index() -> Response {
    const PAGE: &str = "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>Vesper</title><link rel=icon href=/favicon.svg type=image/svg+xml>\
<style>html,body{margin:0;height:100%;background:#0a0a0a;cursor:none}img{position:fixed;inset:0;width:100%;height:100%;object-fit:contain}</style>\
<img id=f alt=Vesper><script>const f=document.getElementById('f');function n(){const i=new Image();i.onload=()=>{f.src=i.src;setTimeout(n,1000)};i.onerror=()=>setTimeout(n,3000);i.src='/frame.png?t='+Date.now()}n()</script>";
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        PAGE,
    )
        .into_response()
}

/// With the hub on, the old screen in a browser is the browser screen.
async fn to_display() -> axum::response::Redirect {
    axum::response::Redirect::temporary("/display")
}

/// With the hub on, every picture goes through the hub's renderers: a browser screen at
/// `/display`, the panel's mirror for a screen.
async fn frame_gone() -> Response {
    (
        StatusCode::GONE,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "This hub draws each screen's own pictures: open /display in a browser for a screen, or a screen's mirror in the panel.\n",
    )
        .into_response()
}

/// The mark, as a self-contained SVG for the browser tab (the ground is baked in so it reads on any tab colour).
async fn favicon() -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        include_str!("../../../assets/brand/vesper-icon.svg"),
    )
        .into_response()
}

/// The screen as it is right now, rendered server-side from the same snapshot the kiosk reads.
async fn frame_png(State(x): State<Extra>, uri: axum::http::Uri) -> Response {
    // ?page=homelab pins a page; no query = the live rotation.
    let theme = uri
        .query()
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("theme=")))
        .and_then(vesper_core::palette::Theme::parse)
        .unwrap_or_default();
    let pin = uri
        .query()
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("page=")))
        .and_then(vesper_core::scene::Page::parse);
    let mut set = WidgetSet::default();
    for w in x.state.snapshot() {
        if let Ok(v) = serde_json::to_value(&w) {
            set.merge_json(&v);
        }
    }
    let layout = vesper_types::Layout {
        theme: theme.into(),
        zones: vesper_types::LayoutZones {
            home: x.state.config.zones.home.0.name().to_string(),
            strip: x
                .state
                .config
                .zones
                .strip
                .iter()
                .map(|z| z.0.name().to_string())
                .collect(),
        },
        ..vesper_types::Layout::default()
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    // Drawn on a blocking thread (the server has one async thread), one at a time under the lock.
    let (frame, version) = (x.frame.clone(), x.state.version.clone());
    let png = tokio::task::spawn_blocking(move || {
        let mut guard = frame.lock().unwrap_or_else(|e| e.into_inner());
        let r = guard.get_or_insert_with(|| Renderer::new(1680, 1050));
        // The preview renderer keeps no history, so every request is a full frame.
        let mut m = Model::new(now, &layout, &set);
        m.rev = now as u64;
        m.version = Some(&version);
        m.pin = pin;
        m.link = Link::Live;
        r.render(&m);
        r.png()
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    match png {
        Ok(b) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            b,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    use vesper_server::{config::parse_config, hub_routes::Hub, store::Store, Registry};

    fn state(hub: bool) -> AppState {
        let cfg = parse_config(
            "timezone: Africa/Cairo\nzones: {home: Africa/Cairo, strip: []}\nwidgets:\n  homelab: {show: []}\n",
        )
        .unwrap();
        let s = AppState::new(cfg, Registry::new(vec![]));
        if hub {
            s.with_hub(Hub::new(Store::open_memory().unwrap()))
        } else {
            s
        }
    }

    async fn get(app: &Router, path: &str) -> (StatusCode, String, String) {
        let r = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = r.status();
        let ct = r
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap().to_owned())
            .unwrap_or_default();
        let body = r.into_body().collect().await.unwrap().to_bytes();
        (status, ct, String::from_utf8_lossy(&body).into_owned())
    }

    /// No answer may be read as another type than it says: the panel, its assets, the API, the
    /// installer and errors alike.
    #[tokio::test]
    async fn every_answer_says_its_type_is_not_to_be_guessed() {
        for hub in [true, false] {
            let app = app(
                state(hub),
                crate::panel::tests::TABLE,
                crate::docs::tests::TABLE,
            );
            for p in [
                "/",
                "/api/v1/health",
                "/metrics",
                "/install",
                "/docs/",
                "/nowhere.js",
            ] {
                let r = app
                    .clone()
                    .oneshot(Request::builder().uri(p).body(Body::empty()).unwrap())
                    .await
                    .unwrap();
                let h = r.headers().get("x-content-type-options");
                assert_eq!(
                    h.map(|v| v.as_bytes()),
                    Some(&b"nosniff"[..]),
                    "{p}, hub {hub}"
                );
            }
        }
    }

    #[tokio::test]
    async fn without_the_hub_slash_is_the_live_screen_as_before() {
        let app = app(
            state(false),
            crate::panel::tests::TABLE,
            crate::docs::tests::TABLE,
        );
        for p in ["/", "/mirror"] {
            let (s, _, b) = get(&app, p).await;
            assert_eq!(s, StatusCode::OK, "{p}");
            assert!(b.contains("/frame.png"), "{p}: {b}");
        }
        let (s, _, _) = get(&app, "/screens").await;
        assert_eq!(
            s,
            StatusCode::NOT_FOUND,
            "no panel fallback without the hub"
        );
        // Its picture, drawn off the async thread.
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/frame.png?page=now")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "image/png");
        let body = r.into_body().collect().await.unwrap().to_bytes();
        assert!(body.starts_with(b"\x89PNG"));
    }

    #[tokio::test]
    async fn with_the_hub_slash_is_the_panel_and_the_screen_moves_to_mirror() {
        let app = app(
            state(true),
            crate::panel::tests::TABLE,
            crate::docs::tests::TABLE,
        );
        for p in ["/", "/screens", "/screens/kitchen/mirror"] {
            let (s, ct, b) = get(&app, p).await;
            assert_eq!(
                (s, b.as_str()),
                (StatusCode::OK, "<!doctype html>panel"),
                "{p}"
            );
            assert_eq!(ct, "text/html; charset=utf-8");
        }
        // The old screen in a browser draws outside the hub's renderers: with the hub on, the
        // browser screen at /display replaces it.
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/mirror")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(r.headers()[header::LOCATION], "/display");
        let (s, _, b) = get(&app, "/frame.png").await;
        assert_eq!(s, StatusCode::GONE);
        assert!(b.contains("/display"), "{b}");
        // A browser screen's page is the hub's own, not the panel (it must run on old TVs).
        for p in ["/display", "/display/"] {
            let (s, ct, b) = get(&app, p).await;
            assert_eq!(
                (s, ct.as_str()),
                (StatusCode::OK, "text/html; charset=utf-8"),
                "{p}"
            );
            assert!(b.contains("/display/display.js"), "{p}: {b}");
        }
        let (s, ct, _) = get(&app, "/assets/index-AbC123.js").await;
        assert_eq!(
            (s, ct.as_str()),
            (StatusCode::OK, "text/javascript; charset=utf-8")
        );
        // The API keeps its own answers; an unknown API path is a JSON 404, not the panel.
        let (s, ct, b) = get(&app, "/api/v1/health").await;
        assert_eq!(s, StatusCode::OK);
        assert!(ct.starts_with("application/json"), "{ct} {b}");
        let (s, ct, _) = get(&app, "/api/v1/nope").await;
        assert_eq!(
            (s, ct.as_str()),
            (StatusCode::NOT_FOUND, "application/json")
        );
        let (s, _, b) = get(&app, "/api/v1/auth/me").await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{b}");
        let (s, _, _) = get(&app, "/favicon.svg").await;
        assert_eq!(s, StatusCode::OK);
    }

    /// With the hub on, /metrics names each screen by its slug and counts the hub's pictures.
    #[tokio::test]
    async fn metrics_tell_each_screen_and_the_pictures_with_the_hub_on() {
        let store = Store::open_memory().unwrap();
        store.seed(&vesper_types::Layout::default()).unwrap();
        let profile = vesper_types::Profile {
            width: 1280,
            height: 800,
            depth: vesper_types::Depth::Rgb,
            refresh_secs: 1,
            animated: true,
        };
        let vesper_server::store::Enrolled::Pending { code } = store
            .enrol(
                &vesper_server::keys::hash("a-screen-key-aaaaaaaaaaaa"),
                &profile,
                "",
                None,
                None,
                None,
            )
            .unwrap()
        else {
            panic!("a new key waits")
        };
        store.claim(&code, Some("Kitchen"), "living-room").unwrap();
        let mut st = state(false);
        st = st.with_hub(Hub::new(store));
        let hub_app = app(st, crate::panel::tests::TABLE, crate::docs::tests::TABLE);
        let (s, _, b) = get(&hub_app, "/metrics").await;
        assert_eq!(s, StatusCode::OK);
        for want in [
            "vesper_screen_up{screen=\"kitchen\"} 0",
            "vesper_screen_last_seen_seconds{screen=\"kitchen\"} -1",
            "vesper_screen_layout_rev{screen=\"kitchen\"} 1",
            "vesper_frames_drawn_total 0",
        ] {
            assert!(b.contains(want), "{want:?} not in {b}");
        }
        let plain = app(
            state(false),
            crate::panel::tests::TABLE,
            crate::docs::tests::TABLE,
        );
        let (_, _, b) = get(&plain, "/metrics").await;
        assert!(!b.contains("vesper_screen_up"), "no hub, no screens: {b}");
    }

    /// Answers every GET with one calendar.
    struct OneCalendar;

    impl vesper_server::http::Http for OneCalendar {
        fn get<'a>(
            &'a self,
            _url: &'a str,
        ) -> vesper_server::http::BoxFut<'a, Result<vesper_server::http::HttpResponse, String>>
        {
            Box::pin(async {
                Ok(vesper_server::http::HttpResponse {
                    status: 200,
                    body: "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Piano\r\nDTSTART:20300101T090000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n".into(),
                })
            })
        }
    }

    #[tokio::test]
    async fn metrics_carry_the_panel_calendars_and_never_their_secrets() {
        use vesper_server::secret::{aad, Secrets};
        use vesper_server::store::{ConfigFeeds, NewCalendar};
        use vesper_server::widgets::calendar::{Live, Mode, Panel};
        let token = "tok-0d2c9b8e71";
        let password = "pass-6a1f-77c3";
        let secrets = Secrets::with_key([3u8; 32]);
        let store = Store::open_memory().unwrap();
        let none = ConfigFeeds::default();
        let link = format!("https://calendar.example.com/feed.ics?token={token}");
        store
            .add_link_feed(&none, "Swim club", None, "calendar.example.com", &|id| {
                secrets.seal(&aad("calendar_feeds", id, "link"), &link)
            })
            .unwrap();
        store
            .add_calendar_account(
                &none,
                "caldav",
                "https://caldav.example.com/",
                "someone@example.com",
                &|id| secrets.seal(&aad("calendar_accounts", id, "password"), password),
                &[NewCalendar {
                    name: "Family".into(),
                    colour: None,
                    host: "caldav.example.com".into(),
                    calendar: "https://caldav.example.com/u/family/".into(),
                }],
            )
            .unwrap();
        let st = state(false);
        let live = Live::new(
            vesper_server::hub_calendars(&st.config),
            Some(Panel {
                store: store.clone(),
                secrets,
            }),
            Arc::new(OneCalendar),
            vesper_server::cache::system_clock(),
        );
        let live = Arc::new(live);
        live.refresh(Mode::All).await;
        let st = st.with_hub(Hub::new(store).with_calendars(Some(live)));
        let hub_app = app(st, crate::panel::tests::TABLE, crate::docs::tests::TABLE);
        let (s, _, b) = get(&hub_app, "/metrics").await;
        assert_eq!(s, StatusCode::OK);
        assert!(b.contains("vesper_widget_up{widget=\"calendar\"} 1"), "{b}");
        assert!(b.contains("source=\"Swim club, Family\""), "{b}");
        for secret in [token, password, "feed.ics", "/u/family/"] {
            assert!(!b.contains(secret), "{secret} in {b}");
        }
    }

    #[tokio::test]
    async fn the_licence_and_the_notices_are_served_with_the_hub_on_or_off() {
        for hub in [false, true] {
            let app = app(
                state(hub),
                crate::panel::tests::TABLE,
                crate::docs::tests::TABLE,
            );
            let (s, ct, b) = get(&app, "/licence.txt").await;
            assert_eq!(
                (s, ct.as_str()),
                (StatusCode::OK, "text/plain; charset=utf-8"),
                "hub {hub}"
            );
            assert_eq!(b, crate::notices::LICENCE, "hub {hub}");
            assert!(b.contains("GNU AFFERO GENERAL PUBLIC LICENSE"));
            let (s, ct, b) = get(&app, "/notices.txt").await;
            assert_eq!(
                (s, ct.as_str()),
                (StatusCode::OK, "text/plain; charset=utf-8"),
                "hub {hub}"
            );
            // The NOTICE first, then every third-party component with its licence.
            assert!(b.starts_with(crate::notices::NOTICE), "hub {hub}");
            assert!(b.ends_with(crate::notices::THIRD_PARTY), "hub {hub}");
        }
    }

    #[tokio::test]
    async fn the_docs_are_at_slash_docs_with_the_hub_on_or_off() {
        for hub in [false, true] {
            let app = app(
                state(hub),
                crate::panel::tests::TABLE,
                crate::docs::tests::TABLE,
            );
            let (s, ct, b) = get(&app, "/docs/").await;
            assert_eq!(
                (s, ct.as_str(), b.as_str()),
                (
                    StatusCode::OK,
                    "text/html; charset=utf-8",
                    "<!doctype html>start"
                ),
                "hub {hub}"
            );
            let (s, _, b) = get(&app, "/docs/hub/deploy/").await;
            assert_eq!((s, b.as_str()), (StatusCode::OK, "<!doctype html>deploy"));
            let (s, _, _) = get(&app, "/docs").await;
            assert_eq!(s, StatusCode::PERMANENT_REDIRECT, "hub {hub}");
            // A docs path the site does not have is the site's 404, never the panel.
            let (s, _, b) = get(&app, "/docs/screens/").await;
            assert_eq!(
                (s, b.as_str()),
                (StatusCode::NOT_FOUND, "<!doctype html>lost")
            );
        }
    }
}
