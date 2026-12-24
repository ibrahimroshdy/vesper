//! `/api/v1/messages` through the real router: who may send (the owner's session, the message
//! token, nothing else), every limit, the cap, expiry, ending early, and what reaches the screens.

use super::tests::{call, cfg, claimed, enrol, hub, login, KEY_A, KEY_B, T};
use super::*;
use crate::cache::Registry;
use axum::http::Method;
use std::sync::atomic::{AtomicI64, Ordering};

/// A test token: 64 hex characters, as `openssl rand -hex 32` makes.
const TOKEN: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

fn bearer(t: &str) -> String {
    format!("Bearer {t}")
}

/// A hub with a password and the message token.
fn hub_with_token() -> T {
    let clock = Arc::new(AtomicI64::new(1_800_000_000));
    let c = clock.clone();
    let store = Store::open_memory()
        .unwrap()
        .with_clock(Arc::new(move || c.load(Ordering::SeqCst)));
    store.seed(&Layout::default()).unwrap();
    let hub = Hub::new(store)
        .with_password_hash(Some(crate::auth::tests::hash_of("correct horse")))
        .with_message_token(parse_message_token(TOKEN).unwrap());
    T {
        state: AppState::new(cfg(), Registry::new(vec![])).with_hub(hub),
        clock,
    }
}

async fn send(t: &T, auth: (&str, &str), body: Value) -> crate::hub_routes::tests::Res {
    call(
        &t.state,
        Method::POST,
        "/api/v1/messages",
        &[auth],
        Some(body),
    )
    .await
}

fn sent(t: &T) -> (u64, u64) {
    t.state.hub.as_ref().unwrap().messages_sent.totals()
}

/// The messages widget a screen gets with its data.
async fn screen_items(t: &T, key: &str) -> Value {
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/widgets",
        &[("authorization", &bearer(key))],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    r.json()
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == "messages")
        .cloned()
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn the_owner_sends_lists_and_ends_messages() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let now = t.clock.load(Ordering::SeqCst);
    let r = send(
        &t,
        ("cookie", &cookie),
        json!({ "text": "  Dinner's\nready ", "title": "Kitchen" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    let m = r.json();
    assert_eq!(m["text"], "Dinner's ready");
    assert_eq!(m["title"], "Kitchen");
    assert_eq!(m["everyScreen"], true);
    assert_eq!(m["sender"], "panel");
    assert_eq!(m["since"], store::iso(now));
    assert_eq!(m["until"], store::iso(now + 60), "a minute when not said");
    assert_eq!(sent(&t), (1, 0));
    let list = call(
        &t.state,
        Method::GET,
        "/api/v1/messages",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.json().as_array().unwrap().len(), 1);
    // The screen has it with its data.
    let w = screen_items(&t, KEY_A).await;
    assert_eq!(w["payload"]["items"][0]["text"], "Dinner's ready");
    // Ended early: gone from the list and from the screen's data; a second end is a 404.
    let uri = format!("/api/v1/messages/{}", m["id"]);
    let r = call(&t.state, Method::DELETE, &uri, &[("cookie", &cookie)], None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(&t.state, Method::DELETE, &uri, &[("cookie", &cookie)], None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/messages/x",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(screen_items(&t, KEY_A).await["payload"]["items"], json!([]));
    for text in ["One", "Two"] {
        send(&t, ("cookie", &cookie), json!({ "text": text })).await;
    }
    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/messages",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json(), json!({ "ended": 2 }));
    let list = call(
        &t.state,
        Method::GET,
        "/api/v1/messages",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(list.json(), json!([]));
}

/// The panel's writes need its session and a JSON body (a form posted from another site has
/// neither): the same protection as every other panel write.
#[tokio::test]
async fn a_send_without_a_session_or_without_json_is_refused() {
    let t = hub();
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/messages",
        &[],
        Some(json!({ "text": "Hi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    for m in [Method::GET, Method::DELETE] {
        let r = call(&t.state, m, "/api/v1/messages", &[], None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/messages",
        &[("cookie", &cookie), ("content-type", "text/plain")],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(sent(&t), (0, 0));
}

#[tokio::test]
async fn the_token_sends_and_opens_nothing_else() {
    let t = hub_with_token();
    let code = enrol(&t.state, KEY_A).await;
    let cookie = login(&t.state).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Office", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let auth = bearer(TOKEN);
    let r = send(
        &t,
        ("authorization", &auth),
        json!({ "text": "Build finished", "screens": ["office"], "seconds": 300 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    assert_eq!(r.json()["sender"], "token");
    assert_eq!(
        r.json()["screens"],
        json!([{ "slug": "office", "name": "Office" }])
    );
    assert_eq!(sent(&t), (0, 1));
    let list = call(
        &t.state,
        Method::GET,
        "/api/v1/messages",
        &[("authorization", &auth)],
        None,
    )
    .await;
    assert_eq!(list.json().as_array().unwrap().len(), 1);
    // A wrong token is refused.
    let wrong = bearer(&TOKEN.replace('0', "1"));
    let r = send(&t, ("authorization", &wrong), json!({ "text": "Hi" })).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // The token opens nothing but the messages.
    for (m, uri) in [
        (Method::GET, "/api/v1/screens"),
        (Method::GET, "/api/v1/screens/office"),
        (Method::GET, "/api/v1/layouts"),
        (Method::GET, "/api/v1/auth/me"),
        (Method::GET, "/api/v1/auth/sessions"),
        (Method::GET, "/api/v1/export"),
        (Method::GET, "/api/v1/widgets"),
        (Method::GET, "/api/v1/config"),
        (Method::GET, "/api/v1/screen"),
        (Method::GET, "/api/v1/screen/frame"),
        (Method::GET, "/api/v1/screens/office/mirror.png"),
        (Method::DELETE, "/api/v1/screens/office"),
        (Method::POST, "/api/v1/screens/office/identify"),
    ] {
        let r = call(&t.state, m.clone(), uri, &[("authorization", &auth)], None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{m} {uri}");
    }
    assert_eq!(
        call(
            &t.state,
            Method::GET,
            "/api/v1/screens/office",
            &[("cookie", &cookie)],
            None
        )
        .await
        .status,
        StatusCode::OK,
        "the screen is still there"
    );
}

#[tokio::test]
async fn without_the_variable_no_token_is_taken() {
    let t = hub();
    let r = send(
        &t,
        ("authorization", &bearer(TOKEN)),
        json!({ "text": "Hi" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(r.json()["error"]
        .as_str()
        .unwrap()
        .contains("VESPER_MESSAGE_TOKEN"));
}

#[tokio::test]
async fn every_limit_is_refused_naming_the_field() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let c = ("cookie", cookie.as_str());
    let cases = [
        (json!({ "text": "" }), "text"),
        (json!({ "text": " \n\t " }), "text"),
        (json!({ "text": "a".repeat(141) }), "text"),
        (json!({ "text": "Door open 🚪" }), "text"),
        (json!({ "text": "zero\u{200B}width" }), "text"),
        (json!({ "text": "Hi", "title": "T".repeat(33) }), "title"),
        (json!({ "text": "Hi", "title": "Tea ☕" }), "title"),
        (json!({ "text": "Hi", "seconds": 4 }), "seconds"),
        (json!({ "text": "Hi", "seconds": 43_201 }), "seconds"),
        (json!({ "text": "Hi", "seconds": -5 }), "seconds"),
        (json!({ "text": "Hi", "seconds": 2.5 }), "seconds"),
        (
            json!({ "text": "Hi", "screens": ["kitchen", "garage"] }),
            "screens[1]",
        ),
        (json!({ "text": "Hi", "screens": [99] }), "screens[0]"),
        (json!({ "text": "Hi", "screens": [true] }), "screens[0]"),
        (json!({ "text": 5 }), "text"),
    ];
    for (body, key) in cases {
        let r = send(&t, c, body.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(r.json()["key"], key, "{body}: {:?}", r.json());
    }
    let r = send(&t, c, json!({ "text": "Door open 🚪" })).await;
    assert!(r.json()["error"].as_str().unwrap().contains('🚪'));
    let r = send(&t, c, json!({ "text": "Hi", "screens": ["garage"] })).await;
    assert!(r.json()["error"].as_str().unwrap().contains("garage"));
    let r = send(&t, c, json!({ "text": "Hi", "colour": "red" })).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    // At the limits exactly, it goes.
    for body in [
        json!({ "text": "a".repeat(140), "title": "T".repeat(32), "seconds": 5 }),
        json!({ "text": "Café crème à 18:30 – “Straße”", "seconds": 43_200, "screens": ["Kitchen"] }),
        json!({ "text": "Hi", "screens": [] }),
    ] {
        let r = send(&t, c, body.clone()).await;
        assert_eq!(r.status, StatusCode::CREATED, "{body}: {:?}", r.json());
    }
    assert_eq!(sent(&t), (3, 0));
}

#[tokio::test]
async fn token_sends_are_limited_to_thirty_a_minute() {
    let t = hub_with_token();
    let auth = bearer(TOKEN);
    for i in 0..TOKEN_SENDS_PER_MINUTE {
        let r = send(
            &t,
            ("authorization", &auth),
            json!({ "text": format!("n{i}") }),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{i}");
        if i % 10 == 9 {
            t.clock.fetch_add(10, Ordering::SeqCst);
        }
    }
    let r = send(
        &t,
        ("authorization", &auth),
        json!({ "text": "one too many" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let wait: i64 = r.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    // The owner is not limited by the token's sends.
    let cookie = login(&t.state).await;
    let r = send(&t, ("cookie", &cookie), json!({ "text": "from the panel" })).await;
    assert_eq!(r.status, StatusCode::CREATED);
    t.clock.fetch_add(wait, Ordering::SeqCst);
    let r = send(&t, ("authorization", &auth), json!({ "text": "again" })).await;
    assert_eq!(r.status, StatusCode::CREATED);
}

/// At most twenty are up at once: the twenty-first ends the oldest, and the answer says so.
#[tokio::test]
async fn past_twenty_the_oldest_ends() {
    let t = hub();
    let cookie = login(&t.state).await;
    let mut first = Value::Null;
    for i in 0..vesper_types::MESSAGE_ACTIVE_MAX {
        let r = send(
            &t,
            ("cookie", &cookie),
            json!({ "text": format!("n{i}"), "seconds": 3600 }),
        )
        .await;
        if i == 0 {
            first = r.json()["id"].clone();
        }
        t.clock.fetch_add(1, Ordering::SeqCst);
    }
    let r = send(
        &t,
        ("cookie", &cookie),
        json!({ "text": "newest", "seconds": 3600 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["ended"], json!([first]));
    let list = call(
        &t.state,
        Method::GET,
        "/api/v1/messages",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    let list = list.json();
    assert_eq!(
        list.as_array().unwrap().len(),
        vesper_types::MESSAGE_ACTIVE_MAX
    );
    assert_eq!(list[0]["text"], "newest");
}

/// A message goes on its own at its end; a screen it does not name never gets it.
#[tokio::test]
async fn a_message_expires_and_goes_only_to_the_screens_it_names() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let code = enrol(&t.state, KEY_B).await;
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/screens/claim",
        &[("cookie", &cookie)],
        Some(json!({ "code": code, "name": "Hall", "layout": "living-room" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = send(
        &t,
        ("cookie", &cookie),
        json!({ "text": "Hall only", "screens": ["Hall"], "seconds": 30 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(
        screen_items(&t, KEY_B).await["payload"]["items"][0]["text"],
        "Hall only"
    );
    let kitchen = screen_items(&t, KEY_A).await;
    assert_eq!(
        kitchen["payload"]["items"],
        json!([]),
        "sent to a claimed screen even empty"
    );
    // The panel's screen summary carries the hold for its countdown.
    let hall = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/hall",
        &[("cookie", &cookie)],
        None,
    )
    .await
    .json();
    assert!(
        hall["hold"]["since"].is_string() && hall["hold"]["until"].is_string(),
        "{hall}"
    );
    t.clock.fetch_add(30, Ordering::SeqCst);
    let list = call(
        &t.state,
        Method::GET,
        "/api/v1/messages",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(list.json(), json!([]));
    let hall = screen_items(&t, KEY_B).await;
    assert_eq!(hall["payload"]["items"], json!([]));
    assert_eq!(hall["payload"]["heldSecs"], 30);
    let hall = call(
        &t.state,
        Method::GET,
        "/api/v1/screens/hall",
        &[("cookie", &cookie)],
        None,
    )
    .await
    .json();
    assert_eq!(hall["hold"], json!({ "secs": 30 }));
}

/// A still picture frame's tag changes when a message comes, when it ends early and when it runs
/// out: the next poll draws it.
#[tokio::test]
async fn a_still_frame_changes_its_tag_when_messages_change() {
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
    let auth = bearer(KEY_B);
    let tag = || async {
        let r = call(
            &t.state,
            Method::GET,
            "/api/v1/screen/frame",
            &[("authorization", &auth)],
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        r.headers[header::ETAG].to_str().unwrap().to_owned()
    };
    // Two tags in a row agree (unless a minute turned between them: ask again).
    let mut before = tag().await;
    for _ in 0..3 {
        let again = tag().await;
        if again == before {
            break;
        }
        before = again;
    }
    let r = send(
        &t,
        ("cookie", &cookie),
        json!({ "text": "Hi", "seconds": 30 }),
    )
    .await;
    let id = r.json()["id"].clone();
    let with = tag().await;
    assert_ne!(with, before, "a message came");
    t.clock.fetch_add(30, Ordering::SeqCst);
    let ran_out = tag().await;
    assert_ne!(ran_out, with, "it ran out");
    send(
        &t,
        ("cookie", &cookie),
        json!({ "text": "Again", "seconds": 300 }),
    )
    .await;
    let up = tag().await;
    assert_ne!(up, ran_out);
    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/messages",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_ne!(tag().await, up, "ended early");
    assert!(id.is_i64());
}

/// The mirror shows what the screen shows: the card while a message is up.
#[tokio::test]
async fn the_mirror_shows_the_message() {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let mirror = || async {
        call(
            &t.state,
            Method::GET,
            "/api/v1/screens/kitchen/mirror.png",
            &[("cookie", &cookie)],
            None,
        )
        .await
        .bytes
    };
    let plain = mirror().await;
    send(
        &t,
        ("cookie", &cookie),
        json!({ "text": "Hi", "seconds": 600 }),
    )
    .await;
    let with = mirror().await;
    assert_ne!(plain, with);
    // The bottom corner: the tab bar under the pages, the card's amber field under a message
    // (amber is red over blue at every hour; the bar's black is neither).
    let corner = |png: &[u8]| {
        let (w, h, px) = image_rgb(png);
        let i = ((h - 3) * w + (w - 3)) * 3;
        (px[i] as i32, px[i + 1] as i32, px[i + 2] as i32)
    };
    let (r, _, b) = corner(&with);
    assert!(r > b + 40, "amber under a message: {:?}", corner(&with));
    let (r, _, b) = corner(&plain);
    assert!(r <= b + 40, "no amber without one: {:?}", corner(&plain));
}

fn image_rgb(png: &[u8]) -> (usize, usize, Vec<u8>) {
    let d = png::Decoder::new(png);
    let mut r = d.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let (w, h) = (info.width as usize, info.height as usize);
    let ch = info.color_type.samples();
    let mut out = Vec::with_capacity(w * h * 3);
    for p in buf[..w * h * ch].chunks(ch) {
        out.extend_from_slice(&p[..3]);
    }
    (w, h, out)
}
