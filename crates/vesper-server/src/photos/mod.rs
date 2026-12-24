//! Photos (decisions D41 to D47, W29 to W33): the hub lists Immich albums and a folder, deals
//! one shuffled order to every screen, prepares each picture at the size a screen's photo field has
//! and keeps it on disk; screens draw what it prepared. Every picture is read and shrunk here, one
//! at a time, so a screen never holds more than the photo it shows and the next one.
//!
//! - `immich`, `folder`: the sources, re-listed every 15 minutes; one failing keeps its last
//!   list (stale in the panel) and never blanks the other.
//! - `deck`: the order (one deck for the hub, no repeats within a cycle).
//! - `picture`, `jpeg`, `exif`: the decoding, cutting, turning and writing.
//! - `cache`: the prepared pictures on disk, at most `cacheMb`.

pub mod cache;
pub mod deck;
pub mod exif;
pub mod folder;
pub mod immich;
pub mod jpeg;
pub mod picture;

use crate::cache::{iso, retry_in, Clock};
use crate::config::PhotosCfg;
use crate::http::Http;
use chrono::{DateTime, Utc};
use deck::{Deck, Visit};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use vesper_core::photo::Photo;
use vesper_types::{PhotoSource, PhotosPayload, WidgetData};

/// How often each source is listed again.
pub const RELIST: Duration = Duration::from_secs(15 * 60);
/// How often the hub looks whether a source is due.
pub const TICK: Duration = Duration::from_secs(60);
/// The way pictures are prepared: a new value prepares every picture again, ignoring the cache.
const PIPELINE: &str = "photos-2";
/// Decoded photos kept for the pictures the hub draws (picture frames, mirrors, previews), in
/// bytes: every picture frame and mirror drawing again finds its photo decoded, whatever its size,
/// unless together they show more than this.
const DECODED_BYTES: usize = 24 * 1024 * 1024;
/// How long a source that could not be reached is passed over: its photos are not dealt, so
/// the other source fills every page meanwhile.
const AWAY: Duration = Duration::from_secs(60);
/// The longest side of a field a picture is prepared for, and the most pixels (a 4K screen's,
/// either way up). A screen with a bigger field gets the picture at this size and scales it.
pub const FIELD_SIDE_MAX: u32 = 3840;
pub const FIELD_PIXELS_MAX: u64 = 3840 * 2160;
/// The smallest side of a field a screen may ask for.
pub const FIELD_SIDE_MIN: u32 = 16;

/// The field a picture is prepared for when a screen asks for `w` by `h`: the same, or past the
/// limits the largest of its shape within them (the screen scales it up to its field). `None`
/// when a side is under [`FIELD_SIDE_MIN`].
pub fn clamp_field(w: u32, h: u32) -> Option<(u32, u32)> {
    if w < FIELD_SIDE_MIN || h < FIELD_SIDE_MIN {
        return None;
    }
    let (wf, hf) = (w as f64, h as f64);
    let k = (FIELD_SIDE_MAX as f64 / wf)
        .min(FIELD_SIDE_MAX as f64 / hf)
        .min((FIELD_PIXELS_MAX as f64 / (wf * hf)).sqrt());
    if k >= 1.0 {
        return Some((w, h));
    }
    // A hair over, so 3840 does not come out 3839 by rounding; checked against the pixels after.
    let side = |v: f64| ((v * k + 1e-6).floor() as u32).clamp(FIELD_SIDE_MIN, FIELD_SIDE_MAX);
    let (mut cw, mut ch) = (side(wf), side(hf));
    while cw as u64 * ch as u64 > FIELD_PIXELS_MAX {
        if cw >= ch {
            cw -= 1;
        } else {
            ch -= 1;
        }
    }
    Some((cw, ch))
}
/// Pictures tried for one visit before it shows "Photo on its way".
const TRIES: usize = 4;

/// A lock, even after a panic elsewhere left it poisoned (the state is still whole: every
/// change to it is made in one step).
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone)]
struct Item {
    taken: Option<String>,
    version: String,
}

struct Source {
    kind: &'static str,
    albums: Option<u32>,
    /// By key (`immich:<id>`, `folder:<path>`). Shared, so a new listing is compared with it
    /// without holding the lock.
    items: Items,
    /// Pictures that could not be prepared (too many pixels, broken, gone from Immich): never
    /// dealt again until the source lists them with another version. Always listed ones.
    bad: HashSet<String>,
    /// Files that could not be read while their folder could: passed over until the next
    /// listing says whether they are there.
    gone: HashSet<String>,
    listed_at: Option<DateTime<Utc>>,
    error: Option<String>,
    /// Left out by the last listing (videos are not counted: they are not pictures).
    skipped: u32,
    tried: Option<Instant>,
    /// Listings failed in a row.
    failures: u32,
    /// Not reached a moment ago: its photos are passed over until then.
    away_until: Option<Instant>,
}

impl Source {
    /// Never listed, or listed `RELIST` ago; sooner when its last listing failed.
    fn due(&self, now: Instant) -> bool {
        let wait = retry_in(RELIST, self.failures).unwrap_or(RELIST);
        self.tried
            .is_none_or(|t| now.saturating_duration_since(t) >= wait)
    }

    fn away(&self, now: Instant) -> bool {
        self.away_until.is_some_and(|t| now < t)
    }
}

struct State {
    sources: Vec<Source>,
    deck: Deck,
    /// Every key the sources hold now.
    all: Vec<String>,
}

/// The source a key is from (the part before its first `:`).
fn kind_of(key: &str) -> &str {
    key.split_once(':').map_or("", |(k, _)| k)
}

/// Whether `key` may be dealt: listed, never refused, its source reachable.
fn dealable(sources: &[Source], key: &str, now: Instant) -> bool {
    let kind = kind_of(key);
    sources.iter().any(|s| {
        s.kind == kind
            && s.items.contains_key(key)
            && !s.bad.contains(key)
            && !s.gone.contains(key)
            && !s.away(now)
    })
}

impl State {
    fn source_mut(&mut self, kind: &str) -> Option<&mut Source> {
        self.sources.iter_mut().find(|s| s.kind == kind)
    }

    fn item(&self, key: &str) -> Option<Item> {
        let kind = kind_of(key);
        self.sources
            .iter()
            .find(|s| s.kind == kind)
            .and_then(|s| s.items.get(key).cloned())
    }
}

/// A picture prepared for a field: the JPEG a screen gets.
#[derive(Debug, Clone)]
pub struct Ready {
    /// The cache's name for it: the same picture at the same size has the same name (an ETag).
    pub name: String,
    pub jpeg: Arc<Vec<u8>>,
    pub taken: Option<String>,
}

enum Failed {
    /// The picture itself: never dealt again.
    Bad(String),
    /// This file could not be read just now: not dealt until its source is listed again.
    Gone(String),
    /// The way to it (Immich down, the folder's share not there): its source is passed over for a while, the next picture
    /// tried.
    Away(String),
}

/// The decoded photos the hub keeps for its own drawing, the most recently used last.
#[derive(Default)]
struct Decoded {
    kept: VecDeque<(String, Photo)>,
    bytes: usize,
}

impl Decoded {
    fn get(&mut self, name: &str) -> Option<Photo> {
        let i = self.kept.iter().position(|(n, _)| n == name)?;
        let e = self.kept.remove(i)?;
        let p = e.1.clone();
        self.kept.push_back(e);
        Some(p)
    }

    fn put(&mut self, name: String, p: Photo) {
        if self.kept.iter().any(|(n, _)| *n == name) {
            return;
        }
        self.bytes += p.rgb.len();
        self.kept.push_back((name, p));
        // The one just decoded always stays.
        while self.bytes > DECODED_BYTES && self.kept.len() > 1 {
            if let Some((_, old)) = self.kept.pop_front() {
                self.bytes -= old.rgb.len();
            }
        }
    }
}

pub struct Photos {
    immich: Option<immich::Immich>,
    /// For listing only (it remembers each file's header); reading a picture needs only
    /// `folder_root`, so a listing never holds one up.
    folder: Option<Arc<Mutex<folder::Folder>>>,
    folder_root: Option<PathBuf>,
    state: Arc<Mutex<State>>,
    cache: Arc<cache::DiskCache>,
    /// One fetch from each source at a time, held until its picture is prepared and kept: at
    /// most one picture's bytes a source in memory, and a slow Immich never holds a folder
    /// picture up.
    fetching_immich: Semaphore,
    fetching_folder: Semaphore,
    /// One picture decoded at a time (D44), whether prepared for a screen or decoded for the
    /// hub's own drawing.
    decoding: Semaphore,
    decoded: Mutex<Decoded>,
    /// One listing at a time.
    listing: tokio::sync::Mutex<()>,
    clock: Clock,
    /// Pictures prepared since start (`/metrics` and the tests).
    prepared: AtomicU64,
    /// Pictures decoded for the hub's own drawing since start (the tests).
    decodes: AtomicU64,
}

/// A visit's key from a layout's rotation: screens on the same rotation share their visits.
pub fn fingerprint(layout: &vesper_types::Layout) -> u64 {
    use sha2::Digest;
    let json = serde_json::to_vec(&layout.rotation).unwrap_or_default();
    let h = sha2::Sha256::digest(&json);
    u64::from_le_bytes(h[..8].try_into().unwrap_or([0; 8]))
}

fn random_seed() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        // Not secret, only a shuffle: the time will do.
        return std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
    }
    u64::from_le_bytes(b)
}

type Listed = Result<(Vec<(String, Item)>, u32), String>;
type Items = Arc<HashMap<String, Item>>;

impl Photos {
    /// The sources in `cfg` (already checked by the config), the cache in `dir`.
    pub fn new(
        cfg: &PhotosCfg,
        dir: &Path,
        http: Arc<dyn Http>,
        clock: Clock,
    ) -> std::io::Result<Photos> {
        let cache = cache::DiskCache::open(&dir.join("cache"), cfg.cache_mb as u64 * 1024 * 1024)?;
        let immich = cfg
            .immich
            .as_ref()
            .map(|i| immich::Immich::new(&i.url, &i.api_key, &i.albums, http));
        let folder = cfg.folder.as_deref().map(folder::Folder::new);
        let folder_root = folder.as_ref().map(|f| f.root().to_path_buf());
        let mut sources = Vec::new();
        if let Some(i) = &immich {
            sources.push(Source::new("immich", Some(i.albums() as u32)));
        }
        if folder.is_some() {
            sources.push(Source::new("folder", None));
        }
        Ok(Photos {
            immich,
            folder: folder.map(|f| Arc::new(Mutex::new(f))),
            folder_root,
            state: Arc::new(Mutex::new(State {
                sources,
                deck: Deck::new(random_seed()),
                all: Vec::new(),
            })),
            cache: Arc::new(cache),
            fetching_immich: Semaphore::new(1),
            fetching_folder: Semaphore::new(1),
            decoding: Semaphore::new(1),
            decoded: Mutex::default(),
            listing: tokio::sync::Mutex::new(()),
            clock,
            prepared: Default::default(),
            decodes: Default::default(),
        })
    }

    /// Pictures prepared since start.
    pub fn prepared(&self) -> u64 {
        self.prepared.load(Ordering::Relaxed)
    }

    /// List every source that is due (`Source::due`); `force` lists them all. A source that fails keeps the list it had.
    pub async fn refresh(&self, force: bool) {
        let _one = self.listing.lock().await;
        let due = |kind: &str| {
            let st = lock(&self.state);
            st.sources
                .iter()
                .find(|s| s.kind == kind)
                .is_some_and(|s| force || s.due(Instant::now()))
        };
        if let Some(i) = &self.immich {
            if due("immich") {
                self.mark_tried("immich");
                // Videos, trashed and archived items are not photos to show, and not skipped
                // photos either.
                let got = i.list().await.map(|(assets, _passed)| {
                    let items = assets
                        .into_iter()
                        .map(|a| {
                            (
                                format!("immich:{}", a.id),
                                Item {
                                    taken: a.taken,
                                    version: a.version,
                                },
                            )
                        })
                        .collect();
                    (items, 0)
                });
                self.listed("immich", got).await;
            }
        }
        if let Some(f) = self.folder.clone() {
            if due("folder") {
                self.mark_tried("folder");
                let got = tokio::task::spawn_blocking(move || lock(&f).list())
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r)
                    .map(|(files, skipped)| {
                        let items = files
                            .into_iter()
                            .map(|f| {
                                (
                                    format!("folder:{}", f.rel),
                                    Item {
                                        taken: f.taken,
                                        version: f.version,
                                    },
                                )
                            })
                            .collect();
                        (items, skipped)
                    });
                self.listed("folder", got).await;
            }
        }
    }

    fn mark_tried(&self, kind: &str) {
        if let Some(s) = lock(&self.state).source_mut(kind) {
            s.tried = Some(Instant::now());
        }
    }

    /// Take a source's new list. The work that grows with the photos (the map of them, the
    /// list of every key) is done on a blocking thread, outside the lock; under it the lists
    /// are only swapped.
    async fn listed(&self, kind: &'static str, got: Listed) {
        let now = (self.clock)();
        let (items, skipped) = match got {
            Ok(x) => x,
            Err(e) => {
                crate::log::warn_!("photos: {kind}: {e}");
                if let Some(s) = lock(&self.state).source_mut(kind) {
                    s.error = Some(e);
                    s.failures = s.failures.saturating_add(1);
                }
                return;
            }
        };
        let state = self.state.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let items: Items = Arc::new(items.into_iter().collect());
            let (old, others): (Items, Vec<Items>) = {
                let st = lock(&state);
                (
                    st.sources
                        .iter()
                        .find(|s| s.kind == kind)
                        .map(|s| s.items.clone())
                        .unwrap_or_default(),
                    st.sources
                        .iter()
                        .filter(|s| s.kind != kind)
                        .map(|s| s.items.clone())
                        .collect(),
                )
            };
            let all: Vec<String> = items
                .keys()
                .chain(others.iter().flat_map(|o| o.keys()))
                .cloned()
                .collect();
            let mut st = lock(&state);
            let State {
                sources, all: was, ..
            } = &mut *st;
            let Some(s) = sources.iter_mut().find(|s| s.kind == kind) else {
                return;
            };
            // A refused picture stays refused only while it is listed with the same version: a
            // new version may be good.
            s.bad.retain(|k| {
                items
                    .get(k)
                    .zip(old.get(k))
                    .is_some_and(|(new, was)| new.version == was.version)
            });
            s.gone.clear();
            s.items = items;
            s.skipped = skipped;
            s.listed_at = Some(now);
            s.error = None;
            s.failures = 0;
            let _gone = std::mem::replace(was, all);
            drop(st);
            // The old lists are freed here, outside the lock.
        })
        .await;
    }

    /// What the panel and the screens see (no address, no key, no file name). Read on every
    /// screen's poll: it counts nothing photo by photo and takes no lock the cache's files are
    /// read or written under.
    pub fn payload(&self) -> PhotosPayload {
        let st = lock(&self.state);
        let out = |s: &Source| s.bad.len() + s.gone.len();
        let shown = |s: &Source| s.items.len().saturating_sub(out(s)) as u32;
        PhotosPayload {
            count: st.sources.iter().map(shown).sum(),
            sources: st
                .sources
                .iter()
                .map(|s| PhotoSource {
                    kind: s.kind.to_owned(),
                    count: shown(s),
                    albums: s.albums,
                    listed_at: s.listed_at.map(iso),
                    stale: s.error.is_some(),
                    error: s.error.clone(),
                    skipped: s.skipped + out(s) as u32,
                })
                .collect(),
            cache_used: self.cache.used(),
            cache_cap: self.cache.cap(),
        }
    }

    /// The `photos` widget: the payload with when it was last listed and whether a source is
    /// failing.
    pub fn widget(&self) -> WidgetData<serde_json::Value> {
        let payload = self.payload();
        let st = lock(&self.state);
        let updated = st
            .sources
            .iter()
            .filter_map(|s| s.listed_at)
            .max()
            .unwrap_or_else(|| (self.clock)());
        let error = st.sources.iter().find_map(|s| s.error.clone());
        let source = match (self.immich.is_some(), self.folder.is_some()) {
            (true, true) => "Immich and a folder",
            (true, false) => "Immich",
            _ => "Folder",
        };
        WidgetData {
            id: "photos".into(),
            ok: st.sources.iter().any(|s| s.listed_at.is_some()),
            updated_at: iso(updated),
            source: source.into(),
            stale: error.is_some(),
            error,
            payload: serde_json::to_value(payload).unwrap_or_default(),
        }
    }

    /// The picture for `visit` (`None`: whichever was dealt last, for a held page), prepared
    /// for a `field` pixels big (clamped by [`clamp_field`]). `None` when there is none to show,
    /// or none of the pictures tried could be reached now.
    pub async fn photo(&self, visit: Option<Visit>, field: (u32, u32)) -> Option<Ready> {
        self.find(visit, field, true).await
    }

    /// For the panel's previews: `visit`'s picture if it was dealt one, else the one a held
    /// page shows. Deals nothing (D46): a preview never takes a card a screen would show.
    pub async fn looked_up(&self, visit: Option<Visit>, field: (u32, u32)) -> Option<Ready> {
        self.find(visit, field, false).await
    }

    async fn find(&self, visit: Option<Visit>, field: (u32, u32), deal: bool) -> Option<Ready> {
        let field = clamp_field(field.0, field.1)?;
        for _ in 0..TRIES {
            let key = {
                let mut guard = lock(&self.state);
                let now = Instant::now();
                let State { deck, sources, all } = &mut *guard;
                let ok = |k: &str| dealable(sources, k, now);
                match (visit, deal) {
                    (Some(v), true) => deck.deal(v, all, &ok),
                    (Some(v), false) => deck.dealt(v, &ok).or_else(|| deck.peek(all, &ok)),
                    (None, _) => deck.peek(all, &ok),
                }
            }?;
            let why = match self.prepare(&key, field).await {
                Ok(r) => return Some(r),
                Err(f) => f,
            };
            let mut st = lock(&self.state);
            match why {
                Failed::Bad(why) => {
                    crate::log::info!("photos: a picture is left out: {why}");
                    if let Some(s) = st.source_mut(kind_of(&key)) {
                        if s.items.contains_key(&key) {
                            s.bad.insert(key);
                        }
                    }
                }
                Failed::Gone(why) => {
                    crate::log::info!("photos: a picture is passed over for now: {why}");
                    if let Some(s) = st.source_mut(kind_of(&key)) {
                        if s.items.contains_key(&key) {
                            s.gone.insert(key);
                        }
                    }
                }
                Failed::Away(why) => {
                    crate::log::warn_!("photos: cannot fetch a picture now: {why}");
                    if let Some(s) = st.source_mut(kind_of(&key)) {
                        s.away_until = Some(Instant::now() + AWAY);
                    }
                }
            }
            if let (Some(v), true) = (visit, deal) {
                st.deck.forget(v);
            }
        }
        None
    }

    fn cache_name(key: &str, item: &Item, field: (u32, u32)) -> String {
        use sha2::Digest;
        let h = sha2::Sha256::digest(
            format!(
                "{PIPELINE}\n{key}\n{}\n{}x{}",
                item.version, field.0, field.1
            )
            .as_bytes(),
        );
        format!("{}.jpg", &crate::keys::hex(&h)[..32])
    }

    async fn cached(&self, name: &str) -> Option<Vec<u8>> {
        let (c, n) = (self.cache.clone(), name.to_owned());
        tokio::task::spawn_blocking(move || c.get(&n))
            .await
            .ok()
            .flatten()
    }

    fn away(&self, kind: &str) -> bool {
        let now = Instant::now();
        lock(&self.state)
            .sources
            .iter()
            .any(|s| s.kind == kind && s.away(now))
    }

    /// `key` prepared for `field`: from the cache, else fetched in its source's turn (no other
    /// fetch from that source meanwhile) and decoded in the one decoding turn, which is taken
    /// only once the bytes are here.
    async fn prepare(&self, key: &str, field: (u32, u32)) -> Result<Ready, Failed> {
        let item = lock(&self.state)
            .item(key)
            .ok_or_else(|| Failed::Bad("no longer listed".into()))?;
        let name = Self::cache_name(key, &item, field);
        let ready = |jpeg: Arc<Vec<u8>>| Ready {
            name: name.clone(),
            jpeg,
            taken: item.taken.clone(),
        };
        if let Some(b) = self.cached(&name).await {
            return Ok(ready(Arc::new(b)));
        }
        let turn_of =
            |s: &'static str| move |e: tokio::sync::AcquireError| Failed::Away(format!("{s}: {e}"));
        let (_turn, bytes, own_turn) = if let Some(id) = key.strip_prefix("immich:") {
            let i = self
                .immich
                .as_ref()
                .ok_or_else(|| Failed::Bad("no Immich".into()))?;
            let turn = self
                .fetching_immich
                .acquire()
                .await
                .map_err(turn_of("immich"))?;
            // Prepared by another request while this one waited, or Immich found away.
            if let Some(b) = self.cached(&name).await {
                return Ok(ready(Arc::new(b)));
            }
            if self.away("immich") {
                return Err(Failed::Away(
                    "Immich could not be reached a moment ago".into(),
                ));
            }
            let b = i.preview(id).await.map_err(|e| match e {
                immich::Fetch::Gone(why) => Failed::Bad(why),
                immich::Fetch::Away(why) => Failed::Away(why),
            })?;
            (turn, b, false)
        } else if let Some(rel) = key.strip_prefix("folder:") {
            let root = self
                .folder_root
                .clone()
                .ok_or_else(|| Failed::Bad("no folder".into()))?;
            let turn = self
                .fetching_folder
                .acquire()
                .await
                .map_err(turn_of("folder"))?;
            if let Some(b) = self.cached(&name).await {
                return Ok(ready(Arc::new(b)));
            }
            let rel = rel.to_owned();
            let b = tokio::task::spawn_blocking(move || folder::read(&root, &rel))
                .await
                .map_err(|e| Failed::Away(e.to_string()))?
                .map_err(|e| match e {
                    folder::Unread::Bad(why) => Failed::Bad(why),
                    folder::Unread::File(why) => Failed::Gone(why),
                    folder::Unread::Folder(why) => Failed::Away(why),
                })?;
            (turn, b, true)
        } else {
            return Err(Failed::Bad("an unknown source".into()));
        };
        let p = {
            let _decoding = self.decoding.acquire().await.map_err(turn_of("decoding"))?;
            tokio::task::spawn_blocking(move || picture::prepare(bytes, field, own_turn))
                .await
                .map_err(|e| Failed::Away(e.to_string()))?
                .map_err(|e| Failed::Bad(e.to_string()))?
        };
        self.prepared.fetch_add(1, Ordering::Relaxed);
        let jpeg = Arc::new(p.jpeg);
        let (c, n, j) = (self.cache.clone(), name.clone(), jpeg.clone());
        let _ = tokio::task::spawn_blocking(move || {
            if let Err(e) = c.put(&n, &j) {
                crate::log::warn_!("photos: cannot keep a prepared picture: {}", e.kind());
            }
        })
        .await;
        Ok(ready(jpeg))
    }

    /// The picture for `visit`, decoded for the hub to draw (picture frames, mirrors, previews),
    /// labelled `label` (the visit the renderer looks it up by). `deal`: a screen's own picture
    /// (a picture frame, a mirror of one); else a preview's, looked up only.
    pub async fn decoded(
        &self,
        visit: Option<Visit>,
        field: (u32, u32),
        label: i64,
        deal: bool,
    ) -> Option<Photo> {
        let r = self.find(visit, field, deal).await?;
        if let Some(p) = lock(&self.decoded).get(&r.name) {
            return Some(Photo { visit: label, ..p });
        }
        let _decoding = self.decoding.acquire().await.ok()?;
        // Decoded by another drawing while this one waited.
        if let Some(p) = lock(&self.decoded).get(&r.name) {
            return Some(Photo { visit: label, ..p });
        }
        let jpeg = r.jpeg.clone();
        let (w, h, rgb) =
            tokio::task::spawn_blocking(move || vesper_core::photo::decode_jpeg(&jpeg))
                .await
                .ok()?
                .ok()?;
        self.decodes.fetch_add(1, Ordering::Relaxed);
        let p = Photo {
            visit: label,
            id: r.name.clone(),
            width: w,
            height: h,
            rgb: rgb.into(),
            taken: r.taken,
        };
        lock(&self.decoded).put(r.name, p.clone());
        Some(p)
    }

    /// Start listing: now, then whenever a source is due.
    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(TICK);
            loop {
                every.tick().await;
                me.refresh(false).await;
            }
        });
    }
}

impl Source {
    fn new(kind: &'static str, albums: Option<u32>) -> Source {
        Source {
            kind,
            albums,
            items: Arc::default(),
            bad: HashSet::new(),
            gone: HashSet::new(),
            listed_at: None,
            error: None,
            skipped: 0,
            tried: None,
            failures: 0,
            away_until: None,
        }
    }
}

#[cfg(test)]
mod tests;
