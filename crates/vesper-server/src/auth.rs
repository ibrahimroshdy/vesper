//! Who is asking: the owner (a session cookie made by signing in with the password whose
//! argon2id hash is in `VESPER_PASSWORD_HASH`) or a screen (its key as a bearer token).
//!
//! The two never mix: a screen key opens only the screen routes, a session only the owner routes.
//! Tokens and keys are stored as sha256 hashes; the password is checked by argon2's own verify,
//! which compares in constant time.

use crate::hub_routes::{blocking, ApiError, Hub};
use crate::keys;
use crate::routes::AppState;
use argon2::password_hash::{PasswordHash, PasswordVerifier};
use argon2::Argon2;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use ipnet::IpNet;
use std::net::{IpAddr, SocketAddr};
use vesper_types::ScreenRef;

/// The session cookie's name.
pub const COOKIE: &str = "vesper_session";
/// Thirty days, like the session itself.
pub const COOKIE_MAX_AGE: i64 = 30 * 24 * 3600;

/// Whether `hash` is an argon2 PHC string this hub can verify against. Checked at start so a
/// bad secret stops the process, naming the variable and the usual mistake: a shell, or Compose,
/// takes the hash's `$` signs for variables of its own.
pub fn check_hash(hash: &str) -> Result<(), String> {
    let bad = |why: &str| {
        format!(
            "VESPER_PASSWORD_HASH is not the whole line `vesper hash-password` prints \
             ($argon2id$...): {why}. Put the hash in single quotes, so its $ signs are kept"
        )
    };
    let h = PasswordHash::new(hash).map_err(|e| bad(&e.to_string()))?;
    // Cut short it still reads as a hash, one no password matches.
    if h.salt.is_none() || h.hash.is_none() {
        return Err(bad("its end is missing"));
    }
    if !h.algorithm.as_str().starts_with("argon2") {
        return Err(format!(
            "VESPER_PASSWORD_HASH uses {}, not argon2",
            h.algorithm
        ));
    }
    Ok(())
}

/// The password against the configured hash. Slow on purpose (argon2): call it off the
/// async threads.
pub fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

/// An argon2id PHC string for `password` with argon2's default cost and a fresh 16-byte salt
/// from the OS: what `vesper hash-password` prints for `VESPER_PASSWORD_HASH`.
pub fn hash_password(password: &str) -> Result<String, String> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| format!("the OS random source failed: {e}"))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| e.to_string())?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

/// Whether a request surely came over plain HTTP, where a browser drops a `Secure` cookie. The
/// browser's own `Origin` says it best, then the proxy's `X-Forwarded-Proto`; that one is read from
/// any peer, since who lies about it only loses their own sign-in. With neither there is nothing
/// to go by. This machine itself is no plain HTTP: browsers keep `Secure` cookies there.
pub fn over_plain_http(headers: &HeaderMap) -> bool {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if let Some((scheme, host)) = text("origin").and_then(|o| o.split_once("://")) {
        let host = host.strip_prefix("[::1]").map_or_else(
            || host.rsplit_once(':').map_or(host, |(h, _)| h),
            |_| "localhost",
        );
        return scheme.eq_ignore_ascii_case("http")
            && host != "localhost"
            && !host.ends_with(".localhost")
            && !host
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|a| a.is_loopback());
    }
    // A chain of proxies adds to the list; the first is the one the browser spoke to.
    text("x-forwarded-proto")
        .and_then(|v| v.split(',').next())
        .is_some_and(|p| p.trim().eq_ignore_ascii_case("http"))
}

/// `Set-Cookie` for a new session.
pub fn session_cookie(token: &str, secure: bool) -> String {
    format!(
        "{COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={COOKIE_MAX_AGE}{}",
        if secure { "; Secure" } else { "" }
    )
}

/// `Set-Cookie` that removes the session cookie.
pub fn clear_cookie(secure: bool) -> String {
    format!(
        "{COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0{}",
        if secure { "; Secure" } else { "" }
    )
}

/// The session token from the `Cookie` header, if any.
pub fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE && !v.is_empty())
        .map(|(_, v)| v.to_owned())
}

/// The bearer token from `Authorization`, if any.
pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = v.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty())
        .then(|| token.trim().to_owned())
}

/// `VESPER_TRUSTED_PROXIES`: the proxies in front of the hub whose `X-Forwarded-For` it
/// believes, as addresses or ranges separated by commas (`10.42.0.0/16, 127.0.0.1`). Empty: none.
/// A bad entry stops the hub at start, naming the variable.
pub fn parse_trusted_proxies(v: &str) -> Result<Vec<IpNet>, String> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<IpNet>()
                .or_else(|_| s.parse::<IpAddr>().map(IpNet::from))
                .map_err(|_| {
                    format!(
                        "VESPER_TRUSTED_PROXIES: {s:?} is not an address or a range like 10.42.0.0/16"
                    )
                })
        })
        .collect()
}

fn is_proxy(ip: IpAddr, proxies: &[IpNet]) -> bool {
    let ip = ip.to_canonical();
    proxies.iter().any(|n| n.contains(&ip))
}

/// Who is on the other end: the TCP peer, unless the peer is one of `proxies`; then the nearest
/// `X-Forwarded-For` hop that is not a proxy itself. Anyone else's `X-Forwarded-For` is ignored,
/// so a client talking to the hub directly cannot choose its own address. Used for the login
/// throttle and to show a screen's address.
pub fn client_ip(parts: &Parts, proxies: &[IpNet]) -> Option<String> {
    let peer = parts
        .extensions
        .get::<ConnectInfo<SocketAddr>>()?
        .0
        .ip()
        .to_canonical();
    if !is_proxy(peer, proxies) {
        return Some(peer.to_string());
    }
    let hops: Vec<&str> = parts
        .headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut client = peer;
    for hop in hops.iter().rev() {
        let Ok(ip) = hop.parse::<IpAddr>() else {
            break;
        };
        client = ip.to_canonical();
        if !is_proxy(client, proxies) {
            break;
        }
    }
    Some(client.to_string())
}

/// The hub, or a 404: hub routes only exist when `DATA_DIR` is set, but an extractor can be
/// reached through a state without one in tests.
pub(crate) fn hub_of(state: &AppState) -> Result<&Hub, ApiError> {
    state
        .hub
        .as_ref()
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "the hub is not enabled"))
}

/// A signed-in owner. Rejects with 401 (JSON) without a live session.
#[derive(Debug, Clone, Copy)]
pub struct Owner {
    pub session_id: i64,
}

impl FromRequestParts<AppState> for Owner {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let hub = hub_of(state)?;
        let token = cookie_token(&parts.headers).ok_or_else(ApiError::sign_in)?;
        let h = keys::hash(&token);
        let id = blocking(&hub.store, move |s| s.session(&h)).await?;
        id.map(|session_id| Owner { session_id })
            .ok_or_else(ApiError::sign_in)
    }
}

/// A claimed screen, by its key. 403 with `{ state: "pending", code }` while it waits to be
/// claimed; 401 for a key the hub does not know (never enrolled, or forgotten).
#[derive(Debug, Clone)]
pub struct Screen(pub ScreenRef);

impl FromRequestParts<AppState> for Screen {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let hub = hub_of(state)?;
        let key = bearer(&parts.headers).ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "send the screen key as a bearer token",
            )
        })?;
        let h = keys::hash(&key);
        match blocking(&hub.store, move |s| s.screen_auth(&h)).await? {
            crate::store::ScreenAuth::Screen(w) => Ok(Screen(w)),
            crate::store::ScreenAuth::Pending { code } => Err(ApiError::pending(
                &code,
                hub.panel_url.as_deref(),
                state.config.zones.home.0.name(),
            )),
            crate::store::ScreenAuth::Unknown => Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "this screen key is not known here; enrol again",
            )),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use argon2::password_hash::{PasswordHasher, SaltString};
    use argon2::{Algorithm, Params, Version};

    /// A real argon2id hash with small parameters, so tests stay fast.
    pub fn hash_of(password: &str) -> String {
        let salt = SaltString::encode_b64(b"vesper-test-salt").unwrap();
        Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(64, 1, 1, None).unwrap(),
        )
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string()
    }

    fn parts(peer: &str, xff: &[&str]) -> Parts {
        let mut b = axum::http::Request::builder();
        for v in xff {
            b = b.header("x-forwarded-for", *v);
        }
        let (mut p, _) = b.body(()).unwrap().into_parts();
        p.extensions
            .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
        p
    }

    #[test]
    fn x_forwarded_for_counts_only_from_a_trusted_proxy() {
        let none: Vec<IpNet> = Vec::new();
        let ingress = parse_trusted_proxies("10.42.0.0/16").unwrap();
        // Straight to the hub: the header is the client's own claim, ignored.
        let p = parts("192.168.1.40:5000", &["1.2.3.4"]);
        assert_eq!(client_ip(&p, &none).as_deref(), Some("192.168.1.40"));
        assert_eq!(client_ip(&p, &ingress).as_deref(), Some("192.168.1.40"));
        // Through the ingress: the hop it added.
        let p = parts("10.42.0.7:5000", &["6.6.6.6, 192.168.1.40"]);
        assert_eq!(client_ip(&p, &ingress).as_deref(), Some("192.168.1.40"));
        assert_eq!(client_ip(&p, &none).as_deref(), Some("10.42.0.7"));
        // Proxies in a row are skipped; a hop that is not an address stops the walk.
        let p = parts("10.42.0.7:5000", &["192.168.1.40", "10.42.0.9"]);
        assert_eq!(client_ip(&p, &ingress).as_deref(), Some("192.168.1.40"));
        let p = parts("10.42.0.7:5000", &["192.168.1.40, junk, 10.42.0.9"]);
        assert_eq!(client_ip(&p, &ingress).as_deref(), Some("10.42.0.9"));
        // An IPv4 peer seen through an IPv6 socket is still that IPv4 address.
        let p = parts("[::ffff:10.42.0.7]:5000", &["192.168.1.40"]);
        assert_eq!(client_ip(&p, &ingress).as_deref(), Some("192.168.1.40"));
    }

    #[test]
    fn trusted_proxies_parse_or_name_the_variable() {
        assert_eq!(parse_trusted_proxies(" ").unwrap(), Vec::<IpNet>::new());
        let l = parse_trusted_proxies("10.42.0.0/16, 127.0.0.1,::1").unwrap();
        assert_eq!(l.len(), 3);
        let e = parse_trusted_proxies("10.42.0.0/16, traefik").unwrap_err();
        assert!(e.starts_with("VESPER_TRUSTED_PROXIES"), "{e}");
    }

    #[test]
    fn the_password_checks_against_an_argon2id_hash() {
        let h = hash_of("correct horse");
        assert!(h.starts_with("$argon2id$"));
        assert!(check_hash(&h).is_ok());
        assert!(verify_password(&h, "correct horse"));
        assert!(!verify_password(&h, "wrong"));
        assert!(!verify_password("garbage", "correct horse"));
        assert!(check_hash("plaintext")
            .unwrap_err()
            .contains("VESPER_PASSWORD_HASH"));
    }

    #[test]
    fn cookies_carry_the_flags_and_are_read_back() {
        let c = session_cookie("tok", false);
        assert_eq!(
            c,
            "vesper_session=tok; HttpOnly; SameSite=Strict; Path=/; Max-Age=2592000"
        );
        assert!(session_cookie("tok", true).ends_with("; Secure"));
        assert!(clear_cookie(false).contains("Max-Age=0"));
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            "a=1; vesper_session=abc; b=2".parse().unwrap(),
        );
        assert_eq!(cookie_token(&h).as_deref(), Some("abc"));
        h.insert(header::COOKIE, "vesper_session=".parse().unwrap());
        assert_eq!(cookie_token(&h), None);
    }

    #[test]
    fn bearer_tokens_are_read_case_insensitively() {
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, "bearer k123".parse().unwrap());
        assert_eq!(bearer(&h).as_deref(), Some("k123"));
        h.insert(header::AUTHORIZATION, "Basic xyz".parse().unwrap());
        assert_eq!(bearer(&h), None);
    }
}
