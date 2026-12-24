//! The device routes under the names they had before 0.7, when a screen was called a wall and what
//! it shows a screen. A device updates itself from the hub within ten minutes; until then, and on a
//! browser left open over the upgrade, these answer it in the words it knows.
//!
//! Only the state it draws from is spelled differently. Its heartbeat's old names are read where
//! the new ones are (`vesper_types::Heartbeat`), and a picture is a picture.

use super::{frame, heartbeat, photos, screen_state_of, ApiResult};
use crate::auth::Screen;
use crate::routes::AppState;
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/wall", get(state))
        .route("/api/v1/wall/heartbeat", post(heartbeat))
        .route("/api/v1/wall/frame", get(frame))
        .route("/api/v1/wall/photo", get(photos::screen_photo))
}

async fn state(State(s): State<AppState>, Screen(w): Screen) -> ApiResult<Json<Value>> {
    let mut v = serde_json::to_value(screen_state_of(&s, w.id).await?).unwrap_or_default();
    rename(&mut v, "screen", "wall");
    if let Some(layout) = v.get_mut("layout") {
        old_layout(layout);
    }
    Ok(Json(v))
}

fn rename(v: &mut Value, from: &str, to: &str) {
    if let Some(m) = v.as_object_mut() {
        if let Some(x) = m.remove(from) {
            m.insert(to.into(), x);
        }
    }
}

/// A layout in the words of 0.6: `rotation[].screen`, `screens`, and the bar's left side.
fn old_layout(v: &mut Value) {
    for slot in v["rotation"].as_array_mut().into_iter().flatten() {
        rename(slot, "page", "screen");
    }
    rename(v, "pages", "screens");
    if let Some(left) = v.pointer_mut("/bar/left") {
        match left.as_str() {
            Some("screen-name") => *left = "wall".into(),
            Some("page-name") => *left = "screen".into(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{call, claimed, hub, KEY_A};
    use super::*;
    use axum::http::{Method, StatusCode};
    use serde_json::json;
    use vesper_types::Layout;

    #[test]
    fn a_layout_goes_back_to_the_words_0_6_wrote() {
        let was: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/layouts/2026-12-06-default.json"
        ))
        .unwrap();
        let mut v =
            serde_json::to_value(serde_json::from_value::<Layout>(was.clone()).unwrap()).unwrap();
        old_layout(&mut v);
        assert_eq!(v, was);
        let mut v = json!({"rotation": [], "bar": {"left": "screen-name"}});
        old_layout(&mut v);
        assert_eq!(v["bar"]["left"], "wall");
    }

    #[tokio::test]
    async fn a_device_from_0_6_is_answered_in_its_own_words() {
        let t = hub();
        let cookie = claimed(&t.state, KEY_A).await;
        let key = format!("Bearer {KEY_A}");
        let h = [("authorization", key.as_str())];
        let r = call(&t.state, Method::GET, "/api/v1/wall", &h, None).await;
        assert_eq!(r.status, StatusCode::OK);
        let v = r.json();
        assert_eq!(v["wall"]["slug"], "kitchen");
        assert_eq!(v["layout"]["rotation"][0]["screen"], "now");
        assert!(v["layout"]["screens"].is_object() && v.get("screen").is_none());

        let hb = json!({"version": "v0.6.6", "screen": "sky",
            "screenSince": "2027-01-15T07:59:58Z", "rev": 1, "width": 1280, "height": 800,
            "uptimeSecs": 5});
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/wall/heartbeat",
            &h,
            Some(hb),
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
        let c = [("cookie", cookie.as_str())];
        let r = call(&t.state, Method::GET, "/api/v1/screens/kitchen", &c, None).await;
        assert_eq!(r.json()["page"], "sky");
        assert_eq!(r.json()["pageSince"], "2027-01-15T07:59:58Z");

        for uri in ["/api/v1/wall/frame", "/api/v1/screen/frame"] {
            let r = call(&t.state, Method::GET, uri, &h, None).await;
            assert_eq!(r.status, StatusCode::OK, "{uri}");
            assert_eq!(r.headers["content-type"], "image/png");
        }
        let r = call(&t.state, Method::GET, "/api/v1/wall", &[], None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_script_that_names_walls_still_sends_its_message() {
        let t = hub();
        let cookie = claimed(&t.state, KEY_A).await;
        let c = [("cookie", cookie.as_str())];
        let r = call(
            &t.state,
            Method::POST,
            "/api/v1/messages",
            &c,
            Some(json!({"text": "Dinner", "walls": ["kitchen"]})),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
        assert_eq!(r.json()["screens"][0]["slug"], "kitchen");
    }
}
