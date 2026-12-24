//! `/api/v1/calendars` through the real router: links read from a stand-in server, CalDAV
//! accounts from a stand-in CalDAV server, the screen's calendar following every change without a
//! restart, and no secret in any answer.

use super::tests::{call, login, Res, T};
use super::*;
use crate::auth::tests::hash_of;
use crate::cache::{Clock, Registry};
use crate::caldav::tests::{ms, ok, Seen, StandIn};
use crate::config::{parse_config_with, Calendars};
use crate::http::fake::FakeHttp;
use crate::http::{BoxFut, DavRequest, DavResponse, Http, HttpResponse, ReqwestHttp};
use crate::secret::Secrets;
use crate::widgets::calendar::{Live, Mode, Panel};
use axum::http::Method;
use std::sync::atomic::{AtomicI64, Ordering};

const PASSWORD: &str = "correct horse";
/// The secrets of these tests: a link's token and an account's password. Neither may appear in
/// any answer.
const TOKEN: &str = "tok-5f1e9c2a7b";
const DAV_PASSWORD: &str = "abcd-efgh-ijkl-mnop";

const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a@example.com\r\nSUMMARY:Piano lesson\r\nDTSTART:20261022T150000Z\r\nDTEND:20261022T160000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b@example.com\r\nSUMMARY:Swim meet\r\nDTSTART;VALUE=DATE:20261024\r\nDTEND;VALUE=DATE:20261025\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:c@example.com\r\nSUMMARY:Last spring\r\nDTSTART:20260322T150000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

fn now() -> Clock {
    Arc::new(|| {
        chrono::DateTime::parse_from_rfc3339("2026-10-22T08:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc)
    })
}

/// GETs from one double, WebDAV requests from another.
struct Both {
    get: FakeHttp,
    dav: StandIn,
}

impl Http for Both {
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        self.get.get(url)
    }
    fn dav<'a>(&'a self, req: DavRequest<'a>) -> BoxFut<'a, Result<DavResponse, String>> {
        self.dav.dav(req)
    }
}

/// A hub reading its calendars through `http`, the config's block `calendars` (YAML under
/// `widgets:`, or none), its secrets sealed with `secrets`.
fn cal_hub(calendars: &str, http: Arc<dyn Http>, secrets: Secrets) -> T {
    let clock = Arc::new(AtomicI64::new(1_800_000_000));
    let c = clock.clone();
    let store = Store::open_memory()
        .unwrap()
        .with_clock(Arc::new(move || c.load(Ordering::SeqCst)));
    store.seed(&Layout::default()).unwrap();
    hub_on(store, clock, calendars, http, secrets)
}

/// The hub started again on the same database, with this `calendars` block.
fn restarted(t: &T, calendars: &str, http: Arc<dyn Http>, secrets: Secrets) -> T {
    let store = t.state.hub.as_ref().unwrap().store.clone();
    hub_on(store, t.clock.clone(), calendars, http, secrets)
}

fn hub_on(
    store: Store,
    clock: Arc<AtomicI64>,
    calendars: &str,
    http: Arc<dyn Http>,
    secrets: Secrets,
) -> T {
    let cfg = parse_config_with(
        &format!(
            "timezone: Europe/London\nzones: {{home: Europe/London, strip: []}}\nwidgets:\n  homelab: {{show: []}}\n{calendars}"
        ),
        &|_| None,
    )
    .unwrap();
    let live = Live::new(
        crate::hub_calendars(&cfg),
        Some(Panel {
            store: store.clone(),
            secrets,
        }),
        http,
        now(),
    );
    let hub = Hub::new(store)
        .with_password_hash(Some(hash_of(PASSWORD)))
        .with_trusted_proxies(crate::auth::parse_trusted_proxies("127.0.0.1").unwrap())
        .with_calendars(Some(Arc::new(live)));
    T {
        state: AppState::new(cfg, Registry::new(vec![])).with_hub(hub),
        clock,
    }
}

fn key() -> Secrets {
    Secrets::with_key(crate::secret::tests::KEY)
}

fn calendar(t: &T) -> Option<vesper_types::WidgetData<Value>> {
    t.state.snapshot().into_iter().find(|w| w.id == "calendar")
}

fn summaries(w: &vesper_types::WidgetData<Value>) -> Vec<String> {
    w.payload["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["summary"].as_str().unwrap().to_owned())
        .collect()
}

async fn post(t: &T, cookie: &str, uri: &str, body: Value) -> Res {
    call(
        &t.state,
        Method::POST,
        uri,
        &[("cookie", cookie)],
        Some(body),
    )
    .await
}

/// A server on this machine: `/good.ics` a calendar, `/page` a web page, `/huge` more than
/// 5 MB, `/private` 403, anything else 404.
async fn feeds_server() -> std::net::SocketAddr {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, body) = if path.starts_with("/good.ics") {
                    ("200 OK", ICS.to_owned())
                } else if path.starts_with("/page") {
                    (
                        "200 OK",
                        "<!doctype html><html><body>Sign in</body></html>".to_owned(),
                    )
                } else if path.starts_with("/huge") {
                    ("200 OK", "x".repeat(5_000_001))
                } else if path.starts_with("/private") {
                    ("403 Forbidden", "no".to_owned())
                } else {
                    ("404 Not Found", "not here".to_owned())
                };
                let _ = sock
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .await;
                let _ = sock.write_all(body.as_bytes()).await;
            });
        }
    });
    addr
}

#[tokio::test]
async fn a_link_is_read_before_it_is_saved_and_shown_by_its_host_only() {
    let addr = feeds_server().await;
    let t = cal_hub("", Arc::new(ReqwestHttp::new()), key());
    let cookie = login(&t.state).await;
    // Not an iCalendar, missing, too big: nothing saved, the reason shown on the link.
    for (path, want) in [
        (
            "page",
            "That link gives a web page, not a calendar. Copy the calendar's own ICS or webcal link",
        ),
        (
            "missing",
            "There is no calendar at that link (404). Copy the calendar's own ICS or webcal link",
        ),
        (
            "private",
            "That link was refused (403). Copy the calendar's own ICS or webcal link",
        ),
        (
            "huge",
            "Can't read that link: the response is larger than 5 MB",
        ),
    ] {
        let r = post(
            &t,
            &cookie,
            "/api/v1/calendars/link",
            json!({ "url": format!("http://{addr}/{path}?token={TOKEN}"), "name": "School" }),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        assert_eq!(r.json(), json!({ "error": want, "key": "url" }), "{path}");
    }
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/calendars",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json()["feeds"], json!([]));
    // A calendar: saved, read, counted.
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": format!("http://{addr}/good.ics?token={TOKEN}"), "name": "School", "colour": "green" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["host"], "127.0.0.1");
    assert_eq!(
        (j["kind"].as_str(), j["source"].as_str()),
        (Some("link"), Some("panel"))
    );
    assert_eq!(j["colour"], "green");
    assert_eq!(j["test"], json!({ "events": 3, "upcoming": 2 }));
    assert_eq!(j["status"]["upcoming"], 2);
    let body = String::from_utf8_lossy(&r.bytes).into_owned();
    assert!(
        !body.contains(TOKEN) && !body.contains("good.ics"),
        "{body}"
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/calendars",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    let list = String::from_utf8_lossy(&r.bytes).into_owned();
    assert!(
        !list.contains(TOKEN) && !list.contains("good.ics"),
        "{list}"
    );
    assert_eq!(r.json()["feeds"][0]["host"], "127.0.0.1");
    assert_eq!(r.json()["max"], 8);
    assert_eq!(
        (
            r.json()["homeZone"].as_str(),
            r.json()["horizonDays"].as_u64()
        ),
        (Some("Europe/London"), Some(7))
    );
}

#[tokio::test]
async fn webcal_is_read_as_https_and_odd_links_are_refused() {
    let http = FakeHttp::ok(ICS);
    let t = cal_hub("", Arc::new(http.clone()), key());
    let cookie = login(&t.state).await;
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": "webcal://calendar.example.com/family.ics", "name": "Family" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(
        http.requested(),
        ["https://calendar.example.com/family.ics"]
    );
    assert_eq!(r.json()["host"], "calendar.example.com");
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": "WEBCALS://calendar.example.com/work.ics", "name": "Work" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(http.requested()[1], "https://calendar.example.com/work.ics");
    for bad in [
        "",
        "calendar.example.com/a.ics",
        "ftp://calendar.example.com/a.ics",
        "https://",
    ] {
        let r = post(
            &t,
            &cookie,
            "/api/v1/calendars/link",
            json!({ "url": bad, "name": "X" }),
        )
        .await;
        assert_eq!(
            (r.status, r.json()["key"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("url")),
            "{bad:?}"
        );
    }
    let long = format!("https://calendar.example.com/{}", "a".repeat(2048));
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": long, "name": "X" }),
    )
    .await;
    assert_eq!(r.json()["error"], "That link is too long");
    assert_eq!(http.requested().len(), 2, "nothing read for a refused link");
}

#[tokio::test]
async fn owner_only_json_only_and_bounded() {
    let t = cal_hub("", Arc::new(FakeHttp::ok(ICS)), key());
    let r = call(&t.state, Method::GET, "/api/v1/calendars", &[], None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/calendars/link",
        &[],
        Some(json!({ "url": "https://calendar.example.com/a.ics", "name": "A" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let cookie = login(&t.state).await;
    // A form post (what another site could send) is refused before anything is read.
    let r = call(
        &t.state,
        Method::POST,
        "/api/v1/calendars/discover",
        &[
            ("cookie", &cookie),
            ("content-type", "application/x-www-form-urlencoded"),
        ],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/discover",
        json!({ "provider": "caldav", "server": "https://caldav.example.com", "username": "u".repeat(255), "password": "p" }),
    )
    .await;
    assert_eq!(r.json()["key"], "username");
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/discover",
        json!({ "provider": "caldav", "server": "https://caldav.example.com", "username": "u", "password": "p".repeat(257) }),
    )
    .await;
    assert_eq!(r.json()["key"], "password");
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/discover",
        json!({ "provider": "google", "username": "u", "password": "p" }),
    )
    .await;
    assert_eq!(r.json()["key"], "provider");
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": "https://calendar.example.com/a.ics", "name": "A", "padding": "x".repeat(40_000) }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(
        r.json()["error"].as_str().unwrap().contains("length limit"),
        "{:?}",
        r.json()
    );
    // A calendar from the config file is not the panel's to change.
    let r = call(
        &t.state,
        Method::DELETE,
        "/api/v1/calendars/config-0",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_new_feed_reaches_the_screens_without_a_restart_and_none_means_no_widget() {
    let t = cal_hub("", Arc::new(FakeHttp::ok(ICS)), key());
    let live = t.state.calendars().unwrap().clone();
    live.refresh(Mode::All).await;
    assert!(
        calendar(&t).is_none(),
        "no feed of any kind: no calendar widget, as before"
    );
    let cookie = login(&t.state).await;
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": "https://calendar.example.com/school.ics", "name": "School" }),
    )
    .await;
    let id = r.json()["id"].as_i64().unwrap();
    // The next poll has it: no restart, no wait for the five-minute round.
    let w = calendar(&t).expect("a calendar widget now");
    assert!(w.ok && !w.stale, "{w:?}");
    assert_eq!(summaries(&w), ["Piano lesson", "Swim meet"]);
    assert_eq!(w.payload["feeds"][0]["name"], "School");
    assert_eq!(w.payload["horizonDays"], 7);
    // Renamed and recoloured: the next poll shows it.
    let r = call(
        &t.state,
        Method::PATCH,
        &format!("/api/v1/calendars/{id}"),
        &[("cookie", &cookie)],
        Some(json!({ "name": "Kids", "colour": "pink" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let w = calendar(&t).unwrap();
    assert_eq!(w.payload["feeds"][0]["name"], "Kids");
    assert_eq!(w.payload["items"][0]["colour"], "pink");
    // Removed, the last feed: no calendar widget again (the screen as it was).
    let r = call(
        &t.state,
        Method::DELETE,
        &format!("/api/v1/calendars/{id}"),
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json(), json!({ "accountRemoved": false }));
    assert!(calendar(&t).is_none());
    // The pictures the hub draws itself (frame and browser screens, mirrors, previews) have none.
    let set = data_for(&t.state, &Layout::default()).await;
    assert!(set.calendar.is_none());
    // An installed screen is told so, and reads it the same way: no calendar.
    let told = live.screen_widget().unwrap();
    assert!(told.ok && !told.stale);
    let mut screen = vesper_types::WidgetSet::from_json(&serde_json::to_value(w).unwrap());
    assert!(screen.calendar.is_some());
    screen.merge_json(&serde_json::to_value(&told).unwrap());
    assert_eq!(screen.calendar, set.calendar);
}

/// The place is picked in the panel and the hub's own zone is in a file nobody need write, so
/// the two differ for most: each screen's events are on its own place's clock.
#[tokio::test]
async fn each_screens_events_are_on_its_own_places_clock() {
    let t = cal_hub("", Arc::new(FakeHttp::ok(ICS)), key());
    let cookie = login(&t.state).await;
    let link = json!({ "url": "https://calendar.example.com/school.ics", "name": "School" });
    let r = post(&t, &cookie, "/api/v1/calendars/link", link).await;
    assert!(r.status.is_success(), "{:?}", r.json());
    for (zone, starts, ends) in [
        ("Europe/London", "16:00", "17:00"),
        ("America/New_York", "11:00", "12:00"),
        ("Asia/Kolkata", "20:30", "21:30"),
    ] {
        let mut l = Layout::default();
        l.zones.home = zone.into();
        let c = data_for(&t.state, &l).await.calendar.unwrap().payload;
        assert_eq!(c.zone.as_deref(), Some(zone));
        let piano = &c.items[0];
        assert_eq!(piano.start_time.as_deref(), Some(starts), "{zone}");
        assert_eq!(piano.end_time.as_deref(), Some(ends), "{zone}");
    }
}

#[tokio::test]
async fn a_feed_taken_out_of_the_config_file_is_cleared_from_the_screens_too() {
    let t = cal_hub(
        "  calendars:\n    homeZone: Europe/London\n    feeds:\n      - {name: Family, url: 'https://calendar.example.com/family.ics'}\n",
        Arc::new(FakeHttp::ok(ICS)),
        key(),
    );
    t.state.calendars().unwrap().refresh(Mode::All).await;
    assert!(calendar(&t).unwrap().ok);
    let t = restarted(&t, "", Arc::new(FakeHttp::ok(ICS)), key());
    let live = t.state.calendars().unwrap();
    // Before the hub has looked, the screens keep what they hold; then they hear there is none.
    assert!(live.screen_widget().is_none());
    live.refresh(Mode::All).await;
    assert!(calendar(&t).is_none());
    assert_eq!(live.screen_widget().unwrap().payload["feeds"], json!([]));
}

#[tokio::test]
async fn eight_at_most_and_names_unique_across_the_config_and_the_panel() {
    let t = cal_hub(
        "  calendars:\n    homeZone: Europe/London\n    horizonDays: 10\n    feeds:\n      - {name: Family, url: 'https://calendar.example.com/family.ics'}\n      - {name: School, url: 'https://calendar.example.com/school.ics', colour: green}\n",
        Arc::new(FakeHttp::ok(ICS)),
        key(),
    );
    let live = t.state.calendars().unwrap().clone();
    live.refresh(Mode::All).await;
    let cookie = login(&t.state).await;
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": "https://calendar.example.com/x.ics", "name": "family" }),
    )
    .await;
    assert_eq!(
        r.json(),
        json!({ "error": "Another calendar is called family", "key": "name" })
    );
    for i in 0..6 {
        let r = post(
            &t,
            &cookie,
            "/api/v1/calendars/link",
            json!({ "url": format!("https://calendar.example.com/{i}.ics"), "name": format!("Club {i}") }),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    }
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": "https://calendar.example.com/9.ics", "name": "Ninth" }),
    )
    .await;
    assert_eq!(
        r.json(),
        json!({ "error": "The hub reads 8 calendars at most. Remove one first.", "key": "calendars" })
    );
    // The list: the config's two first, read-only, then the panel's; the block's zone and
    // horizon for all.
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/calendars",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    let j = r.json();
    let feeds = j["feeds"].as_array().unwrap();
    assert_eq!(feeds.len(), 8);
    assert_eq!(feeds[0]["source"], "config");
    assert_eq!(feeds[0]["id"], Value::Null);
    assert_eq!(feeds[0]["host"], "calendar.example.com");
    assert_eq!(feeds[1]["colour"], "green");
    assert_eq!(feeds[2]["source"], "panel");
    assert_eq!(j["horizonDays"], 10);
    let w = calendar(&t).unwrap();
    assert_eq!(w.payload["feeds"].as_array().unwrap().len(), 8);
    assert_eq!(w.payload["horizonDays"], 10);
    assert_eq!(
        w.source,
        "Family, School, Club 0, Club 1, Club 2, Club 3, Club 4, Club 5"
    );
}

/// A CalDAV server at https://caldav.example.com: principal, home, two calendars with events
/// (Family red, Work) and one of tasks; a REPORT on Family gives two events sharing a
/// VTIMEZONE; the password is [`DAV_PASSWORD`].
fn dav_server() -> StandIn {
    StandIn::new(|s: &Seen| {
        let basic = format!(
            "Basic {}",
            base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                format!("someone@example.com:{DAV_PASSWORD}")
            )
        );
        if s.auth.as_deref() != Some(basic.as_str()) {
            return (401, String::new(), None);
        }
        let path = url::Url::parse(&s.url).unwrap().path().to_owned();
        match (s.method.as_str(), path.as_str(), s.depth.as_str()) {
            ("PROPFIND", "/", "0") => (207, ms(&ok("/", "<D:current-user-principal><D:href>/u/</D:href></D:current-user-principal>")), None),
            ("PROPFIND", "/u/", "0") => (207, ms(&ok("/u/", "<C:calendar-home-set><D:href>/u/cals/</D:href></C:calendar-home-set>")), None),
            ("PROPFIND", "/u/cals/", "1") => (
                207,
                ms(&[
                    ok("/u/cals/family/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype><D:displayname>Family</D:displayname><A:calendar-color>#FF2968</A:calendar-color><C:supported-calendar-component-set><C:comp name=\"VEVENT\"/></C:supported-calendar-component-set>"),
                    ok("/u/cals/tasks/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype><D:displayname>Tasks</D:displayname><C:supported-calendar-component-set><C:comp name=\"VTODO\"/></C:supported-calendar-component-set>"),
                    ok("/u/cals/work/", "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype><D:displayname>Work</D:displayname>"),
                ]
                .concat()),
                None,
            ),
            ("REPORT", "/u/cals/family/", _) => {
                let zone = "BEGIN:VTIMEZONE\nTZID:Europe/London\nBEGIN:STANDARD\nDTSTART:19701025T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0000\nEND:STANDARD\nEND:VTIMEZONE";
                let ev = |uid: &str, what: &str, at: &str| format!("<D:response><D:href>/u/cals/family/{uid}.ics</D:href><D:propstat><D:prop><C:calendar-data>BEGIN:VCALENDAR\nVERSION:2.0\n{zone}\nBEGIN:VEVENT\nUID:{uid}\nSUMMARY:{what}\nDTSTART;TZID=Europe/London:{at}\nDTEND;TZID=Europe/London:{at}\nEND:VEVENT\nEND:VCALENDAR\n</C:calendar-data></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>");
                (207, ms(&[ev("one", "Dentist", "20261022T170000"), ev("two", "Book club", "20261025T190000")].concat()), None)
            }
            ("REPORT", "/u/cals/work/", _) => (207, ms(""), None),
            _ => (404, String::new(), None),
        }
    })
}

#[tokio::test]
async fn sign_in_find_tick_add_and_the_events_reach_the_screen() {
    let dav = dav_server();
    let http = Arc::new(Both {
        get: FakeHttp::status(500),
        dav: dav.clone(),
    });
    let t = cal_hub("", http, key());
    let cookie = login(&t.state).await;
    let sign_in = json!({
        "provider": "caldav",
        "server": "https://caldav.example.com",
        "username": "someone@example.com",
        "password": DAV_PASSWORD,
    });
    // A wrong password: plain words on the password, never a 401 (that is the panel's sign-in).
    let mut wrong = sign_in.clone();
    wrong["password"] = json!("not-it");
    let r = post(&t, &cookie, "/api/v1/calendars/discover", wrong).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        r.json(),
        json!({ "error": "the server did not accept the username or password", "key": "password" })
    );
    // Found: the calendars with events, none ticked, nothing stored.
    let r = post(&t, &cookie, "/api/v1/calendars/discover", sign_in.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let j = r.json();
    assert_eq!(
        j["account"],
        json!({ "provider": "caldav", "username": "someone@example.com", "server": "caldav.example.com" })
    );
    let cals = j["calendars"].as_array().unwrap();
    let names: Vec<&str> = cals.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Family", "Work"]);
    assert_eq!(cals[0]["colour"], "red");
    assert_eq!(cals[1]["colour"], Value::Null);
    assert_eq!(cals[0]["added"], false);
    let found = String::from_utf8_lossy(&r.bytes).into_owned();
    assert!(
        !found.contains("/u/cals/") && !found.contains(DAV_PASSWORD),
        "{found}"
    );
    assert_eq!(
        t.state
            .hub
            .as_ref()
            .unwrap()
            .store
            .calendar_account_count()
            .unwrap(),
        0
    );
    // Ticked: Family. Added, read at once, on the screen's next poll.
    let mut add = sign_in.clone();
    add["calendars"] = json!([{ "id": cals[0]["id"], "name": "Family" }]);
    let r = post(&t, &cookie, "/api/v1/calendars/accounts", add).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    let feed = r.json()["feeds"][0].clone();
    assert_eq!(feed["kind"], "caldav");
    assert_eq!(
        feed["colour"], "red",
        "the calendar's own colour, nearest marker"
    );
    assert_eq!(feed["host"], "caldav.example.com");
    assert_eq!(feed["account"]["provider"], "caldav");
    assert_eq!(feed["status"]["events"], 2);
    let w = calendar(&t).expect("the calendar widget");
    assert_eq!(summaries(&w), ["Dentist", "Book club"]);
    assert_eq!(w.payload["items"][0]["startTime"], "17:00");
    let report = dav
        .seen
        .lock()
        .unwrap()
        .iter()
        .find(|s| s.method == "REPORT")
        .unwrap()
        .body
        .clone();
    // From the start of yesterday in London (BST) to 9 days ahead.
    assert!(
        report.contains(r#"start="20261020T230000Z" end="20261031T000000Z""#),
        "{report}"
    );
    // Found again: Family marked added.
    let r = post(&t, &cookie, "/api/v1/calendars/discover", sign_in.clone()).await;
    assert_eq!(r.json()["calendars"][0]["added"], true);
    // Sign in again: a wrong password is refused and the saved one kept; the right one saved.
    let account = feed["account"]["id"].as_i64().unwrap();
    let uri = format!("/api/v1/calendars/accounts/{account}/sign-in");
    let r = post(&t, &cookie, &uri, json!({ "password": "not-it" })).await;
    assert_eq!(r.json()["key"], "password");
    let r = post(&t, &cookie, &uri, json!({ "password": DAV_PASSWORD })).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    // Removed: the account's last calendar takes the account and its password.
    let id = feed["id"].as_i64().unwrap();
    let r = call(
        &t.state,
        Method::DELETE,
        &format!("/api/v1/calendars/{id}"),
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.json(), json!({ "accountRemoved": true }));
    assert_eq!(
        t.state
            .hub
            .as_ref()
            .unwrap()
            .store
            .calendar_account_count()
            .unwrap(),
        0
    );
    assert!(calendar(&t).is_none());
}

#[tokio::test]
async fn icloud_says_apple_and_needs_an_app_specific_password() {
    let t = cal_hub(
        "",
        Arc::new(Both {
            get: FakeHttp::status(500),
            dav: StandIn::new(|_| (401, String::new(), None)),
        }),
        key(),
    );
    let cookie = login(&t.state).await;
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/discover",
        json!({ "provider": "icloud", "username": "someone@example.com", "password": "nope-nope-nope-nope" }),
    )
    .await;
    assert_eq!(
        r.json(),
        json!({ "error": "Apple did not accept the Apple ID or app-specific password", "key": "password" })
    );
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/calendars",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(
        r.json()["icloudHelp"],
        "https://support.apple.com/en-us/102654"
    );
}

#[tokio::test]
async fn no_secret_in_any_answer_the_config_the_export_or_an_error() {
    let dav = dav_server();
    let http = Arc::new(Both {
        get: FakeHttp::new(|url: &str| {
            if url.contains("broken") {
                Ok(HttpResponse {
                    status: 503,
                    body: format!("down {url}"),
                })
            } else {
                Ok(HttpResponse {
                    status: 200,
                    body: ICS.to_owned(),
                })
            }
        }),
        dav,
    });
    let t = cal_hub("", http, key());
    let cookie = login(&t.state).await;
    let link = format!("https://calendar.example.com/private/{TOKEN}/basic.ics?key={TOKEN}");
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": link, "name": "Swim club" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let mut answers = vec![String::from_utf8_lossy(&r.bytes).into_owned()];
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/discover",
        json!({ "provider": "caldav", "server": "https://caldav.example.com", "username": "someone@example.com", "password": DAV_PASSWORD }),
    )
    .await;
    let id = r.json()["calendars"][0]["id"].clone();
    answers.push(String::from_utf8_lossy(&r.bytes).into_owned());
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/accounts",
        json!({ "provider": "caldav", "server": "https://caldav.example.com", "username": "someone@example.com", "password": DAV_PASSWORD, "calendars": [{ "id": id, "name": "Family" }] }),
    )
    .await;
    answers.push(String::from_utf8_lossy(&r.bytes).into_owned());
    // A link that fails, with the token in it: the error says why, never where.
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/link",
        json!({ "url": format!("https://calendar.example.com/broken.ics?key={TOKEN}"), "name": "Broken" }),
    )
    .await;
    assert_eq!(
        r.json()["error"],
        "Can't read that link: calendar feed responded 503"
    );
    answers.push(String::from_utf8_lossy(&r.bytes).into_owned());
    // A wrong password: the error never repeats it.
    let r = post(
        &t,
        &cookie,
        "/api/v1/calendars/discover",
        json!({ "provider": "caldav", "server": "https://caldav.example.com", "username": "someone@example.com", "password": "Wr0ng-Secret-77" }),
    )
    .await;
    let wrong = String::from_utf8_lossy(&r.bytes).into_owned();
    assert!(!wrong.contains("Wr0ng-Secret-77"), "{wrong}");
    for uri in [
        "/api/v1/calendars",
        "/api/v1/config",
        "/api/v1/export",
        "/api/v1/widgets",
    ] {
        let r = call(&t.state, Method::GET, uri, &[("cookie", &cookie)], None).await;
        assert_eq!(r.status, StatusCode::OK, "{uri}");
        answers.push(String::from_utf8_lossy(&r.bytes).into_owned());
    }
    let export = answers[answers.len() - 2].clone();
    assert!(
        !export.contains("Swim club") && !export.contains("caldav.example.com"),
        "the export carries no panel calendar: {export}"
    );
    let b64 = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        format!("someone@example.com:{DAV_PASSWORD}"),
    );
    for a in &answers {
        for secret in [TOKEN, DAV_PASSWORD, b64.as_str(), "/private/", "/u/cals/"] {
            assert!(!a.contains(secret), "{secret:?} in {a}");
        }
    }
    // Nor in the store in the clear.
    let rows: Vec<(Vec<u8>,)> = t
        .state
        .hub
        .as_ref()
        .unwrap()
        .store
        .with(|c| {
            let mut st = c.prepare("SELECT link FROM calendar_feeds WHERE link IS NOT NULL UNION ALL SELECT password FROM calendar_accounts")?;
            let r = st.query_map([], |r| Ok((r.get(0)?,)))?;
            Ok(r.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .unwrap();
    assert_eq!(rows.len(), 2);
    for (bytes,) in rows {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(TOKEN) && !text.contains(DAV_PASSWORD));
    }
}

#[tokio::test]
async fn a_value_that_does_not_open_is_a_plain_status_and_the_rest_still_read() {
    // Saved with one key...
    let t = cal_hub("", Arc::new(FakeHttp::ok(ICS)), key());
    let cookie = login(&t.state).await;
    for (name, url) in [
        ("School", "https://calendar.example.com/a.ics"),
        ("Work", "https://calendar.example.com/b.ics"),
    ] {
        let r = post(
            &t,
            &cookie,
            "/api/v1/calendars/link",
            json!({ "url": url, "name": name }),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED);
    }
    // ...one damaged in the database (as a changed or lost key would leave it).
    let store = t.state.hub.as_ref().unwrap().store.clone();
    store
        .with(|c| {
            Ok(c.execute(
                "UPDATE calendar_feeds SET link = x'01020304' WHERE name = 'Work'",
                [],
            )?)
        })
        .unwrap();
    let live = t.state.calendars().unwrap().clone();
    live.refresh(Mode::All).await;
    let w = calendar(&t).unwrap();
    assert!(w.ok, "one feed still reads: {w:?}");
    let feeds = w.payload["feeds"].as_array().unwrap();
    assert_eq!(feeds[1]["name"], "Work");
    assert_eq!(feeds[1]["error"], "Can't read the saved link: add it again");
    assert_eq!(feeds[1]["stale"], true);
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/calendars",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(
        r.json()["feeds"][1]["status"]["error"],
        "Can't read the saved link: add it again"
    );
    // A hub whose key is another: every panel feed says so, none is read, nothing crashes.
    let other = Live::new(
        Calendars {
            home_zone: chrono_tz::Tz::Europe__London,
            horizon_days: 7,
            feeds: Vec::new(),
            single: false,
        },
        Some(Panel {
            store,
            secrets: Secrets::with_key([9u8; 32]),
        }),
        Arc::new(FakeHttp::status(500)),
        now(),
    );
    other.refresh(Mode::All).await;
    let w = other.widget().unwrap();
    assert!(!w.ok, "no feed read");
    assert!(w
        .error
        .unwrap()
        .contains("Can't read the saved link: add it again"));
}

#[tokio::test]
async fn feeds_added_to_the_config_since_come_first_and_the_hub_still_reads_eight() {
    let t = cal_hub("", Arc::new(FakeHttp::ok(ICS)), key());
    let cookie = login(&t.state).await;
    for name in ["School", "Club"] {
        let r = post(
            &t,
            &cookie,
            "/api/v1/calendars/link",
            json!({ "url": "https://calendar.example.com/a.ics", "name": name }),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED);
    }
    // The same database, and a config file that since lists seven: one of the two has room.
    let feeds = (0..7)
        .map(|i| format!("      - {{name: C{i}, url: 'https://calendar.example.com/{i}.ics'}}"))
        .collect::<Vec<_>>()
        .join("\n");
    let cfg = parse_config_with(
        &format!(
            "timezone: Europe/London\nzones: {{home: Europe/London, strip: []}}\nwidgets:\n  homelab: {{show: []}}\n  calendars:\n    homeZone: Europe/London\n    feeds:\n{feeds}\n"
        ),
        &|_| None,
    )
    .unwrap();
    let http = FakeHttp::ok(ICS);
    let panel = t.state.calendars().unwrap().panel().cloned();
    let live = Live::new(
        crate::hub_calendars(&cfg),
        panel,
        Arc::new(http.clone()),
        now(),
    );
    live.refresh(Mode::All).await;
    assert_eq!(http.requested().len(), 8);
    let w = live.widget().unwrap();
    assert!(w.ok, "{w:?}");
    let shown = w.payload["feeds"].as_array().unwrap();
    assert_eq!(shown.len(), 9);
    assert_eq!(
        (shown[7]["name"].as_str(), shown[7]["error"].as_str()),
        (Some("School"), None)
    );
    assert_eq!(
        (shown[8]["name"].as_str(), shown[8]["error"].as_str()),
        (Some("Club"), Some(crate::widgets::calendar::OVER_LIMIT))
    );
}

// ── changes while feeds fail, and changes during a round ────────────────────

/// A stand-in for feeds whose answers the test holds back and changes: `/NAME.ics` gives one
/// event called NAME, 503 when listed as failing, and waits for `open` while `gate` is on.
struct Gated {
    failing: std::sync::Mutex<std::collections::HashSet<String>>,
    gate: std::sync::atomic::AtomicBool,
    open: tokio::sync::Notify,
    waiting: tokio::sync::Notify,
    gets: std::sync::Mutex<Vec<String>>,
}

impl Gated {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            failing: std::sync::Mutex::default(),
            gate: false.into(),
            open: tokio::sync::Notify::new(),
            waiting: tokio::sync::Notify::new(),
            gets: std::sync::Mutex::default(),
        })
    }
    fn fail(&self, name: &str, on: bool) {
        let mut f = self.failing.lock().unwrap();
        if on {
            f.insert(name.to_owned());
        } else {
            f.remove(name);
        }
    }
    fn gets(&self) -> Vec<String> {
        std::mem::take(&mut *self.gets.lock().unwrap())
    }
}

fn one_event(name: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:{name}\r\nSUMMARY:{name}\r\nDTSTART:20261023T150000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
}

impl Http for Gated {
    fn get<'a>(&'a self, url: &'a str) -> BoxFut<'a, Result<HttpResponse, String>> {
        Box::pin(async move {
            let name = url
                .rsplit('/')
                .next()
                .unwrap_or("")
                .trim_end_matches(".ics")
                .to_owned();
            self.gets.lock().unwrap().push(name.clone());
            let fails = self.failing.lock().unwrap().contains(&name);
            if self.gate.swap(false, Ordering::SeqCst) {
                self.waiting.notify_one();
                self.open.notified().await;
            }
            Ok(HttpResponse {
                status: if fails { 503 } else { 200 },
                body: if fails {
                    String::new()
                } else {
                    one_event(&name)
                },
            })
        })
    }
}

async fn add(t: &T, cookie: &str, name: &str) -> i64 {
    let r = post(
        t,
        cookie,
        "/api/v1/calendars/link",
        json!({ "url": format!("https://calendar.example.com/{name}.ics"), "name": name }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.json());
    r.json()["id"].as_i64().unwrap()
}

async fn edit(t: &T, cookie: &str, id: i64, body: Value) -> Res {
    call(
        &t.state,
        Method::PATCH,
        &format!("/api/v1/calendars/{id}"),
        &[("cookie", cookie)],
        Some(body),
    )
    .await
}

async fn remove(t: &T, cookie: &str, id: i64) -> Res {
    call(
        &t.state,
        Method::DELETE,
        &format!("/api/v1/calendars/{id}"),
        &[("cookie", cookie)],
        None,
    )
    .await
}

/// The list's feeds, by name: their status errors.
async fn errors(t: &T, cookie: &str) -> Vec<(String, Value)> {
    let r = call(
        &t.state,
        Method::GET,
        "/api/v1/calendars",
        &[("cookie", cookie)],
        None,
    )
    .await;
    r.json()["feeds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_owned(),
                f["status"]["error"].clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn a_change_shows_even_while_every_feed_fails() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let live = t.state.calendars().unwrap().clone();
    let cookie = login(&t.state).await;
    let school = add(&t, &cookie, "School").await;
    let swim = add(&t, &cookie, "Swim").await;
    http.fail("School", true);
    http.fail("Swim", true);
    live.refresh(Mode::All).await;
    let w = calendar(&t).unwrap();
    assert!(!w.ok && w.stale, "{w:?}");
    assert_eq!(
        w.error.as_deref(),
        Some("School: calendar feed responded 503; Swim: calendar feed responded 503")
    );
    assert_eq!(summaries(&w), ["School", "Swim"], "the last good events");

    // Renamed and recoloured: the screen follows, its events still the last good ones.
    let r = edit(
        &t,
        &cookie,
        school,
        json!({ "name": "Kids", "colour": "pink" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let w = calendar(&t).unwrap();
    assert!(!w.ok && w.stale);
    let feeds: Vec<_> = w.payload["feeds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["name"].clone(), f["colour"].clone(), f["stale"].clone()))
        .collect();
    assert_eq!(
        feeds,
        [
            (json!("Kids"), json!("pink"), json!(true)),
            (json!("Swim"), json!("orange"), json!(true))
        ]
    );
    assert_eq!(w.payload["items"][0]["feed"], "Kids");
    assert_eq!(w.payload["items"][0]["colour"], "pink");
    assert_eq!(w.source, "Kids, Swim");
    assert_eq!(
        w.updated_at, "2026-10-22T08:00:00.000Z",
        "its good read's time"
    );

    // Removed: gone, though nothing has read since.
    remove(&t, &cookie, swim).await;
    let w = calendar(&t).unwrap();
    assert!(!w.ok && w.stale);
    assert_eq!(summaries(&w), ["School"]);
    assert_eq!(w.payload["feeds"].as_array().unwrap().len(), 1);
    assert_eq!(
        w.error.as_deref(),
        Some("Kids: calendar feed responded 503")
    );
}

#[tokio::test]
async fn a_feed_that_fails_is_tried_again_within_a_minute_and_the_others_left_alone() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let cookie = login(&t.state).await;
    add(&t, &cookie, "School").await;
    add(&t, &cookie, "Swim").await;
    // The hub starts again while one of them does not answer.
    http.fail("Swim", true);
    let t = restarted(&t, "", http.clone(), key());
    let live = t.state.calendars().unwrap().clone();
    tokio::time::pause();
    http.gets();
    live.start();
    live.wait_primed().await;
    assert_eq!(summaries(&calendar(&t).unwrap()), ["School"]);
    assert_eq!(http.gets().len(), 2);

    http.fail("Swim", false);
    tokio::time::sleep(std::time::Duration::from_secs(31)).await;
    assert_eq!(summaries(&calendar(&t).unwrap()), ["School", "Swim"]);
    assert_eq!(http.gets(), ["Swim"], "only the one that failed");

    // Both again at the round they were due for: five minutes after the first.
    tokio::time::sleep(std::time::Duration::from_secs(260)).await;
    assert!(http.gets().is_empty());
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    assert_eq!(http.gets().len(), 2);
}

#[tokio::test]
async fn after_a_restart_with_nothing_read_the_screens_keep_what_they_hold_until_one_is_removed() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let cookie = login(&t.state).await;
    add(&t, &cookie, "School").await;
    let swim = add(&t, &cookie, "Swim").await;
    // The hub starts again while neither answers.
    http.fail("School", true);
    http.fail("Swim", true);
    let t = restarted(&t, "", http.clone(), key());
    let live = t.state.calendars().unwrap().clone();
    live.refresh(Mode::All).await;
    let w = calendar(&t).unwrap();
    assert!(!w.ok && w.stale);
    assert!(
        w.payload.is_null(),
        "no payload, so a screen keeps its last events: {w:?}"
    );
    let cookie = login(&t.state).await;
    remove(&t, &cookie, swim).await;
    let w = calendar(&t).unwrap();
    assert!(!w.ok && w.stale);
    assert_eq!(summaries(&w), [] as [&str; 0]);
    assert_eq!(w.payload["feeds"].as_array().unwrap().len(), 1);
    assert_eq!(w.payload["feeds"][0]["name"], "School");
}

/// Start a full round and wait until it is held at its first request.
async fn held_round(live: &Arc<Live>, http: &Arc<Gated>) -> tokio::task::JoinHandle<()> {
    http.gate.store(true, Ordering::SeqCst);
    let l = live.clone();
    let round = tokio::spawn(async move { l.refresh(Mode::All).await });
    http.waiting.notified().await;
    round
}

#[tokio::test]
async fn a_link_replaced_during_a_round_is_not_overwritten_by_it() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let live = t.state.calendars().unwrap().clone();
    let cookie = login(&t.state).await;
    let id = add(&t, &cookie, "Old").await;
    let round = held_round(&live, &http).await;
    // While the round waits for the old address, the link is replaced.
    let (t2, c2) = (t.state.clone(), cookie.clone());
    let change = tokio::spawn(async move {
        call(
            &t2,
            Method::PATCH,
            &format!("/api/v1/calendars/{id}"),
            &[("cookie", &c2)],
            Some(json!({ "url": "https://calendar.example.com/New.ics" })),
        )
        .await
    });
    while !http.gets.lock().unwrap().iter().any(|n| n == "New") {
        tokio::task::yield_now().await;
    }
    // Let the change reach its own round, which waits its turn.
    for _ in 0..200 {
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    http.open.notify_one();
    round.await.unwrap();
    assert_eq!(change.await.unwrap().status, StatusCode::OK);
    assert_eq!(
        summaries(&calendar(&t).unwrap()),
        ["New"],
        "the old link's answer is dropped"
    );
}

#[tokio::test]
async fn a_feed_marked_due_during_a_round_is_read_again_after_it() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let live = t.state.calendars().unwrap().clone();
    let cookie = login(&t.state).await;
    let id = add(&t, &cookie, "School").await;
    // The round under way uses what was saved when it began (an old password, refused).
    http.fail("School", true);
    let round = held_round(&live, &http).await;
    // Signed in again meanwhile: due, and the server answers now.
    http.fail("School", false);
    live.mark_due([crate::widgets::calendar::panel_key(id)]);
    http.open.notify_one();
    round.await.unwrap();
    http.gets();
    live.refresh(Mode::Due).await;
    assert_eq!(http.gets(), ["School"], "read again, with the new password");
    let w = calendar(&t).unwrap();
    assert!(w.ok && !w.stale, "{w:?}");
    assert_eq!(errors(&t, &cookie).await, [("School".into(), Value::Null)]);
}

#[tokio::test]
async fn a_feed_removed_during_a_round_is_not_in_what_it_makes() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let live = t.state.calendars().unwrap().clone();
    let cookie = login(&t.state).await;
    add(&t, &cookie, "School").await;
    let swim = add(&t, &cookie, "Swim").await;
    let round = held_round(&live, &http).await;
    let (t2, c2) = (t.state.clone(), cookie.clone());
    let removal = tokio::spawn(async move {
        call(
            &t2,
            Method::DELETE,
            &format!("/api/v1/calendars/{swim}"),
            &[("cookie", &c2)],
            None,
        )
        .await
    });
    let store = t.state.hub.as_ref().unwrap().store.clone();
    while store.calendar_feeds().unwrap().len() > 1 {
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    http.open.notify_one();
    round.await.unwrap();
    // The round itself leaves it out: no poll between it and the next one shows it again.
    assert_eq!(summaries(&calendar(&t).unwrap()), ["School"]);
    assert_eq!(removal.await.unwrap().status, StatusCode::OK);
    assert_eq!(summaries(&calendar(&t).unwrap()), ["School"]);
}

#[tokio::test]
async fn a_removal_lets_the_calendar_over_the_limit_in_at_once() {
    let http = Gated::new();
    let t = cal_hub("", http.clone(), key());
    let cookie = login(&t.state).await;
    let mut ids = Vec::new();
    for i in 1..=8 {
        ids.push(add(&t, &cookie, &format!("Club {i}")).await);
    }
    // The config file grew by one since: the panel's last is over the limit.
    let t = restarted(
        &t,
        "  calendars:\n    homeZone: Europe/London\n    feeds:\n      - {name: Family, url: 'https://calendar.example.com/Family.ics'}\n",
        http.clone(),
        key(),
    );
    let live = t.state.calendars().unwrap().clone();
    live.refresh(Mode::All).await;
    let cookie = login(&t.state).await;
    let over = json!(crate::widgets::calendar::OVER_LIMIT);
    assert_eq!(
        errors(&t, &cookie).await.last(),
        Some(&("Club 8".into(), over.clone()))
    );
    // One goes. While the one that now fits is being read, nothing says it is over the limit.
    http.gets();
    http.gate.store(true, Ordering::SeqCst);
    let (t2, c2, first) = (t.state.clone(), cookie.clone(), ids[0]);
    let removal = tokio::spawn(async move {
        call(
            &t2,
            Method::DELETE,
            &format!("/api/v1/calendars/{first}"),
            &[("cookie", &c2)],
            None,
        )
        .await
    });
    let waited =
        tokio::time::timeout(std::time::Duration::from_secs(5), http.waiting.notified()).await;
    assert!(waited.is_ok(), "the one that now fits is read at once");
    assert_eq!(
        errors(&t, &cookie).await.last(),
        Some(&("Club 8".into(), Value::Null))
    );
    http.open.notify_one();
    assert_eq!(removal.await.unwrap().status, StatusCode::OK);
    assert_eq!(http.gets(), ["Club%208"], "and only it");
    let w = calendar(&t).unwrap();
    assert!(w.ok, "{w:?}");
    assert_eq!(w.payload["feeds"].as_array().unwrap().len(), 8);
    assert!(!w.payload.to_string().contains("limit"), "{}", w.payload);
}

#[tokio::test]
async fn before_the_first_round_a_config_feed_is_a_widget_not_read_yet() {
    let t = cal_hub(
        "  calendars:\n    homeZone: Europe/London\n    feeds:\n      - {name: Family, url: 'https://calendar.example.com/Family.ics'}\n",
        Gated::new(),
        key(),
    );
    // As the registry gave before the hub read its own calendars: there from the first second,
    // down until it has read (`vesper_widget_up{widget="calendar"} 0`).
    let w = calendar(&t).expect("the config has a feed");
    assert!(!w.ok && w.stale);
    assert_eq!(w.source, "calendar");
    assert_eq!(w.error.as_deref(), Some("not read yet"));
    // With no feed in the config, nothing until the hub has looked.
    let t = cal_hub("", Gated::new(), key());
    assert!(calendar(&t).is_none());
}

#[tokio::test]
async fn the_configs_feeds_alone_keep_their_last_payload_when_none_reads_as_before() {
    let http = Gated::new();
    let t = cal_hub(
        "  calendars:\n    homeZone: Europe/London\n    feeds:\n      - {name: Family, url: 'https://calendar.example.com/Family.ics'}\n      - {name: School, url: 'https://calendar.example.com/School.ics'}\n",
        http.clone(),
        key(),
    );
    let live = t.state.calendars().unwrap().clone();
    live.refresh(Mode::All).await;
    let good = calendar(&t).unwrap();
    http.fail("Family", true);
    http.fail("School", true);
    live.refresh(Mode::All).await;
    let w = calendar(&t).unwrap();
    assert_eq!(
        w.error.as_deref(),
        Some("Family: calendar feed responded 503; School: calendar feed responded 503")
    );
    // 0.4.0's: the payload as it was, its own time, not ok and stale.
    assert_eq!(
        w,
        vesper_types::WidgetData {
            ok: false,
            stale: true,
            error: w.error.clone(),
            ..good
        }
    );
}
