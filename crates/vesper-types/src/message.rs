//! Messages (decisions W23 to W26): a short notice the owner, or an automation holding the hub's
//! message token, sends to some screens or every screen for a while ("Dinner's ready"). The hub keeps
//! them and sends each claimed screen the ones meant for it as the `messages` widget, with its data,
//! every poll; the screen draws the newest over its pages until it ends.
//!
//! Times are RFC 3339 strings in UTC, as everywhere else between a screen and its hub.

use serde::{Deserialize, Serialize};

/// The most characters a message's text may have: what fits the smallest canvas the screen draws
/// on (16:10 at 130%, 985 by 615 design units) at the card's least size, even in the widest
/// letters (tested in vesper-core's `tests/messages.rs`).
pub const MESSAGE_TEXT_MAX: usize = 140;
/// The most characters a message's title may have.
pub const MESSAGE_TITLE_MAX: usize = 32;
/// How long a message shows when the sender does not say, seconds.
pub const MESSAGE_SECS_DEFAULT: u64 = 60;
/// The shortest and longest a message may show, seconds (5 s to 12 hours).
pub const MESSAGE_SECS_MIN: u64 = 5;
pub const MESSAGE_SECS_MAX: u64 = 12 * 3600;
/// The most messages active at once on the hub; a new one past it ends the oldest (W25).
pub const MESSAGE_ACTIVE_MAX: usize = 20;

/// One message as a screen gets it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageItem {
    pub id: i64,
    /// Plain text, trimmed, one space between words, at most [`MESSAGE_TEXT_MAX`] characters.
    pub text: String,
    /// At most [`MESSAGE_TITLE_MAX`] characters; drawn in capitals above the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// When it was sent.
    pub since: String,
    /// When it ends (it was ended early when this is before its sender asked).
    pub until: String,
}

/// The `messages` widget: what a screen shows over its pages, and how long its rotation has been
/// held for messages, so it resumes where it stopped (W24).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MessagesPayload {
    /// The messages showing on this screen now, newest first. Empty when none.
    pub items: Vec<MessageItem>,
    /// Seconds the screen's rotation has stood still under messages that have ended.
    pub held_secs: i64,
    /// When the messages showing now began to cover the screen (the first of a run of messages
    /// that overlap); `None` when none shows. The rotation stands still from then until the last
    /// of them ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_since: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WidgetSet;
    use serde_json::json;

    #[test]
    fn a_messages_widget_round_trips_and_folds_into_the_set() {
        let w = json!({
            "id": "messages", "ok": true, "updatedAt": "2026-12-14T12:00:00Z", "source": "Vesper",
            "stale": false,
            "payload": {
                "items": [
                    {"id": 7, "text": "Dinner's ready", "title": "Kitchen", "since": "2026-12-14T11:59:30Z", "until": "2026-12-14T12:00:30Z"},
                    {"id": 6, "text": "Washing machine done", "since": "2026-12-14T11:58:00Z", "until": "2026-12-14T12:03:00Z"}
                ],
                "heldSecs": 90,
                "heldSince": "2026-12-14T11:58:00Z"
            }
        });
        let set = WidgetSet::from_json(&json!([w.clone()]));
        let m = set.messages.as_ref().expect("the messages slot");
        assert_eq!(m.payload.items.len(), 2);
        assert_eq!(m.payload.items[0].title.as_deref(), Some("Kitchen"));
        assert_eq!(m.payload.items[1].title, None);
        assert_eq!(m.payload.held_secs, 90);
        assert_eq!(serde_json::to_value(m).unwrap(), w);
    }

    /// Nothing showing is an empty list, and a hub before messages sends no widget at all: the
    /// slot stays empty and the screen draws as before.
    #[test]
    fn no_messages_reads_as_the_default() {
        let p: MessagesPayload = serde_json::from_value(json!({})).unwrap();
        assert_eq!(p, MessagesPayload::default());
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v, json!({"items": [], "heldSecs": 0}));
        assert_eq!(WidgetSet::from_json(&json!([])).messages, None);
    }

    /// A poll whose list is empty clears the messages the screen held: the hub always sends the
    /// widget to a claimed screen, so the last message going is a change too.
    #[test]
    fn an_empty_list_replaces_the_last_one() {
        let one = json!({"id": "messages", "ok": true, "updatedAt": "2026-12-14T12:00:00Z", "source": "Vesper", "stale": false,
            "payload": {"items": [{"id": 1, "text": "Hi", "since": "2026-12-14T12:00:00Z", "until": "2026-12-14T12:01:00Z"}], "heldSecs": 0, "heldSince": "2026-12-14T12:00:00Z"}});
        let none = json!({"id": "messages", "ok": true, "updatedAt": "2026-12-14T12:00:10Z", "source": "Vesper", "stale": false,
            "payload": {"items": [], "heldSecs": 10}});
        let mut set = WidgetSet::from_json(&json!([one]));
        set.merge_json(&json!([none]));
        let p = &set.messages.as_ref().unwrap().payload;
        assert!(p.items.is_empty());
        assert_eq!((p.held_secs, p.held_since.as_deref()), (10, None));
    }
}
