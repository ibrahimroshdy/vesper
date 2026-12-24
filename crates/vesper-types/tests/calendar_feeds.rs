//! The calendar's wire form with several feeds (decisions W17 to W20): each item names its feed and
//! its marker colour, says when it ends, and the payload lists every feed with how its last read
//! went. Everything new is optional, so a payload from a hub before several feeds still reads, and
//! a new payload still reads on a screen that knows none of it.
use serde_json::json;
use vesper_types::*;

#[test]
fn marker_colours_are_a_small_fixed_set_by_name() {
    let ids: Vec<&str> = MarkerColour::ALL.iter().map(|c| c.id()).collect();
    assert_eq!(
        ids,
        ["blue", "orange", "green", "pink", "yellow", "purple", "teal", "red"]
    );
    for c in MarkerColour::ALL {
        assert_eq!(serde_json::to_value(c).unwrap(), json!(c.id()));
        assert_eq!(
            serde_json::from_value::<MarkerColour>(json!(c.id())).unwrap(),
            c
        );
        assert_eq!(MarkerColour::parse(c.id()), Some(c));
    }
    // Never free hex, never a poster's name that is not a marker.
    assert!(serde_json::from_value::<MarkerColour>(json!("#ff0000")).is_err());
    assert!(serde_json::from_value::<MarkerColour>(json!("paper")).is_err());
    // The default for the nth feed cycles through the set in order.
    assert_eq!(MarkerColour::nth(0), MarkerColour::Blue);
    assert_eq!(MarkerColour::nth(1), MarkerColour::Orange);
    assert_eq!(MarkerColour::nth(8), MarkerColour::Blue);
}

#[test]
fn an_item_from_a_hub_before_several_feeds_still_reads() {
    let old = json!({
        "uid": "a@x", "summary": "Lunch", "startDate": "2026-10-22",
        "startTime": "12:00", "allDay": false, "recurring": false
    });
    let i: CalendarItem = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(i.feed, None);
    assert_eq!(i.colour, None);
    assert_eq!(i.last_date, None);
    assert_eq!(i.end_time, None);
    // And writes back exactly as it came: nothing new on the wire when unset.
    assert_eq!(serde_json::to_value(&i).unwrap(), old);
    let p: CalendarPayload =
        serde_json::from_value(json!({"today": "2026-10-22", "horizonDays": 7, "items": [old]}))
            .unwrap();
    assert!(p.feeds.is_empty());
    assert!(serde_json::to_value(&p).unwrap().get("feeds").is_none());
}

#[test]
fn an_item_names_its_feed_colour_and_end() {
    let i = CalendarItem {
        uid: "a@x".into(),
        summary: "Swim".into(),
        start_date: "2026-10-22".into(),
        start_time: Some("17:00".into()),
        all_day: false,
        recurring: false,
        feed: Some("School".into()),
        colour: Some(MarkerColour::Green),
        last_date: Some("2026-10-22".into()),
        end_time: Some("18:30".into()),
    };
    let v = serde_json::to_value(&i).unwrap();
    assert_eq!(
        v,
        json!({
            "uid": "a@x", "summary": "Swim", "startDate": "2026-10-22", "startTime": "17:00",
            "allDay": false, "recurring": false, "feed": "School", "colour": "green",
            "lastDate": "2026-10-22", "endTime": "18:30"
        })
    );
    assert_eq!(serde_json::from_value::<CalendarItem>(v).unwrap(), i);
}

#[test]
fn a_feeds_status_says_how_its_last_read_went() {
    let f = FeedStatus {
        name: "Work".into(),
        colour: MarkerColour::Orange,
        updated_at: Some("2026-10-22T08:00:00.000Z".into()),
        stale: true,
        error: Some("calendar feed responded 503".into()),
        events: 40,
        upcoming: 6,
        skipped: 2,
        first_only: 1,
    };
    let v = serde_json::to_value(&f).unwrap();
    assert_eq!(
        v,
        json!({
            "name": "Work", "colour": "orange", "updatedAt": "2026-10-22T08:00:00.000Z",
            "stale": true, "error": "calendar feed responded 503", "events": 40, "upcoming": 6,
            "skipped": 2, "firstOnly": 1
        })
    );
    assert_eq!(serde_json::from_value::<FeedStatus>(v).unwrap(), f);
    // A feed never read has no time and says why.
    let never: FeedStatus = serde_json::from_value(json!({
        "name": "Family", "colour": "blue", "stale": true, "error": "not read yet",
        "events": 0, "upcoming": 0, "skipped": 0, "firstOnly": 0
    }))
    .unwrap();
    assert_eq!(never.updated_at, None);
}

#[test]
fn a_new_payload_reads_into_the_screens_widget_set() {
    let mut set = WidgetSet::default();
    set.merge_json(&json!([{
        "id": "calendar", "ok": true, "stale": false, "source": "Family, Work",
        "updatedAt": "2026-10-22T08:00:00.000Z",
        "payload": {
            "today": "2026-10-22", "horizonDays": 7,
            "items": [{"uid": "a", "summary": "Swim", "startDate": "2026-10-22", "startTime": "17:00",
                       "allDay": false, "recurring": false, "feed": "Family", "colour": "blue"}],
            "feeds": [{"name": "Family", "colour": "blue", "updatedAt": "2026-10-22T08:00:00.000Z",
                       "stale": false, "events": 1, "upcoming": 1, "skipped": 0, "firstOnly": 0}]
        }
    }]));
    let c = set.calendar.unwrap();
    assert_eq!(c.payload.items[0].colour, Some(MarkerColour::Blue));
    assert_eq!(c.payload.feeds[0].name, "Family");
}

#[test]
fn a_calendar_that_names_no_feeds_is_no_calendar() {
    let with = json!({"id": "calendar", "ok": true, "updatedAt": "2026-10-22T07:00:00Z", "source": "Family", "stale": false,
        "payload": {"today": "2026-10-22", "horizonDays": 7, "items": [
            {"uid": "a", "summary": "Piano lesson", "startDate": "2026-10-22", "startTime": null, "allDay": true, "recurring": false}
        ], "feeds": [{"name": "Family", "colour": "blue", "stale": false, "events": 1, "upcoming": 1, "skipped": 0, "firstOnly": 0}]}});
    let mut none = with.clone();
    none["payload"]["items"] = json!([]);
    none["payload"]["feeds"] = json!([]);
    let mut s = WidgetSet::from_json(&json!([with]));
    assert!(s.calendar.is_some());
    s.merge_json(&json!([none]));
    assert_eq!(s, WidgetSet::default(), "as if there had never been one");
    // An older hub names no feeds at all: its one feed, with nothing coming up.
    let mut older = none.clone();
    older["payload"].as_object_mut().unwrap().remove("feeds");
    assert!(WidgetSet::from_json(&json!([older])).calendar.is_some());
}
