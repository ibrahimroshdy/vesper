//! The photo service end to end, against a fake Immich written to its v3.4.2 schemas and a
//! folder of pictures made here (solid colours and halves; never a photograph).

use super::immich::tests::{asset, server, FakeImmich, ALBUM, KEY};
use super::picture::tests::halves;
use super::*;
use crate::config::ImmichCfg;
use crate::http::{BoxFut, BytesResponse, HttpResponse, Request};
use chrono::TimeZone;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The fake Immich, unreachable while `down` is set.
#[derive(Clone)]
struct Switch {
    inner: FakeImmich,
    down: Arc<AtomicBool>,
}

impl Http for Switch {
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        self.inner.get(url)
    }
    fn send<'a>(&'a self, req: Request<'a>) -> BoxFut<'a, Result<BytesResponse, String>> {
        if self.down.load(Ordering::SeqCst) {
            return Box::pin(async { Err("connection refused".to_owned()) });
        }
        self.inner.send(req)
    }
}

/// The fake Immich, its previews coming `delay` late.
#[derive(Clone)]
struct Slow {
    inner: FakeImmich,
    delay: Duration,
}

impl Http for Slow {
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        self.inner.get(url)
    }
    fn send<'a>(&'a self, req: Request<'a>) -> BoxFut<'a, Result<BytesResponse, String>> {
        let late = req.url.contains("/thumbnail");
        let delay = self.delay;
        let answer = self.inner.send(req);
        Box::pin(async move {
            if late {
                tokio::time::sleep(delay).await;
            }
            answer.await
        })
    }
}

fn clock() -> Clock {
    Arc::new(|| Utc.with_ymd_and_hms(2026, 10, 22, 6, 0, 0).unwrap())
}

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("vesper-photos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Rig {
    photos: Photos,
    down: Arc<AtomicBool>,
    folder: std::path::PathBuf,
    data: std::path::PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

/// Immich with `assets` (two photos unless given), and a folder with `files` pictures.
fn rig(name: &str, fake: FakeImmich, files: usize, cache_mb: u32) -> Rig {
    let down = Arc::new(AtomicBool::new(false));
    let http = Arc::new(Switch {
        inner: fake,
        down: down.clone(),
    });
    rig_with(name, http, down, files, cache_mb)
}

fn rig_with(
    name: &str,
    http: Arc<dyn Http>,
    down: Arc<AtomicBool>,
    files: usize,
    cache_mb: u32,
) -> Rig {
    let folder = temp(&format!("{name}-folder"));
    for i in 0..files {
        std::fs::write(
            folder.join(format!("p{i}.jpg")),
            halves(64 + 8 * i as u32, 36, 1, Some("2024:05:12 10:00:00")),
        )
        .unwrap();
    }
    let data = temp(&format!("{name}-data"));
    let cfg = PhotosCfg {
        immich: Some(ImmichCfg {
            url: "https://immich.example.com".into(),
            api_key_env: "VESPER_IMMICH_KEY".into(),
            albums: vec![ALBUM.into()],
            api_key: KEY.into(),
        }),
        folder: Some(folder.to_str().unwrap().into()),
        cache_mb,
    };
    let photos = Photos::new(&cfg, &data, http, clock()).unwrap();
    Rig {
        photos,
        down,
        folder,
        data,
    }
}

fn two_photos() -> FakeImmich {
    server(
        (3, 4, 2),
        2,
        vec![
            asset(1, "IMAGE", false, false),
            asset(2, "IMAGE", false, false),
        ],
    )
}

#[tokio::test]
async fn a_failing_source_keeps_its_last_list_and_never_blanks_the_other() {
    let r = rig("stale", two_photos(), 3, 50);
    r.photos.refresh(true).await;
    let p = r.photos.payload();
    assert_eq!(p.count, 5);
    assert_eq!(
        p.sources
            .iter()
            .map(|s| (s.kind.as_str(), s.count, s.stale))
            .collect::<Vec<_>>(),
        [("immich", 2, false), ("folder", 3, false)]
    );
    assert_eq!(p.sources[0].albums, Some(1));
    assert_eq!(
        p.sources[0].listed_at.as_deref(),
        Some("2026-10-22T06:00:00.000Z")
    );
    // Immich goes away: its two photos stay, marked stale with why; the folder is untouched.
    r.down.store(true, Ordering::SeqCst);
    r.photos.refresh(true).await;
    let p = r.photos.payload();
    assert_eq!(p.count, 5);
    assert!(p.sources[0].stale);
    assert_eq!(
        p.sources[0].error.as_deref(),
        Some("cannot reach Immich: connection refused")
    );
    assert!(!p.sources[1].stale);
    let w = r.photos.widget();
    assert!(w.ok && w.stale);
    assert_eq!(w.source, "Immich and a folder");
    // The folder going away does not blank Immich either.
    r.down.store(false, Ordering::SeqCst);
    std::fs::remove_dir_all(&r.folder).unwrap();
    r.photos.refresh(true).await;
    let p = r.photos.payload();
    assert_eq!((p.sources[0].stale, p.sources[1].stale), (false, true));
    assert_eq!(p.count, 5, "the folder's last list is kept");
    // Not due again before fifteen minutes.
    r.photos.refresh(false).await;
    assert!(r.photos.payload().sources[1].stale);
}

/// Whether the source `kind` is listed again at the first look `after` its last listing.
fn due_after(r: &Rig, kind: &str, after: Duration) -> bool {
    let st = lock(&r.photos.state);
    let s = st.sources.iter().find(|s| s.kind == kind).unwrap();
    s.due(s.tried.unwrap() + after)
}

#[tokio::test]
async fn a_source_that_cannot_be_listed_is_tried_again_within_a_minute() {
    let r = rig("retry", two_photos(), 1, 50);
    r.down.store(true, Ordering::SeqCst);
    r.photos.refresh(true).await;
    // The hub looks every minute (`TICK`), a hair less after the last listing than that.
    let look = TICK - Duration::from_millis(5);
    assert!(due_after(&r, "immich", look));
    assert!(!due_after(&r, "folder", look), "listed well: in 15 minutes");
    assert!(due_after(&r, "folder", RELIST));
    // Still down: less and less often, never later than the 15 minutes.
    for _ in 0..3 {
        r.photos.refresh(true).await;
    }
    assert!(!due_after(&r, "immich", Duration::from_secs(239)));
    assert!(due_after(&r, "immich", Duration::from_secs(240)));
    for _ in 0..40 {
        r.photos.refresh(true).await;
    }
    assert!(due_after(&r, "immich", RELIST));
    // Back: on its own schedule again.
    r.down.store(false, Ordering::SeqCst);
    r.photos.refresh(true).await;
    assert!(!due_after(&r, "immich", look));
}

#[tokio::test]
async fn nothing_the_panel_or_a_screen_reads_carries_the_key_or_an_address() {
    let r = rig("secret", two_photos(), 1, 50);
    r.photos.refresh(true).await;
    r.down.store(true, Ordering::SeqCst);
    r.photos.refresh(true).await;
    let text = serde_json::to_string(&r.photos.widget()).unwrap();
    for secret in [
        KEY,
        "immich.example.com",
        ALBUM,
        r.folder.to_str().unwrap(),
        "p0.jpg",
    ] {
        assert!(!text.contains(secret), "{secret} leaked: {text}");
    }
}

#[tokio::test]
async fn every_visit_gets_a_prepared_picture_once_and_the_cache_answers_again() {
    let r = rig("deal", two_photos(), 3, 50);
    r.photos.refresh(true).await;
    let field = (128, 72);
    let mut names = Vec::new();
    for v in 0..5 {
        let p = r.photos.photo(Some((7, v)), field).await.unwrap();
        let (w, h, _) = vesper_core::photo::decode_jpeg(&p.jpeg).unwrap();
        assert!(w <= 128 && h <= 72 && (w == 128 || h == 72), "{w}x{h}");
        names.push(p.name);
    }
    let unique: HashSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), 5, "five photos, five visits, none twice");
    assert_eq!(r.photos.prepared(), 5);
    // The same visit again (a second screen, a mirror): the same picture, from the cache.
    let again = r.photos.photo(Some((7, 2)), field).await.unwrap();
    assert_eq!(again.name, names[2]);
    assert_eq!(r.photos.prepared(), 5);
    // Another size is prepared on its own.
    r.photos.photo(Some((7, 2)), (64, 36)).await.unwrap();
    assert_eq!(r.photos.prepared(), 6);
    let p = r.photos.payload();
    assert!(p.cache_used > 0 && p.cache_cap == 50 * 1024 * 1024);
    // A held page shows the last one dealt (visit 4's), dealing nothing.
    let held = r.photos.photo(None, (64, 36)).await.unwrap();
    assert_eq!(
        held.name,
        r.photos.photo(Some((7, 4)), (64, 36)).await.unwrap().name
    );
    // Dates come with it.
    assert!(held.taken.is_some());
}

#[tokio::test]
async fn a_picture_that_cannot_be_prepared_is_skipped_and_the_next_one_shown() {
    let base = two_photos();
    let inner = base.answer.clone();
    // The second photo's preview is not a picture.
    let fake = FakeImmich {
        seen: base.seen.clone(),
        answer: Arc::new(move |m, p, b| {
            if p.contains("000000000002/thumbnail") {
                (200, b"not a picture".to_vec())
            } else {
                inner(m, p, b)
            }
        }),
    };
    let r = rig("bad", fake, 0, 50);
    r.photos.refresh(true).await;
    assert_eq!(r.photos.payload().count, 2);
    // Every visit still gets a picture: the bad one is passed over.
    for v in 0..4 {
        assert!(r.photos.photo(Some((1, v)), (64, 36)).await.is_some());
    }
    let p = r.photos.payload();
    assert_eq!(p.count, 1);
    assert_eq!(p.sources[0].skipped, 1);
    // Immich unreachable mid-show: no picture now, nothing marked bad.
    r.down.store(true, Ordering::SeqCst);
    assert!(r.photos.photo(Some((1, 99)), (32, 18)).await.is_none());
    assert_eq!(r.photos.payload().count, 1);
}

#[tokio::test]
async fn no_source_with_photos_means_no_picture() {
    let r = rig("empty", server((3, 4, 2), 0, vec![]), 0, 50);
    r.photos.refresh(true).await;
    assert_eq!(r.photos.payload().count, 0);
    assert!(r.photos.photo(Some((1, 1)), (64, 36)).await.is_none());
    assert!(r.photos.photo(None, (64, 36)).await.is_none());
    let w = r.photos.widget();
    assert!(w.ok && !w.stale);
}

#[tokio::test]
async fn a_decoded_photo_is_labelled_for_the_visit_the_renderer_looks_up() {
    let r = rig("decoded", two_photos(), 0, 50);
    r.photos.refresh(true).await;
    let p = r
        .photos
        .decoded(Some((3, 10)), (64, 36), 10, true)
        .await
        .unwrap();
    assert_eq!((p.visit, p.width, p.height), (10, 64, 36));
    let still = r
        .photos
        .decoded(Some((3, 10)), (64, 36), vesper_core::photo::ANY, true)
        .await
        .unwrap();
    assert_eq!(still.id, p.id);
    assert_eq!(still.visit, vesper_core::photo::ANY);
}

#[tokio::test]
async fn an_unreachable_immich_is_passed_over_and_the_folder_fills_every_visit() {
    let r = rig("away", two_photos(), 3, 50);
    r.photos.refresh(true).await;
    r.down.store(true, Ordering::SeqCst);
    // Over a whole round and more: whenever Immich's turn comes, the folder fills it.
    for v in 0..8 {
        assert!(
            r.photos.photo(Some((1, v)), (64, 36)).await.is_some(),
            "visit {v}"
        );
    }
    // Nothing was refused for it: Immich's photos are dealt again once it answers.
    assert_eq!(r.photos.payload().count, 5);
}

/// A share that drops for a moment: the photos are passed over, not given up until a restart.
/// Away as a whole, or an empty mount point where the share was.
#[tokio::test]
async fn a_folder_that_drops_out_for_a_moment_comes_back() {
    for empty in [false, true] {
        let r = rig(&format!("drop-{empty}"), two_photos(), 3, 50);
        r.photos.refresh(true).await;
        r.down.store(true, Ordering::SeqCst);
        let aside = r.folder.with_extension("aside");
        std::fs::rename(&r.folder, &aside).unwrap();
        if empty {
            std::fs::create_dir(&r.folder).unwrap();
        }
        for v in 0..6 {
            assert!(r.photos.photo(Some((1, v)), (64, 36)).await.is_none());
        }
        let p = r.photos.payload();
        assert_eq!(
            (p.sources[1].count, p.sources[1].skipped),
            (3, 0),
            "none refused"
        );
        if empty {
            std::fs::remove_dir(&r.folder).unwrap();
        }
        std::fs::rename(&aside, &r.folder).unwrap();
        // The minute it is passed over for is up.
        lock(&r.photos.state)
            .source_mut("folder")
            .unwrap()
            .away_until = None;
        for v in 6..9 {
            assert!(
                r.photos.photo(Some((1, v)), (64, 36)).await.is_some(),
                "visit {v}"
            );
        }
    }
}

/// One file taken out of the folder: the others go on at once, and it is dealt again when a
/// listing finds it back.
#[tokio::test]
async fn a_file_taken_out_is_passed_over_until_the_next_listing() {
    let r = rig("taken", two_photos(), 3, 50);
    r.photos.refresh(true).await;
    r.down.store(true, Ordering::SeqCst);
    let aside = r.data.join("p1.jpg");
    std::fs::rename(r.folder.join("p1.jpg"), &aside).unwrap();
    for v in 0..6 {
        assert!(
            r.photos.photo(Some((1, v)), (64, 36)).await.is_some(),
            "visit {v}"
        );
    }
    let folder = |r: &Rig| r.photos.payload().sources[1].count;
    assert_eq!(folder(&r), 2);
    std::fs::rename(&aside, r.folder.join("p1.jpg")).unwrap();
    r.photos.refresh(true).await;
    assert_eq!(folder(&r), 3, "the same file, back");
}

#[tokio::test]
async fn a_photo_immich_no_longer_has_is_skipped_for_good() {
    let base = two_photos();
    let inner = base.answer.clone();
    let fake = FakeImmich {
        seen: base.seen.clone(),
        answer: Arc::new(move |m, p, b| {
            if p.contains("000000000002/thumbnail") {
                (404, b"{}".to_vec())
            } else {
                inner(m, p, b)
            }
        }),
    };
    let r = rig("gone", fake, 0, 50);
    r.photos.refresh(true).await;
    for v in 0..4 {
        assert!(r.photos.photo(Some((1, v)), (64, 36)).await.is_some());
    }
    let p = r.photos.payload();
    assert_eq!((p.count, p.sources[0].skipped), (1, 1));
}

#[tokio::test]
async fn a_slow_immich_never_holds_a_folder_picture_up() {
    let http = Arc::new(Slow {
        inner: two_photos(),
        delay: Duration::from_secs(3),
    });
    let r = rig_with("slow", http, Arc::default(), 1, 50);
    r.photos.refresh(true).await;
    let field = (64, 36);
    let immich = r
        .photos
        .prepare("immich:00000000-0000-4000-8000-000000000001", field);
    let folder = async {
        // The Immich fetch is under way first.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let t = Instant::now();
        let got = r.photos.prepare("folder:p0.jpg", field).await;
        (got.is_ok(), t.elapsed())
    };
    let (slow, (ok, took)) = tokio::join!(immich, folder);
    assert!(slow.is_ok());
    assert!(ok && took < Duration::from_secs(2), "{took:?}");
}

#[tokio::test]
async fn a_listing_reading_headers_holds_no_picture_up() {
    let r = rig("listing", server((3, 4, 2), 0, vec![]), 1, 50);
    r.photos.refresh(true).await;
    // The folder's listing lock, held as a long listing reading headers holds it.
    let f = r.photos.folder.clone().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let _listing = lock(&f);
        tx.send(()).unwrap();
        std::thread::sleep(Duration::from_secs(3));
    });
    rx.recv().unwrap();
    let t = Instant::now();
    let got = r.photos.prepare("folder:p0.jpg", (64, 36)).await;
    assert!(
        got.is_ok() && t.elapsed() < Duration::from_secs(2),
        "{:?}",
        t.elapsed()
    );
    holder.join().unwrap();
}

#[tokio::test]
async fn a_preview_looks_a_photo_up_and_deals_none() {
    let r = rig("lookup", two_photos(), 3, 50);
    r.photos.refresh(true).await;
    let field = (64, 36);
    // Nothing dealt yet: a preview shows the card the deck would deal first, and keeps it there.
    let first = r.photos.looked_up(Some((5, 1)), field).await.unwrap();
    for v in 2..6 {
        let again = r.photos.looked_up(Some((5, v)), field).await.unwrap();
        assert_eq!(again.name, first.name, "visit {v}");
    }
    // A screen's first visit gets that card all the same.
    assert_eq!(
        r.photos.photo(Some((7, 1)), field).await.unwrap().name,
        first.name
    );
    let second = r.photos.photo(Some((7, 2)), field).await.unwrap();
    assert_ne!(second.name, first.name);
    // A dealt visit looks up its own card; one never dealt, the card dealt last.
    assert_eq!(
        r.photos.looked_up(Some((7, 1)), field).await.unwrap().name,
        first.name
    );
    assert_eq!(
        r.photos.looked_up(Some((5, 1)), field).await.unwrap().name,
        second.name
    );
}

#[tokio::test]
async fn the_hub_keeps_its_decoded_photos_for_every_size_it_draws() {
    let r = rig("sizes", two_photos(), 1, 50);
    r.photos.refresh(true).await;
    // Five picture frames of five sizes, each drawn twice.
    let fields = [(64, 36), (80, 45), (96, 54), (112, 63), (128, 72)];
    for _ in 0..2 {
        for (i, f) in fields.iter().enumerate() {
            r.photos
                .decoded(Some((3, i as i64)), *f, 0, true)
                .await
                .unwrap();
        }
    }
    assert_eq!(r.photos.decodes.load(Ordering::Relaxed), 5);
}

#[test]
fn a_field_past_the_limit_keeps_its_shape_within_it() {
    assert_eq!(clamp_field(1920, 907), Some((1920, 907)));
    assert_eq!(clamp_field(3840, 2160), Some((3840, 2160)));
    assert_eq!(clamp_field(7680, 4320), Some((3840, 2160)));
    assert_eq!(clamp_field(2160, 7680), Some((1080, 3840)));
    // Under the side limit but over the pixels: the same shape, a 4K screen's pixels at most.
    let (w, h) = clamp_field(3800, 3800).unwrap();
    assert!(
        w == h && (w as u64 * h as u64) <= FIELD_PIXELS_MAX,
        "{w}x{h}"
    );
    // A sliver keeps its least side.
    assert_eq!(clamp_field(100_000, 16), Some((3840, 16)));
    assert_eq!(clamp_field(8, 100), None);
}
