//! The first password: chosen in the panel on the first visit, once, unless the environment has one.

use super::tests::{call, hub_with, login, PASSWORD};
use axum::http::{header, Method, StatusCode};
use serde_json::{json, Value};

const PATH: &str = "/api/v1/auth/password";

async fn choose(t: &super::tests::T, headers: &[(&str, &str)], p: &str) -> super::tests::Res {
    let body = Some(json!({ "password": p }));
    call(&t.state, Method::POST, PATH, headers, body).await
}

async fn is_set(t: &super::tests::T) -> Value {
    let r = call(&t.state, Method::GET, PATH, &[], None).await;
    assert_eq!(r.status, StatusCode::OK);
    r.json()["set"].clone()
}

#[tokio::test]
async fn a_new_hub_takes_its_first_password_and_signs_the_owner_in() {
    let t = hub_with(None, false);
    assert_eq!(is_set(&t).await, false);
    let r = choose(&t, &[], PASSWORD).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.json());
    let cookie = r.headers[header::SET_COOKIE].to_str().unwrap().to_owned();
    let cookie = cookie.split(';').next().unwrap();
    let me = [("cookie", cookie)];
    let r = call(&t.state, Method::GET, "/api/v1/auth/me", &me, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(is_set(&t).await, true);
    // And from now on it is the password.
    login(&t.state).await;
}

#[tokio::test]
async fn only_the_first_one_is_taken() {
    let t = hub_with(None, false);
    choose(&t, &[], PASSWORD).await;
    let r = choose(&t, &[], "somebody else's password").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    login(&t.state).await;
    // Nor over the environment's, signed in or not.
    let t = hub_with(Some(PASSWORD), false);
    assert_eq!(is_set(&t).await, true);
    let cookie = login(&t.state).await;
    for headers in [vec![], vec![("cookie", cookie.as_str())]] {
        let r = choose(&t, &headers, "somebody else's password").await;
        assert_eq!(r.status, StatusCode::CONFLICT);
    }
}

#[tokio::test]
async fn a_short_one_is_refused_and_plain_http_on_a_secure_hub() {
    let t = hub_with(None, false);
    let r = choose(&t, &[], "eleven char").await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        r.json(),
        json!({ "error": "Use at least 12 characters", "key": "password" })
    );
    assert_eq!(is_set(&t).await, false);
    let t = hub_with(None, true);
    let r = choose(&t, &[("origin", "http://192.168.1.10:7900")], PASSWORD).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(is_set(&t).await, false);
}

/// `vesper password` beside the hub: a forgotten password is replaced, and every session ends.
#[tokio::test]
async fn this_machines_own_key_replaces_it() {
    let mut t = hub_with(None, false);
    let hub = t.state.hub.take().unwrap().with_local_key("vsp_here");
    t.state = t.state.with_hub(hub);
    choose(&t, &[], "the one they forgot").await;
    let r = choose(&t, &[("authorization", "Bearer vsp_here")], PASSWORD).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.json());
    assert!(!r.headers.contains_key(header::SET_COOKIE));
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/auth/sessions",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json().as_array().unwrap().len(), 1, "the old one is gone");
    // The environment's is changed in the environment.
    let mut t = hub_with(Some(PASSWORD), false);
    let hub = t.state.hub.take().unwrap().with_local_key("vsp_here");
    t.state = t.state.with_hub(hub);
    let r = choose(
        &t,
        &[("authorization", "Bearer vsp_here")],
        "another password",
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(r.json()["error"]
        .as_str()
        .unwrap()
        .contains("VESPER_PASSWORD_HASH"));
}
