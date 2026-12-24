//! Photos from Immich albums (decision D42), using only what Immich's own OpenAPI document
//! describes. Read from the `v3.4.2` release tag (commit
//! b6b4b80df113656bfa4872cab31c7319e89438a9, 2026-11-18), `open-api/immich-openapi-specs.json`:
//!
//! - every path is under `/api`; the key goes in the `x-api-key` header (`api_key` scheme);
//! - `GET /server/version` (`getServerVersion`, no key needed): `{major, minor, patch}`;
//! - `GET /albums/{id}` (`getAlbumInfo`, permission `album.read`): `assetCount`;
//! - `POST /search/metadata` (`searchAssets`, permission `asset.read`) with
//!   `{filter: {albumIds: {any: [id]}, type: {eq: "IMAGE"}, visibility: {eq: "timeline"}},
//!   size: 1000, cursor}`: `assets.items` (`AssetResponseDto`) and `assets.nextCursor`. `filter`
//!   and `cursor` came in v3.2.0 (the flat `albumIds`/`page` form is deprecated there), so an
//!   older server is refused rather than asked in a way it would read differently;
//! - `GET /assets/{id}/thumbnail?size=preview` (`viewAsset`, permission `asset.view`): the
//!   preview JPEG. Immich makes previews upright already (its media service orients them by
//!   EXIF when it generates them), so the hub does not turn them again (D45).
//!
//! Each item is checked again here: a photo (`type` IMAGE), not trashed, not archived, on the
//! timeline. Nothing here ever puts the key or the server's address in an error.

use crate::http::{Http, Request};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

/// The oldest Immich whose search this reads correctly.
pub const MIN_VERSION: (u64, u64) = (3, 2);
/// Assets asked for a page (the most `searchAssets` gives).
const PAGE: u32 = 1000;
/// The most photos one album may bring (a bound on memory, not a limit anyone should meet).
pub const ALBUM_MAX: usize = 50_000;
/// The largest preview the hub reads.
pub const PREVIEW_MAX_BYTES: usize = 32 * 1024 * 1024;
const JSON_MAX_BYTES: usize = 64 * 1024 * 1024;

pub struct Immich {
    api: String,
    key: String,
    albums: Vec<String>,
    http: Arc<dyn Http>,
}

/// One photo the albums hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: String,
    /// `YYYY-MM-DD`: the local day it was taken (`localDateTime`).
    pub taken: Option<String>,
    /// Changes when the photo does (`updatedAt`), so an edited photo is prepared again.
    pub version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionDto {
    major: u64,
    minor: u64,
    patch: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlbumDto {
    asset_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchDto {
    assets: SearchAssets,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchAssets {
    items: Vec<AssetDto>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetDto {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    is_trashed: bool,
    #[serde(default)]
    is_archived: bool,
    #[serde(default)]
    visibility: Option<String>,
    #[serde(default)]
    local_date_time: Option<String>,
    #[serde(default)]
    updated_at: Option<String>,
}

fn day_of(s: &str) -> Option<String> {
    let d = s.get(..10)?;
    let ok = d.bytes().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    });
    ok.then(|| d.to_owned())
}

/// A refusal in words the owner can act on; never the address or the key.
fn status_words(what: &str, status: u16) -> String {
    match status {
        401 | 403 => format!(
            "Immich refused the API key for {what} (it needs album.read, asset.read and asset.view)"
        ),
        404 => format!("Immich has no {what}"),
        // Not followed: the key would go wherever it points (`Http::send`).
        300..=399 => format!(
            "Immich answered {what} with a redirect (HTTP {status}); set url to the address Immich itself answers on"
        ),
        s => format!("Immich answered {what} with HTTP {s}"),
    }
}

/// Why a preview did not come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetch {
    /// The photo itself: Immich no longer has it (404, 410), or its preview is too big. Not
    /// asked for again.
    Gone(String),
    /// The way to it: Immich unreachable, refusing the key, redirecting, failing. Asked again
    /// later.
    Away(String),
}

/// One page of a search, read on a blocking thread (a thousand assets is a few hundred
/// kilobytes of JSON): the photos to show, and how many items were passed over.
fn read_page(
    body: &[u8],
    what: &str,
) -> Result<(Vec<AssetDto>, u32, usize, Option<String>), String> {
    let page: SearchDto = serde_json::from_slice(body)
        .map_err(|_| format!("Immich's search answer for {what} was not understood"))?;
    let returned = page.assets.items.len();
    let mut passed = 0u32;
    let shown: Vec<AssetDto> = page
        .assets
        .items
        .into_iter()
        .filter(|it| {
            let shown = it.kind == "IMAGE"
                && !it.is_trashed
                && !it.is_archived
                && it.visibility.as_deref().is_none_or(|v| v == "timeline");
            if !shown {
                passed += 1;
            }
            shown
        })
        .collect();
    Ok((shown, passed, returned, page.assets.next_cursor))
}

impl Immich {
    pub fn new(url: &str, key: &str, albums: &[String], http: Arc<dyn Http>) -> Immich {
        Immich {
            api: format!("{}/api", url.trim_end_matches('/')),
            key: key.to_owned(),
            albums: albums.to_vec(),
            http,
        }
    }

    pub fn albums(&self) -> usize {
        self.albums.len()
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        max_bytes: usize,
        keyed: bool,
    ) -> Result<(u16, Vec<u8>), String> {
        let url = format!("{}{path}", self.api);
        let headers = [
            ("x-api-key", self.key.as_str()),
            ("accept", "application/json"),
        ];
        let r = self
            .http
            .send(Request {
                method,
                url: &url,
                headers: if keyed { &headers } else { &headers[1..] },
                json: body,
                max_bytes,
            })
            .await
            .map_err(|e| format!("cannot reach Immich: {}", scrub(&e, &self.key)))?;
        Ok((r.status, r.body))
    }

    /// Every photo in the albums (each once), and how many items were passed over (videos,
    /// trashed, archived, hidden).
    pub async fn list(&self) -> Result<(Vec<Asset>, u32), String> {
        let (s, body) = self
            .call("GET", "/server/version", None, 64 * 1024, false)
            .await?;
        if s != 200 {
            return Err(status_words("its version", s));
        }
        let v: VersionDto = serde_json::from_slice(&body)
            .map_err(|_| "Immich's version answer was not understood".to_owned())?;
        if (v.major, v.minor) < MIN_VERSION {
            return Err(format!(
                "Immich {}.{}.{} is too old: photos need {}.{} or newer",
                v.major, v.minor, v.patch, MIN_VERSION.0, MIN_VERSION.1
            ));
        }
        let mut out: Vec<Asset> = Vec::new();
        // Ids already in `out`: an asset in two albums is listed once.
        let mut ids: HashSet<String> = HashSet::new();
        let mut passed = 0u32;
        for (n, album) in self.albums.iter().enumerate() {
            let what = format!("album {} of {}", n + 1, self.albums.len());
            let (s, body) = self
                .call(
                    "GET",
                    &format!("/albums/{album}"),
                    None,
                    JSON_MAX_BYTES,
                    true,
                )
                .await?;
            if s != 200 {
                return Err(status_words(&what, s));
            }
            let a: AlbumDto = serde_json::from_slice(&body)
                .map_err(|_| format!("Immich's answer for {what} was not understood"))?;
            let mut cursor: Option<String> = None;
            let mut returned = 0u64;
            loop {
                let mut q = json!({
                    "filter": {
                        "albumIds": {"any": [album]},
                        "type": {"eq": "IMAGE"},
                        "visibility": {"eq": "timeline"}
                    },
                    "size": PAGE,
                });
                if let Some(c) = &cursor {
                    q["cursor"] = json!(c);
                }
                let (s, body) = self
                    .call("POST", "/search/metadata", Some(&q), JSON_MAX_BYTES, true)
                    .await?;
                if s != 200 {
                    return Err(status_words(&format!("the search of {what}"), s));
                }
                let w = what.clone();
                let (items, skipped, count, next) =
                    tokio::task::spawn_blocking(move || read_page(&body, &w))
                        .await
                        .map_err(|e| e.to_string())??;
                passed += skipped;
                returned += count as u64;
                // More than the album holds: the server did not read the album filter. Stop
                // before a photo from outside the album could reach a screen.
                if returned > a.asset_count {
                    return Err(format!(
                        "Immich returned more photos than {what} holds; it may be older than {}.{}",
                        MIN_VERSION.0, MIN_VERSION.1
                    ));
                }
                for it in items {
                    if ids.contains(&it.id) {
                        continue;
                    }
                    if out.len() >= ALBUM_MAX * self.albums.len() {
                        break;
                    }
                    ids.insert(it.id.clone());
                    out.push(Asset {
                        taken: it.local_date_time.as_deref().and_then(day_of),
                        version: it.updated_at.unwrap_or_default(),
                        id: it.id,
                    });
                }
                match next.filter(|c| !c.is_empty()) {
                    Some(c) if Some(&c) != cursor.as_ref() => cursor = Some(c),
                    _ => break,
                }
            }
        }
        Ok((out, passed))
    }

    /// The preview JPEG of asset `id`.
    pub async fn preview(&self, id: &str) -> Result<Vec<u8>, Fetch> {
        if !crate::config::is_album_id(id) {
            return Err(Fetch::Gone("not an Immich asset id".into()));
        }
        let (s, body) = self
            .call(
                "GET",
                &format!("/assets/{id}/thumbnail?size=preview"),
                None,
                PREVIEW_MAX_BYTES,
                true,
            )
            .await
            .map_err(|e| {
                if e.ends_with(&crate::http::too_big(PREVIEW_MAX_BYTES)) {
                    Fetch::Gone(e)
                } else {
                    Fetch::Away(e)
                }
            })?;
        match s {
            200 => Ok(body),
            404 | 410 => Err(Fetch::Gone(status_words("that photo", s))),
            s => Err(Fetch::Away(status_words("a photo's preview", s))),
        }
    }
}

/// An error string with the key taken out, should a transport ever echo it.
fn scrub(e: &str, key: &str) -> String {
    if key.is_empty() {
        e.to_owned()
    } else {
        e.replace(key, "[key]")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::http::{BoxFut, BytesResponse, HttpResponse};
    use std::sync::Mutex;

    pub(crate) const ALBUM: &str = "00000000-0000-4000-8000-0000000000a1";
    pub(crate) const KEY: &str = "test-key-not-a-real-one-0123456789";

    /// One recorded call: method, path after `/api`, whether the key came, the body.
    pub(crate) type Seen = (String, String, bool, Option<Value>);

    /// How the fake answers a call: method, path after `/api`, body; status and bytes.
    pub(crate) type Answer =
        Arc<dyn Fn(&str, &str, Option<&Value>) -> (u16, Vec<u8>) + Send + Sync>;

    /// A fake Immich answering from fixtures written to the v3.4.2 schemas.
    #[derive(Clone)]
    pub(crate) struct FakeImmich {
        pub(crate) seen: Arc<Mutex<Vec<Seen>>>,
        pub(crate) answer: Answer,
    }

    impl Http for FakeImmich {
        fn get<'a>(&'a self, _url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
            Box::pin(async { Err("no plain GETs here".to_owned()) })
        }
        fn send<'a>(&'a self, req: Request<'a>) -> BoxFut<'a, Result<BytesResponse, String>> {
            let path = req
                .url
                .strip_prefix("https://immich.example.com/api")
                .unwrap_or(req.url)
                .to_owned();
            let keyed = req
                .headers
                .iter()
                .any(|(k, v)| *k == "x-api-key" && *v == KEY);
            self.seen.lock().unwrap().push((
                req.method.to_owned(),
                path.clone(),
                keyed,
                req.json.cloned(),
            ));
            let (status, body) = (self.answer)(req.method, &path, req.json);
            Box::pin(async move { Ok(BytesResponse { status, body }) })
        }
    }

    pub(crate) fn asset(n: u32, kind: &str, trashed: bool, archived: bool) -> Value {
        json!({
            "id": format!("00000000-0000-4000-8000-{n:012}"),
            "type": kind,
            "isTrashed": trashed,
            "isArchived": archived,
            "visibility": if archived { "archive" } else { "timeline" },
            "localDateTime": "2024-05-12T13:45:00.000Z",
            "fileCreatedAt": "2024-05-12T11:45:00.000Z",
            "updatedAt": "2024-06-01T08:00:00.000Z",
            "width": 4000, "height": 3000,
            "checksum": "c2FtcGxl", "createdAt": "2024-05-12T11:45:00.000Z", "duration": "0:00:00.00000",
            "fileModifiedAt": "2024-05-12T11:45:00.000Z", "hasMetadata": true, "isEdited": false,
            "isFavorite": false, "isOffline": false, "originalFileName": "sample.jpg",
            "originalPath": "/data/sample.jpg", "ownerId": "00000000-0000-4000-8000-00000000000f",
            "thumbhash": null
        })
    }

    /// An album of `items` (two pages when there are more than two), on a v3.4.2 server.
    pub(crate) fn server(version: (u64, u64, u64), count: u64, items: Vec<Value>) -> FakeImmich {
        FakeImmich {
            seen: Arc::default(),
            answer: Arc::new(move |method, path, body| {
                let j = |v: Value| (200, serde_json::to_vec(&v).unwrap());
                match (method, path) {
                    ("GET", "/server/version") => {
                        j(json!({"major": version.0, "minor": version.1, "patch": version.2}))
                    }
                    ("GET", p) if p == format!("/albums/{ALBUM}") => j(json!({
                        "id": ALBUM, "albumName": "Sample", "assetCount": count,
                        "albumThumbnailAssetId": null, "albumUsers": [], "createdAt": "2024-01-01T00:00:00.000Z",
                        "description": "", "hasSharedLink": false, "isActivityEnabled": false,
                        "shared": false, "updatedAt": "2024-01-01T00:00:00.000Z"
                    })),
                    ("GET", p) if p.starts_with("/albums/") => (404, b"{}".to_vec()),
                    ("POST", "/search/metadata") => {
                        let second = body.and_then(|b| b.get("cursor")).is_some();
                        let half = items.len().div_ceil(2).max(1);
                        let (page, next): (Vec<Value>, Value) = if items.len() <= 2 {
                            (items.clone(), Value::Null)
                        } else if second {
                            (items[half..].to_vec(), Value::Null)
                        } else {
                            (items[..half].to_vec(), json!("page-2"))
                        };
                        j(json!({
                            "albums": {"count": 0, "facets": [], "items": [], "total": 0},
                            "assets": {"count": page.len(), "facets": [], "items": page, "nextCursor": next, "total": items.len()}
                        }))
                    }
                    ("GET", p) if p.ends_with("/thumbnail?size=preview") => {
                        (200, crate::photos::picture::tests::halves(64, 36, 1, None))
                    }
                    _ => (404, b"{}".to_vec()),
                }
            }),
        }
    }

    fn immich(f: &FakeImmich) -> Immich {
        Immich::new(
            "https://immich.example.com",
            KEY,
            &[ALBUM.to_owned()],
            Arc::new(f.clone()),
        )
    }

    #[tokio::test]
    async fn lists_the_albums_photos_only_with_the_schemas_calls() {
        let items = vec![
            asset(1, "IMAGE", false, false),
            asset(2, "VIDEO", false, false),
            asset(3, "IMAGE", true, false),
            asset(4, "IMAGE", false, true),
            asset(5, "IMAGE", false, false),
        ];
        let f = server((3, 4, 2), 5, items);
        let (list, passed) = immich(&f).list().await.unwrap();
        assert_eq!(
            list.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            [
                "00000000-0000-4000-8000-000000000001",
                "00000000-0000-4000-8000-000000000005"
            ]
        );
        assert_eq!(passed, 3, "a video, a trashed and an archived photo");
        assert_eq!(list[0].taken.as_deref(), Some("2024-05-12"));
        let seen = f.seen.lock().unwrap().clone();
        let calls: Vec<(&str, &str, bool)> = seen
            .iter()
            .map(|(m, p, k, _)| (m.as_str(), p.as_str(), *k))
            .collect();
        assert_eq!(
            calls,
            [
                ("GET", "/server/version", false),
                ("GET", &*format!("/albums/{ALBUM}"), true),
                ("POST", "/search/metadata", true),
                ("POST", "/search/metadata", true),
            ]
        );
        let body = seen[2].3.clone().unwrap();
        assert_eq!(body["filter"]["albumIds"]["any"], json!([ALBUM]));
        assert_eq!(body["filter"]["type"]["eq"], "IMAGE");
        assert_eq!(body["filter"]["visibility"]["eq"], "timeline");
        assert_eq!(body["size"], 1000);
        assert_eq!(seen[3].3.clone().unwrap()["cursor"], "page-2");
    }

    #[tokio::test]
    async fn an_old_server_or_one_that_ignores_the_album_is_refused() {
        let e = immich(&server((3, 1, 0), 1, vec![asset(1, "IMAGE", false, false)]))
            .list()
            .await
            .unwrap_err();
        assert!(e.contains("too old"), "{e}");
        // The album holds one photo; the search brings two (the filter was not applied).
        let e = immich(&server(
            (3, 4, 2),
            1,
            vec![
                asset(1, "IMAGE", false, false),
                asset(2, "IMAGE", false, false),
            ],
        ))
        .list()
        .await
        .unwrap_err();
        assert!(e.contains("more photos than"), "{e}");
    }

    #[tokio::test]
    async fn refusals_say_what_to_fix_and_never_the_key_or_address() {
        let f = FakeImmich {
            seen: Arc::default(),
            answer: Arc::new(|_, path, _| {
                if path == "/server/version" {
                    (200, br#"{"major":3,"minor":4,"patch":2}"#.to_vec())
                } else {
                    (401, b"{}".to_vec())
                }
            }),
        };
        let e = immich(&f).list().await.unwrap_err();
        assert!(e.contains("album.read, asset.read and asset.view"), "{e}");
        assert!(!e.contains(KEY) && !e.contains("immich.example.com"), "{e}");
        let f = server((3, 4, 2), 0, vec![]);
        let i = Immich::new(
            "https://immich.example.com",
            KEY,
            &["00000000-0000-4000-8000-0000000000ff".to_owned()],
            Arc::new(f),
        );
        let e = i.list().await.unwrap_err();
        assert_eq!(e, "Immich has no album 1 of 1");
        assert_eq!(scrub(&format!("boom {KEY}"), KEY), "boom [key]");
    }

    #[tokio::test]
    async fn a_missing_photo_is_gone_and_a_refusal_or_redirect_is_away() {
        let answer = |status: u16| FakeImmich {
            seen: Arc::default(),
            answer: Arc::new(move |_, _, _| (status, b"{}".to_vec())),
        };
        let id = "00000000-0000-4000-8000-000000000001";
        for (status, gone) in [
            (404, true),
            (410, true),
            (401, false),
            (302, false),
            (503, false),
        ] {
            let got = immich(&answer(status)).preview(id).await.unwrap_err();
            assert_eq!(matches!(got, Fetch::Gone(_)), gone, "{status}: {got:?}");
        }
        let Fetch::Away(e) = immich(&answer(307)).preview(id).await.unwrap_err() else {
            panic!("a redirect is the way, not the photo");
        };
        assert!(e.contains("redirect (HTTP 307)"), "{e}");
    }

    #[tokio::test]
    async fn an_album_of_many_photos_lists_each_once_quickly() {
        // Two albums holding the same 40,000 photos: each listed once, and the listing does
        // not compare every photo with every other (that took over five seconds here; this
        // takes well under one).
        let items: Vec<Value> = (0..40_000)
            .map(|n| {
                json!({
                    "id": format!("00000000-0000-4000-8000-{n:012}"), "type": "IMAGE",
                    "isTrashed": false, "isArchived": false, "visibility": "timeline",
                    "localDateTime": "2024-05-12T13:45:00.000Z",
                    "updatedAt": "2024-06-01T08:00:00.000Z"
                })
            })
            .collect();
        let pages = Arc::new(items);
        let f = FakeImmich {
            seen: Arc::default(),
            answer: Arc::new(move |method, path, body| {
                let j = |v: Value| (200, serde_json::to_vec(&v).unwrap());
                match (method, path) {
                    ("GET", "/server/version") => j(json!({"major": 3, "minor": 4, "patch": 2})),
                    ("GET", p) if p.starts_with("/albums/") => j(json!({"assetCount": 40_000})),
                    ("POST", "/search/metadata") => {
                        let at: usize = body
                            .and_then(|b| b.get("cursor"))
                            .and_then(|c| c.as_str())
                            .and_then(|c| c.parse().ok())
                            .unwrap_or(0);
                        let end = (at + 1000).min(pages.len());
                        let next = (end < pages.len()).then(|| end.to_string());
                        j(json!({"assets": {"items": pages[at..end].to_vec(), "nextCursor": next}}))
                    }
                    _ => (404, b"{}".to_vec()),
                }
            }),
        };
        let other = "00000000-0000-4000-8000-0000000000aa".to_owned();
        let i = Immich::new(
            "https://immich.example.com",
            KEY,
            &[ALBUM.to_owned(), other],
            Arc::new(f),
        );
        let started = std::time::Instant::now();
        let (list, _) = i.list().await.unwrap();
        assert_eq!(list.len(), 40_000);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn a_preview_is_fetched_with_the_key_by_its_id_only() {
        let f = server((3, 4, 2), 0, vec![]);
        let i = immich(&f);
        let b = i
            .preview("00000000-0000-4000-8000-000000000001")
            .await
            .unwrap();
        assert!(crate::photos::picture::sniff(&b).is_some());
        assert!(matches!(
            i.preview("../../server/version").await,
            Err(Fetch::Gone(_))
        ));
        let seen = f.seen.lock().unwrap().clone();
        assert_eq!(
            seen.last().map(|s| (s.1.as_str(), s.2)),
            Some((
                "/assets/00000000-0000-4000-8000-000000000001/thumbnail?size=preview",
                true
            ))
        );
    }
}
