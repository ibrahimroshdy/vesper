//! The owner's password: `VESPER_PASSWORD_HASH` when it is set, else the one chosen in the panel on
//! the first visit, kept as its argon2id hash. Until there is one, whoever opens the panel first
//! chooses it, as with any new hub on a home network.
//!
//! `GET /api/v1/auth/password` answers `{ set }`, so the sign-in page knows which it is. `POST`
//! takes the first one and signs its owner in; with this machine's own key (`vesper password`) it
//! replaces a forgotten one and ends every session.

use super::*;

/// The shortest password accepted, in characters.
pub const MIN_CHARS: usize = 12;

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/auth/password", get(state).post(choose))
}

impl Hub {
    /// The hash sign-in checks against: the environment's, else the panel's.
    pub(super) async fn password(&self) -> ApiResult<Option<Arc<str>>> {
        if self.password_hash.is_some() {
            return Ok(self.password_hash.clone());
        }
        Ok(blocking(&self.store, |s| s.password())
            .await?
            .map(Into::into))
    }
}

async fn state(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let set = hub(&s)?.password().await?.is_some();
    Ok(Json(json!({ "set": set })))
}

async fn choose(
    State(s): State<AppState>,
    headers: HeaderMap,
    JsonBody(body): JsonBody<LoginBody>,
) -> ApiResult<Response> {
    let hub = hub(&s)?;
    let local = auth::is_local(&headers, hub);
    if hub.password_hash.is_some() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "VESPER_PASSWORD_HASH sets this hub's password; change it there",
        ));
    }
    let taken = || ApiError::new(StatusCode::CONFLICT, "This hub has a password already");
    if !local {
        if hub.password().await?.is_some() {
            return Err(taken());
        }
        https_only(hub, &headers)?;
    }
    if body.password.chars().count() < MIN_CHARS {
        return Err(ApiError::keyed(
            StatusCode::UNPROCESSABLE_ENTITY,
            "password",
            format!("Use at least {MIN_CHARS} characters"),
        ));
    }
    let hash = argon2(hub, move || auth::hash_password(&body.password))
        .await?
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    if local {
        blocking(&hub.store, move |s| s.replace_password(&hash)).await?;
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    if !blocking(&hub.store, move |s| s.first_password(&hash)).await? {
        return Err(taken());
    }
    sign_in(hub, &headers).await
}
