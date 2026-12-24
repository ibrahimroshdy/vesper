//! CalDAV (decision D50): find someone's calendars on iCloud or another server, and read one
//! calendar's events for the calendar widget's window.
//!
//! Finding them follows RFC 6764, 5397 and 4791: `current-user-principal`, then its
//! `calendar-home-set`, then a Depth 1 PROPFIND of the home listing every calendar that holds
//! events (`supported-calendar-component-set` with VEVENT, or none said), with its display name
//! and, when the server gives one, Apple's `calendar-color`. Nothing is stored here.
//!
//! Reading a calendar is one REPORT `calendar-query` for VEVENTs in a time range; the
//! `calendar-data` it returns is put together into one VCALENDAR (each VTIMEZONE once) for the
//! hub's own ICS reader, with the limits of any feed.
//!
//! The password goes only where it was meant to: the host entered, and for the iCloud preset
//! hosts under `icloud.com`, since iCloud answers with a per-account partition host
//! (`pNN-caldav.icloud.com`). Every request is checked before it is sent, redirects are followed
//! by hand (three at most, to those hosts only), and an href or a redirect to any other host is an
//! error naming that host. HTTPS always; plain HTTP only to an address that is a loopback or
//! private IP literal (a server on the LAN, the tests). HTTP Basic only: Digest is not supported.
//!
//! Apple's server address and its partition hosts, checked 2026-12-15:
//! - vdirsyncer's iCloud tutorial gives `url = "https://caldav.icloud.com/"`:
//!   <https://github.com/pimutils/vdirsyncer/blob/main/docs/tutorials/icloud.rst>
//! - python-caldav gives the same address and a typical calendar at `https://p12-caldav.icloud.com/12345/calendars/CALNAME`, and notes
//!   that the calendar home lives on a per-account partition host while some hrefs stay on
//!   caldav.icloud.com, and that Basic with an app-specific password is what works:
//!   <https://github.com/python-caldav/caldav/blob/3aa5de470e8781ba75e09458310ba3b75c781551/docs/source/about.rst>,
//!   <https://github.com/python-caldav/caldav/blob/3aa5de470e8781ba75e09458310ba3b75c781551/caldav/compatibility_hints.py>
//! - Apple on app-specific passwords: <https://support.apple.com/en-us/102654>

use crate::http::{DavRequest, Http};
use crate::secret::Hidden;
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::time::Duration;
use url::{Host, Url};
use vesper_types::MarkerColour;

/// Apple's CalDAV server (sources above).
pub const ICLOUD_SERVER: &str = "https://caldav.icloud.com/";
/// iCloud's partition hosts are under this domain.
const ICLOUD_DOMAIN: &str = "icloud.com";
/// Apple's help page on app-specific passwords.
pub const ICLOUD_HELP: &str = "https://support.apple.com/en-us/102654";
/// The most bytes of one answer while finding calendars.
pub const DISCOVERY_MAX_BYTES: usize = 1_000_000;
/// The most calendars one account lists.
pub const MAX_CALENDARS: usize = 64;
/// One request's wait.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// Redirects followed for one request.
pub const MAX_REDIRECTS: usize = 3;
/// The longest server address accepted.
pub const MAX_URL: usize = 2048;

const DAV: &str = "DAV:";
const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const APPLE: &str = "http://apple.com/ns/ical/";

/// Which server: Apple's, or one the owner names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Icloud,
    Caldav,
}

impl Provider {
    pub fn id(self) -> &'static str {
        match self {
            Provider::Icloud => "icloud",
            Provider::Caldav => "caldav",
        }
    }
    pub fn parse(s: &str) -> Option<Provider> {
        match s {
            "icloud" => Some(Provider::Icloud),
            "caldav" => Some(Provider::Caldav),
            _ => None,
        }
    }
    /// What a 401 says.
    pub fn refused(self) -> &'static str {
        match self {
            Provider::Icloud => "Apple did not accept the Apple ID or app-specific password",
            Provider::Caldav => "the server did not accept the username or password",
        }
    }
}

/// What went wrong talking to a CalDAV server. The words never carry the password, the username
/// or a path: hosts only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DavError {
    /// The server address entered cannot be used (422 on `server`).
    Server(String),
    /// 401: the username or password (422 on `password`).
    Refused(String),
    /// 403: the server knows the request and will not answer it; nothing about the password.
    Forbidden(String),
    /// Anything else: the network, the server's answer, a host not allowed.
    Other(String),
}

impl DavError {
    pub fn message(&self) -> &str {
        match self {
            DavError::Server(m)
            | DavError::Refused(m)
            | DavError::Forbidden(m)
            | DavError::Other(m) => m,
        }
    }
}

impl std::fmt::Display for DavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

/// The host of a URL as shown: no port, no path, no query.
pub fn host_of(u: &Url) -> String {
    match u.host() {
        Some(Host::Domain(d)) => d.to_owned(),
        Some(Host::Ipv4(a)) => a.to_string(),
        Some(Host::Ipv6(a)) => format!("[{a}]"),
        None => String::new(),
    }
}

/// A loopback or private address: plain HTTP is allowed there (a server on the LAN).
fn private_ip(u: &Url) -> bool {
    let ip = match u.host() {
        Some(Host::Ipv4(a)) => IpAddr::V4(a),
        Some(Host::Ipv6(a)) => IpAddr::V6(a),
        _ => return false,
    };
    match ip {
        IpAddr::V4(a) => a.is_loopback() || a.is_private(),
        IpAddr::V6(a) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00,
    }
}

/// The scheme rule: HTTPS, or HTTP to a loopback or private IP literal.
fn scheme_ok(u: &Url) -> bool {
    u.scheme() == "https" || (u.scheme() == "http" && private_ip(u))
}

/// The server address the owner entered, checked: an `https://` address with a host, or `http://`
/// to a loopback or private IP literal; no user or password in it; at most `MAX_URL` characters.
pub fn parse_server(s: &str) -> Result<Url, DavError> {
    let s = s.trim();
    let bad = |m: &str| Err(DavError::Server(m.to_owned()));
    if s.is_empty() {
        return bad("Enter the server's address, like https://caldav.example.com");
    }
    if s.chars().count() > MAX_URL {
        return bad("That address is too long");
    }
    let Ok(mut u) = Url::parse(s) else {
        return bad("Enter the server's address, like https://caldav.example.com");
    };
    if !matches!(u.scheme(), "https" | "http") || u.host().is_none() {
        return bad("Enter the server's address, like https://caldav.example.com");
    }
    if !u.username().is_empty() || u.password().is_some() {
        return bad("Leave the username and password out of the address");
    }
    if !scheme_ok(&u) {
        return bad("Use https://. Plain http:// is only for a server at a private IP address");
    }
    u.set_fragment(None);
    Ok(u)
}

/// One CalDAV account in memory: the server, who, and the password (never shown).
#[derive(Debug, Clone)]
pub struct Account {
    pub provider: Provider,
    pub server: Url,
    pub username: String,
    pub password: Hidden,
}

impl Account {
    /// An account on `server` (ignored for iCloud, which is always Apple's address).
    pub fn new(
        provider: Provider,
        server: &str,
        username: &str,
        password: Hidden,
    ) -> Result<Account, DavError> {
        let server = match provider {
            Provider::Icloud => parse_server(ICLOUD_SERVER)?,
            Provider::Caldav => parse_server(server)?,
        };
        Ok(Account {
            provider,
            server,
            username: username.to_owned(),
            password,
        })
    }

    /// The host the owner entered, as shown.
    pub fn host(&self) -> String {
        host_of(&self.server)
    }

    /// Whether the password may go to `u`: the scheme rule, and the entered host and port (for
    /// iCloud, any host under icloud.com, HTTPS on its own port).
    fn check(&self, u: &Url) -> Result<(), DavError> {
        let host = host_of(u);
        let icloud = self.provider == Provider::Icloud
            && (host.eq_ignore_ascii_case(ICLOUD_DOMAIN)
                || host
                    .to_ascii_lowercase()
                    .ends_with(&format!(".{ICLOUD_DOMAIN}")));
        if !icloud && !host.eq_ignore_ascii_case(&self.host()) {
            return Err(DavError::Other(format!(
                "the server pointed to another host, {host}; Vesper signs in to {} only",
                self.host()
            )));
        }
        if !scheme_ok(u) || (self.server.scheme() == "https" && u.scheme() != "https") {
            return Err(DavError::Other(format!(
                "{host} pointed to an address without https; Vesper sends the password over https only"
            )));
        }
        let (port, mine) = (
            u.port_or_known_default().unwrap_or_default(),
            self.server.port_or_known_default().unwrap_or_default(),
        );
        if port != mine {
            return Err(DavError::Other(format!(
                "{host} pointed to another port, {port}; Vesper signs in to port {mine} only"
            )));
        }
        Ok(())
    }

    fn authorization(&self) -> String {
        let pair = format!("{}:{}", self.username, self.password.expose());
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(pair.as_bytes())
        )
    }

    /// Send one request (a PROPFIND or a REPORT), following redirects by hand to allowed hosts:
    /// the URL that answered, and its body.
    async fn send(
        &self,
        http: &dyn Http,
        method: &str,
        url: &Url,
        depth: &str,
        body: &str,
        max_bytes: usize,
    ) -> Result<(Url, String), DavError> {
        let mut at = url.clone();
        let auth = self.authorization();
        for hop in 0..=MAX_REDIRECTS {
            self.check(&at)?;
            let headers = [
                ("authorization", auth.as_str()),
                ("depth", depth),
                ("content-type", "application/xml; charset=utf-8"),
                ("accept", "application/xml, text/xml"),
            ];
            let res = tokio::time::timeout(
                REQUEST_TIMEOUT,
                http.dav(DavRequest {
                    method,
                    url: at.as_str(),
                    headers: &headers,
                    body,
                    max_bytes,
                }),
            )
            .await
            .map_err(|_| DavError::Other(format!("{} did not answer in time", host_of(&at))))?
            .map_err(DavError::Other)?;
            match res.status {
                200..=299 => {
                    let text = String::from_utf8(res.body)
                        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
                    return Ok((at, text));
                }
                301 | 302 | 303 | 307 | 308 => {
                    if hop == MAX_REDIRECTS {
                        return Err(DavError::Other(format!(
                            "{} redirected more than {MAX_REDIRECTS} times",
                            self.host()
                        )));
                    }
                    let next = res
                        .location
                        .as_deref()
                        .and_then(|l| at.join(l.trim()).ok())
                        .ok_or_else(|| {
                            DavError::Other(format!(
                                "{} redirected nowhere ({})",
                                host_of(&at),
                                res.status
                            ))
                        })?;
                    at = next;
                }
                401 => return Err(DavError::Refused(self.provider.refused().into())),
                403 => {
                    return Err(DavError::Forbidden(format!(
                        "{} refused the request (403)",
                        host_of(&at)
                    )))
                }
                s => return Err(DavError::Other(format!("{} answered {s}", host_of(&at)))),
            }
        }
        Err(DavError::Other(format!(
            "{} redirected more than {MAX_REDIRECTS} times",
            self.host()
        )))
    }

    async fn propfind(
        &self,
        http: &dyn Http,
        url: &Url,
        depth: &str,
    ) -> Result<(Url, Vec<Response>), DavError> {
        let (at, body) = self
            .send(http, "PROPFIND", url, depth, PROPFIND, DISCOVERY_MAX_BYTES)
            .await?;
        let host = host_of(&at);
        let list = reading(move || multistatus(&body))
            .await?
            .map_err(|e| DavError::Other(format!("{host} answered with {e}")))?;
        Ok((at, list))
    }

    /// An href from an answer at `at`, as a URL the password may go to.
    fn href(&self, at: &Url, href: &str) -> Result<Url, DavError> {
        let u = at.join(href.trim()).map_err(|_| {
            DavError::Other(format!(
                "{} answered with an address that is not one",
                host_of(at)
            ))
        })?;
        self.check(&u)?;
        Ok(u)
    }

    /// Every calendar of this account that holds events, at most [`MAX_CALENDARS`]. One at an
    /// address the password may not go to (one shared from another host) is left out; when that
    /// leaves none, why. Stores nothing.
    pub async fn discover(&self, http: &dyn Http) -> Result<Vec<Found>, DavError> {
        let home = self.home(http).await?;
        let (at, list) = self.propfind(http, &home, "1").await?;
        let mut out: Vec<Found> = Vec::new();
        let mut left_out = None;
        for r in list {
            if !r.props.is_calendar || !r.props.has_events() {
                continue;
            }
            let url = match self.href(&at, &r.href) {
                Ok(u) => u,
                Err(e) => {
                    left_out.get_or_insert(e);
                    continue;
                }
            };
            if url == home || out.iter().any(|f| f.url == url) {
                continue;
            }
            let name = r
                .props
                .display
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| last_segment(&url));
            out.push(Found {
                host: host_of(&url),
                colour: r.props.colour.as_deref().and_then(nearest_colour),
                name,
                url,
            });
            if out.len() == MAX_CALENDARS {
                break;
            }
        }
        match left_out {
            Some(e) if out.is_empty() => Err(e),
            _ => Ok(out),
        }
    }

    /// The calendar home: from the address entered (itself, its principal's, or a calendar
    /// there), else from `/.well-known/caldav` (RFC 6764).
    async fn home(&self, http: &dyn Http) -> Result<Url, DavError> {
        let first = self.propfind(http, &self.server, "0").await;
        let mut why = match first {
            Ok((at, list)) => match self.home_from(http, &at, &list).await? {
                Some(h) => return Ok(h),
                None => None,
            },
            Err(e @ DavError::Refused(_)) => return Err(e),
            Err(e) => Some(e),
        };
        if self.server.path() != "/.well-known/caldav" {
            let wk = self
                .server
                .join("/.well-known/caldav")
                .map_err(|_| DavError::Server("That address cannot be used".into()))?;
            match self.propfind(http, &wk, "0").await {
                Ok((at, list)) => {
                    if let Some(h) = self.home_from(http, &at, &list).await? {
                        return Ok(h);
                    }
                }
                Err(e @ (DavError::Refused(_) | DavError::Forbidden(_))) => return Err(e),
                Err(e) if why.is_none() => why = Some(e),
                Err(_) => {}
            }
        }
        Err(why.unwrap_or_else(|| {
            DavError::Other(format!(
                "{} has no CalDAV calendars at that address",
                self.host()
            ))
        }))
    }

    /// The home a Depth 0 answer at `at` leads to: its `calendar-home-set`; else its principal's;
    /// else, when it is a calendar itself, the collection it is in.
    async fn home_from(
        &self,
        http: &dyn Http,
        at: &Url,
        list: &[Response],
    ) -> Result<Option<Url>, DavError> {
        if let Some(h) = list.iter().find_map(|r| r.props.home.as_deref()) {
            return self.href(at, h).map(Some);
        }
        if let Some(p) = list.iter().find_map(|r| r.props.principal.as_deref()) {
            let principal = self.href(at, p)?;
            let (pat, plist) = self.propfind(http, &principal, "0").await?;
            if let Some(h) = plist.iter().find_map(|r| r.props.home.as_deref()) {
                return self.href(&pat, h).map(Some);
            }
            return Err(DavError::Other(format!(
                "{} did not say where the calendars are",
                host_of(&pat)
            )));
        }
        if list.iter().any(|r| r.props.is_calendar) {
            return at.join("..").map(Some).map_err(|_| {
                DavError::Other(format!(
                    "{} answered with an address that is not one",
                    host_of(at)
                ))
            });
        }
        Ok(None)
    }

    /// One calendar's events from `start` to `end` (UTC) as one VCALENDAR, its answer at most
    /// `max_bytes`. Parsing the answer and putting it together run on a blocking thread.
    pub async fn read(
        &self,
        http: &dyn Http,
        calendar: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        max_bytes: usize,
    ) -> Result<String, DavError> {
        let url = Url::parse(calendar)
            .map_err(|_| DavError::Other("the calendar's saved address cannot be used".into()))?;
        let body = report_body(start, end);
        let (at, text) = self
            .send(http, "REPORT", &url, "1", &body, max_bytes)
            .await?;
        let host = host_of(&at);
        reading(move || {
            let list = multistatus(&text).map_err(|e| format!("{host} answered with {e}"))?;
            let parts: Vec<&str> = list
                .iter()
                .filter_map(|r| r.props.calendar_data.as_deref())
                .collect();
            Ok(merge(&parts))
        })
        .await?
        .map_err(DavError::Other)
    }
}

/// Read an answer on a blocking thread, one at a time in the whole hub: what the largest one
/// costs in memory is then the most all of a round's calendars cost together.
async fn reading<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, DavError> {
    static ONE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let stopped = || DavError::Other("reading the answer stopped".into());
    let one = ONE.acquire().await.map_err(|_| stopped())?;
    // Held by the thread: a caller that gives up waiting does not let a second one start.
    let work = move || {
        let _one = one;
        f()
    };
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| stopped())
}

/// A calendar found on an account.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub url: Url,
    pub name: String,
    pub colour: Option<MarkerColour>,
    pub host: String,
}

fn last_segment(u: &Url) -> String {
    let seg = u
        .path_segments()
        .and_then(|mut s| s.rfind(|p| !p.is_empty()))
        .unwrap_or("Calendar");
    percent_decode(seg)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (
            b.get(i),
            b.get(i + 1).copied().and_then(hex),
            b.get(i + 2).copied().and_then(hex),
        ) {
            (Some(b'%'), Some(h), Some(l)) => {
                out.push(u8::try_from(h * 16 + l).unwrap_or(b'?'));
                i += 3;
            }
            (Some(c), _, _) => {
                out.push(*c);
                i += 1;
            }
            (None, _, _) => break,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The day colours of the screen's markers (`vesper-core/src/palette.rs`), for the nearest match.
const MARKER_RGB: [(MarkerColour, [i32; 3]); 8] = [
    (MarkerColour::Blue, [0x4C, 0x8D, 0xFF]),
    (MarkerColour::Orange, [0xFF, 0x8A, 0x1F]),
    (MarkerColour::Green, [0x1F, 0xC4, 0x6A]),
    (MarkerColour::Pink, [0xFF, 0x6F, 0xB0]),
    (MarkerColour::Yellow, [0xFF, 0xD8, 0x1A]),
    (MarkerColour::Purple, [0xA9, 0x7B, 0xFF]),
    (MarkerColour::Teal, [0x1F, 0xC9, 0xC0]),
    (MarkerColour::Red, [0xFF, 0x4A, 0x4A]),
];

/// The marker colour nearest a calendar's `#RRGGBB` or `#RRGGBBAA`; `None` for anything else.
pub fn nearest_colour(s: &str) -> Option<MarkerColour> {
    let h = s.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| {
        h.get(i..i + 2)
            .and_then(|x| i32::from_str_radix(x, 16).ok())
    };
    let rgb = [byte(0)?, byte(2)?, byte(4)?];
    MARKER_RGB
        .iter()
        .min_by_key(|(_, m)| {
            m.iter()
                .zip(rgb)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<i32>()
        })
        .map(|(c, _)| *c)
}

const PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/">
  <d:prop>
    <d:current-user-principal/>
    <c:calendar-home-set/>
    <d:resourcetype/>
    <d:displayname/>
    <a:calendar-color/>
    <c:supported-calendar-component-set/>
  </d:prop>
</d:propfind>
"#;

/// A UTC time as CalDAV writes it.
fn utc(t: DateTime<Utc>) -> String {
    t.format("%Y%m%dT%H%M%SZ").to_string()
}

fn report_body(start: DateTime<Utc>, end: DateTime<Utc>) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop><c:calendar-data/></d:prop>
  <c:filter>
    <c:comp-filter name="VCALENDAR">
      <c:comp-filter name="VEVENT">
        <c:time-range start="{}" end="{}"/>
      </c:comp-filter>
    </c:comp-filter>
  </c:filter>
</c:calendar-query>
"#,
        utc(start),
        utc(end)
    )
}

/// What one `response` of a multistatus says, from its 200 propstats.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Props {
    pub principal: Option<String>,
    pub home: Option<String>,
    pub is_calendar: bool,
    pub display: Option<String>,
    pub colour: Option<String>,
    /// `None` when the server does not say (then every kind is allowed, RFC 4791 5.2.3).
    pub components: Option<Vec<String>>,
    pub calendar_data: Option<String>,
}

impl Props {
    fn has_events(&self) -> bool {
        self.components
            .as_ref()
            .is_none_or(|c| c.iter().any(|n| n.eq_ignore_ascii_case("VEVENT")))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Response {
    pub href: String,
    pub props: Props,
}

fn is(n: &roxmltree::Node, ns: &str, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(ns)
}

fn child<'a, 'i>(
    n: &roxmltree::Node<'a, 'i>,
    ns: &str,
    name: &str,
) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| is(c, ns, name))
}

fn text(n: &roxmltree::Node) -> String {
    n.descendants()
        .filter(|d| d.is_text())
        .filter_map(|d| d.text())
        .collect::<String>()
}

/// What one answer's XML may hold. A real one stays well inside: elements nest about eight deep,
/// carry one or two attributes, and a server declares a dozen namespaces, on the root or again on
/// each element; the densest answer of [`crate::widgets::calendar::MAX_FEED_BYTES`] has some
/// 12,000 events and 260,000 nodes. Past a limit the answer is refused: the parser copies the
/// namespaces in scope for every element that declares one, so a new one at each level of 1 MB
/// took gigabytes (`tests/xml_memory.rs` measures the worst answers within the limits).
const XML_NODES: u32 = 400_000;
const XML_RESPONSES: usize = 20_000;
const XML_DEPTH: usize = 32;
/// Attributes on one element, namespace declarations among them.
const XML_ATTRIBUTES_EACH: usize = 64;
/// The same over the whole answer.
const XML_ATTRIBUTES: usize = 100_000;
/// Namespaces declared on an element and on those around it.
const XML_NAMESPACES_IN_SCOPE: usize = 32;

/// What an answer past one of them says.
const XML_TOO_MUCH: &str = "more XML than the hub reads";

/// Whether `xml` is within the limits the parser has no option for, in one pass over its tags and
/// without keeping any of it. Only what the parser would read matters: what is not well-formed,
/// the parser refuses when it gets there.
fn within_limits(xml: &str) -> bool {
    let mut rest = xml;
    // The namespaces declared on each element still open.
    let mut open: Vec<usize> = Vec::with_capacity(XML_DEPTH);
    let (mut in_scope, mut attributes) = (0usize, 0usize);
    while let Some(i) = rest.find('<') {
        rest = rest.get(i + 1..).unwrap_or_default();
        // What is not an element: passed over whole.
        let other = [("!--", "-->"), ("![CDATA[", "]]>"), ("?", "?>")];
        if let Some((start, end)) = other.iter().find(|(start, _)| rest.starts_with(start)) {
            let body = rest.get(start.len()..).unwrap_or_default();
            match body.find(end) {
                Some(i) => rest = body.get(i + end.len()..).unwrap_or_default(),
                None => return true,
            }
            continue;
        }
        if rest.starts_with('/') {
            in_scope = in_scope.saturating_sub(open.pop().unwrap_or(0));
            continue;
        }
        // A start tag, to its `>` outside quotes.
        let (mut quote, mut mine, mut declared, mut end) = (None, 0usize, 0usize, None);
        let bytes = rest.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            match (quote, b) {
                (Some(q), _) if b == q => quote = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quote = Some(b),
                (None, b'=') => {
                    mine += 1;
                    let name = bytes.get(..i).unwrap_or_default().trim_ascii_end();
                    let from = name
                        .iter()
                        .rposition(|c| c.is_ascii_whitespace() || matches!(c, b'"' | b'\''))
                        .map_or(0, |at| at + 1);
                    if name.get(from..).is_some_and(|n| n.starts_with(b"xmlns")) {
                        declared += 1;
                    }
                }
                (None, b'>') => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
            if mine > XML_ATTRIBUTES_EACH {
                return false;
            }
        }
        let Some(end) = end else { return true };
        let closed = bytes.get(..end).is_some_and(|t| t.ends_with(b"/"));
        rest = rest.get(end + 1..).unwrap_or_default();
        attributes += mine;
        in_scope += declared;
        if attributes > XML_ATTRIBUTES
            || in_scope > XML_NAMESPACES_IN_SCOPE
            || open.len() >= XML_DEPTH
        {
            return false;
        }
        if closed {
            in_scope -= declared;
        } else {
            open.push(declared);
        }
    }
    true
}

/// A WebDAV multistatus, read namespace-aware (any prefixes), with no DTD allowed (so no
/// entities of any kind) and within the limits above.
pub fn multistatus(xml: &str) -> Result<Vec<Response>, String> {
    if !within_limits(xml) {
        return Err(XML_TOO_MUCH.into());
    }
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: XML_NODES,
            ..roxmltree::ParsingOptions::default()
        },
    )
    .map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => XML_TOO_MUCH.to_owned(),
        _ => "something that is not WebDAV XML".to_owned(),
    })?;
    let root = doc.root_element();
    if !is(&root, DAV, "multistatus") {
        return Err("something that is not a WebDAV multistatus".into());
    }
    let mut out = Vec::new();
    for r in root.children().filter(|c| is(c, DAV, "response")) {
        if out.len() == XML_RESPONSES {
            return Err(XML_TOO_MUCH.into());
        }
        let href = child(&r, DAV, "href").map(|h| text(&h)).unwrap_or_default();
        let mut p = Props::default();
        for ps in r.children().filter(|c| is(c, DAV, "propstat")) {
            let ok = child(&ps, DAV, "status").is_some_and(|s| {
                let t = text(&s);
                t.split_whitespace()
                    .nth(1)
                    .is_some_and(|c| c.starts_with('2'))
            });
            let Some(prop) = child(&ps, DAV, "prop").filter(|_| ok) else {
                continue;
            };
            for v in prop.children().filter(roxmltree::Node::is_element) {
                let href_in = || child(&v, DAV, "href").map(|h| text(&h).trim().to_owned());
                if is(&v, DAV, "current-user-principal") {
                    p.principal = href_in();
                } else if is(&v, CALDAV, "calendar-home-set") {
                    p.home = href_in();
                } else if is(&v, DAV, "resourcetype") {
                    p.is_calendar = child(&v, CALDAV, "calendar").is_some();
                } else if is(&v, DAV, "displayname") {
                    p.display = Some(text(&v));
                } else if is(&v, APPLE, "calendar-color") {
                    p.colour = Some(text(&v).trim().to_owned());
                } else if is(&v, CALDAV, "supported-calendar-component-set") {
                    p.components = Some(
                        v.children()
                            .filter(|c| is(c, CALDAV, "comp"))
                            .filter_map(|c| c.attribute("name").map(str::to_owned))
                            .collect(),
                    );
                } else if is(&v, CALDAV, "calendar-data") {
                    p.calendar_data = Some(text(&v));
                }
            }
        }
        out.push(Response { href, props: p });
    }
    Ok(out)
}

/// The VCALENDARs of a REPORT as one: every component once, and each VTIMEZONE once per TZID.
/// A part that is not an iCalendar is passed over.
pub fn merge(parts: &[&str]) -> String {
    let mut seen_zones: std::collections::HashSet<String> = std::collections::HashSet::new();
    let (mut zones, mut rest) = (String::new(), String::new());
    let mut block = String::new();
    for part in parts {
        let Ok(lines) = crate::ics::unfold(part) else {
            continue;
        };
        let mut depth = 0usize;
        let mut block_kind = String::new();
        let mut tzid: Option<String> = None;
        block.clear();
        for line in lines {
            let line = line.trim_end();
            let upper = line.to_ascii_uppercase();
            if let Some(kind) = upper.strip_prefix("BEGIN:") {
                depth += 1;
                if depth == 2 {
                    block.clear();
                    block_kind = kind.to_owned();
                    tzid = None;
                }
            }
            if depth >= 2 {
                block.push_str(line);
                block.push_str("\r\n");
                if depth == 2 && block_kind == "VTIMEZONE" && upper.starts_with("TZID") {
                    tzid = line.split_once(':').map(|(_, v)| v.trim().to_owned());
                }
            }
            if upper.starts_with("END:") {
                if depth == 2 {
                    if block_kind != "VTIMEZONE" {
                        rest.push_str(&block);
                    } else if seen_zones.insert(tzid.clone().unwrap_or_else(|| block.clone())) {
                        zones.push_str(&block);
                    }
                    block.clear();
                }
                depth = depth.saturating_sub(1);
            }
        }
    }
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Vesper//CalDAV read//EN\r\n{zones}{rest}END:VCALENDAR\r\n"
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::http::{BoxFut, DavResponse, HttpResponse};
    use std::sync::{Arc, Mutex};

    /// One request a stand-in server saw: method, URL, Depth, whether it carried credentials.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Seen {
        pub method: String,
        pub url: String,
        pub depth: String,
        pub auth: Option<String>,
        pub body: String,
    }

    type Handler = dyn Fn(&Seen) -> (u16, String, Option<String>) + Send + Sync;

    /// A stand-in CalDAV server in process: answers by method and URL, records every request.
    #[derive(Clone)]
    pub struct StandIn {
        pub seen: Arc<Mutex<Vec<Seen>>>,
        handler: Arc<Handler>,
    }

    impl StandIn {
        pub fn new(
            f: impl Fn(&Seen) -> (u16, String, Option<String>) + Send + Sync + 'static,
        ) -> Self {
            Self {
                seen: Arc::default(),
                handler: Arc::new(f),
            }
        }
        pub fn urls(&self) -> Vec<String> {
            self.seen
                .lock()
                .unwrap()
                .iter()
                .map(|s| s.url.clone())
                .collect()
        }
    }

    impl Http for StandIn {
        fn get<'a>(&'a self, _url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
            Box::pin(async { Err("no GET here".to_owned()) })
        }
        fn dav<'a>(&'a self, req: DavRequest<'a>) -> BoxFut<'a, Result<DavResponse, String>> {
            let h = |n: &str| {
                req.headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(n))
                    .map(|(_, v)| (*v).to_owned())
            };
            let seen = Seen {
                method: req.method.to_owned(),
                url: req.url.to_owned(),
                depth: h("depth").unwrap_or_default(),
                auth: h("authorization"),
                body: req.body.to_owned(),
            };
            self.seen.lock().unwrap().push(seen.clone());
            let (status, body, location) = (self.handler)(&seen);
            let max = req.max_bytes;
            Box::pin(async move {
                if body.len() > max {
                    return Err(crate::http::too_big(max));
                }
                Ok(DavResponse {
                    status,
                    body: body.into_bytes(),
                    location,
                })
            })
        }
    }

    pub fn ms(responses: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><D:multistatus xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:A="http://apple.com/ns/ical/">{responses}</D:multistatus>"#
        )
    }

    pub fn ok(href: &str, props: &str) -> String {
        format!("<D:response><D:href>{href}</D:href><D:propstat><D:prop>{props}</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>")
    }

    pub const PASSWORD: &str = "pw-for-tests-only-7f3a";

    fn account(provider: Provider, server: &str) -> Account {
        Account::new(
            provider,
            server,
            "someone@example.com",
            Hidden::new(PASSWORD),
        )
        .unwrap()
    }

    /// A server like Radicale at https://caldav.example.com: principal at /user/, home /user/,
    /// three collections: Family (events), Chores (tasks only), Work (no component set).
    pub fn plain_server(s: &Seen) -> (u16, String, Option<String>) {
        let path = Url::parse(&s.url).unwrap().path().to_owned();
        match (s.method.as_str(), path.as_str(), s.depth.as_str()) {
            ("PROPFIND", "/", "0") => (
                207,
                ms(&ok("/", "<D:current-user-principal><D:href>/user/</D:href></D:current-user-principal><D:resourcetype><D:collection/></D:resourcetype>")),
                None,
            ),
            ("PROPFIND", "/user/", "0") => (
                207,
                ms(&ok("/user/", "<C:calendar-home-set><D:href>/user/</D:href></C:calendar-home-set>")),
                None,
            ),
            ("PROPFIND", "/user/", "1") => (
                207,
                ms(&[
                    ok("/user/", "<D:resourcetype><D:collection/></D:resourcetype>"),
                    ok("/user/family/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype><D:displayname>Family</D:displayname><A:calendar-color>#FF2968FF</A:calendar-color><C:supported-calendar-component-set><C:comp name=\"VEVENT\"/></C:supported-calendar-component-set>"),
                    ok("/user/chores/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype><D:displayname>Chores</D:displayname><C:supported-calendar-component-set><C:comp name=\"VTODO\"/></C:supported-calendar-component-set>"),
                    ok("/user/work%20team/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>"),
                ]
                .concat()),
                None,
            ),
            _ => (404, String::new(), None),
        }
    }

    #[tokio::test]
    async fn finds_the_principal_the_home_and_the_calendars_with_events() {
        let srv = StandIn::new(plain_server);
        let a = account(Provider::Caldav, "https://caldav.example.com");
        let found = a.discover(&srv).await.unwrap();
        let got: Vec<(&str, &str, Option<MarkerColour>)> = found
            .iter()
            .map(|f| (f.name.as_str(), f.url.as_str(), f.colour))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "Family",
                    "https://caldav.example.com/user/family/",
                    Some(MarkerColour::Red)
                ),
                // No display name: its last segment, decoded. No component set: events allowed.
                (
                    "work team",
                    "https://caldav.example.com/user/work%20team/",
                    None
                ),
            ]
        );
        let seen = srv.seen.lock().unwrap().clone();
        assert_eq!(
            seen.iter()
                .map(|s| (s.method.as_str(), s.depth.as_str()))
                .collect::<Vec<_>>(),
            [("PROPFIND", "0"), ("PROPFIND", "0"), ("PROPFIND", "1")]
        );
        let basic = format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD
                .encode(format!("someone@example.com:{PASSWORD}"))
        );
        assert!(seen
            .iter()
            .all(|s| s.auth.as_deref() == Some(basic.as_str())));
    }

    #[tokio::test]
    async fn namespaces_are_read_by_uri_whatever_the_prefix() {
        let srv = StandIn::new(|s| {
            let path = Url::parse(&s.url).unwrap().path().to_owned();
            let body = match (path.as_str(), s.depth.as_str()) {
                ("/", "0") => r#"<x:multistatus xmlns:x="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav"><x:response><x:href>/</x:href><x:propstat><x:prop><cal:calendar-home-set><x:href>/home/</x:href></cal:calendar-home-set></x:prop><x:status>HTTP/1.1 200 OK</x:status></x:propstat></x:response></x:multistatus>"#.to_owned(),
                ("/home/", "1") => r#"<multistatus xmlns="DAV:"><response><href>/home/</href><propstat><prop><resourcetype><collection/></resourcetype></prop><status>HTTP/1.1 200 OK</status></propstat></response><response><href>/home/a/</href><propstat><prop><resourcetype><collection/><q:calendar xmlns:q="urn:ietf:params:xml:ns:caldav"/></resourcetype><displayname>School</displayname><z:calendar-color xmlns:z="http://apple.com/ns/ical/">#1BADF8</z:calendar-color></prop><status>HTTP/1.1 200 OK</status></propstat><propstat><prop><q:supported-calendar-component-set xmlns:q="urn:ietf:params:xml:ns:caldav"/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response><response><href>/home/b/</href><propstat><prop><resourcetype><collection/><calendar/></resourcetype><displayname>Not CalDAV</displayname></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#.to_owned(),
                _ => return (404, String::new(), None),
            };
            (207, body, None)
        });
        let found = account(Provider::Caldav, "https://caldav.example.com/")
            .discover(&srv)
            .await
            .unwrap();
        // `calendar` in the DAV: namespace is not CalDAV's calendar.
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.as_str(), found[0].colour),
            ("School", Some(MarkerColour::Blue))
        );
    }

    #[test]
    fn a_document_with_a_dtd_or_entities_is_refused() {
        let xml = r#"<?xml version="1.0"?><!DOCTYPE m [<!ENTITY x SYSTEM "file:///etc/passwd">]><D:multistatus xmlns:D="DAV:"><D:response><D:href>&x;</D:href></D:response></D:multistatus>"#;
        assert!(multistatus(xml).is_err());
        assert!(multistatus("<html><body>Sign in</body></html>").is_err());
        assert!(multistatus("not xml").is_err());
    }

    /// iCloud as the sources describe it: the principal on caldav.icloud.com, the home on a
    /// partition host.
    fn icloud_like(home_host: &'static str) -> StandIn {
        StandIn::new(move |s| {
            let u = Url::parse(&s.url).unwrap();
            match (u.host_str().unwrap_or(""), u.path(), s.depth.as_str()) {
                ("caldav.icloud.com", "/", "0") => (207, ms(&ok("/", "<D:current-user-principal><D:href>/1234567/principal/</D:href></D:current-user-principal>")), None),
                ("caldav.icloud.com", "/1234567/principal/", "0") => (
                    207,
                    ms(&ok("/1234567/principal/", &format!("<C:calendar-home-set><D:href>https://{home_host}:443/1234567/calendars/</D:href></C:calendar-home-set>"))),
                    None,
                ),
                (_, "/1234567/calendars/", "1") => (
                    207,
                    ms(&ok("/1234567/calendars/home/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype><D:displayname>Home</D:displayname><A:calendar-color>#34AADC</A:calendar-color>")),
                    None,
                ),
                _ => (404, String::new(), None),
            }
        })
    }

    #[tokio::test]
    async fn a_partition_host_is_allowed_for_icloud_and_refused_for_any_other_server() {
        let srv = icloud_like("p12-caldav.icloud.com");
        let found = account(Provider::Icloud, "ignored for iCloud")
            .discover(&srv)
            .await
            .unwrap();
        assert_eq!(
            found[0].url.as_str(),
            "https://p12-caldav.icloud.com/1234567/calendars/home/"
        );
        assert_eq!(found[0].host, "p12-caldav.icloud.com");
        // The same answers from a server entered as "Other server": the home on another host is
        // an error naming that host, and nothing is sent there.
        let srv = icloud_like("p12-caldav.icloud.com");
        let e = account(Provider::Caldav, "https://caldav.icloud.com")
            .discover(&srv)
            .await
            .unwrap_err();
        assert_eq!(
            e,
            DavError::Other("the server pointed to another host, p12-caldav.icloud.com; Vesper signs in to caldav.icloud.com only".into())
        );
        assert!(srv
            .urls()
            .iter()
            .all(|u| u.starts_with("https://caldav.icloud.com/")));
        // Even for iCloud, a host outside icloud.com is refused.
        let srv = icloud_like("calendar.example.com");
        let e = account(Provider::Icloud, "")
            .discover(&srv)
            .await
            .unwrap_err();
        assert!(e.message().contains("calendar.example.com"), "{e}");
        assert!(srv.urls().iter().all(|u| !u.contains("example.com")));
        assert!(!e.message().contains(PASSWORD) && !e.message().contains("someone"));
    }

    #[tokio::test]
    async fn a_redirect_to_another_host_is_refused_and_one_to_the_same_host_followed() {
        let srv = StandIn::new(|s| {
            let u = Url::parse(&s.url).unwrap();
            match (u.host_str().unwrap_or(""), u.path()) {
                ("caldav.example.com", "/") => (301, String::new(), Some("/dav/".into())),
                ("caldav.example.com", "/dav/") => (
                    302,
                    String::new(),
                    Some("https://elsewhere.example.net/steal/".into()),
                ),
                _ => (500, String::new(), None),
            }
        });
        let e = account(Provider::Caldav, "https://caldav.example.com")
            .discover(&srv)
            .await
            .unwrap_err();
        assert!(e.message().contains("elsewhere.example.net"), "{e}");
        assert!(
            srv.urls().iter().all(|u| !u.contains("elsewhere")),
            "{:?}",
            srv.urls()
        );
        // A loop is cut after three redirects.
        let srv = StandIn::new(|_| (307, String::new(), Some("/again/".into())));
        let e = account(Provider::Caldav, "https://caldav.example.com")
            .discover(&srv)
            .await
            .unwrap_err();
        assert!(e.message().contains("redirected more than 3 times"), "{e}");
    }

    #[tokio::test]
    async fn a_refused_password_says_so_in_plain_words() {
        let srv = StandIn::new(|_| (401, "Unauthorized".into(), None));
        let e = account(Provider::Caldav, "https://caldav.example.com")
            .discover(&srv)
            .await
            .unwrap_err();
        assert_eq!(
            e,
            DavError::Refused("the server did not accept the username or password".into())
        );
        assert_eq!(srv.urls().len(), 1, "no second try with the same password");
        let e = account(Provider::Icloud, "")
            .discover(&srv)
            .await
            .unwrap_err();
        assert_eq!(
            e.message(),
            "Apple did not accept the Apple ID or app-specific password"
        );
    }

    #[tokio::test]
    async fn an_answer_over_a_megabyte_is_refused() {
        let big = ms(&ok(
            "/",
            &format!(
                "<D:displayname>{}</D:displayname>",
                "x".repeat(DISCOVERY_MAX_BYTES)
            ),
        ));
        let srv = StandIn::new(move |_| (207, big.clone(), None));
        let e = account(Provider::Caldav, "https://caldav.example.com")
            .discover(&srv)
            .await
            .unwrap_err();
        assert_eq!(e.message(), "the response is larger than 1 MB");
    }

    #[tokio::test]
    async fn well_known_is_tried_when_the_address_says_nothing() {
        let srv = StandIn::new(|s| {
            let u = Url::parse(&s.url).unwrap();
            match (u.path(), s.depth.as_str()) {
                ("/", "0") => (405, String::new(), None),
                ("/.well-known/caldav", "0") => (301, String::new(), Some("/dav/".into())),
                ("/dav/", "0") => (207, ms(&ok("/dav/", "<D:current-user-principal><D:href>/dav/u/</D:href></D:current-user-principal>")), None),
                ("/dav/u/", "0") => (207, ms(&ok("/dav/u/", "<C:calendar-home-set><D:href>/dav/u/cals/</D:href></C:calendar-home-set>")), None),
                ("/dav/u/cals/", "1") => (207, ms(&ok("/dav/u/cals/x/", "<D:resourcetype><C:calendar/></D:resourcetype><D:displayname>Club</D:displayname>")), None),
                _ => (404, String::new(), None),
            }
        });
        let found = account(Provider::Caldav, "https://caldav.example.com")
            .discover(&srv)
            .await
            .unwrap();
        assert_eq!(found[0].name, "Club");
    }

    #[test]
    fn server_addresses_https_or_a_private_ip_and_nothing_else() {
        for ok in [
            "https://caldav.example.com",
            "https://caldav.example.com:8443/dav/",
            "http://192.168.1.20:5232/",
            "http://127.0.0.1:5232",
            "http://[::1]:5232/",
            "http://10.0.0.5/",
        ] {
            assert!(parse_server(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://caldav.example.com",
            "http://8.8.8.8/",
            "ftp://caldav.example.com",
            "https://user:pass@caldav.example.com",
            "caldav.example.com",
            "",
        ] {
            assert!(
                matches!(parse_server(bad), Err(DavError::Server(_))),
                "{bad}"
            );
        }
        assert!(parse_server(&format!(
            "https://caldav.example.com/{}",
            "a".repeat(MAX_URL)
        ))
        .is_err());
    }

    #[test]
    fn colours_map_to_the_nearest_marker() {
        assert_eq!(nearest_colour("#FF2968"), Some(MarkerColour::Red));
        assert_eq!(nearest_colour("#1BADF8FF"), Some(MarkerColour::Blue));
        assert_eq!(nearest_colour("#63DA38"), Some(MarkerColour::Green));
        assert_eq!(nearest_colour("#CC73E1"), Some(MarkerColour::Purple));
        assert_eq!(nearest_colour("#FFCC00"), Some(MarkerColour::Yellow));
        assert_eq!(nearest_colour("blue"), None);
        assert_eq!(nearest_colour("#12345"), None);
        assert_eq!(nearest_colour("#ééé"), None);
    }

    #[test]
    fn report_data_becomes_one_calendar_with_each_zone_once() {
        let zone = "BEGIN:VTIMEZONE\r\nTZID:Europe/London\r\nBEGIN:STANDARD\r\nDTSTART:19701025T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0000\r\nEND:STANDARD\r\nEND:VTIMEZONE";
        let a = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{zone}\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Piano\r\nDTSTART;TZID=Europe/London:20261022T160000\r\nDTEND;TZID=Europe/London:20261022T163000\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let b = format!("BEGIN:VCALENDAR\r\n{zone}\r\nBEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Swim\r\n ming\r\nDTSTART;TZID=Europe/London:20261023T170000\r\nDTEND;TZID=Europe/London:20261023T180000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let merged = merge(&[&a, "not a calendar at all", &b]);
        assert_eq!(merged.matches("BEGIN:VTIMEZONE").count(), 1);
        assert_eq!(merged.matches("BEGIN:VEVENT").count(), 2);
        assert_eq!(merged.matches("BEGIN:VCALENDAR").count(), 1);
        assert!(merged.contains("SUMMARY:Swimming"), "unfolded");
        let cal = crate::ics::read(&merged, chrono_tz::Tz::Europe__London).unwrap();
        assert_eq!(cal.event_count(), 2);
    }

    #[tokio::test]
    async fn a_report_asks_for_the_window_and_reads_every_event() {
        let ev = |uid: &str, sum: &str, at: &str| {
            format!("BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:{uid}\nSUMMARY:{sum}\nDTSTART:{at}\nEND:VEVENT\nEND:VCALENDAR\n")
        };
        let body = ms(&[
            format!("<D:response><D:href>/c/1.ics</D:href><D:propstat><D:prop><C:calendar-data>{}</C:calendar-data></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>", ev("1", "One", "20261022T100000Z")),
            format!("<D:response><D:href>/c/2.ics</D:href><D:propstat><D:prop><C:calendar-data><![CDATA[{}]]></C:calendar-data></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>", ev("2", "Two &amp; more", "20261023T100000Z")),
        ].concat());
        let srv = StandIn::new(move |s| {
            assert_eq!((s.method.as_str(), s.depth.as_str()), ("REPORT", "1"));
            (207, body.clone(), None)
        });
        let start = DateTime::parse_from_rfc3339("2026-10-20T22:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2026-10-31T22:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let text = account(Provider::Caldav, "https://caldav.example.com")
            .read(&srv, "https://caldav.example.com/c/", start, end, 5_000_000)
            .await
            .unwrap();
        let req = srv.seen.lock().unwrap()[0].body.clone();
        assert!(
            req.contains(r#"start="20261020T220000Z" end="20261031T220000Z""#),
            "{req}"
        );
        assert!(req.contains(r#"<c:comp-filter name="VEVENT">"#));
        assert!(
            text.contains("SUMMARY:One") && text.contains("SUMMARY:Two &amp; more"),
            "{text}"
        );
        // A calendar saved on another host than the account's is never read with its password.
        let e = account(Provider::Caldav, "https://caldav.example.com")
            .read(&srv, "https://other.example.org/c/", start, end, 5_000_000)
            .await
            .unwrap_err();
        assert!(e.message().contains("other.example.org"));
        assert_eq!(srv.urls().len(), 1);
    }

    #[tokio::test]
    async fn only_a_401_is_the_password_and_a_403_at_the_root_is_not_the_end() {
        // A server that keeps its root to itself and answers at the well-known path.
        let srv = StandIn::new(|s| {
            let path = Url::parse(&s.url).unwrap().path().to_owned();
            match path.as_str() {
                "/" => (403, "Forbidden".into(), None),
                "/.well-known/caldav" => (301, String::new(), Some("/user/".into())),
                _ => plain_server(s),
            }
        });
        let a = account(Provider::Caldav, "https://caldav.example.com");
        let found = a.discover(&srv).await.unwrap();
        assert_eq!(found.len(), 2, "{found:?}");

        // Refused everywhere: the request, not the password.
        let srv = StandIn::new(|_| (403, "Forbidden".into(), None));
        assert_eq!(
            a.discover(&srv).await.unwrap_err(),
            DavError::Forbidden("caldav.example.com refused the request (403)".into())
        );
        // Only at the well-known path, the root saying nothing: still the refusal.
        let srv = StandIn::new(|s| match s.url.contains("well-known") {
            true => (403, String::new(), None),
            false => (404, String::new(), None),
        });
        assert_eq!(
            a.discover(&srv).await.unwrap_err().message(),
            "caldav.example.com refused the request (403)"
        );
        // Apple's words are for a sign-in Apple refused.
        let icloud = account(Provider::Icloud, "");
        let srv = StandIn::new(|_| (403, String::new(), None));
        assert_eq!(
            icloud.discover(&srv).await.unwrap_err(),
            DavError::Forbidden("caldav.icloud.com refused the request (403)".into())
        );
        let srv = StandIn::new(|_| (401, String::new(), None));
        assert_eq!(
            icloud.discover(&srv).await.unwrap_err(),
            DavError::Refused(Provider::Icloud.refused().into())
        );
    }

    #[tokio::test]
    async fn a_redirect_to_the_same_host_without_https_or_on_another_port_says_which() {
        let to = |location: &'static str| {
            StandIn::new(move |_| (302, String::new(), Some(location.to_owned())))
        };
        let a = account(Provider::Caldav, "https://caldav.example.com");
        for (location, says) in [
            (
                "http://caldav.example.com/dav/",
                "caldav.example.com pointed to an address without https; Vesper sends the password over https only",
            ),
            (
                "https://caldav.example.com:8443/dav/",
                "caldav.example.com pointed to another port, 8443; Vesper signs in to port 443 only",
            ),
            (
                "http://elsewhere.example.com/dav/",
                "the server pointed to another host, elsewhere.example.com; Vesper signs in to caldav.example.com only",
            ),
        ] {
            let srv = to(location);
            assert_eq!(
                a.discover(&srv).await.unwrap_err(),
                DavError::Other(says.into())
            );
            assert!(
                srv.urls()
                    .iter()
                    .all(|u| u.starts_with("https://caldav.example.com/")),
                "nothing sent there: {:?}",
                srv.urls()
            );
        }
    }

    #[tokio::test]
    async fn a_calendar_on_another_host_is_left_out_and_the_rest_are_found() {
        let list = |calendars: &'static [&'static str]| {
            StandIn::new(move |s| {
                if s.depth != "1" {
                    return plain_server(s);
                }
                let one = |h: &&str| {
                    ok(
                        h,
                        "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>",
                    )
                };
                let all: String = calendars.iter().map(one).collect();
                (207, ms(&all), None)
            })
        };
        let a = account(Provider::Caldav, "https://caldav.example.com");
        let srv = list(&[
            "https://shared.example.com/holidays/",
            "/user/family/",
            "/user/work/",
        ]);
        let found = a.discover(&srv).await.unwrap();
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["family", "work"]);
        assert!(srv.urls().iter().all(|u| !u.contains("shared")));
        // None of them here: why, as before.
        let srv = list(&["https://shared.example.com/holidays/"]);
        assert_eq!(
            a.discover(&srv).await.unwrap_err().message(),
            "the server pointed to another host, shared.example.com; Vesper signs in to caldav.example.com only"
        );
    }

    #[test]
    fn the_limits_on_xml_fit_real_answers_and_count_only_what_the_parser_reads() {
        // A server that names the namespace again on every element, as iCloud does.
        let one = "<response xmlns=\"DAV:\"><href xmlns=\"DAV:\">/1/a.ics</href><propstat xmlns=\"DAV:\"><prop xmlns=\"DAV:\"><getetag xmlns=\"DAV:\">1</getetag><calendar-data xmlns=\"urn:ietf:params:xml:ns:caldav\"><![CDATA[BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n]]></calendar-data></prop><status xmlns=\"DAV:\">HTTP/1.1 200 OK</status></propstat></response>";
        let many = format!(
            "<?xml version='1.0'?><multistatus xmlns='DAV:'>{}</multistatus>",
            one.repeat(12_000)
        );
        assert_eq!(multistatus(&many).unwrap().len(), 12_000);

        // Markup inside text is text: an event whose description is a web page.
        let page = "<html xmlns:o='urn:o'><a href='x'>".repeat(200_000 / 34);
        for text in [format!("<![CDATA[{page}]]>"), format!("<!--{page}-->")] {
            let xml = ms(&format!(
                "<D:response><D:href>/a</D:href></D:response>{text}"
            ));
            assert_eq!(multistatus(&xml).unwrap().len(), 1);
        }
        // A `>` or an `=` inside quotes is part of the value.
        let quoted = "<D:response><D:href a=\"1>2 xmlns:b='3' />\">/a</D:href></D:response>";
        assert_eq!(multistatus(&ms(quoted)).unwrap().len(), 1);

        // At each limit, and one past it.
        let deep = |n: usize| ms(&format!("{}{}", "<a>".repeat(n), "</a>".repeat(n)));
        let wide = |n: usize| {
            let a: Vec<String> = (0..n).map(|i| format!(" a{i}=''")).collect();
            ms(&format!("<a{}/>", a.concat()))
        };
        let scope = |n: usize| {
            let a: Vec<String> = (0..n).map(|i| format!(" xmlns:n{i}='u'")).collect();
            ms(&format!("<a{}/>", a.concat()))
        };
        let in_all = |n: usize| ms(&"<a b=''/>".repeat(n));
        // `ms` itself is one element, and declares its namespaces.
        let root = ms("").matches("xmlns").count();
        assert!(multistatus(&deep(XML_DEPTH - 1)).is_ok());
        assert!(multistatus(&wide(XML_ATTRIBUTES_EACH)).is_ok());
        assert!(multistatus(&scope(XML_NAMESPACES_IN_SCOPE - root)).is_ok());
        assert!(multistatus(&in_all(XML_ATTRIBUTES - root)).is_ok());
        for xml in [
            deep(XML_DEPTH),
            wide(XML_ATTRIBUTES_EACH + 1),
            scope(XML_NAMESPACES_IN_SCOPE - root + 1),
            in_all(XML_ATTRIBUTES - root + 1),
            ms(&"<a/>".repeat(400_000)),
            ms(&"<D:response><D:href>/a</D:href></D:response>".repeat(XML_RESPONSES + 1)),
        ] {
            assert_eq!(multistatus(&xml).unwrap_err(), XML_TOO_MUCH);
        }
        // Cut off anywhere: refused by the parser, never a panic.
        for i in 0..quoted.len() {
            assert!(
                multistatus(&format!("<D:multistatus xmlns:D='DAV:'>{}", &quoted[..i])).is_err()
            );
        }
    }
}
