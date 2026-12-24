use super::super::agents::tests::key;
use super::super::tests::{call, claimed, enrol, hub, login, KEY_A};
use super::*;
use axum::http::StatusCode;

/// A hub with one screen, Kitchen, and an agent's headers.
async fn with_agent(changes: bool) -> (super::super::tests::T, HeaderMap, String) {
    let t = hub();
    let cookie = claimed(&t.state, KEY_A).await;
    let auth = key(&t.state, &cookie, "Desk agent", changes).await;
    let mut h = HeaderMap::new();
    h.insert(header::AUTHORIZATION, auth.parse().unwrap());
    (t, h, cookie)
}

async fn said(s: &AppState, h: &HeaderMap, name: &str, args: Value) -> Said<String> {
    match run(&Api::new(s, h), name, args).await?.remove(0) {
        Content::Text(t) => Ok(t),
        Content::Png(b) => Ok(format!("png {}", b.len())),
    }
}

async fn read(s: &AppState, h: &HeaderMap, name: &str, args: Value) -> Value {
    serde_json::from_str(&said(s, h, name, args).await.unwrap()).unwrap()
}

#[test]
fn every_tool_says_what_it_takes_and_a_key_that_looks_sees_only_those_that_look() {
    let all = list(true);
    let look = list(false);
    assert_eq!((all.len(), look.len()), (19, 9));
    assert!(look
        .iter()
        .all(|t| t["annotations"]["readOnlyHint"] == true));
    for t in &all {
        let name = t["name"].as_str().unwrap();
        assert!(exists(name));
        let props = t["inputSchema"]["properties"].as_object().unwrap();
        for r in t["inputSchema"]["required"].as_array().unwrap() {
            assert!(props.contains_key(r.as_str().unwrap()), "{name}");
        }
        for (k, p) in props {
            assert!(p.get("type").is_some(), "{name}.{k}");
        }
    }
    // What an agent reads before every conversation: kept short.
    assert!(json!(all).to_string().len() < 12_000);
}

/// The names `check_fields` knows are the ones a layout really has.
#[test]
fn the_known_fields_are_a_layouts_own() {
    let mut l = serde_json::to_value(Layout::default()).unwrap();
    merge(
        &mut l,
        &json!({
            "formats": {"weekday": "short", "year": false, "seconds": true, "meridiem": "lower", "leadingZero": true},
            "bar": {"left": "page-name"},
            "home": {"name": "London", "country": "United Kingdom", "lat": 51.5, "lon": -0.1, "zone": "Europe/London"},
        }),
    );
    let l = serde_json::to_value(serde_json::from_value::<Layout>(l).unwrap()).unwrap();
    for (at, fields) in FIELDS {
        let here = at
            .split('.')
            .filter(|s| !s.is_empty())
            .fold(&l, |v, k| &v[k]);
        let mut has: Vec<&str> = here
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut knows = fields.to_vec();
        has.sort_unstable();
        knows.sort_unstable();
        assert_eq!(has, knows, "{at}");
    }
}

#[tokio::test]
async fn an_agent_sees_the_screens_and_those_waiting() {
    let (t, h, _) = with_agent(false).await;
    let code = enrol(&t.state, "another-key-another-key-another-key-another").await;
    let v = read(&t.state, &h, "list_screens", json!({})).await;
    assert_eq!(v["screens"][0]["name"], "Kitchen");
    assert_eq!(v["screens"][0]["layout"], "Living room");
    assert_eq!(v["waiting"][0]["code"], code.as_str());

    // The one screen need not be named; a page goes by its name.
    let png = said(&t.state, &h, "see_screen", json!({"page": "Weather"}))
        .await
        .unwrap();
    assert!(png.starts_with("png "), "{png}");
    let e = said(&t.state, &h, "see_screen", json!({"screen": "Attic"}))
        .await
        .unwrap_err();
    assert_eq!(e, "no screen is called \"Attic\"; there is Kitchen");
    let e = said(&t.state, &h, "see_screen", json!({"page": "Moon"}))
        .await
        .unwrap_err();
    assert!(
        e.starts_with("no page is called \"Moon\"; there is NOW, "),
        "{e}"
    );
}

#[tokio::test]
async fn a_key_that_looks_is_told_it_may_not_change() {
    let (t, h, _) = with_agent(false).await;
    for (name, args) in [
        ("identify_screen", json!({})),
        ("send_message", json!({"text": "Dinner"})),
        ("update_layout", json!({"change": {"theme": "night"}})),
        ("undo_change", json!({"version": 1})),
    ] {
        let e = said(&t.state, &h, name, args).await.unwrap_err();
        assert_eq!(e, "this agent key may look, not change", "{name}");
    }
}

#[tokio::test]
async fn changing_a_layout_touches_only_what_was_named_and_can_be_undone() {
    let (t, h, _) = with_agent(true).await;
    let s = &t.state;
    let before = read(s, &h, "get_layout", json!({})).await["layout"].clone();
    let change = json!({
        "theme": "night",
        "formats": {"clock": "12h"},
        // A page by its name, and a part keeping the widget it has.
        "pages": {"NOW": {"regions": {"clock": {"options": {"seconds": false}}}}},
    });
    let png = said(s, &h, "preview_layout", json!({"change": change}))
        .await
        .unwrap();
    assert!(png.starts_with("png "));
    assert_eq!(
        read(s, &h, "get_layout", json!({})).await["layout"],
        before,
        "a preview saves nothing"
    );
    let r = said(
        s,
        &h,
        "update_layout",
        json!({"layout": "living room", "change": change, "summary": "Night, 12-hour"}),
    )
    .await
    .unwrap();
    assert_eq!(r, "Saved Living room. 1 screen follows within seconds.");
    let after = read(s, &h, "get_layout", json!({})).await["layout"].clone();
    assert_eq!(after["theme"], "night");
    assert_eq!(after["formats"]["clock"], "12h");
    assert_eq!(after["formats"]["date"], before["formats"]["date"]);
    assert_eq!(after["rotation"], before["rotation"]);
    assert_eq!(
        after["pages"]["now"]["regions"]["clock"],
        json!({"kind": "clock", "options": {"seconds": false}})
    );
    let v = read(s, &h, "list_changes", json!({})).await;
    assert_eq!(v["changes"][0]["summary"], "Night, 12-hour");
    assert_eq!(v["changes"][0]["agent"], "Desk agent");

    let r = said(
        s,
        &h,
        "update_layout",
        json!({"change": {"theme": "night"}}),
    )
    .await
    .unwrap();
    assert_eq!(r, "Nothing to change: Living room is like that already.");

    let r = said(s, &h, "undo_change", json!({})).await.unwrap();
    assert!(
        r.starts_with("Living room is back to how it was on "),
        "{r}"
    );
    assert_eq!(read(s, &h, "get_layout", json!({})).await["layout"], before);
}

#[tokio::test]
async fn a_slip_comes_back_in_words_and_saves_nothing() {
    let (t, h, _) = with_agent(true).await;
    for (change, want) in [
        (
            json!({"them": "night"}),
            "them: no such field; there is rotation, theme",
        ),
        (
            json!({"formats": {"hours": 12}}),
            "formats.hours: no such field",
        ),
        (json!({"theme": "dark"}), "theme: "),
        (json!({}), "change: say what changes"),
        (json!({"pages": {"moon": {}}}), "no page is called \"moon\""),
        (
            json!({"pages": {"now": {"regions": {"clock": {"options": {"colour": 1}}}}}}),
            "pages.now.regions.clock",
        ),
    ] {
        let e = said(&t.state, &h, "update_layout", json!({"change": change}))
            .await
            .unwrap_err();
        assert!(e.contains(want), "{e}");
    }
    let e = said(&t.state, &h, "update_layout", json!({}))
        .await
        .unwrap_err();
    assert_eq!(e, "change: needed");
    let e = said(&t.state, &h, "see_screen", json!({"name": "Kitchen"}))
        .await
        .unwrap_err();
    assert!(e.starts_with("see_screen takes no \"name\""), "{e}");
    let v = read(&t.state, &h, "list_changes", json!({})).await;
    assert_eq!(v["total"], 1);
}

#[tokio::test]
async fn set_pages_shows_the_list_in_order_and_keeps_the_rest_switched_off() {
    let (t, h, _) = with_agent(true).await;
    let s = &t.state;
    let before = read(s, &h, "get_layout", json!({})).await["layout"]["rotation"].clone();
    let weather = before
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["page"] == "weather")
        .unwrap()["dwell"]
        .clone();
    said(
        s,
        &h,
        "set_pages",
        json!({"pages": [{"page": "Weather"}, {"page": "now", "seconds": 40, "colour": "sky"}]}),
    )
    .await
    .unwrap();
    let after = read(s, &h, "get_layout", json!({})).await["layout"]["rotation"].clone();
    assert_eq!(
        after[0],
        json!({"page": "weather", "enabled": true, "dwell": weather, "colour": null})
    );
    assert_eq!(
        after[1],
        json!({"page": "now", "enabled": true, "dwell": 40, "colour": "sky"})
    );
    assert_eq!(
        after.as_array().unwrap().len(),
        before.as_array().unwrap().len()
    );
    assert!(after.as_array().unwrap()[2..]
        .iter()
        .all(|p| p["enabled"] == false));
    let v = read(s, &h, "list_layouts", json!({})).await;
    assert_eq!(
        v["layouts"][0]["pages"],
        json!([{"page": "weather", "seconds": weather}, {"page": "now", "seconds": 40}])
    );
    let e = said(
        s,
        &h,
        "set_pages",
        json!({"pages": [{"page": "now", "seconds": 1}]}),
    )
    .await
    .unwrap_err();
    assert!(e.contains("between 8 and 60"), "{e}");
}

/// "Make NOW stay 40 seconds" with `set_pages` meant sending every page back, and an agent swapped
/// two of them on the way.
#[tokio::test]
async fn update_page_changes_one_page_and_leaves_the_others_where_they_are() {
    let (t, h, _) = with_agent(true).await;
    let s = &t.state;
    let before = read(s, &h, "get_layout", json!({})).await["layout"]["rotation"].clone();
    let change = json!({"page": "Weather", "seconds": 40, "colour": "sky"});
    said(s, &h, "update_page", change).await.unwrap();
    let after = read(s, &h, "get_layout", json!({})).await["layout"]["rotation"].clone();
    let mut want = before.clone();
    for p in want.as_array_mut().unwrap() {
        if p["page"] == "weather" {
            p["dwell"] = json!(40);
            p["colour"] = json!("sky");
        }
    }
    assert_eq!(after, want);
    let off = json!({"page": "weather", "show": false});
    said(s, &h, "update_page", off).await.unwrap();
    let v = read(s, &h, "list_layouts", json!({})).await;
    let shown = v["layouts"][0]["pages"].as_array().unwrap();
    assert!(!shown.is_empty() && shown.iter().all(|p| p["page"] != "weather"));
    for (args, why) in [
        (json!({"page": "weather"}), "say what changes"),
        (json!({"page": "weather", "seconds": 1}), "between 8 and 60"),
        (
            json!({"page": "nowhere", "show": true}),
            "no page is called",
        ),
    ] {
        let e = said(s, &h, "update_page", args).await.unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}

#[tokio::test]
async fn a_new_layout_a_new_screen_and_a_message() {
    let (t, h, cookie) = with_agent(true).await;
    let s = &t.state;
    let made = said(
        s,
        &h,
        "create_layout",
        json!({"name": "Bedroom", "from_layout": "Living room"}),
    )
    .await
    .unwrap();
    assert_eq!(
        made,
        "Made Bedroom. Give it to a screen with update_screen."
    );
    let code = enrol(s, "another-key-another-key-another-key-another").await;
    let e = said(s, &h, "add_screen", json!({"code": code}))
        .await
        .unwrap_err();
    assert_eq!(e, "say which layout: Bedroom, Living room");
    let r = said(
        s,
        &h,
        "add_screen",
        json!({"code": code.to_lowercase(), "name": "Bedroom", "layout": "bedroom"}),
    )
    .await
    .unwrap();
    assert_eq!(r, "Bedroom is added. It shows Bedroom in a moment.");
    let v = read(
        s,
        &h,
        "update_screen",
        json!({"screen": "Bedroom", "name": "Office", "layout": "Living room"}),
    )
    .await;
    assert_eq!(
        (&v["name"], &v["layout"]),
        (&json!("Office"), &json!("Living room"))
    );

    let m = read(
        s,
        &h,
        "send_message",
        json!({"text": "Dinner is ready", "screens": ["Office"], "seconds": 120}),
    )
    .await;
    assert_eq!(m["screens"][0]["name"], "Office");
    let up = read(s, &h, "list_messages", json!({})).await;
    assert_eq!(up[0]["text"], "Dinner is ready");
    let r = said(s, &h, "end_messages", json!({})).await.unwrap();
    assert_eq!(r, "1 message is off the screens.");
    let r = said(s, &h, "list_messages", json!({})).await.unwrap();
    assert_eq!(r, "No message is up.");

    // The panel's own list says it was not sent from the panel.
    let r = call(
        s,
        Method::GET,
        "/api/v1/versions",
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["items"][0]["agent"], "Desk agent");
}

#[tokio::test]
async fn the_options_come_in_parts() {
    let (t, h, _) = with_agent(false).await;
    let s = &t.state;
    let v = read(s, &h, "describe_options", json!({})).await;
    assert_eq!(v["pages"][0], "NOW");
    assert!(v["widgets"].as_array().unwrap().contains(&json!("clock")));
    // Every field of a layout is described.
    for f in FIELDS[0].1 {
        assert!(v["fields"].get(f).is_some(), "{f}");
    }
    for f in FIELDS[1].1 {
        assert!(v["fields"]["formats"].get(f).is_some(), "{f}");
    }
    let v = read(s, &h, "describe_options", json!({"about": "clock"})).await;
    assert_eq!(v["options"][0]["key"], "seconds");
    let v = read(s, &h, "describe_options", json!({"about": "pages"})).await;
    assert_eq!(v[0]["regions"]["clock"]["kind"], "clock");
    let v = read(s, &h, "describe_options", json!({"about": "calendar"})).await;
    assert!(v["methods"].is_array() && v.get("countries").is_none());
    let e = said(s, &h, "describe_options", json!({"about": "rockets"}))
        .await
        .unwrap_err();
    assert!(e.contains("clock, date"), "{e}");
    let v = read(s, &h, "search", json!({"what": "symbol", "text": "gold"})).await;
    assert!(v[0]["symbol"].is_string());
    let v = read(s, &h, "search", json!({"what": "country", "text": "japan"})).await;
    assert_eq!(v[0]["code"], "JP");
}

#[test]
fn a_merge_patch_merges_as_the_rfc_says() {
    let mut v = json!({"a": "b", "c": {"d": "e", "f": "g"}});
    merge(&mut v, &json!({"a": "z", "c": {"f": null}, "l": [1]}));
    assert_eq!(v, json!({"a": "z", "c": {"d": "e"}, "l": [1]}));
}

#[tokio::test]
async fn nothing_to_undo_is_said_so() {
    let t = hub();
    let cookie = login(&t.state).await;
    let auth = key(&t.state, &cookie, "Desk agent", true).await;
    let mut h = HeaderMap::new();
    h.insert(header::AUTHORIZATION, auth.parse().unwrap());
    let e = said(&t.state, &h, "undo_change", json!({}))
        .await
        .unwrap_err();
    assert_eq!(e, "there is nothing to undo: this is its first version");
    let e = said(&t.state, &h, "see_screen", json!({}))
        .await
        .unwrap_err();
    assert_eq!(e, "there is no screen yet");
}
