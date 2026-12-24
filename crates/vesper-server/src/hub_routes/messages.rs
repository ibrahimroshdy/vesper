//! `/api/v1/messages` (decisions W23 to W27, D39, D40): send a short message to some screens or
//! every screen, list the ones up, end one or all early.
//!
//! Two kinds of caller: the signed-in owner (the panel: the session cookie, and a JSON body for
//! a send, as every other panel write), and an automation with `Authorization: Bearer <token>`
//! where the token is the hub's `VESPER_MESSAGE_TOKEN`. The token opens these four routes and
//! nothing else; without the variable, a bearer token is refused here. It is compared in
//! constant time (as SHA-256 digests) and never logged. Sends with the token are limited to
//! `TOKEN_SENDS_PER_MINUTE`; a 429 says when to try again (`Retry-After`).

use super::{blocking, hub, ApiError, ApiResult, JsonBody};
use crate::auth::{self, Editor, Owner, Reader};
use crate::routes::AppState;
use crate::store::{check_message, MessageInfo, NewMessage, Sender, Target};
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Digest;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The shortest `VESPER_MESSAGE_TOKEN` the hub starts with.
pub const TOKEN_MIN: usize = 32;
/// Sends with the token in any minute.
pub const TOKEN_SENDS_PER_MINUTE: usize = 30;

/// `VESPER_MESSAGE_TOKEN` as set: empty is off; else at least [`TOKEN_MIN`] visible ASCII
/// characters (letters, digits, punctuation; no spaces). The error names the variable and never
/// repeats the value.
pub fn parse_message_token(v: &str) -> Result<Option<String>, String> {
    let v = v.trim();
    if v.is_empty() {
        return Ok(None);
    }
    if !v.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(
            "VESPER_MESSAGE_TOKEN: use letters, digits and ASCII punctuation only, no spaces \
             (openssl rand -hex 32 makes one)"
                .into(),
        );
    }
    if v.len() < TOKEN_MIN {
        return Err(format!(
            "VESPER_MESSAGE_TOKEN is {} characters; use at least {TOKEN_MIN} (openssl rand -hex 32 makes 64)",
            v.len()
        ));
    }
    Ok(Some(v.to_owned()))
}

/// The token's digest, kept instead of the token.
pub fn token_digest(token: &str) -> [u8; 32] {
    sha2::Sha256::digest(token.as_bytes()).into()
}

/// Equal digests, compared without stopping at the first difference.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Sends with the token in the last minute: at most `per_window` in `window` seconds.
pub struct Limiter {
    per_window: usize,
    window: i64,
    seen: Mutex<VecDeque<i64>>,
}

impl Default for Limiter {
    fn default() -> Self {
        Self::new(TOKEN_SENDS_PER_MINUTE, 60)
    }
}

impl Limiter {
    pub fn new(per_window: usize, window: i64) -> Self {
        Self {
            per_window,
            window,
            seen: Mutex::new(VecDeque::new()),
        }
    }

    /// Count a send at `now`; when the window is full, counting nothing, the seconds until a
    /// send is let through again.
    pub fn take(&self, now: i64) -> Result<(), i64> {
        let mut q = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        while q.front().is_some_and(|t| now - t >= self.window) {
            q.pop_front();
        }
        if q.len() >= self.per_window {
            let oldest = *q.front().unwrap_or(&now);
            return Err((oldest + self.window - now).max(1));
        }
        q.push_back(now);
        Ok(())
    }
}

/// Messages sent since the hub started, by sender (`vesper_messages_sent_total`).
#[derive(Default)]
pub struct Sent {
    panel: AtomicU64,
    token: AtomicU64,
}

impl Sent {
    fn count(&self, s: Sender) {
        match s {
            Sender::Panel => &self.panel,
            Sender::Token => &self.token,
        }
        .fetch_add(1, Ordering::Relaxed);
    }

    /// (panel, token).
    pub fn totals(&self) -> (u64, u64) {
        (
            self.panel.load(Ordering::Relaxed),
            self.token.load(Ordering::Relaxed),
        )
    }
}

/// Who is calling a message route: the owner's session, or the message token.
pub struct Caller(pub Sender);

impl FromRequestParts<AppState> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<Self, ApiError> {
        let hub = hub(s)?;
        let given = auth::bearer(&parts.headers);
        // An agent: its key says whether it may send and end, or only list. Its sends count as an
        // automation's, and are held to the same number a minute.
        if given
            .as_deref()
            .is_some_and(|k| k.starts_with(auth::AGENT_KEY))
        {
            let agent = if parts.method == axum::http::Method::GET {
                Reader::from_request_parts(parts, s).await?;
                true
            } else {
                Editor::from_request_parts(parts, s).await?.agent.is_some()
            };
            return Ok(Caller(if agent { Sender::Token } else { Sender::Panel }));
        }
        if let Some(given) = given {
            let Some(want) = hub.message_token.as_deref() else {
                return Err(ApiError::new(
                    StatusCode::UNAUTHORIZED,
                    "this hub takes no message token: set VESPER_MESSAGE_TOKEN to send with one",
                ));
            };
            if !same(want, &token_digest(&given)) {
                return Err(ApiError::new(
                    StatusCode::UNAUTHORIZED,
                    "that message token is not right",
                ));
            }
            return Ok(Caller(Sender::Token));
        }
        Owner::from_request_parts(parts, s).await?;
        Ok(Caller(Sender::Panel))
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/messages", get(list).post(send).delete(end_all))
        .route("/api/v1/messages/{id}", delete(end_one))
}

/// What a send carries. `screens` names screens by slug, by name or by id; none (or an empty list)
/// is every screen.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendBody {
    text: String,
    #[serde(default)]
    title: Option<String>,
    /// Scripts written before 0.7 say `walls`.
    #[serde(default, alias = "walls")]
    screens: Option<Vec<Value>>,
    #[serde(default)]
    seconds: Option<u64>,
}

fn targets(screens: Option<Vec<Value>>) -> ApiResult<Option<Vec<Target>>> {
    let Some(list) = screens else {
        return Ok(None);
    };
    list.into_iter()
        .enumerate()
        .map(|(i, v)| match v {
            Value::String(s) if !s.trim().is_empty() => Ok(Target::Name(s)),
            Value::Number(n) if n.as_i64().is_some() => Ok(Target::Id(n.as_i64().unwrap_or(0))),
            _ => Err(ApiError::keyed(
                StatusCode::UNPROCESSABLE_ENTITY,
                &format!("screens[{i}]"),
                "name a screen by its name, its slug or its id",
            )),
        })
        .collect::<ApiResult<Vec<_>>>()
        .map(Some)
}

async fn send(
    State(s): State<AppState>,
    Caller(sender): Caller,
    JsonBody(body): JsonBody<SendBody>,
) -> ApiResult<Response> {
    let hub = hub(&s)?;
    let (text, title, secs) = check_message(&body.text, body.title.as_deref(), body.seconds)?;
    let screens = targets(body.screens)?;
    if sender == Sender::Token {
        if let Err(wait) = hub.message_limit.take(hub.store.now()) {
            let mut r = ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                format!(
                    "at most {TOKEN_SENDS_PER_MINUTE} messages a minute from automations and agents; try again in {wait} s"
                ),
            )
            .into_response();
            r.headers_mut().insert(
                header::RETRY_AFTER,
                header::HeaderValue::from_str(&wait.to_string())
                    .unwrap_or(header::HeaderValue::from_static("60")),
            );
            return Ok(r);
        }
    }
    let m = NewMessage {
        text,
        title,
        screens,
        secs,
        sender,
    };
    let info: MessageInfo = blocking(&hub.store, move |st| st.send_message(&m)).await?;
    hub.messages_sent.count(sender);
    Ok((StatusCode::CREATED, Json(info)).into_response())
}

async fn list(State(s): State<AppState>, _: Caller) -> ApiResult<Json<Vec<MessageInfo>>> {
    Ok(Json(blocking(&hub(&s)?.store, |st| st.messages()).await?))
}

async fn end_one(
    State(s): State<AppState>,
    _: Caller,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let id: i64 = id
        .parse()
        .map_err(|_| ApiError::new(StatusCode::NOT_FOUND, format!("no message {id} is up")))?;
    blocking(&hub(&s)?.store, move |st| st.end_message(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn end_all(State(s): State<AppState>, _: Caller) -> ApiResult<Json<Value>> {
    let n = blocking(&hub(&s)?.store, |st| st.end_messages()).await?;
    Ok(Json(json!({ "ended": n })))
}

/// The `messages` widget for the claimed screen `id`, as the data route serves widgets.
pub async fn screen_widget(
    s: &AppState,
    id: i64,
) -> ApiResult<vesper_types::WidgetData<vesper_types::MessagesPayload>> {
    blocking(&hub(s)?.store, move |st| st.screen_messages(id)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_is_long_visible_ascii_or_off() {
        assert_eq!(parse_message_token("  "), Ok(None));
        let hex = "0123456789abcdef".repeat(4);
        assert_eq!(
            parse_message_token(&format!(" {hex} ")),
            Ok(Some(hex.clone()))
        );
        let short = parse_message_token("tooshort").unwrap_err();
        assert!(short.contains("VESPER_MESSAGE_TOKEN") && short.contains("8 characters"));
        assert!(
            !short.contains("tooshort"),
            "the error never repeats the value"
        );
        let spaced = parse_message_token(&format!("{} {}", &hex[..20], &hex[..20])).unwrap_err();
        assert!(spaced.contains("VESPER_MESSAGE_TOKEN") && !spaced.contains(&hex[..20]));
        assert!(parse_message_token(&"é".repeat(40)).is_err());
    }

    #[test]
    fn digests_compare_equal_only_when_the_tokens_are() {
        let a = token_digest(&"a".repeat(40));
        assert!(same(&a, &token_digest(&"a".repeat(40))));
        assert!(!same(&a, &token_digest(&"a".repeat(41))));
    }

    #[test]
    fn the_limiter_lets_a_minute_through_then_says_when() {
        let l = Limiter::new(3, 60);
        for t in [100, 110, 120] {
            assert_eq!(l.take(t), Ok(()));
        }
        assert_eq!(l.take(130), Err(30));
        assert_eq!(l.take(160), Ok(()));
        assert_eq!(l.take(161), Err(9));
    }
}
