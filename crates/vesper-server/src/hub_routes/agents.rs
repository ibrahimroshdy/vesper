//! `/api/v1/keys`: the keys agents sign in with (`Authorization: Bearer vsp_...`), over MCP
//! ([`super::mcp`]), the command line or this API. The owner makes, lists and removes them; the
//! key is in the answer to making it and nowhere after.

use super::{blocking, hub, ApiResult, JsonBody};
use crate::auth::{Owner, AGENT_KEY};
use crate::keys;
use crate::routes::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/keys", get(list).post(add))
        .route("/api/v1/keys/{id}", delete(remove))
}

/// A new agent key.
pub fn new_key() -> String {
    format!("{AGENT_KEY}{}", keys::random_token())
}

/// The file under `DATA_DIR` with this machine's own key.
pub const LOCAL_KEY: &str = "local-key";

/// Write a new key for the `vesper` command on this machine, readable by the hub's user alone.
/// Whoever can read it can read the database beside it, so it opens nothing new.
pub fn write_local_key(dir: &std::path::Path) -> std::io::Result<String> {
    use std::io::Write;
    let key = new_key();
    let tmp = dir.join("local-key.new");
    // Left by a stop before the rename.
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(&tmp)?.write_all(key.as_bytes())?;
    std::fs::rename(&tmp, dir.join(LOCAL_KEY))?;
    Ok(key)
}

async fn list(State(s): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    let items = blocking(&hub(&s)?.store, |st| st.agent_keys()).await?;
    Ok(Json(json!(items)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NewKey {
    name: String,
    #[serde(default)]
    can_change: bool,
}

async fn add(
    State(s): State<AppState>,
    _: Owner,
    JsonBody(b): JsonBody<NewKey>,
) -> ApiResult<Response> {
    let key = new_key();
    let h = keys::hash(&key);
    let made = blocking(&hub(&s)?.store, move |st| {
        st.add_agent_key(&b.name, b.can_change, &h)
    })
    .await?;
    let mut v = serde_json::to_value(made).unwrap_or_default();
    v["key"] = json!(key);
    Ok((
        StatusCode::CREATED,
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(v),
    )
        .into_response())
}

async fn remove(State(s): State<AppState>, _: Owner, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    blocking(&hub(&s)?.store, move |st| st.remove_agent_key(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{call, claimed, hub, login, owner_routes, KEY_A};
    use super::*;
    use axum::http::Method;

    /// A key made on the panel, as its `Authorization` value.
    pub async fn key(state: &AppState, cookie: &str, name: &str, can_change: bool) -> String {
        let r = call(
            state,
            Method::POST,
            "/api/v1/keys",
            &[("cookie", cookie)],
            Some(json!({"name": name, "canChange": can_change})),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
        format!("Bearer {}", r.json()["key"].as_str().unwrap())
    }

    /// What an agent may never do, whatever its key: these stay the owner's.
    fn owners_alone(m: &Method, uri: &str) -> bool {
        uri.contains("/auth/")
            || uri.contains("/keys")
            || uri.ends_with("/export")
            || uri.ends_with("/import")
            || m == Method::DELETE
    }

    #[tokio::test]
    async fn an_agent_may_look_or_change_as_its_key_says_and_never_be_the_owner() {
        let t = hub();
        let cookie = claimed(&t.state, KEY_A).await;
        let look = key(&t.state, &cookie, "Reads", false).await;
        let change = key(&t.state, &cookie, "Edits", true).await;
        let mut routes = owner_routes();
        routes.extend([
            (Method::GET, "/api/v1/keys"),
            (Method::POST, "/api/v1/keys"),
            (Method::DELETE, "/api/v1/keys/1"),
        ]);
        for (m, uri) in routes {
            let body = (m != Method::GET && m != Method::DELETE).then(|| json!({}));
            let reads = m == Method::GET || uri.ends_with("/preview.png");
            for (auth, edits) in [(&look, false), (&change, true)] {
                let r = call(
                    &t.state,
                    m.clone(),
                    uri,
                    &[("authorization", auth)],
                    body.clone(),
                )
                .await;
                if owners_alone(&m, uri) {
                    assert_eq!(r.status, StatusCode::FORBIDDEN, "{m} {uri}");
                } else if reads || edits {
                    assert!(
                        r.status != StatusCode::UNAUTHORIZED && r.status != StatusCode::FORBIDDEN,
                        "{m} {uri}: {}",
                        r.status
                    );
                } else {
                    assert_eq!(r.status, StatusCode::FORBIDDEN, "{m} {uri}");
                    assert_eq!(r.json()["error"], "this agent key may look, not change");
                }
            }
        }
    }

    #[tokio::test]
    async fn a_key_is_shown_once_and_stops_when_it_is_removed() {
        let t = hub();
        let cookie = login(&t.state).await;
        let c = [("cookie", cookie.as_str())];
        let auth = key(&t.state, &cookie, "Desk agent", true).await;
        assert!(auth.starts_with("Bearer vsp_"));
        let r = call(&t.state, Method::GET, "/api/v1/keys", &c, None).await;
        let listed = r.json();
        assert_eq!(listed[0]["name"], "Desk agent");
        assert_eq!(listed[0]["canChange"], true);
        assert!(listed[0].get("key").is_none() && listed[0].get("hash").is_none());
        let a = [("authorization", auth.as_str())];
        let r = call(&t.state, Method::GET, "/api/v1/screens", &a, None).await;
        assert_eq!(r.status, StatusCode::OK);
        let id = listed[0]["id"].as_i64().unwrap();
        let r = call(
            &t.state,
            Method::DELETE,
            &format!("/api/v1/keys/{id}"),
            &c,
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
        let r = call(&t.state, Method::GET, "/api/v1/screens", &a, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn history_names_the_agent_and_only_for_its_own_changes() {
        let t = hub();
        let cookie = login(&t.state).await;
        let auth = key(&t.state, &cookie, "Desk agent", true).await;
        let a = [("authorization", auth.as_str())];
        let c = [("cookie", cookie.as_str())];
        let l = call(
            &t.state,
            Method::GET,
            "/api/v1/layouts/living-room",
            &a,
            None,
        )
        .await
        .json();
        let mut layout = l["layout"].clone();
        let put = |layout: Value, rev: u64| json!({"layout": layout, "baseRev": rev});
        // The same layout again writes nothing, and signs nothing.
        let r = call(
            &t.state,
            Method::PUT,
            "/api/v1/layouts/living-room",
            &a,
            Some(put(layout.clone(), 1)),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        layout["theme"] = json!("night");
        call(
            &t.state,
            Method::PUT,
            "/api/v1/layouts/living-room",
            &a,
            Some(put(layout.clone(), 1)),
        )
        .await;
        layout["theme"] = json!("day");
        call(
            &t.state,
            Method::PUT,
            "/api/v1/layouts/living-room",
            &c,
            Some(put(layout, 2)),
        )
        .await;
        let v = call(&t.state, Method::GET, "/api/v1/versions", &c, None)
            .await
            .json();
        let by: Vec<_> = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["agent"].as_str())
            .collect();
        assert_eq!(by, [None, Some("Desk agent"), None]);
    }

    #[tokio::test]
    async fn the_machines_own_key_is_the_owners() {
        let mut t = hub();
        let dir = std::env::temp_dir().join(format!("vesper-local-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = write_local_key(&dir).unwrap();
        let k = write_local_key(&dir).unwrap();
        assert_ne!(first, k, "new at every start");
        let file = dir.join(LOCAL_KEY);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), k);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&dir).unwrap();
        let own = t.state.hub.take().unwrap().with_local_key(&k);
        t.state.hub = Some(own);
        let auth = format!("Bearer {k}");
        let a = [("authorization", auth.as_str())];
        for uri in ["/api/v1/keys", "/api/v1/export", "/api/v1/screens"] {
            let r = call(&t.state, Method::GET, uri, &a, None).await;
            assert_eq!(r.status, StatusCode::OK, "{uri}");
        }
    }
}
