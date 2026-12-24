//! Every row of the hub's contract through the real router (tower `oneshot`), against an
//! in-memory store on a clock the test moves.

use super::*;
use crate::auth::tests::hash_of;
use crate::cache::Registry;
use crate::config::parse_config;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request};
use http_body_util::BodyExt;
use std::sync::atomic::{AtomicI64, Ordering};
use tower::ServiceExt;

const PASSWORD: &str = "correct horse";
/// Every test request comes from here; the test hub trusts it as its ingress, so a test's
/// `X-Forwarded-For` names the client as the homelab's ingress would.
const PEER: std::net::SocketAddr =
    std::net::SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 40000);

pub(crate) struct T {
    pub state: AppState,
    pub clock: Arc<AtomicI64>,
}

pub(crate) fn cfg() -> crate::Config {
    parse_config(
        "timezone: Africa/Cairo\nzones: {home: Africa/Cairo, strip: [America/New_York]}\nwidgets:\n  homelab: {show: []}\n",
    )
    .unwrap()
}

pub(crate) fn hub_with(password: Option<&str>, secure: bool) -> T {
    let clock = Arc::new(AtomicI64::new(1_800_000_000));
    let c = clock.clone();
    let store = Store::open_memory()
        .unwrap()
        .with_clock(Arc::new(move || c.load(Ordering::SeqCst)));
    store.seed(&Layout::default()).unwrap();
    let hub = Hub::new(store)
        .with_password_hash(password.map(hash_of))
        .with_cookie_secure(secure)
        .with_trusted_proxies(crate::auth::parse_trusted_proxies("127.0.0.1").unwrap());
    T {
        state: AppState::new(cfg(), Registry::new(vec![])).with_hub(hub),
        clock,
    }
}

pub(crate) fn hub() -> T {
    hub_with(Some(PASSWORD), false)
}

pub(crate) struct Res {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub bytes: Bytes,
}

impl Res {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

pub(crate) async fn call(
    state: &AppState,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Res {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .extension(axum::extract::ConnectInfo(PEER));
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let req = match body {
        Some(v) => b
            .header("content-type", "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let res = crate::router(state.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Res {
        status,
        headers,
        bytes,
    }
}

/// Sign in and return the `Cookie` header value to send back.
pub(crate) async fn login(state: &AppState) -> String {
    let r = call(
        state,
        Method::POST,
        "/api/v1/auth/login",
        &[],
        Some(json!({ "password": PASSWORD })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let set = r.headers[header::SET_COOKIE].to_str().unwrap();
    set.split(';').next().unwrap().to_owned()
}

fn profile() -> Value {
    json!({ "width": 1280, "height": 800, "depth": "rgb", "refreshSecs": 1, "animated": true })
}

pub(crate) const KEY_A: &str = "screen-key-aaaaaaaaaaaaaaaaaaaa";
pub(crate) const KEY_B: &str = "screen-key-bbbbbbbbbbbbbbbbbbbb";

pub(crate) async fn enrol(state: &AppState, key: &str) -> String {
    let r = call(
        state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": key, "profile": profile(), "version": "0.4.0" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    r.json()["code"].as_str().unwrap().to_owned()
}

/// Enrol `key` and claim it as "Kitchen" on Living room; returns the owner cookie.
pub(crate) async fn claimed(state: &AppState, key: &str) -> String {
    let code = enrol(state, key).await;
    let cookie = login(state).await;
    let r = call(
        state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Kitchen", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    cookie
}

fn bearer(key: &str) -> String {
    format!("Bearer {key}")
}

// ── the hub is off without DATA_DIR ─────────────────────────────────────────

#[tokio::test]
async fn without_a_hub_the_hub_routes_do_not_exist_and_the_legacy_ones_do() {
    let state = AppState::new(cfg(), Registry::new(vec![]));
    for uri in ["/api/v1/screens", "/api/v1/screen", "/api/v1/auth/me"] {
        let r = call(&state, Method::GET, uri, &[], None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{uri}");
    }
    for uri in ["/api/v1/health", "/api/v1/widgets", "/api/v1/config"] {
        assert_eq!(
            call(&state, Method::GET, uri, &[], None).await.status,
            StatusCode::OK
        );
    }
}

/// With the hub on, the screens' data and the config are for its screens and its owner: a claimed
/// screen's key or a signed-in session. Health stays open (probes, the installer, a browser screen).
#[tokio::test]
async fn with_the_hub_on_screen_data_needs_a_screen_key_or_a_session() {
    let t = hub();
    for uri in ["/api/v1/widgets", "/api/v1/widgets/clock", "/api/v1/config"] {
        let r = call(&t.state, Method::GET, uri, &[], None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert!(r.json()["error"].as_str().is_some(), "{uri}");
        let r = call(
            &t.state,
            Method::GET,
            uri,
            &[("authorization", &bearer("never-enrolled-key-xxxxxx"))],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}: an unknown key");
    }
    // A screen waiting to be claimed reads nothing yet.
    enrol(&t.state, KEY_B).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/widgets",
        &[("authorization", &bearer(KEY_B))],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let cookie = claimed(&t.state, KEY_A).await;
    let key = bearer(KEY_A);
    for (h, who) in [
        (("authorization", key.as_str()), "screen"),
        (("cookie", cookie.as_str()), "owner"),
    ] {
        for uri in ["/api/v1/widgets", "/api/v1/config"] {
            let r = call(&t.state, Method::GET, uri, &[h], None).await;
            assert_eq!(r.status, StatusCode::OK, "{who} {uri}");
        }
    }
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/config",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json()["timezone"], "Africa/Cairo");
    assert_eq!(
        call(&t.state, Method::GET, "/api/v1/health", &[], None)
            .await
            .status,
        StatusCode::OK
    );
}

// ── sign-in ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn login_sets_an_httponly_strict_cookie_for_thirty_days() {
    let t = hub();
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/login",
        &[("user-agent", "Safari on iPhone")],
        Some(json!({ "password": PASSWORD })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let c = r.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(c.starts_with("vesper_session="));
    for flag in ["HttpOnly", "SameSite=Strict", "Path=/", "Max-Age=2592000"] {
        assert!(c.contains(flag), "{c}");
    }
    assert!(!c.contains("Secure"));
    let cookie = c.split(';').next().unwrap();
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/auth/me",
        &[("cookie", cookie)],
        None,
    )
    .await;
    assert_eq!(
        (r.status, r.json()),
        (StatusCode::OK, json!({ "ok": true }))
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/auth/sessions",
        &[("cookie", cookie)],
        None,
    )
    .await;
    let items = r.json();
    assert_eq!(items[0]["userAgent"], "Safari on iPhone");
    assert_eq!(items[0]["current"], true);
}

#[tokio::test]
async fn the_cookie_is_secure_when_asked() {
    let t = hub_with(Some(PASSWORD), true);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/login",
        &[],
        Some(json!({ "password": PASSWORD })),
    )
    .await;
    assert!(r.headers[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .ends_with("; Secure"));
}

/// A browser drops a `Secure` cookie on plain HTTP, so the right password there gave the empty
/// form again without a word. The hub says why instead, before it looks at the password.
#[tokio::test]
async fn a_secure_hub_refuses_a_sign_in_over_plain_http_and_says_why() {
    let sign_in = |secure: bool, headers: &'static [(&str, &str)], password: &'static str| async move {
        let t = hub_with(Some(PASSWORD), secure);
        let body = Some(json!({ "password": password }));
        call(&t.state, Method::POST, "/api/v1/auth/login", headers, body).await
    };
    let plain: [&[(&str, &str)]; 3] = [
        &[("origin", "http://192.168.1.10:7900")],
        &[("x-forwarded-proto", "http")],
        &[
            ("origin", "http://vesper.example.com"),
            ("x-forwarded-proto", "https"),
        ],
    ];
    for headers in plain {
        for password in [PASSWORD, "nope"] {
            let r = sign_in(true, headers, password).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{headers:?}");
            assert_eq!(
                r.json()["error"],
                "This hub accepts sign-in over HTTPS only",
                "{:?}",
                r.json()
            );
            assert!(!r.headers.contains_key(header::SET_COOKIE));
        }
        let r = sign_in(false, headers, PASSWORD).await;
        assert_eq!(
            r.status,
            StatusCode::NO_CONTENT,
            "no Secure cookie: {headers:?}"
        );
    }
    // HTTPS behind a proxy, named by the browser or the proxy, or by neither (a script through
    // a proxy that adds nothing), and this machine itself, where browsers keep the cookie.
    let fine: [&[(&str, &str)]; 8] = [
        &[],
        &[("origin", "https://vesper.example.com")],
        &[
            ("origin", "https://vesper.example.com"),
            ("x-forwarded-proto", "http"),
        ],
        &[("x-forwarded-proto", "https")],
        &[("x-forwarded-proto", "https, http")],
        &[("origin", "null"), ("x-forwarded-proto", "https")],
        &[("origin", "http://localhost:7900")],
        &[("origin", "http://[::1]:7900")],
    ];
    for headers in fine {
        let r = sign_in(true, headers, PASSWORD).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{headers:?}");
    }
}

#[tokio::test]
async fn a_burst_of_wrong_passwords_sent_at_once_is_held_to_five() {
    let t = hub();
    let ip = [("x-forwarded-for", "10.0.0.5")];
    let all = futures_util::future::join_all((0..10).map(|_| {
        call(
            &t.state,
            Method::POST,
            "/api/v1/auth/login",
            &ip,
            Some(json!({ "password": "nope" })),
        )
    }))
    .await;
    let n = |st: StatusCode| all.iter().filter(|r| r.status == st).count();
    assert_eq!(n(StatusCode::UNAUTHORIZED), 5);
    assert_eq!(n(StatusCode::TOO_MANY_REQUESTS), 5);
}

#[tokio::test]
async fn one_password_check_at_a_time() {
    let t = hub();
    let checks = t.state.hub.as_ref().unwrap().password_checks.clone();
    let held = checks.clone().acquire_owned().await.unwrap();
    let state = t.state.clone();
    let mut signing_in = tokio::spawn(async move {
        call(
            &state,
            Method::POST,
            "/api/v1/auth/login",
            &[],
            Some(json!({ "password": PASSWORD })),
        )
        .await
        .status
    });
    let waited = tokio::time::timeout(std::time::Duration::from_millis(100), &mut signing_in).await;
    assert!(waited.is_err(), "waits while another check runs");
    drop(held);
    assert_eq!(signing_in.await.unwrap(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_right_password_does_not_count_toward_the_five() {
    let t = hub();
    let wrong = || Some(json!({ "password": "nope" }));
    for _ in 0..4 {
        let r = call(&t.state, Method::POST, "/api/v1/auth/login", &[], wrong()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    login(&t.state).await;
    let r = call(&t.state, Method::POST, "/api/v1/auth/login", &[], wrong()).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "the fifth wrong one");
    let r = call(&t.state, Method::POST, "/api/v1/auth/login", &[], wrong()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_client_cannot_pick_its_own_address_without_a_trusted_proxy() {
    let mut t = hub();
    // The same hub with no proxy in front: every request is the peer's, whatever it claims.
    let h = t.state.hub.take().unwrap().with_trusted_proxies(Vec::new());
    t.state = t.state.with_hub(h);
    let wrong = || Some(json!({ "password": "nope" }));
    for i in 0..5 {
        let claim = format!("10.0.0.{i}");
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/auth/login",
            &[("x-forwarded-for", &claim)],
            wrong(),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/login",
        &[("x-forwarded-for", "10.0.0.99")],
        wrong(),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_wrong_password_is_401_and_five_a_minute_is_429() {
    let t = hub();
    let wrong = || Some(json!({ "password": "nope" }));
    let ip = [("x-forwarded-for", "10.0.0.5")];
    for _ in 0..5 {
        let r = call(&t.state, Method::POST, "/api/v1/auth/login", &ip, wrong()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        assert_eq!(r.json()["error"], "that password is not right");
    }
    let r = call(&t.state, Method::POST, "/api/v1/auth/login", &ip, wrong()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    // Even the right password waits.
    let right = Some(json!({ "password": PASSWORD }));
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/login",
        &ip,
        right.clone(),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    // Another client is not locked out; a minute later this one is not either.
    let other = [("x-forwarded-for", "10.0.0.6")];
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/login",
        &other,
        right.clone(),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    t.clock.fetch_add(61, Ordering::SeqCst);
    let r = call(&t.state, Method::POST, "/api/v1/auth/login", &ip, right).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn without_a_password_hash_sign_in_is_503() {
    let t = hub_with(None, false);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/login",
        &[],
        Some(json!({ "password": PASSWORD })),
    )
    .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(r.json()["error"]
        .as_str()
        .unwrap()
        .contains("VESPER_PASSWORD_HASH"));
}

#[tokio::test]
async fn logout_ends_the_session_and_sessions_can_be_revoked() {
    let t = hub();
    let a = login(&t.state).await;
    let b = login(&t.state).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/auth/logout",
        &[("cookie", &a)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(r.headers[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .contains("Max-Age=0"));
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/auth/me",
        &[("cookie", &a)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/auth/sessions",
        &[("cookie", &b)],
        None,
    )
    .await;
    let items = r.json().as_array().unwrap().clone();
    assert_eq!(items.len(), 1);
    let id = items[0]["id"].as_i64().unwrap();
    let r = call(
        &t.state,
        Method::DELETE,
        &format!("/api/v1/auth/sessions/{id}"),
        &[("cookie", &b)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/auth/me",
        &[("cookie", &b)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// Every owner route, with a body where it needs one.
pub(crate) fn owner_routes() -> Vec<(Method, &'static str)> {
    vec![
        (Method::GET, "/api/v1/auth/me"),
        (Method::GET, "/api/v1/auth/sessions"),
        (Method::DELETE, "/api/v1/auth/sessions/1"),
        (Method::GET, "/api/v1/screens"),
        (Method::POST, "/api/v1/screens/claim"),
        (Method::GET, "/api/v1/screens/kitchen"),
        (Method::PATCH, "/api/v1/screens/kitchen"),
        (Method::DELETE, "/api/v1/screens/kitchen"),
        (Method::POST, "/api/v1/screens/kitchen/identify"),
        (Method::GET, "/api/v1/screens/kitchen/mirror.png"),
        (Method::POST, "/api/v1/layouts/living-room/preview.png"),
        (Method::GET, "/api/v1/versions/1/preview.png"),
        (Method::GET, "/api/v1/versions/1/changed"),
        (Method::GET, "/api/v1/templates/1/preview.png"),
        (Method::GET, "/api/v1/layouts"),
        (Method::POST, "/api/v1/layouts"),
        (Method::GET, "/api/v1/layouts/living-room"),
        (Method::PUT, "/api/v1/layouts/living-room"),
        (Method::PATCH, "/api/v1/layouts/living-room"),
        (Method::DELETE, "/api/v1/layouts/living-room"),
        (Method::GET, "/api/v1/versions"),
        (Method::GET, "/api/v1/versions/1"),
        (Method::POST, "/api/v1/versions/1/restore"),
        (Method::POST, "/api/v1/versions/1/snapshot"),
        (Method::GET, "/api/v1/snapshots"),
        (Method::PATCH, "/api/v1/snapshots/1"),
        (Method::DELETE, "/api/v1/snapshots/1"),
        (Method::GET, "/api/v1/templates"),
        (Method::POST, "/api/v1/templates"),
        (Method::GET, "/api/v1/templates/vesper-default"),
        (Method::PATCH, "/api/v1/templates/vesper-default"),
        (Method::DELETE, "/api/v1/templates/vesper-default"),
        (Method::POST, "/api/v1/templates/vesper-default/apply"),
        (Method::GET, "/api/v1/layouts/living-room/turns"),
        (Method::GET, "/api/v1/catalog"),
        (Method::GET, "/api/v1/search/place?q=London"),
        (Method::GET, "/api/v1/search/symbol?q=gold"),
        (Method::GET, "/api/v1/export"),
        (Method::POST, "/api/v1/import"),
    ]
}

#[tokio::test]
async fn every_owner_route_is_401_without_a_session_even_with_a_screen_key() {
    let t = hub();
    claimed(&t.state, KEY_A).await;
    let screen = bearer(KEY_A);
    for (m, uri) in owner_routes() {
        let body = (m != Method::GET && m != Method::DELETE).then(|| json!({}));
        let r = call(&t.state, m.clone(), uri, &[], body.clone()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{m} {uri}");
        assert_eq!(r.json()["error"], "sign in first", "{m} {uri}");
        let r = call(
            &t.state,
            m.clone(),
            uri,
            &[("authorization", &screen)],
            body,
        )
        .await;
        assert_eq!(
            r.status,
            StatusCode::UNAUTHORIZED,
            "screen key on {m} {uri}"
        );
    }
    // Nothing was changed by any of it.
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn a_session_cannot_call_the_screen_routes() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let c = [("cookie", cookie.as_str())];
    assert_eq!(
        call(&t.state, Method::GET, "/api/v1/screen", &c, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &c,
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// ── screens ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_screen_enrols_waits_is_claimed_and_draws_its_layout() {
    let t = hub();
    let code = enrol(&t.state, KEY_A).await;
    assert_eq!(code.len(), 6);
    assert_eq!(enrol(&t.state, KEY_A).await, code, "same key, same code");
    let auth = bearer(KEY_A);
    let h = [("authorization", auth.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/screen", &h, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(
        r.json(),
        json!({ "state": "pending", "code": code, "zone": "Africa/Cairo" })
    );

    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/screens", &c, None).await;
    assert_eq!(r.json()["pending"][0]["code"], code.as_str());
    assert_eq!(r.json()["pending"][0]["profile"], profile());
    assert_eq!(r.json()["total"], 0);

    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &c,
        Some(json!({ "code": code, "name": "Kitchen", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let w = r.json();
    assert_eq!(
        (w["slug"].as_str(), w["name"].as_str()),
        (Some("kitchen"), Some("Kitchen"))
    );
    assert_eq!(
        w["layout"],
        json!({ "slug": "living-room", "name": "Living room" })
    );
    assert_eq!(
        (w["online"].clone(), w["layoutRev"].clone()),
        (json!(false), json!(1))
    );

    let r = call(&t.state, Method::GET, "/api/v1/screen", &h, None).await;
    assert_eq!(r.status, StatusCode::OK);
    let st = r.json();
    assert_eq!(
        st["screen"],
        json!({ "id": w["id"], "slug": "kitchen", "name": "Kitchen" })
    );
    assert_eq!(st["rev"], 1);
    assert_eq!(
        st["layout"],
        serde_json::to_value(Layout::default()).unwrap()
    );
    assert!(st.get("identifyUntil").is_none());

    // Enrolling a claimed key says so.
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_A, "profile": profile() })),
    )
    .await;
    assert_eq!(r.json(), json!({ "claimed": true }));
}

#[tokio::test]
async fn heartbeat_shows_the_screen_online_with_what_it_is_on() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let auth = bearer(KEY_A);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &[("authorization", &auth), ("x-forwarded-for", "192.168.1.40")],
        Some(json!({ "version": "0.5.2", "page": "markets", "rev": 1, "width": 1680, "height": 1050, "uptimeSecs": 300, "pageSince": "2027-01-15T07:59:54Z" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens?status=online",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    let w = &r.json()["items"][0];
    assert_eq!(w["online"], true);
    assert_eq!(
        (w["page"].as_str(), w["rev"].as_u64(), w["version"].as_str()),
        (Some("markets"), Some(1), Some("0.5.2"))
    );
    assert_eq!(w["address"], "192.168.1.40");
    // Enough for "MARKETS, 6 s left" without inventing a number.
    assert_eq!(
        (w["pageSince"].clone(), w["dwell"].clone()),
        (json!("2027-01-15T07:59:54Z"), json!(14))
    );
    t.clock.fetch_add(91, Ordering::SeqCst);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens?status=online",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json()["total"], 0);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens?status=offline&q=kit",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json()["total"], 1);
}

#[tokio::test]
async fn enrol_checks_its_body() {
    let t = hub();
    let short = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": "short", "profile": profile() })),
    )
    .await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(short.json()["key"], "key");
    let mut p = profile();
    p["width"] = json!(10);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_A, "profile": p })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("profile.width"))
    );
    let mut p = profile();
    p["depth"] = json!("sepia");
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_A, "profile": p })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("profile.depth"))
    );
    // Not JSON at all.
    let res = crate::router(t.state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/enrol")
                .header("content-type", "text/plain")
                .body(Body::from("hello"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn a_flood_of_waiting_screens_is_429() {
    let t = hub();
    for i in 0..crate::store::MAX_PENDING {
        enrol(&t.state, &format!("{KEY_A}-{i}")).await;
    }
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_B, "profile": profile() })),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn the_suggested_name_waits_with_the_screen_and_names_it_on_claim() {
    let t = hub();
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_A, "profile": profile(), "suggestedName": "Desk" })),
    )
    .await;
    let code = r.json()["code"].as_str().unwrap().to_owned();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/screens", &c, None).await;
    assert_eq!(r.json()["pending"][0]["suggestedName"], "Desk");
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &c,
        Some(json!({ "code": code, "layout": "living-room" })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["name"].clone()),
        (StatusCode::CREATED, json!("Desk"))
    );
}

#[tokio::test]
async fn claim_with_an_unknown_code_or_layout_says_which() {
    let t = hub();
    let code = enrol(&t.state, KEY_A).await;
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &c,
        Some(json!({ "code": "ZZZZZZ", "name": "X", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &c,
        Some(json!({ "code": code, "name": "X", "layout": "nope" })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("layout"))
    );
}

#[tokio::test]
async fn a_screen_is_renamed_moved_identified_and_forgotten() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let c = [("cookie", cookie.as_str())];
    call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": "Desk" })),
    )
    .await;
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/kitchen",
        &c,
        Some(json!({ "name": "Fridge", "layout": "desk" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        (r.json()["name"].clone(), r.json()["layout"]["slug"].clone()),
        (json!("Fridge"), json!("desk"))
    );
    let r = call(&t.state, Method::GET, "/api/v1/screens/kitchen", &c, None).await;
    assert_eq!(r.json()["slug"], "kitchen", "the slug stays");
    assert_eq!(
        call(&t.state, Method::GET, "/api/v1/screens/nope", &c, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/kitchen/identify",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let auth = bearer(KEY_A);
    let h = [("authorization", auth.as_str())];
    // The ten seconds start when the screen next asks, not when the owner tapped Identify.
    t.clock.fetch_add(8, Ordering::SeqCst);
    let st = call(&t.state, Method::GET, "/api/v1/screen", &h, None)
        .await
        .json();
    assert_eq!(st["identifyUntil"], "2027-01-15T08:00:18Z");
    assert_eq!(st["screen"]["name"], "Fridge");

    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/screens/kitchen",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(&t.state, Method::GET, "/api/v1/screen", &h, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "a forgotten key");
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &h,
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_unknown_or_missing_screen_key_is_401() {
    let t = hub();
    let r = call(&t.state, Method::GET, "/api/v1/screen", &[], None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screen",
        &[("authorization", "Bearer never-seen-this-key")],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// ── layouts ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn layouts_list_create_get_rename_and_delete() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/layouts", &c, None).await;
    assert_eq!(r.json()["total"], 1);
    assert_eq!(r.json()["items"][0]["screens"], json!(["Kitchen"]));
    assert_eq!(r.json()["items"][0]["updatedAt"], "2027-01-15T08:00:00Z");

    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": "Mum's screen", "from": { "layout": "living-room" } })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(
        (r.json()["slug"].clone(), r.json()["rev"].clone()),
        (json!("mum-s-screen"), json!(1))
    );
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": "X", "from": { "layout": "a", "template": "b" } })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("from"))
    );
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": " " })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("name"))
    );

    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/layouts/mum-s-screen",
        &c,
        None,
    )
    .await;
    assert_eq!(
        r.json()["layout"],
        serde_json::to_value(Layout::default()).unwrap()
    );
    assert_eq!(r.json()["screens"], json!([]));
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/layouts/mum-s-screen",
        &c,
        Some(json!({ "name": "Mum" })),
    )
    .await;
    assert_eq!(
        (r.json()["slug"].clone(), r.json()["name"].clone()),
        (json!("mum-s-screen"), json!("Mum"))
    );

    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/layouts/living-room",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(r.json()["error"].as_str().unwrap().contains("Kitchen"));
    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/layouts/mum-s-screen",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/layouts/mum-s-screen",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn put_applies_live_and_the_screen_sees_it_on_its_next_poll() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let c = [("cookie", cookie.as_str())];
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["theme"] = json!("night");
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let saved = r.json();
    assert_eq!(
        (saved["rev"].clone(), saved["appliedTo"].clone()),
        (json!(2), json!(1))
    );
    assert!(saved["versionId"].as_i64().is_some());
    let auth = bearer(KEY_A);
    let st = call(
        &t.state,
        Method::GET,
        "/api/v1/screen",
        &[("authorization", &auth)],
        None,
    )
    .await
    .json();
    assert_eq!(
        (st["rev"].clone(), st["layout"]["theme"].clone()),
        (json!(2), json!("night"))
    );
    // The summary is written for History.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/versions?layout=living-room",
        &c,
        None,
    )
    .await;
    assert_eq!(r.json()["items"][0]["summary"], "Theme pinned to night");
}

#[tokio::test]
async fn put_with_a_stale_base_rev_is_409() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["theme"] = json!("day");
    call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l.clone(), "baseRev": 1 })),
    )
    .await;
    l["theme"] = json!("night");
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(r.json()["error"].as_str().unwrap().contains("revision 2"));
}

/// `layout` with `region` of `page` holding `widget`.
fn with_widget(page: &str, region: &str, widget: Value) -> Value {
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["pages"][page] = json!({ "regions": { region: widget } });
    l
}

#[tokio::test]
async fn widget_choices_are_checked_by_the_registry_on_save_preview_and_import() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let cases = [
        (
            with_widget("weather", "tiles", json!({ "kind": "nope" })),
            "pages.weather.regions.tiles.kind",
        ),
        (
            with_widget(
                "weather",
                "tiles",
                json!({ "kind": "weather-tiles", "options": { "show": ["wind", "snow"] } }),
            ),
            "pages.weather.regions.tiles.options.show[1]",
        ),
        (
            with_widget(
                "weather",
                "tiles",
                json!({ "kind": "weather-tiles", "options": { "nope": true } }),
            ),
            "pages.weather.regions.tiles.options.nope",
        ),
        (
            // A board of eight tiles does not fit a region of size L.
            with_widget("weather", "tiles", json!({ "kind": "ticker-board" })),
            "pages.weather.regions.tiles.kind",
        ),
        (
            with_widget("weather", "nowhere", json!({ "kind": "weather-tiles" })),
            "pages.weather.regions.nowhere",
        ),
    ];
    for (l, key) in cases {
        let r = call(
            &t.state,
            Method::PUT,
            "/api/v1/layouts/living-room",
            &c,
            Some(json!({ "layout": l, "baseRev": 1 })),
        )
        .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{key}: {:?}",
            r.json()
        );
        assert_eq!(r.json()["key"], format!("layout.{key}"), "{:?}", r.json());
        assert!(r.json()["error"].as_str().is_some_and(|e| !e.is_empty()));
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/layouts/living-room/preview.png",
            &c,
            Some(l.clone()),
        )
        .await;
        assert_eq!(
            (r.status, r.json()["key"].clone()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!(key))
        );
    }
    // A custom page names a template the registry has.
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["custom"] = json!([{ "id": "custom-1", "name": "Mine", "template": "nope" }]);
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.json()["key"], "layout.custom[0].template");
    // A good choice saves.
    let good = with_widget(
        "weather",
        "tiles",
        json!({ "kind": "weather-tiles", "options": { "show": ["wind", "rain"] } }),
    );
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": good, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    // An import is checked the same way, before anything is written.
    // JSON is YAML: the bad layout inline.
    let yaml = format!(
        "vesper: 1\nlayouts:\n  - name: Bad\n    layout: {}\n",
        with_widget("weather", "tiles", json!({ "kind": "nope" }))
    );
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/import")
        .header("cookie", cookie.as_str())
        .header("content-type", "application/yaml")
        .body(Body::from(yaml))
        .unwrap();
    let res = crate::router(t.state.clone()).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        body["key"],
        "layouts[0].layout.pages.weather.regions.tiles.kind"
    );
}

#[tokio::test]
async fn an_invalid_layout_is_422_with_the_dotted_key() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["rotation"][3]["dwell"] = json!(2);
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        r.json(),
        json!({ "error": "must be between 8 and 60 seconds", "key": "layout.rotation[3].dwell" })
    );
    // A value that does not even parse names its key too.
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["rotation"][0]["colour"] = json!("purple");
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("layout.rotation[0].colour")
        )
    );
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": {} })),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "baseRev is required"
    );
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/nope",
        &c,
        Some(json!({ "layout": {}, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// ── history ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn versions_restore_and_snapshots() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["theme"] = json!("night");
    let saved = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await
    .json();
    let r = call(&t.state, Method::GET, "/api/v1/versions", &c, None).await;
    let items = r.json()["items"].clone();
    assert_eq!(r.json()["total"], 2);
    assert_eq!(
        items[0]["layout"],
        json!({ "slug": "living-room", "name": "Living room" })
    );
    assert_eq!(items[1]["summary"], "Imported from dashboard.yaml");
    let v1 = items[1]["id"].as_i64().unwrap();

    let r = call(
        &t.state,
        Method::GET,
        &format!("/api/v1/versions/{v1}"),
        &c,
        None,
    )
    .await;
    assert_eq!(
        (
            r.json()["rev"].clone(),
            r.json()["content"]["theme"].clone()
        ),
        (json!(1), json!("auto"))
    );
    assert_eq!(
        call(&t.state, Method::GET, "/api/v1/versions/999", &c, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let r = call(
        &t.state,
        Method::POST,
        &format!("/api/v1/versions/{v1}/restore"),
        &c,
        None,
    )
    .await;
    assert_eq!(
        (r.status, r.json()["rev"].clone()),
        (StatusCode::OK, json!(3))
    );
    let live = call(
        &t.state,
        Method::GET,
        "/api/v1/layouts/living-room",
        &c,
        None,
    )
    .await
    .json();
    assert_eq!(live["layout"]["theme"], "auto");

    let vid = saved["versionId"].as_i64().unwrap();
    let r = call(
        &t.state,
        Method::POST,
        &format!("/api/v1/versions/{vid}/snapshot"),
        &c,
        Some(json!({ "name": "Ramadan" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let sid = r.json()["id"].as_i64().unwrap();
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/versions?kind=snapshot",
        &c,
        None,
    )
    .await;
    assert_eq!(
        (
            r.json()["total"].clone(),
            r.json()["items"][0]["snapshot"].clone()
        ),
        (json!(1), json!("Ramadan"))
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/snapshots?layout=living-room",
        &c,
        None,
    )
    .await;
    assert_eq!(r.json()[0]["name"], "Ramadan");
    assert_eq!(
        r.json()[0]["layout"],
        json!({ "slug": "living-room", "name": "Living room" })
    );
    assert_eq!(r.json()[0]["versionId"], vid);
    let r = call(
        &t.state,
        Method::PATCH,
        &format!("/api/v1/snapshots/{sid}"),
        &c,
        Some(json!({ "name": "Eid" })),
    )
    .await;
    assert_eq!(r.json()["name"], "Eid");
    let r = call(
        &t.state,
        Method::DELETE,
        &format!("/api/v1/snapshots/{sid}"),
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(&t.state, Method::GET, "/api/v1/versions?q=night", &c, None).await;
    assert_eq!(r.json()["total"], 1);
    let r = call(&t.state, Method::GET, "/api/v1/versions?page=2", &c, None).await;
    assert_eq!(
        (r.json()["total"].clone(), r.json()["items"].clone()),
        (json!(3), json!([]))
    );
}

// ── templates ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn templates_list_create_apply_and_the_builtin_one_stays() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/templates", &c, None).await;
    assert_eq!(r.json()[0]["id"], 1, "ids are numbers");
    assert_eq!(r.json()[0]["slug"], "vesper-default");
    assert_eq!(r.json()[0]["builtin"], true);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/templates",
        &c,
        Some(json!({ "name": "Mine", "from": { "layout": "living-room" } })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["id"].clone(), r.json()["slug"].clone()),
        (StatusCode::CREATED, json!(2), json!("mine"))
    );
    // A layout can start from a template by its number.
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": "From mine", "from": { "template": 2 } })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/templates",
        &c,
        Some(json!({ "name": "X", "from": {} })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = call(&t.state, Method::GET, "/api/v1/templates/2", &c, None).await;
    assert_eq!(r.json()["content"]["theme"], "auto");
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/templates/1",
        &c,
        Some(json!({ "name": "Other" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = call(&t.state, Method::DELETE, "/api/v1/templates/1", &c, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/templates/2",
        &c,
        Some(json!({ "name": "Ours" })),
    )
    .await;
    assert_eq!(r.json()["name"], "Ours");
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/templates/2/apply",
        &c,
        Some(json!({ "layout": "living-room" })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["rev"].clone()),
        (StatusCode::OK, json!(2))
    );
    let r = call(&t.state, Method::DELETE, "/api/v1/templates/2", &c, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

// ── catalog, export, import ─────────────────────────────────────────────────

#[tokio::test]
async fn the_catalog_lists_the_choices() {
    let t = hub();
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/catalog",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let v = r.json();
    for k in [
        "pages",
        "posters",
        "dateFormats",
        "clockFormats",
        "temperatureUnits",
        "zones",
        "depths",
    ] {
        assert!(v[k].as_array().is_some_and(|a| !a.is_empty()), "{k}");
    }
    // The panel's Add a screen says how to set the screen address when the hub has none.
    assert_eq!(v["hub"]["hubUrl"], Value::Null);
    let t = T {
        state: t.state.clone().with_install(crate::install::Install::new(
            Some("http://192.168.1.20:7900/".into()),
            "/nonexistent".into(),
        )),
        clock: t.clock.clone(),
    };
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/catalog",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json()["hub"]["hubUrl"], "http://192.168.1.20:7900");
}

#[tokio::test]
async fn export_is_yaml_and_import_merges_it_back() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/export", &c, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.headers[header::CONTENT_TYPE]
        .to_str()
        .unwrap()
        .starts_with("application/yaml"));
    assert!(r.headers[header::CONTENT_DISPOSITION]
        .to_str()
        .unwrap()
        .contains("vesper-export-2027-01-15.yaml"));
    let yaml = String::from_utf8(r.bytes.to_vec())
        .unwrap()
        .replace("theme: auto", "theme: deep");
    let res = crate::router(t.state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/import")
                .header("cookie", &cookie)
                .header("content-type", "application/yaml")
                .body(Body::from(yaml))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let rep: Value =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        (
            rep["layouts"].clone(),
            rep["snapshots"].clone(),
            rep["templates"].clone()
        ),
        (json!(1), json!(0), json!(0))
    );
    let live = call(
        &t.state,
        Method::GET,
        "/api/v1/layouts/living-room",
        &c,
        None,
    )
    .await
    .json();
    assert_eq!(live["layout"]["theme"], "deep");
    let res = crate::router(t.state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/import")
                .header("cookie", &cookie)
                .body(Body::from("vesper: 7\n"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// An export holds every layout and snapshot, so the hub takes back one of any size it writes.
#[tokio::test]
async fn an_export_of_many_snapshots_can_be_imported() {
    let t = hub();
    let cookie = login(&t.state).await;
    let mut file: Value = serde_yaml::from_str(
        &crate::auth::hub_of(&t.state)
            .unwrap()
            .store
            .export_yaml()
            .unwrap(),
    )
    .unwrap();
    // A comment is the cheapest way past two megabytes; the parser reads all of it.
    file["exportedAt"] = json!("2027-01-15T08:00:00Z");
    let yaml = format!(
        "# {}\n{}",
        "x".repeat(3 << 20),
        serde_yaml::to_string(&file).unwrap()
    );
    let send = |body: String| {
        let req = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/import")
            .header("cookie", &cookie)
            .body(Body::from(body))
            .unwrap();
        crate::router(t.state.clone()).oneshot(req)
    };
    assert_eq!(send(yaml).await.unwrap().status(), StatusCode::OK);
    let huge = send("#".repeat(33 << 20)).await.unwrap();
    assert_eq!(huge.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

/// The panel counts down the pages a screen really shows, so the hub says which those are: one
/// with nothing to show yet is not among them.
#[tokio::test]
async fn a_layouts_turns_are_the_pages_that_come_round_now() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let on: Vec<String> = Layout::default()
        .rotation
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.page.clone())
        .collect();
    assert!(on.contains(&"homelab".to_owned()), "{on:?}");
    let get = |slug: &str| {
        let uri = format!("/api/v1/layouts/{slug}/turns");
        let (state, c) = (t.state.clone(), c);
        async move { call(&state, Method::GET, &uri, &c, None).await }
    };
    let r = get("living-room").await;
    assert_eq!(r.status, StatusCode::OK);
    let turns: Vec<String> = serde_json::from_value(r.json()["turns"].clone()).unwrap();
    assert!(!turns.contains(&"homelab".to_owned()), "{turns:?}");
    assert!(turns.contains(&"now".to_owned()), "{turns:?}");
    assert!(turns.iter().all(|s| on.contains(s)), "{turns:?}");
    assert_eq!(get("nowhere").await.status, StatusCode::NOT_FOUND);
}

// ── pictures ────────────────────────────────────────────────────────────────

fn png_info(bytes: &[u8]) -> (u32, u32, png::ColorType, png::BitDepth) {
    crate::render::tests::info(bytes)
}

#[tokio::test]
async fn the_mirror_is_the_screens_picture_at_its_pages_shape() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen/mirror.png",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(png_info(&r.bytes).0, 1280, "the profile's size");
    // After a heartbeat from a 1920x1080 page: that shape, fitted to 1280 wide.
    let auth = bearer(KEY_A);
    call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &[("authorization", &auth)],
        Some(json!({ "page": "now", "rev": 1, "width": 1920, "height": 1080 })),
    )
    .await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen/mirror.png?page=markets",
        &c,
        None,
    )
    .await;
    let i = png_info(&r.bytes);
    assert_eq!((i.0, i.1), (1280, 720));
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen/mirror.png?page=nope",
        &c,
        None,
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("page"))
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/nope/mirror.png",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_draft_previews_without_being_saved() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["theme"] = json!("night");
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts/living-room/preview.png?page=now&at=2026-11-11T20:00:00Z",
        &c,
        Some(l.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(png_info(&r.bytes).0, 1280);
    let live = call(
        &t.state,
        Method::GET,
        "/api/v1/layouts/living-room",
        &c,
        None,
    )
    .await
    .json();
    assert_eq!(
        (live["rev"].clone(), live["layout"]["theme"].clone()),
        (json!(1), json!("auto"))
    );
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts/living-room/preview.png?at=yesterday",
        &c,
        Some(l.clone()),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("at"))
    );
    l["rotation"][2]["dwell"] = json!(99);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts/living-room/preview.png",
        &c,
        Some(l),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("rotation[2].dwell"))
    );
    let ok = serde_json::to_value(Layout::default()).unwrap();
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts/nope/preview.png",
        &c,
        Some(ok),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn versions_and_templates_have_pictures() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    for uri in [
        "/api/v1/versions/1/preview.png",
        "/api/v1/templates/1/preview.png",
        "/api/v1/templates/vesper-default/preview.png?page=sky",
    ] {
        let r = call(&t.state, Method::GET, uri, &c, None).await;
        assert_eq!(r.status, StatusCode::OK, "{uri}");
        assert_eq!(r.headers[header::CONTENT_TYPE], "image/png");
    }
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/versions/99/preview.png",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_frame_screen_gets_its_depth_and_a_304_when_nothing_moved() {
    let t = hub();
    // An e-paper panel: black and white, still.
    let code = {
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/enrol",
            &[],
            Some(json!({ "key": KEY_B, "profile": { "width": 800, "height": 480, "depth": "bw", "refreshSecs": 60, "animated": false } })),
        )
        .await;
        r.json()["code"].as_str().unwrap().to_owned()
    };
    let auth = bearer(KEY_B);
    let h = [("authorization", auth.as_str())];
    let r = call(&t.state, Method::GET, "/api/v1/screen/frame", &h, None).await;
    assert_eq!(r.status, StatusCode::OK, "not claimed yet: its claim card");
    assert_eq!(
        png_info(&r.bytes),
        (800, 480, png::ColorType::Grayscale, png::BitDepth::One)
    );
    let cookie = login(&t.state).await;
    call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Hall", "layout": "living-room" })),
    )
    .await;
    let r = call(&t.state, Method::GET, "/api/v1/screen/frame", &h, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        png_info(&r.bytes),
        (800, 480, png::ColorType::Grayscale, png::BitDepth::One)
    );
    let etag = r.headers[header::ETAG].to_str().unwrap().to_owned();
    assert!(etag.starts_with('"') && etag.len() == 18, "{etag}");
    // Still panel, no seconds: asked again straight away, the picture has not moved.
    let mut again = None;
    for _ in 0..3 {
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen/frame",
            &[("authorization", &auth), ("if-none-match", &etag)],
            None,
        )
        .await;
        if r.status == StatusCode::NOT_MODIFIED {
            again = Some(r);
            break;
        }
    }
    let r = again.expect("a 304 within a minute boundary");
    assert!(r.bytes.is_empty());
    assert_eq!(r.headers[header::ETAG].to_str().unwrap(), etag);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screen/frame",
        &[("authorization", &auth), ("if-none-match", "\"other\"")],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    // An owner session is not a screen.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screen/frame",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// What a still picture frame on Living room (the default layout) should get right now, drawn
/// directly with the screen's renderer.
fn still(t: &T, size: (u32, u32), card: Option<vesper_core::scene::Card>) -> Vec<u8> {
    let mut widgets = render::widget_set(&t.state.registry);
    // A claimed screen's layout shows holidays: draw with the same list the hub sends it.
    if let Some(h) = t.state.data.holidays_for(&Layout::default()) {
        widgets.merge_json(&serde_json::to_value(&h).unwrap());
    }
    render::Frames::default()
        .png(&Shot {
            layout: &Layout::default(),
            widgets: &widgets,
            size,
            now: unix_now(),
            pin: None,
            animated: false,
            depth: Depth::Gray,
            version: &t.state.version,
            card,
            fit: vesper_core::panel::Fit::default(),
            screen: None,
            photos: &[],
        })
        .unwrap()
}

/// The frame the hub sends, compared with `want` drawn at the same minute (a still frame holds
/// for the minute; asked again when the minute turned between the two).
async fn frame_is(t: &T, key: &str, want: impl Fn() -> Vec<u8>) -> bool {
    let auth = bearer(key);
    for _ in 0..3 {
        let expect = want();
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen/frame",
            &[("authorization", &auth)],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        if r.bytes.as_ref() == expect.as_slice() {
            return true;
        }
    }
    false
}

/// A browser screen asks for its picture every second with the last one's tag. An unchanged
/// picture is a 304 worked out before drawing: it costs no render. A change (here the layout's
/// theme) is drawn and gets a new tag.
#[tokio::test]
async fn an_unchanged_frame_is_a_304_that_costs_no_render() {
    let t = hub();
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_B, "profile": { "width": 640, "height": 400, "depth": "rgb", "refreshSecs": 1, "animated": false } })),
    )
    .await;
    let code = r.json()["code"].as_str().unwrap().to_owned();
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Hall", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let frames = t.state.hub.as_ref().unwrap().frames.clone();
    let get = |etag: Option<String>| {
        let state = t.state.clone();
        async move {
            let key = bearer(KEY_B);
            let mut h = vec![("authorization", key.as_str())];
            if let Some(e) = etag.as_deref() {
                h.push(("if-none-match", e));
            }
            call(&state, Method::GET, "/api/v1/screen/frame", &h, None).await
        }
    };
    // Asked at the same instant as far as the picture goes: the hub's clock is the test's, but
    // the frame route reads the real time, so retry once if a minute or a page turned between.
    let mut ok = false;
    for _ in 0..3 {
        let first = get(None).await;
        assert_eq!(first.status, StatusCode::OK);
        let tag = first.headers[header::ETAG].to_str().unwrap().to_owned();
        let drawn = frames.drawn();
        let again = get(Some(tag.clone())).await;
        if again.status == StatusCode::NOT_MODIFIED {
            assert!(again.bytes.is_empty());
            assert_eq!(frames.drawn(), drawn, "a 304 draws nothing");
            ok = true;
            break;
        }
    }
    assert!(ok, "an unchanged picture is a 304");
    // The layout changes: a new picture, drawn, with a new tag.
    let l = call(
        &t.state,
        Method::GET,
        "/api/v1/layouts/living-room",
        &[("cookie", &cookie)],
        None,
    )
    .await
    .json();
    let mut layout = l["layout"].clone();
    layout["theme"] = json!("night");
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &[("cookie", &cookie)],
        Some(json!({ "layout": layout, "baseRev": l["rev"] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let drawn = frames.drawn();
    let r = get(Some("\"0000000000000000\"".into())).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(frames.drawn(), drawn + 1);
}

#[tokio::test]
async fn a_frame_screen_is_drawn_its_claim_card_and_its_name_on_identify() {
    use vesper_core::scene::Card;
    let t = hub();
    let size = (800, 480);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_B, "profile": { "width": 800, "height": 480, "depth": "gray", "refreshSecs": 60, "animated": false } })),
    )
    .await;
    let code = r.json()["code"].as_str().unwrap().to_owned();
    // Waiting: the claim card with its code, at its own size and depth, so an ESP32 draws nothing.
    assert!(
        frame_is(&t, KEY_B, || still(
            &t,
            size,
            Some(Card::Claim {
                code: &code,
                panel: None
            })
        ))
        .await
    );
    assert_ne!(
        still(
            &t,
            size,
            Some(Card::Claim {
                code: &code,
                panel: None
            })
        ),
        still(&t, size, None)
    );
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Hall", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    // Claimed: the screen itself.
    assert!(frame_is(&t, KEY_B, || still(&t, size, None)).await);
    // Identify: its name, for ten seconds from its next frame.
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/hall/identify",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(
        frame_is(&t, KEY_B, || still(
            &t,
            size,
            Some(Card::Identify { name: "Hall" })
        ))
        .await
    );
    t.clock.fetch_add(9, Ordering::SeqCst);
    assert!(
        frame_is(&t, KEY_B, || still(
            &t,
            size,
            Some(Card::Identify { name: "Hall" })
        ))
        .await
    );
    t.clock.fetch_add(2, Ordering::SeqCst);
    assert!(frame_is(&t, KEY_B, || still(&t, size, None)).await);
    // A key the hub does not know.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screen/frame",
        &[("authorization", &bearer("never-enrolled-key-xxxxxx"))],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// Every QR code in a PNG frame, read back from its pixels (any depth the hub sends).
fn scan_png(bytes: &[u8]) -> Vec<String> {
    let mut dec = png::Decoder::new(bytes);
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let (w, h) = (info.width as usize, info.height as usize);
    let ch = info.color_type.samples();
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| {
        let i = (y * w + x) * ch;
        if ch >= 3 {
            ((buf[i] as u32 * 299 + buf[i + 1] as u32 * 587 + buf[i + 2] as u32 * 114) / 1000) as u8
        } else {
            buf[i]
        }
    });
    img.detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok().map(|(_, s)| s))
        .collect()
}

/// A picture frame that is not claimed yet (an ESP32, a browser) is sent the claim card at its own
/// size: the code and the QR that opens the panel's claim sheet with that code, readable from
/// the frame's pixels whether the panel is colour or one-bit.
#[tokio::test]
async fn a_pending_frame_screen_gets_the_claim_card_with_a_qr_at_its_size() {
    use vesper_core::scene::{claim_url, Card};
    for (key, (w, h), depth, colour) in [
        (KEY_A, (1280, 800), "rgb", png::ColorType::Rgb),
        (KEY_B, (800, 480), "bw", png::ColorType::Grayscale),
    ] {
        let t = hub_at_panel(Some(PANEL));
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/enrol",
            &[],
            Some(json!({ "key": key, "profile": { "width": w, "height": h, "depth": depth, "refreshSecs": 60, "animated": false } })),
        )
        .await;
        let code = r.json()["code"].as_str().unwrap().to_owned();
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen/frame",
            &[("authorization", &bearer(key))],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        let (fw, fh, ct, _) = png_info(&r.bytes);
        assert_eq!((fw, fh, ct), (w, h, colour), "{depth}");
        assert_eq!(scan_png(&r.bytes), vec![claim_url(PANEL, &code)], "{depth}");
        if depth == "rgb" {
            // The picture is exactly the claim card the screen's renderer draws.
            let want = || {
                let widgets = render::widget_set(&t.state.registry);
                render::Frames::default()
                    .png(&Shot {
                        layout: &Layout::default(),
                        widgets: &widgets,
                        size: (w, h),
                        now: unix_now(),
                        pin: None,
                        animated: false,
                        depth: Depth::Rgb,
                        version: &t.state.version,
                        card: Some(Card::Claim {
                            code: &code,
                            panel: Some(PANEL),
                        }),
                        fit: vesper_core::panel::Fit::default(),
                        screen: None,
                        photos: &[],
                    })
                    .unwrap()
            };
            assert!(frame_is(&t, key, want).await);
        }
    }
}

/// The owner's panel as `VESPER_PANEL_URL` gives it.
const PANEL: &str = "https://vesper.example.com";

/// A hub that knows the owner's panel at `panel` (or not).
fn hub_at_panel(panel: Option<&str>) -> T {
    let mut t = hub();
    let h = t.state.hub.take().unwrap();
    t.state = t.state.with_hub(h.with_panel_url(panel.map(String::from)));
    t
}

/// The panel's address reaches a waiting screen in its enrolment answer and in every pending
/// answer, so its claim card can name it; a hub that was not told it sends none, and the card
/// shows the code alone, with no QR.
#[tokio::test]
async fn a_waiting_screen_is_told_the_panel_address_only_when_the_hub_knows_it() {
    for panel in [Some(PANEL), None] {
        let t = hub_at_panel(panel);
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/enrol",
            &[],
            Some(json!({ "key": KEY_A, "profile": profile() })),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.json()["panelUrl"].as_str(), panel, "enrol");
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen",
            &[("authorization", &bearer(KEY_A))],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN);
        assert_eq!(r.json()["panelUrl"].as_str(), panel, "pending");
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen/frame",
            &[("authorization", &bearer(KEY_A))],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        let qr = scan_png(&r.bytes);
        assert_eq!(qr.is_empty(), panel.is_none(), "{qr:?}");
    }
}

/// A waiting screen has no layout yet, so its card's clock must be told the hub's zone: it read
/// the built-in one, two or seven hours off for everyone else.
#[tokio::test]
async fn a_waiting_screen_is_told_the_hubs_zone_and_its_picture_is_drawn_in_it() {
    let mut pictures = Vec::new();
    for zone in ["America/New_York", "Africa/Cairo"] {
        let mut t = hub();
        t.state.config = Arc::new(
            parse_config(&format!("timezone: {zone}\nzones: {{home: {zone}}}\n")).unwrap(),
        );
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/enrol",
            &[],
            Some(json!({ "key": KEY_A, "profile": profile() })),
        )
        .await;
        assert_eq!(r.json()["zone"], zone, "enrol");
        let auth = [("authorization", &*bearer(KEY_A))];
        let r = call(&t.state, Method::GET, "/api/v1/screen", &auth, None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN);
        assert_eq!(r.json()["zone"], zone, "pending");
        let r = call(&t.state, Method::GET, "/api/v1/screen/frame", &auth, None).await;
        assert_eq!(r.status, StatusCode::OK);
        pictures.push(clock_box(&r.bytes));
    }
    assert_ne!(pictures[0], pictures[1], "two zones, two clocks");
}

/// The top bar's right end of a 1280 by 800 picture, where the clock is.
fn clock_box(bytes: &[u8]) -> Vec<u8> {
    let mut dec = png::Decoder::new(bytes);
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let ch = info.color_type.samples();
    let row = info.width as usize * ch;
    (0..70)
        .flat_map(|y| buf[y * row + 900 * ch..(y + 1) * row].to_vec())
        .collect()
}

/// The panel is at the address the screens use, so the claim card needs no second setting; behind
/// TLS that address cannot hold a sign-in, so there the owner must say.
#[test]
fn without_a_panel_address_the_screens_own_is_the_panel() {
    use crate::hub_routes::panel_url_from;
    const SCREEN: &str = "http://192.168.1.10:7900/";
    let some = |s: &str| Ok(Some(s.to_owned()));
    assert_eq!(
        panel_url_from("", SCREEN, false),
        some("http://192.168.1.10:7900")
    );
    assert_eq!(panel_url_from(PANEL, SCREEN, false), some(PANEL));
    assert_eq!(panel_url_from(PANEL, SCREEN, true), some(PANEL));
    assert_eq!(
        panel_url_from("", SCREEN, true),
        Ok(None),
        "a Secure cookie over plain HTTP"
    );
    // No screen can use an https address, and a browser can.
    assert_eq!(
        panel_url_from("", "https://vesper.example.com", true),
        some("https://vesper.example.com")
    );
    assert_eq!(panel_url_from("", "", false), Ok(None));
    assert_eq!(panel_url_from("", "192.168.1.10:7900", false), Ok(None));
    assert!(
        panel_url_from("vesper", SCREEN, false).is_err(),
        "its own mistake is still said"
    );
}

#[test]
fn the_panel_address_must_be_a_web_address() {
    use crate::hub_routes::parse_panel_url;
    assert_eq!(parse_panel_url(""), Ok(None));
    assert_eq!(parse_panel_url("  "), Ok(None));
    assert_eq!(
        parse_panel_url(" https://vesper.example.com/ "),
        Ok(Some("https://vesper.example.com".into()))
    );
    assert_eq!(
        parse_panel_url("http://192.168.1.20:7900"),
        Ok(Some("http://192.168.1.20:7900".into()))
    );
    for bad in [
        "vesper.example.com",
        "ftp://vesper.example.com",
        "https://",
        "https://vesper example.com",
    ] {
        let e = parse_panel_url(bad).unwrap_err();
        assert!(e.contains("VESPER_PANEL_URL"), "{bad}: {e}");
    }
    let long = format!("https://{}.example.com", "a".repeat(120));
    assert!(parse_panel_url(&long).is_err());
}

// ── data per screen (plan C5) ─────────────────────────────────────────────────

const CAIRO_WEATHER: &str = include_str!("../../fixtures/open-meteo-v2.json");
const CAIRO_PRAYER: &str = include_str!("../../fixtures/aladhan-cairo.json");
const LONDON_WEATHER: &str = include_str!("../../fixtures/open-meteo-london-mph-inch.json");
const LONDON_PRAYER: &str = include_str!("../../fixtures/aladhan-london-coords.json");
const LONDON_PLACES: &str = include_str!("../../fixtures/open-meteo-geocoding-london.json");
const QUOTE: &str = r#"{"chart":{"result":[{"meta":{"currency":"USD","regularMarketPrice":110.0,"chartPreviousClose":100.0,"regularMarketTime":1794400000}}],"error":null}}"#;

/// The upstreams, recorded: London by its coordinates, Cairo otherwise.
fn upstream() -> crate::http::fake::FakeHttp {
    crate::http::fake::FakeHttp::new(|url| {
        let london = url.contains("latitude=51.5085");
        let body = if url.contains("geocoding-api.open-meteo.com") {
            LONDON_PLACES
        } else if url.contains("api.open-meteo.com") {
            if london {
                LONDON_WEATHER
            } else {
                CAIRO_WEATHER
            }
        } else if url.contains("aladhan") {
            if london {
                LONDON_PRAYER
            } else {
                CAIRO_PRAYER
            }
        } else if url.contains("finance.yahoo") {
            QUOTE
        } else {
            return Ok(crate::http::HttpResponse {
                status: 404,
                body: String::new(),
            });
        };
        Ok(crate::http::HttpResponse {
            status: 200,
            body: body.into(),
        })
    })
}

/// A hub configured for Cairo's weather and prayer times, its default set and its keyed reads
/// both reading `http`.
async fn hub_reading(http: crate::http::fake::FakeHttp) -> T {
    let mut t = hub();
    let c = parse_config(
        "timezone: Africa/Cairo\nzones: {home: Africa/Cairo, strip: [America/New_York]}\nwidgets:\n  homelab: {show: []}\n  weather: {latitude: 30.0444, longitude: 31.2357, timezone: Africa/Cairo}\n  prayer: {city: Cairo, country: Egypt, timezone: Africa/Cairo, method: 5}\n",
    )
    .unwrap();
    let reg = Registry::new(crate::widgets::build_widgets(
        &c,
        Arc::new(http.clone()),
        crate::cache::system_clock(),
    ));
    for id in reg.ids() {
        reg.refresh(&id).await;
    }
    t.state = AppState::new(c, reg)
        .with_http(Arc::new(http), crate::cache::system_clock())
        .with_hub(t.state.hub.clone().unwrap());
    t
}

fn london() -> Value {
    json!({ "name": "London", "country": "United Kingdom", "admin": "England",
            "lat": 51.50853, "lon": -0.12574, "zone": "Europe/London" })
}

/// Make layout `name` from today's screen with `edit` applied, and claim the screen `key` on it.
async fn screen_on(t: &T, cookie: &str, key: &str, name: &str, edit: impl Fn(&mut Value)) {
    let c = [("cookie", cookie)];
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": name })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    let slug = r.json()["slug"].as_str().unwrap().to_owned();
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    edit(&mut l);
    let r = call(
        &t.state,
        Method::PUT,
        &format!("/api/v1/layouts/{slug}"),
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let code = enrol(&t.state, key).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &c,
        Some(json!({ "code": code, "name": name, "layout": slug })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
}

/// `/api/v1/widgets` as the screen with `key` reads it (no key: the legacy path).
async fn widgets_as(t: &T, key: Option<&str>) -> Vec<Value> {
    let auth = key.map(bearer);
    let h: Vec<(&str, &str)> = auth
        .as_deref()
        .map(|a| vec![("authorization", a)])
        .unwrap_or_default();
    let r = call(&t.state, Method::GET, "/api/v1/widgets", &h, None).await;
    assert_eq!(r.status, StatusCode::OK);
    r.json().as_array().unwrap().clone()
}

fn by_id<'a>(list: &'a [Value], id: &str) -> &'a Value {
    list.iter().find(|w| w["id"] == id).unwrap()
}

#[tokio::test]
async fn a_screen_at_home_in_london_reads_londons_weather_and_prayers_and_cairo_screens_are_untouched(
) {
    let http = upstream();
    let t = hub_reading(http.clone()).await;
    let cookie = claimed(&t.state, KEY_A).await; // Kitchen, on Living room: Cairo, as always.
    screen_on(&t, &cookie, KEY_B, "London", |l| {
        l["home"] = london();
        l["units"] = json!({ "wind": "mph", "rain": "in" });
    })
    .await;

    let ldn = widgets_as(&t, Some(KEY_B)).await;
    let (w, p) = (
        &by_id(&ldn, "weather")["payload"],
        &by_id(&ldn, "prayer")["payload"],
    );
    assert_eq!(w["timezone"], "Europe/London");
    assert_eq!(
        (
            w["units"]["wind"].as_str(),
            w["units"]["precipitation"].as_str()
        ),
        (Some("mp/h"), Some("inch")),
        "the units the layout asked for, as the upstream answered them"
    );
    assert_eq!(p["timezone"], "Europe/London");
    assert_eq!(p["prayers"]["Fajr"], "05:07");
    assert_eq!(by_id(&ldn, "weather")["source"], "Open-Meteo");

    let cai = widgets_as(&t, Some(KEY_A)).await;
    let (w, p) = (
        &by_id(&cai, "weather")["payload"],
        &by_id(&cai, "prayer")["payload"],
    );
    assert_eq!(w["timezone"], "Africa/Cairo");
    assert_eq!(w["units"]["wind"], "km/h");
    assert_eq!(p["timezone"], "Africa/Cairo");
    assert_eq!(p["prayers"]["Fajr"], "05:32");
    // The owner (a session, no screen key) reads the default set, as the legacy path did; a
    // claimed screen adds the holidays its layout shows (your calendar) and its messages (W25).
    let cai_set: Vec<Value> = cai
        .iter()
        .filter(|w| w["id"] != "holidays" && w["id"] != "messages")
        .cloned()
        .collect();
    assert!(cai.iter().any(|w| w["id"] == "holidays"));
    assert!(cai.iter().any(|w| w["id"] == "messages"));
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/widgets",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json().as_array().unwrap(), &cai_set);
    // One widget by id is the screen's own too.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/widgets/weather",
        &[("authorization", &bearer(KEY_B))],
        None,
    )
    .await;
    assert_eq!(r.json()["payload"]["timezone"], "Europe/London");

    // Each place read once, however often the screens asked.
    widgets_as(&t, Some(KEY_B)).await;
    let urls = http.requested();
    let n = |a: &str, b: &str| {
        urls.iter()
            .filter(|u| u.contains(a) && u.contains(b))
            .count()
    };
    assert_eq!(n("api.open-meteo.com", "latitude=30.0444"), 1);
    assert_eq!(n("api.open-meteo.com", "latitude=51.5085"), 1);
    assert_eq!(n("aladhan.com/v1/timings/", "latitude=51.5085"), 1);
    assert!(urls
        .iter()
        .any(|u| u.contains("wind_speed_unit=mph&precipitation_unit=inch")));
}

#[tokio::test]
async fn a_saved_ticker_off_the_boards_is_read_now_and_joins_only_its_screens_board() {
    let http = upstream();
    let t = hub_reading(http.clone()).await;
    let cookie = claimed(&t.state, KEY_A).await;
    screen_on(&t, &cookie, KEY_B, "Desk", |l| {
        l["markets"] = json!(["AAPL", "^GSPC"]);
        l["money"] = json!(["BTC-USD"]);
    })
    .await;
    // Read on the claim, before the screen asks.
    let mut read = false;
    for _ in 0..100 {
        if http.requested().iter().any(|u| u.contains("BTC-USD")) {
            read = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(read, "BTC-USD was read on the claim");
    let desk = widgets_as(&t, Some(KEY_B)).await;
    let syms: Vec<&str> = by_id(&desk, "markets")["payload"]["quotes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["symbol"].as_str().unwrap())
        .collect();
    assert!(syms.contains(&"AAPL") && syms.contains(&"BTC-USD") && syms.contains(&"^GSPC"));
    let kitchen = widgets_as(&t, Some(KEY_A)).await;
    assert!(!by_id(&kitchen, "markets")["payload"]["quotes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|q| q["symbol"] == "AAPL"));
    // Today's boards are read by the default set only: never twice.
    assert_eq!(
        http.requested()
            .iter()
            .filter(|u| u.contains("/chart/%5EGSPC"))
            .count(),
        1
    );
}

#[tokio::test]
async fn previews_and_frames_draw_with_their_layouts_own_data() {
    let t = hub_reading(upstream()).await;
    let cookie = login(&t.state).await;
    let ldn: Layout = serde_json::from_value({
        let mut l = serde_json::to_value(Layout::default()).unwrap();
        l["home"] = london();
        l
    })
    .unwrap();
    let at = "2026-11-12T10:00:00Z";
    let now = vesper_core::timez::parse_iso(at).unwrap();
    let r = call(
        &t.state,
        Method::POST,
        &format!("/api/v1/layouts/living-room/preview.png?page=weather&at={at}"),
        &[("cookie", &cookie)],
        Some(serde_json::to_value(&ldn).unwrap()),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let draw = |widgets: &WidgetSet| {
        render::Frames::default()
            .png(&Shot {
                layout: &ldn,
                widgets,
                size: render::MIRROR_MAX,
                now,
                pin: Some(Page::Weather),
                animated: true,
                depth: Depth::Rgb,
                version: &t.state.version,
                card: None,
                fit: vesper_core::panel::Fit::default(),
                screen: None,
                photos: &[],
            })
            .unwrap()
    };
    let own = render::widget_set_of(
        &t.state
            .data
            .widgets_for(t.state.registry.snapshot(), &ldn)
            .await,
    );
    assert_eq!(
        own.weather.as_ref().unwrap().payload.timezone,
        "Europe/London"
    );
    assert_eq!(r.bytes.as_ref(), draw(&own).as_slice(), "London's data");
    assert_ne!(
        r.bytes.as_ref(),
        draw(&render::widget_set(&t.state.registry)).as_slice(),
        "never Cairo's"
    );

    // A picture frame on a London layout is drawn with London's data too.
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": KEY_B, "profile": { "width": 800, "height": 480, "depth": "gray", "refreshSecs": 60, "animated": false } })),
    )
    .await;
    let code = r.json()["code"].as_str().unwrap().to_owned();
    let c = [("cookie", cookie.as_str())];
    call(
        &t.state,
        Method::POST,
        "/api/v1/layouts",
        &c,
        Some(json!({ "name": "London" })),
    )
    .await;
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/london",
        &c,
        Some(json!({ "layout": ldn, "baseRev": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &c,
        Some(json!({ "code": code, "name": "Hall", "layout": "london" })),
    )
    .await;
    let still_ldn = || {
        render::Frames::default()
            .png(&Shot {
                layout: &ldn,
                widgets: &own,
                size: (800, 480),
                now: unix_now(),
                pin: None,
                animated: false,
                depth: Depth::Gray,
                version: &t.state.version,
                card: None,
                fit: vesper_core::panel::Fit::default(),
                screen: None,
                photos: &[],
            })
            .unwrap()
    };
    assert!(frame_is(&t, KEY_B, still_ldn).await);
}

// ── search (plan C6) ────────────────────────────────────────────────────────

#[tokio::test]
async fn place_search_answers_places_from_two_letters_for_the_owner_only() {
    let http = upstream();
    let t = hub_reading(http.clone()).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/place?q=London",
        &[],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/place?q=London",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let v = r.json();
    assert_eq!(v.as_array().unwrap().len(), 3);
    let mut want = london();
    want["countryCode"] = json!("GB");
    assert_eq!(v[0], want);
    assert_eq!(v[2]["admin"], "Ohio");
    for q in ["", "L", "%20L%20"] {
        let r = call(
            &t.state,
            Method::GET,
            &format!("/api/v1/search/place?q={q}"),
            &c,
            None,
        )
        .await;
        assert_eq!((r.status, r.json()), (StatusCode::OK, json!([])), "{q:?}");
    }
    let r = call(&t.state, Method::GET, "/api/v1/search/place", &c, None).await;
    assert_eq!((r.status, r.json()), (StatusCode::OK, json!([])));
    // Cached: London again does not ask again.
    call(
        &t.state,
        Method::GET,
        "/api/v1/search/place?q=london",
        &c,
        None,
    )
    .await;
    assert_eq!(
        http.requested()
            .iter()
            .filter(|u| u.contains("geocoding"))
            .count(),
        1
    );
}

#[tokio::test]
async fn a_place_search_that_fails_upstream_is_a_502_naming_it() {
    let mut t = hub();
    t.state = t.state.with_http(
        Arc::new(crate::http::fake::FakeHttp::status(503)),
        crate::cache::system_clock(),
    );
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/place?q=Paris",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
    assert!(r.json()["error"]
        .as_str()
        .unwrap()
        .contains("Open-Meteo geocoding responded 503"));
}

#[tokio::test]
async fn symbol_search_answers_the_catalogue_with_the_hubs_last_prices() {
    let t = hub_reading(upstream()).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/symbol?q=gold",
        &[],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/symbol?q=gold",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let v = r.json();
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(
        (
            &v[0]["symbol"],
            &v[0]["name"],
            &v[0]["kind"],
            &v[0]["group"]
        ),
        (
            &json!("GC=F"),
            &json!("Gold"),
            &json!("Metal"),
            &json!("metals")
        )
    );
    // On today's boards, so the hub has read it: its price, move, time and source.
    let q = &v[0]["quote"];
    assert_eq!(
        (q["price"].as_f64(), q["source"].as_str()),
        (Some(110.0), Some("Yahoo Finance"))
    );
    assert!((q["changePct"].as_f64().unwrap() - 10.0).abs() < 1e-9);
    assert_eq!(
        q["at"], "2026-11-11T12:26:40.000Z",
        "the time the upstream struck it"
    );
    // Off the boards and not read: no price, never a made-up one.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/symbol?q=AAPL",
        &c,
        None,
    )
    .await;
    assert_eq!(r.json()[0]["quote"], Value::Null);
    // A group alone is the group; no words and no group the whole catalogue.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/symbol?group=egypt",
        &c,
        None,
    )
    .await;
    assert!(r
        .json()
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["group"] == "egypt"));
    let r = call(&t.state, Method::GET, "/api/v1/search/symbol", &c, None).await;
    assert_eq!(
        r.json().as_array().unwrap().len(),
        crate::search::catalogue().len()
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/search/symbol?group=crypto",
        &c,
        None,
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("group"))
    );
}

// ── changed areas (plan C6) ─────────────────────────────────────────────────

const AT: &str = "2026-11-12T10:00:00Z";

async fn preview_before(t: &T, cookie: &str, layout: &Layout, q: &str) -> Res {
    call(
        &t.state,
        Method::POST,
        &format!("/api/v1/layouts/living-room/preview.png?at={AT}&{q}"),
        &[("cookie", cookie)],
        Some(serde_json::to_value(layout).unwrap()),
    )
    .await
}

fn changed(r: &Res) -> Vec<Rect> {
    let h = r.headers[CHANGED_HEADER].to_str().unwrap();
    if h.is_empty() {
        return Vec::new();
    }
    h.split(';')
        .map(|p| {
            let n: Vec<u32> = p.split(',').map(|x| x.parse().unwrap()).collect();
            Rect {
                x: n[0],
                y: n[1],
                w: n[2],
                h: n[3],
            }
        })
        .collect()
}

#[tokio::test]
async fn a_preview_names_what_changed_against_a_revision() {
    let t = hub();
    let cookie = login(&t.state).await;
    // The same layout as rev 1: nothing changed, and the header says so.
    let r = preview_before(&t, &cookie, &Layout::default(), "page=now&before=1").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(changed(&r), vec![]);
    // A new colour for NOW: its field changes, so the change is big and on the content.
    let mut yellow = Layout::default();
    yellow.rotation[0].colour = Some(vesper_types::Poster::Sky);
    let r = preview_before(&t, &cookie, &yellow, "page=now&before=1").await;
    let rects = changed(&r);
    assert!(
        !rects.is_empty() && rects.len() <= render::MAX_RECTS,
        "{rects:?}"
    );
    let area: u32 = rects.iter().map(|r| r.w * r.h).sum();
    assert!(area > 1280 * 800 / 3, "{rects:?}");
    assert!(rects.iter().all(|r| r.x + r.w <= 1280 && r.y + r.h <= 800));
    // The picture is the draft's, the same as a plain preview of it.
    let plain = preview_before(&t, &cookie, &yellow, "page=now").await;
    assert!(plain.headers.get(CHANGED_HEADER).is_none());
    assert_eq!(plain.bytes, r.bytes);
    // A revision the layout never had, and one that is not a number.
    let r = preview_before(&t, &cookie, &yellow, "page=now&before=9").await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::NOT_FOUND, json!("before"))
    );
    let r = preview_before(&t, &cookie, &yellow, "before=x").await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("before"))
    );
}

#[tokio::test]
async fn a_small_edit_is_a_small_area_where_it_is() {
    let t = hub();
    let cookie = login(&t.state).await;
    // 24h to 12h: only the clocks change on NOW, never the whole page.
    let mut h12 = Layout::default();
    h12.formats.clock = vesper_types::ClockFormat::H12;
    let r = preview_before(&t, &cookie, &h12, "page=now&before=1").await;
    let rects = changed(&r);
    assert!(!rects.is_empty(), "the clock changed");
    let area: u32 = rects.iter().map(|r| r.w * r.h).sum();
    assert!(area < 1280 * 800 / 2, "{rects:?}");
}

#[tokio::test]
async fn a_versions_changes_are_against_the_version_before_it() {
    let t = hub();
    let cookie = login(&t.state).await;
    let c = [("cookie", cookie.as_str())];
    // Rev 2 recolours SKY; rev 1 is the first.
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    l["rotation"][3]["colour"] = json!("pink");
    let r = call(
        &t.state,
        Method::PUT,
        "/api/v1/layouts/living-room",
        &c,
        Some(json!({ "layout": l, "baseRev": 1 })),
    )
    .await;
    let v2 = r.json()["versionId"].as_i64().unwrap();
    let get = |q: String| {
        let state = t.state.clone();
        let cookie = cookie.clone();
        async move {
            call(&state, Method::GET, &q, &[("cookie", &cookie)], None)
                .await
                .json()
        }
    };
    let v = get(format!("/api/v1/versions/{v2}/changed?at={AT}")).await;
    assert_eq!(v["page"], "sky", "the first page whose picture changed");
    assert_eq!(v["before"], v2 - 1);
    assert!(!v["rects"].as_array().unwrap().is_empty());
    // Asked for a page that did not change: no rects, that page.
    let v = get(format!("/api/v1/versions/{v2}/changed?page=now&at={AT}")).await;
    assert_eq!(
        (v["page"].clone(), v["rects"].clone()),
        (json!("now"), json!([]))
    );
    // The first version has nothing before it.
    let v = get(format!("/api/v1/versions/{}/changed", v2 - 1)).await;
    assert_eq!(v, json!({ "rects": [], "page": "now", "before": null }));
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/versions/999/changed",
        &c,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// ── display fit ─────────────────────────────────────────────────────────────

/// A TV on HDMI as a Pi's kiosk reads it.
pub(crate) fn tv_display(mode: (u32, u32, u32)) -> Value {
    json!({
        "kind": "drm",
        "connector": "HDMI-A-1",
        "mode": { "width": mode.0, "height": mode.1, "refreshHz": mode.2 },
        "preferred": { "width": 1920, "height": 1080, "refreshHz": 60 },
        "modes": [
            { "width": 3840, "height": 2160, "refreshHz": 30 },
            { "width": 1920, "height": 1080, "refreshHz": 60 },
            { "width": 1920, "height": 1080, "refreshHz": 50 },
            { "width": 1280, "height": 720, "refreshHz": 60 }
        ],
        "sizeMm": { "width": 1210, "height": 680 }
    })
}

/// Enrol `key` with a display, claim it as "Kitchen"; returns the owner cookie.
pub(crate) async fn claimed_with(state: &AppState, key: &str, display: Value) -> String {
    let r = call(
        state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": key, "profile": profile(), "version": "0.5.0", "display": display })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let code = r.json()["code"].as_str().unwrap().to_owned();
    let cookie = login(state).await;
    let r = call(
        state,
        Method::GET,
        "/api/v1/screens",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(
        r.json()["pending"][0]["display"],
        display,
        "a waiting screen says too"
    );
    let r = call(
        state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Kitchen", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    cookie
}

#[tokio::test]
async fn a_screen_says_what_its_page_is_and_the_panel_reads_it() {
    let t = hub();
    let c = claimed_with(&t.state, KEY_A, tv_display((1920, 1080, 60))).await;
    let h = [("cookie", c.as_str())];
    let get = || call(&t.state, Method::GET, "/api/v1/screens/kitchen", &h, None);
    let w = get().await.json();
    assert_eq!(w["display"], tv_display((1920, 1080, 60)));
    // Each heartbeat that says replaces it (the mode changed from the panel).
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &[("authorization", &bearer(KEY_A))],
        Some(json!({ "page": "now", "rev": 1, "width": 3840, "height": 2160, "display": tv_display((3840, 2160, 30)) })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(get().await.json()["display"]["mode"]["width"], 3840);
    // An older screen's heartbeat without it keeps the last report.
    call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &[("authorization", &bearer(KEY_A))],
        Some(json!({ "page": "now", "rev": 1 })),
    )
    .await;
    assert_eq!(get().await.json()["display"]["mode"]["width"], 3840);
    // A screen that never said: null.
    let c2 = claimed(&t.state, KEY_B).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen-2",
        &[("cookie", &c2)],
        None,
    )
    .await;
    assert!(r.json()["display"].is_null(), "{:?}", r.json());
}

#[tokio::test]
async fn the_owner_sets_how_a_screen_drives_its_page_and_the_screen_reads_it() {
    let t = hub();
    let c = claimed_with(&t.state, KEY_A, tv_display((1920, 1080, 60))).await;
    let h = [("cookie", c.as_str())];
    let patch = |body: Value| {
        call(
            &t.state,
            Method::PATCH,
            "/api/v1/screens/kitchen",
            &h,
            Some(body),
        )
    };
    // The defaults: the display's own mode, upright, edge to edge, 100%.
    let w = call(&t.state, Method::GET, "/api/v1/screens/kitchen", &h, None)
        .await
        .json();
    assert_eq!(
        w["displaySettings"],
        json!({"mode": null, "rotate": 0, "edges": {"top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0}, "textScale": 100})
    );
    // Only what is named changes, edges key by key.
    let r = patch(json!({ "display": { "edges": { "left": 2.5, "top": 1.5 }, "textScale": 130 } }))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let r = patch(json!({ "display": { "edges": { "right": 2.0 }, "rotate": 180, "mode": { "width": 1280, "height": 720, "refreshHz": 60 } } })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let d = r.json()["displaySettings"].clone();
    assert_eq!(
        d,
        json!({"mode": {"width": 1280, "height": 720, "refreshHz": 60}, "rotate": 180, "edges": {"top": 1.5, "right": 2.0, "bottom": 0.0, "left": 2.5}, "textScale": 130})
    );
    // The screen gets them with its layout.
    let st = call(
        &t.state,
        Method::GET,
        "/api/v1/screen",
        &[("authorization", &bearer(KEY_A))],
        None,
    )
    .await;
    assert_eq!(st.json()["displaySettings"], d);
    // Back to the display's best mode.
    let r = patch(json!({ "display": { "mode": null } })).await;
    assert!(r.json()["displaySettings"]["mode"].is_null());

    // Each bad value is named by its dotted key, and changes nothing (not even the name).
    for (body, key) in [
        (json!({ "edges": { "left": 10.5 } }), "display.edges.left"),
        (json!({ "edges": { "top": 1.25 } }), "display.edges.top"),
        (json!({ "edges": { "middle": 1 } }), "display.edges.middle"),
        (
            json!({ "edges": { "bottom": "lots" } }),
            "display.edges.bottom",
        ),
        (json!({ "rotate": 90 }), "display.rotate"),
        (json!({ "textScale": 120 }), "display.textScale"),
        (json!({ "textScale": "big" }), "display.textScale"),
        (
            json!({ "mode": { "width": 2560, "height": 1440, "refreshHz": 60 } }),
            "display.mode",
        ),
        (json!({ "mode": "4k" }), "display.mode"),
        (json!({ "zoom": 2 }), "display.zoom"),
        (json!([1]), "display"),
    ] {
        let r = patch(json!({ "name": "Renamed", "display": body })).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{key}");
        assert_eq!(r.json()["key"], key, "{:?}", r.json());
    }
    let w = call(&t.state, Method::GET, "/api/v1/screens/kitchen", &h, None)
        .await
        .json();
    assert_eq!(w["name"], "Kitchen");
    assert_eq!(w["displaySettings"]["edges"]["left"], 2.5);

    // A screen that offered no modes (it never said, a browser) cannot be given one.
    claimed(&t.state, KEY_B).await;
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/kitchen-2",
        &h,
        Some(json!({ "display": { "mode": { "width": 1920, "height": 1080, "refreshHz": 60 } } })),
    )
    .await;
    assert_eq!(r.json()["key"], "display.mode");
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/kitchen-2",
        &h,
        Some(json!({ "display": { "edges": { "top": 3 }, "textScale": 115 } })),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "everything but the mode is fine: {:?}",
        r.json()
    );
}

/// RGB pixels of a PNG the hub sent, with its size.
fn rgb_of(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let mut dec = png::Decoder::new(bytes);
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type.samples(), 3);
    (buf, info.width, info.height)
}

fn at(img: &(Vec<u8>, u32, u32), x: u32, y: u32) -> [u8; 3] {
    let i = ((y * img.1 + x) * 3) as usize;
    [img.0[i], img.0[i + 1], img.0[i + 2]]
}

#[tokio::test]
async fn calibration_shows_the_card_on_the_screen_and_the_mirror_until_it_ends() {
    let t = hub();
    let c = claimed_with(&t.state, KEY_A, tv_display((1920, 1080, 60))).await;
    let h = [("cookie", c.as_str())];
    let screen = [("authorization", bearer(KEY_A))];
    let screen = [("authorization", screen[0].1.as_str())];
    let state = || call(&t.state, Method::GET, "/api/v1/screen", &screen, None);
    assert!(state().await.json().get("calibrateUntil").is_none());
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/kitchen/calibrate",
        &h,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    // Five minutes from now, on the panel's summary and the screen's state.
    let until = "2027-01-15T08:05:00Z";
    assert_eq!(r.json()["calibrateUntil"], until);
    assert_eq!(state().await.json()["calibrateUntil"], until);
    // The mirror is the card: the TV's shape, a bracket in each corner on the yellow field.
    let mirror = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/kitchen/mirror.png",
        &h,
        None,
    )
    .await;
    let img = rgb_of(&mirror.bytes);
    assert_eq!((img.1, img.2), (1280, 720));
    let (bracket, field) = (at(&img, 3, 3), at(&img, 640, 150));
    assert_ne!(bracket, field, "a bracket in the corner");
    assert_eq!(at(&img, 1276, 716), bracket, "and the opposite one");
    // Edges in: the brackets come in with them, the margin black.
    call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/kitchen",
        &h,
        Some(json!({ "display": { "edges": { "left": 10, "top": 10 } } })),
    )
    .await;
    let img = rgb_of(
        &call(
            &t.state,
            Method::GET,
            "/api/v1/screens/kitchen/mirror.png",
            &h,
            None,
        )
        .await
        .bytes,
    );
    assert_eq!(at(&img, 3, 3), [0, 0, 0], "the margin");
    assert_eq!(
        at(&img, 128 + 3, 72 + 3),
        bracket,
        "the bracket at the safe area"
    );
    // Done: back to the rotation, on the screen and in the mirror.
    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/screens/kitchen/calibrate",
        &h,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.json().get("calibrateUntil").is_none());
    assert!(state().await.json().get("calibrateUntil").is_none());
    // Five minutes run out by themselves too.
    call(
        &t.state,
        Method::POST,
        "/api/v1/screens/kitchen/calibrate",
        &h,
        None,
    )
    .await;
    t.clock.fetch_add(301, Ordering::SeqCst);
    assert!(state().await.json().get("calibrateUntil").is_none());
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/nope/calibrate",
        &h,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/kitchen/calibrate",
        &[],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_mirror_and_previews_draw_at_the_screens_shape_edges_and_size() {
    let t = hub();
    let c = claimed_with(&t.state, KEY_A, tv_display((1920, 1080, 60))).await;
    let h = [("cookie", c.as_str())];
    // The mirror takes the TV's mode for its shape before any heartbeat.
    let get = |uri: &'static str| call(&t.state, Method::GET, uri, &h, None);
    let img = rgb_of(
        &get("/api/v1/screens/kitchen/mirror.png?page=now")
            .await
            .bytes,
    );
    assert_eq!((img.1, img.2), (1280, 720));
    assert_ne!(
        at(&img, 1270, 360),
        [0, 0, 0],
        "no letterbox: the picture reaches the side"
    );
    call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/kitchen",
        &h,
        Some(json!({ "display": { "edges": { "right": 5 }, "rotate": 180, "textScale": 130 } })),
    )
    .await;
    let img = rgb_of(
        &get("/api/v1/screens/kitchen/mirror.png?page=now")
            .await
            .bytes,
    );
    assert_eq!(at(&img, 1270, 360), [0, 0, 0], "the right edge's margin");
    assert_ne!(
        at(&img, 5, 360),
        [0, 0, 0],
        "upright: the panel shows what the room sees"
    );
    // A version's preview for that screen: its shape and its settings; without: the design canvas.
    let v = call(&t.state, Method::GET, "/api/v1/versions", &h, None)
        .await
        .json()["items"][0]["id"]
        .as_i64()
        .unwrap();
    let r = call(
        &t.state,
        Method::GET,
        &format!("/api/v1/versions/{v}/preview.png?page=now&screen=kitchen"),
        &h,
        None,
    )
    .await;
    let img = rgb_of(&r.bytes);
    assert_eq!((img.1, img.2), (1280, 720));
    assert_eq!(at(&img, 1270, 360), [0, 0, 0]);
    let r = call(
        &t.state,
        Method::GET,
        &format!("/api/v1/versions/{v}/preview.png?page=now"),
        &h,
        None,
    )
    .await;
    assert_eq!(png_info(&r.bytes).0, 1280);
    assert_eq!(png_info(&r.bytes).1, 800);
    let r = call(
        &t.state,
        Method::GET,
        &format!("/api/v1/versions/{v}/preview.png?screen=nope"),
        &h,
        None,
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (StatusCode::NOT_FOUND, json!("screen"))
    );
}

#[tokio::test]
async fn a_frame_screen_hung_upside_down_gets_its_frame_turned() {
    let t = hub();
    let key = "browser-screen-key-turned-0000000";
    let still =
        json!({ "width": 640, "height": 400, "depth": "rgb", "refreshSecs": 1, "animated": false });
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(json!({ "key": key, "profile": still, "version": "browser",
            "display": { "kind": "browser", "mode": { "width": 640, "height": 400 }, "pixelRatio": 1.0 } })),
    )
    .await;
    let code = r.json()["code"].as_str().unwrap().to_owned();
    let cookie = login(&t.state).await;
    let h = [("cookie", cookie.as_str())];
    call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &h,
        Some(json!({ "code": code, "name": "Hall", "layout": "living-room" })),
    )
    .await;
    let frame = || async {
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen/frame",
            &[("authorization", &bearer(key))],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        rgb_of(&r.bytes)
    };
    let upright = frame().await;
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/hall",
        &h,
        Some(json!({ "display": { "rotate": 180 } })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let turned = frame().await;
    assert_eq!((turned.1, turned.2), (640, 400));
    // The mark and the name in the top bar land in the bottom right, upside down.
    for x in (10..150).step_by(7) {
        for y in (4..34).step_by(5) {
            assert_eq!(at(&upright, x, y), at(&turned, 639 - x, 399 - y), "{x},{y}");
        }
    }
}

// ── browser screens (spec "browser screens", 2026-11-13) ─────────────────────────

/// A browser at `/display` as the page enrols it: its window in device pixels, still frames.
fn browser_enrol(key: &str, w: u32, h: u32) -> Value {
    json!({
        "key": key,
        "profile": { "width": w, "height": h, "depth": "rgb", "refreshSecs": 1, "animated": false },
        "version": "v0.1.0",
        "display": { "kind": "browser", "mode": { "width": w, "height": h, "refreshHz": 60 }, "pixelRatio": 1.0 }
    })
}

/// A browser screen's heartbeat after its window became `w` by `h`.
fn browser_beat(w: u32, h: u32, browser: Value) -> Value {
    json!({
        "version": "v0.1.0", "page": "", "rev": 1, "width": w, "height": h, "uptimeSecs": 30,
        "display": { "kind": "browser", "mode": { "width": w, "height": h, "refreshHz": 60 },
            "pixelRatio": 1.0, "browser": browser }
    })
}

const BROWSER_KEY: &str = "browser-screen-key-0000000000000000";

/// Enrol a browser screen at `w` by `h` and claim it as Hall; the owner cookie.
async fn claimed_browser(t: &T, w: u32, h: u32) -> String {
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/enrol",
        &[],
        Some(browser_enrol(BROWSER_KEY, w, h)),
    )
    .await;
    let code = r.json()["code"].as_str().unwrap().to_owned();
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Hall", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    cookie
}

async fn frame_size(t: &T, key: &str) -> (u32, u32) {
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screen/frame",
        &[("authorization", &bearer(key))],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let (w, h, _, _) = png_info(&r.bytes);
    (w, h)
}

async fn beat(t: &T, body: Value) {
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screen/heartbeat",
        &[("authorization", &bearer(BROWSER_KEY))],
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.json());
}

#[tokio::test]
async fn a_browser_screen_is_drawn_at_the_size_it_last_reported() {
    let t = hub();
    claimed_browser(&t, 1280, 800).await;
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1280, 800));
    // Turned upright: the next heartbeat says so and the next frame is upright.
    beat(&t, browser_beat(800, 1280, json!({}))).await;
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (800, 1280));
    // A 1440p window is drawn within the cap, at its own shape.
    beat(&t, browser_beat(2560, 1440, json!({}))).await;
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1920, 1080));
    // An iPad upright at 2x: the cap is turned for an upright screen (the same pixels).
    beat(&t, browser_beat(1536, 2048, json!({}))).await;
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1200, 1600));
    // A heartbeat that says nothing of its screen keeps the last size.
    beat(
        &t,
        json!({ "version": "v0.1.0", "rev": 1, "width": 1536, "height": 2048, "uptimeSecs": 60 }),
    )
    .await;
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1200, 1600));
}

#[tokio::test]
async fn the_owner_picks_a_browser_screens_picture_size() {
    let t = hub();
    let cookie = claimed_browser(&t, 1920, 1080).await;
    let h = [("cookie", cookie.as_str())];
    let set = |size: &'static str| {
        call(
            &t.state,
            Method::PATCH,
            "/api/v1/screens/hall",
            &h,
            Some(json!({ "display": { "renderSize": size } })),
        )
    };
    let r = set("half").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    assert_eq!(r.json()["displaySettings"]["renderSize"], "half");
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (960, 540));
    assert_eq!(set("1280x720").await.status, StatusCode::OK);
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1280, 720));
    // The size follows the screen's shape: upright, the box turns.
    beat(&t, browser_beat(1080, 1920, json!({}))).await;
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (720, 1280));
    assert_eq!(set("match").await.status, StatusCode::OK);
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1080, 1920));
    let r = call(&t.state, Method::GET, "/api/v1/screens/hall", &h, None).await;
    assert!(
        r.json()["displaySettings"].get("renderSize").is_none(),
        "back at the default, off the wire: {}",
        r.json()["displaySettings"]
    );
    let r = set("4k").await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("display.renderSize")
        )
    );
    // A installed screen draws its own pictures: it has no picture size to pick.
    let c = claimed_with(&t.state, KEY_A, tv_display((1920, 1080, 60))).await;
    let r = call(
        &t.state,
        Method::PATCH,
        "/api/v1/screens/kitchen",
        &[("cookie", c.as_str())],
        Some(json!({ "display": { "renderSize": "half" } })),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["key"].clone()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("display.renderSize")
        )
    );
}

#[tokio::test]
async fn a_waiting_browser_screen_gets_its_claim_card_at_its_new_shape() {
    let t = hub();
    let enrol = |w, h| {
        call(
            &t.state,
            Method::POST,
            "/api/v1/enrol",
            &[],
            Some(browser_enrol(BROWSER_KEY, w, h)),
        )
    };
    let code = enrol(1280, 800).await.json()["code"].clone();
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (1280, 800));
    // Turned before it was claimed: it enrols again with the same key, keeps its code.
    assert_eq!(enrol(1170, 2532).await.json()["code"], code);
    assert_eq!(frame_size(&t, BROWSER_KEY).await, (887, 1920));
}

#[tokio::test]
async fn what_a_browser_screen_measures_reaches_the_panel_kept_short() {
    let t = hub();
    let cookie = claimed_browser(&t, 1920, 1080).await;
    beat(
        &t,
        browser_beat(
            1920,
            1080,
            json!({
                "name": "Chrome", "version": "38.0.2125.102", "os": "webOS TV",
                "userAgent": format!("Mozilla/5.0 (Web0S; Linux/SmartTV) {}", "x".repeat(900)),
                "page": {"width": 1920, "height": 1080}, "window": {"width": 1920, "height": 1080},
                "orientation": "landscape", "refreshHz": 60, "fps": 0.98, "frameMs": 140,
                "frame": {"width": 1920, "height": 1080},
                "fullscreen": true, "canFullscreen": true, "wake": "video", "installed": false
            }),
        ),
    )
    .await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/hall",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    let b = &r.json()["display"]["browser"];
    assert_eq!(b["name"], "Chrome");
    assert_eq!(b["os"], "webOS TV");
    assert_eq!(b["wake"], "video");
    assert_eq!(b["refreshHz"], 60);
    assert_eq!(b["frameMs"], 140);
    assert_eq!(b["fullscreen"], true);
    assert_eq!(b["userAgent"].as_str().unwrap().chars().count(), 400);
    // The list says the same.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/screens",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(r.json()["items"][0]["display"]["browser"]["name"], "Chrome");
}

#[tokio::test]
async fn the_browser_screens_page_is_the_hubs_own_and_needs_no_panel() {
    let t = hub();
    for p in ["/display", "/display/"] {
        let r = call(&t.state, Method::GET, p, &[], None).await;
        assert_eq!(r.status, StatusCode::OK, "{p}");
        assert_eq!(r.headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(r.headers[header::CACHE_CONTROL], "no-cache");
        let html = String::from_utf8(r.bytes.to_vec()).unwrap();
        for want in [
            "/display/display.js",
            "/display/manifest.webmanifest",
            "apple-mobile-web-app-capable",
            "mobile-web-app-capable",
        ] {
            assert!(html.contains(want), "{p}: {want}");
        }
        // The hub's version, for the page to reload itself after an upgrade.
        assert!(html.contains(&*t.state.version), "{p}");
        assert!(!html.contains("@@"), "{p}: a marker left in");
        assert!(
            !html.contains("type=\"module\""),
            "{p}: a plain script, not a module"
        );
    }
    for (p, ct) in [
        ("/display/display.js", "text/javascript; charset=utf-8"),
        ("/display/manifest.webmanifest", "application/manifest+json"),
        ("/display/keep-awake.mp4", "video/mp4"),
        ("/display/keep-awake.webm", "video/webm"),
        ("/display/icon-192.png", "image/png"),
    ] {
        let r = call(&t.state, Method::GET, p, &[], None).await;
        assert_eq!(r.status, StatusCode::OK, "{p}");
        assert_eq!(r.headers[header::CONTENT_TYPE], ct, "{p}");
        assert!(!r.bytes.is_empty(), "{p}");
    }
    let m: Value = serde_json::from_slice(
        &call(
            &t.state,
            Method::GET,
            "/display/manifest.webmanifest",
            &[],
            None,
        )
        .await
        .bytes,
    )
    .unwrap();
    assert_eq!(m["display"], "fullscreen");
    assert_eq!(m["start_url"], "/display");
    // The keep-awake videos are a few kilobytes, not a download a TV notices.
    for p in ["/display/keep-awake.mp4", "/display/keep-awake.webm"] {
        let r = call(&t.state, Method::GET, p, &[], None).await;
        assert!(r.bytes.len() < 16 * 1024, "{p}: {} bytes", r.bytes.len());
    }
    assert_eq!(
        call(&t.state, Method::GET, "/display/nope.js", &[], None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // Without the hub there is nothing to enrol with, so no page either.
    let off = AppState::new(cfg(), Registry::new(vec![]));
    assert_eq!(
        call(&off, Method::GET, "/display", &[], None).await.status,
        StatusCode::NOT_FOUND
    );
}
