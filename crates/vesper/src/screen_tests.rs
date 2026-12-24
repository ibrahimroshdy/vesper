//! The hub and a installed screen together: the real router on a port of this machine and the
//! kiosk's own client, so what the screen holds, keeps on disk and draws follows the hub's
//! calendars, through the screen's own merge.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vesper_core::scene::{rotation, Model, Page, Renderer};
use vesper_kiosk::hub::{Hub as ScreenClient, HubOptions, ScreenStatus};
use vesper_kiosk::poll::Shared;
use vesper_server::cache::Registry;
use vesper_server::config::parse_config;
use vesper_server::http::{BoxFut, Http, HttpResponse};
use vesper_server::hub_routes::Hub;
use vesper_server::routes::AppState;
use vesper_server::secret::{aad, Secrets};
use vesper_server::store::{ConfigFeeds, Store};
use vesper_server::widgets::calendar::{Live, Mode, Panel};
use vesper_types::{Layout, WidgetSet};

/// 08:00 in London on Thursday 22 October 2026.
const NOW: &str = "2026-10-22T07:00:00Z";

/// Every address is a calendar holding one event named after its file, on the next day, unless
/// the address is listed as failing.
#[derive(Default)]
struct Feeds {
    failing: Mutex<HashSet<String>>,
}

impl Feeds {
    fn fail(&self, name: &str) {
        self.failing.lock().unwrap().insert(name.to_owned());
    }
}

impl Http for Feeds {
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        let name = url
            .rsplit('/')
            .next()
            .unwrap_or("")
            .trim_end_matches(".ics");
        let failing = self.failing.lock().unwrap().contains(name);
        Box::pin(async move {
            if failing {
                return Ok(HttpResponse {
                    status: 503,
                    body: String::new(),
                });
            }
            Ok(HttpResponse {
                status: 200,
                body: format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:{name}\r\nSUMMARY:{name} event\r\nDTSTART:20261023T090000Z\r\nDTEND:20261023T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"),
            })
        })
    }
}

/// A hub listening on this machine, its calendars, and one claimed screen with its own state
/// directory.
struct Rig {
    url: String,
    store: Store,
    live: Arc<Live>,
    feeds: Arc<Feeds>,
    secrets: Secrets,
    state: PathBuf,
    screen: Option<ScreenClient>,
    shared: Arc<Mutex<Shared>>,
}

impl Rig {
    async fn new(name: &str, layout: &Layout) -> Rig {
        let cfg = parse_config(
            "timezone: Europe/London\nzones: {home: Europe/London, strip: []}\nwidgets:\n  homelab: {show: []}\n",
        )
        .unwrap();
        let store = Store::open_memory().unwrap();
        store.seed(layout).unwrap();
        let feeds = Arc::new(Feeds::default());
        let secrets = Secrets::with_key([3u8; 32]);
        let live = Arc::new(Live::new(
            vesper_server::hub_calendars(&cfg),
            Some(Panel {
                store: store.clone(),
                secrets: secrets.clone(),
            }),
            feeds.clone(),
            Arc::new(|| NOW.parse().unwrap()),
        ));
        live.refresh(Mode::All).await;
        let state = AppState::new(cfg, Registry::new(vec![]))
            .with_hub(Hub::new(store.clone()).with_calendars(Some(live.clone())));
        let app = crate::serve::app(state, crate::panel::tests::TABLE, crate::docs::tests::TABLE);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let state =
            std::env::temp_dir().join(format!("vesper-screen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        let mut rig = Rig {
            url,
            store,
            live,
            feeds,
            secrets,
            state,
            screen: None,
            shared: Arc::default(),
        };
        rig.restart_screen();
        rig.poll().await;
        let code = match &rig.shared.lock().unwrap().screen {
            ScreenStatus::Pending { code, .. } => code.clone(),
            other => panic!("the screen shows a code: {other:?}"),
        };
        rig.store
            .claim(&code, Some("Kitchen"), "living-room")
            .unwrap();
        rig.poll().await;
        rig
    }

    /// Start the kiosk's client again from its state directory, as after a restart.
    fn restart_screen(&mut self) {
        let mut screen = ScreenClient::open(
            HubOptions {
                hub: self.url.clone(),
                state: self.state.clone(),
                suggested_name: None,
                profile: vesper_types::Profile {
                    width: 1280,
                    height: 800,
                    depth: vesper_types::Depth::Rgb,
                    refresh_secs: 1,
                    animated: true,
                },
                version: "test".into(),
            },
            0.0,
        )
        .unwrap();
        let mut shared = Shared::default();
        screen.load_cache(&mut shared);
        self.screen = Some(screen);
        *self.shared.lock().unwrap() = shared;
    }

    /// One poll of the hub by the screen.
    async fn poll(&mut self) {
        let mut screen = self.screen.take().unwrap();
        let shared = self.shared.clone();
        let screen = tokio::task::spawn_blocking(move || {
            screen.cycle(&shared, 1_000.0).unwrap();
            screen
        })
        .await
        .unwrap();
        self.screen = Some(screen);
    }

    /// Add a link, as the panel does, and let the hub read it.
    async fn add(&self, name: &str) -> i64 {
        let url = format!("https://calendar.example.com/{name}.ics");
        let id = self
            .store
            .add_link_feed(
                &ConfigFeeds::default(),
                name,
                None,
                "calendar.example.com",
                &|id| self.secrets.seal(&aad("calendar_feeds", id, "link"), &url),
            )
            .unwrap()
            .id;
        self.live.refresh(Mode::Due).await;
        id
    }

    async fn remove(&self, id: i64) {
        self.store.remove_calendar_feed(id).unwrap();
        self.live.refresh(Mode::Due).await;
    }

    fn held(&self) -> WidgetSet {
        self.shared.lock().unwrap().widgets.clone()
    }

    /// The titles of the events the screen holds (none without a calendar).
    fn events(&self) -> Vec<String> {
        self.held()
            .calendar
            .map(|c| c.payload.items.iter().map(|i| i.summary.clone()).collect())
            .unwrap_or_default()
    }

    /// The `calendar` widget in the hub's answer to this screen, as it goes over the wire.
    async fn sent(&self) -> Option<serde_json::Value> {
        let (url, key) = (self.url.clone(), self.state.join("key"));
        let body = tokio::task::spawn_blocking(move || {
            let base = vesper_kiosk::http::parse_url(&url).unwrap();
            let key = std::fs::read_to_string(key).unwrap();
            let wait = std::time::Duration::from_secs(4);
            let r = vesper_kiosk::http::get_auth(&base, "/api/v1/widgets", Some(key.trim()), wait)
                .unwrap();
            assert_eq!(r.status, 200);
            r.body
        })
        .await
        .unwrap();
        let all: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
        all.into_iter().find(|w| w["id"] == "calendar")
    }

    fn on_disk(&self) -> String {
        std::fs::read_to_string(self.state.join("widgets.json")).unwrap_or_default()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.state);
    }
}

/// The screen's AHEAD page drawn from what it holds.
fn ahead(layout: &Layout, w: &WidgetSet) -> Vec<u8> {
    let now = vesper_core::timez::parse_iso(NOW).unwrap();
    let mut m = Model::new(now, layout, w);
    m.pin = Page::from_id("ahead");
    let mut r = Renderer::new(640, 400);
    r.render(&m);
    r.png().unwrap()
}

#[tokio::test]
async fn removing_the_last_calendar_clears_it_from_the_screen_and_its_disk() {
    let layout = vesper_core::widgets::fresh_layout(None, "Europe/London");
    let mut rig = Rig::new("last", &layout).await;
    let (before, before_disk) = (rig.held(), rig.on_disk());
    assert!(before.calendar.is_none(), "no calendar, nothing sent");
    let turns = rotation(&before, &layout);
    let picture = ahead(&layout, &before);

    let id = rig.add("Piano").await;
    rig.poll().await;
    assert_eq!(rig.events(), ["Piano event"]);
    assert!(rig.on_disk().contains("Piano event"));
    assert_ne!(ahead(&layout, &rig.held()), picture);

    rig.remove(id).await;
    rig.poll().await;
    assert_eq!(rig.events(), [] as [&str; 0], "gone from the screen");
    assert!(!rig.on_disk().contains("Piano"), "{}", rig.on_disk());
    // As a screen that never had one: the same pages in turn, the same picture.
    assert_eq!(rotation(&rig.held(), &layout), turns);
    assert!(ahead(&layout, &rig.held()) == picture, "the same picture");
    assert!(before_disk.is_empty() || rig.on_disk() == before_disk);

    // And after the screen restarts, before and after it hears from the hub.
    rig.restart_screen();
    assert_eq!(rig.events(), [] as [&str; 0]);
    assert!(rig.held().calendar.is_none());
    rig.poll().await;
    let rev = rig.shared.lock().unwrap().rev;
    rig.live.refresh(Mode::All).await;
    rig.poll().await;
    assert!(rig.held().calendar.is_none());
    assert_eq!(rig.shared.lock().unwrap().rev, rev, "nothing new to draw");
}

#[tokio::test]
async fn a_calendar_removed_while_the_others_fail_leaves_the_screen() {
    let layout = vesper_core::widgets::fresh_layout(None, "Europe/London");
    let mut rig = Rig::new("failing", &layout).await;
    rig.add("School").await;
    let swim = rig.add("Swim").await;
    rig.poll().await;
    assert_eq!(rig.events(), ["School event", "Swim event"]);

    // The one that stays stops answering; the other is removed.
    rig.feeds.fail("School");
    rig.live.refresh(Mode::All).await;
    rig.remove(swim).await;
    rig.live.refresh(Mode::All).await;
    rig.poll().await;
    assert_eq!(rig.events(), ["School event"], "its own last good events");
    let c = rig.held().calendar.unwrap();
    assert!(!c.ok && c.stale, "still said to be stale");
    assert!(!rig.on_disk().contains("Swim"), "{}", rig.on_disk());
}

#[tokio::test]
async fn a_hub_that_never_had_a_calendar_sends_its_screens_none() {
    // A 0.4.0 screen takes an empty calendar for one with nothing on it, and shows AHEAD for it:
    // the raw answer has no calendar until the hub has had one.
    let layout = vesper_core::widgets::fresh_layout(None, "Europe/London");
    let rig = Rig::new("never", &layout).await;
    assert!(rig.sent().await.is_none());
    let id = rig.add("Piano").await;
    assert_eq!(
        rig.sent().await.unwrap()["payload"]["items"][0]["summary"],
        "Piano event"
    );
    rig.remove(id).await;
    let sent = rig.sent().await.unwrap();
    assert_eq!(
        (
            &sent["ok"],
            &sent["stale"],
            &sent["payload"]["items"],
            &sent["payload"]["feeds"]
        ),
        (
            &true.into(),
            &false.into(),
            &serde_json::json!([]),
            &serde_json::json!([])
        )
    );
    // Word for word the same at the next poll and after the next round: nothing to redraw.
    rig.live.refresh(Mode::All).await;
    assert_eq!(rig.sent().await.unwrap(), sent);
    // Remembered over a restart: a screen that was away while it was removed still hears of it.
    assert!(rig.store.had_calendar(false).unwrap());
}
