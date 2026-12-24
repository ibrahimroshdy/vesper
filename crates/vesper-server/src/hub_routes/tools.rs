//! What an agent can do with the hub: the tools `/mcp` lists and the `vesper` command calls.
//!
//! A tool is a short walk over this hub's own API, made with the agent's own key, so an agent may
//! do exactly what its key may and every check stays in one place. A screen or a layout goes by
//! its name or its slug, and may be left out while there is only one.

use crate::routes::AppState;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, HeaderMap, HeaderValue, Method, Request};
use serde_json::{json, Map, Value};
use std::net::SocketAddr;
use tower::ServiceExt;
use vesper_types::{Layout, DEFAULT_DWELL_SECS, MAX_DWELL_SECS, MIN_DWELL_SECS};

type Said<T> = Result<T, String>;

/// A part of a tool's answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    Png(Vec<u8>),
}

struct Tool {
    name: &'static str,
    title: &'static str,
    about: &'static str,
    /// Whether it changes anything: a key that may only look is not shown it.
    change: bool,
    /// Its arguments, as JSON Schema properties.
    args: fn() -> Value,
    required: &'static [&'static str],
}

fn none() -> Value {
    json!({})
}

fn screen() -> Value {
    json!({ "type": "string", "description": "A screen's name. May be left out when there is only one." })
}

fn layout() -> Value {
    json!({ "type": "string", "description": "A layout's name. May be left out when there is only one." })
}

fn page() -> Value {
    json!({ "type": "string", "description": "Draw this page instead of the one showing now, such as WEATHER." })
}

fn change() -> Value {
    json!({
        "type": "object",
        "description": "Only what changes, as a JSON merge patch of the layout: objects merge, lists replace, null puts a field back to its default. Such as {\"theme\": \"night\"} or {\"formats\": {\"clock\": \"12h\"}} or {\"pages\": {\"now\": {\"regions\": {\"clock\": {\"options\": {\"seconds\": false}}}}}}.",
    })
}

static TOOLS: [Tool; 19] = [
    Tool {
        name: "list_screens",
        title: "List screens",
        about: "Every screen: its name, its layout, whether it is online and the page it shows. Also the screens waiting to be added, with their codes.",
        change: false,
        args: none,
        required: &[],
    },
    Tool {
        name: "see_screen",
        title: "See a screen",
        about: "A picture of what a screen shows now, or of any one of its pages.",
        change: false,
        args: || json!({ "screen": screen(), "page": page() }),
        required: &[],
    },
    Tool {
        name: "list_layouts",
        title: "List layouts",
        about: "Every layout with the screens that use it and its pages in order, and the templates a new layout can start from.",
        change: false,
        args: none,
        required: &[],
    },
    Tool {
        name: "get_layout",
        title: "Read a layout",
        about: "One layout whole: its pages, their order and seconds, the widgets, and the settings.",
        change: false,
        args: || json!({ "layout": layout() }),
        required: &[],
    },
    Tool {
        name: "preview_layout",
        title: "Preview a change",
        about: "A picture of a page of the layout with a change that is not saved. Leave out change to see the layout as it is.",
        change: false,
        args: || {
            json!({
                "layout": layout(),
                "change": change(),
                "page": { "type": "string", "description": "The page to draw. The first one shown, when left out." },
                "screen": { "type": "string", "description": "Draw it at this screen's size." },
            })
        },
        required: &[],
    },
    Tool {
        name: "describe_options",
        title: "Describe the options",
        about: "What a layout can hold. Start with \"layout\" for every field and the names of the pages, widgets and templates, then ask about one of them.",
        change: false,
        args: || {
            json!({
                "about": {
                    "type": "string",
                    "description": "\"layout\", \"pages\" (the parts of each page and their usual widgets), \"templates\" (the arrangements of a page), \"calendar\" (prayer methods and holidays), or a widget's kind such as \"clock\" for its options.",
                },
            })
        },
        required: &[],
    },
    Tool {
        name: "search",
        title: "Search places, tickers and countries",
        about: "Find a place (for home), a ticker (for markets and money) or a country (for holidays). A place comes back ready to use as home.",
        change: false,
        args: || {
            json!({
                "what": { "type": "string", "enum": ["place", "symbol", "country"] },
                "text": { "type": "string", "description": "A name, or a part of one." },
            })
        },
        required: &["what", "text"],
    },
    Tool {
        name: "list_messages",
        title: "List messages",
        about: "The messages up on the screens now, with who they are for and when they end.",
        change: false,
        args: none,
        required: &[],
    },
    Tool {
        name: "list_changes",
        title: "List changes",
        about: "The history of the layouts, newest first: what changed, when, and which agent did it (none named: the owner). Twenty at a time.",
        change: false,
        args: || {
            json!({
                "layout": { "type": "string", "description": "Only this layout's changes." },
                "page": { "type": "integer", "minimum": 1, "description": "The next twenty: 2, 3..." },
            })
        },
        required: &[],
    },
    Tool {
        name: "identify_screen",
        title: "Identify a screen",
        about: "Shows a screen's name on it for ten seconds, to tell which one it is.",
        change: true,
        args: || json!({ "screen": screen() }),
        required: &[],
    },
    Tool {
        name: "add_screen",
        title: "Add a screen",
        about: "Adds the screen that shows this six-letter code (list_screens names those waiting).",
        change: true,
        args: || {
            json!({
                "code": { "type": "string", "description": "The code on the screen." },
                "name": { "type": "string", "description": "What to call it, such as Kitchen." },
                "layout": { "type": "string", "description": "The layout it shows. May be left out when there is only one." },
            })
        },
        required: &["code"],
    },
    Tool {
        name: "update_screen",
        title: "Update a screen",
        about: "Renames a screen, gives it another layout, or changes how it uses its display.",
        change: true,
        args: || {
            json!({
                "screen": screen(),
                "name": { "type": "string", "description": "Its new name." },
                "layout": { "type": "string", "description": "The layout to show." },
                "display": {
                    "type": "object",
                    "description": "Only what changes: rotate (true for upside down), textScale (percent), edges ({top, right, bottom, left} in percent).",
                },
            })
        },
        required: &[],
    },
    Tool {
        name: "update_page",
        title: "Change one page",
        about: "How long one page of a layout stays up, whether it is shown, or its background. The other pages stay as they are. For what is on the page, update_layout.",
        change: true,
        args: || {
            json!({
                "layout": layout(),
                "page": { "type": "string", "description": "Such as NOW." },
                "seconds": { "type": "integer", "minimum": MIN_DWELL_SECS, "maximum": MAX_DWELL_SECS, "description": "How long it stays up." },
                "show": { "type": "boolean", "description": "Whether the layout shows it." },
                "colour": { "type": ["string", "null"], "description": "Its background, such as sky; null for its own." },
            })
        },
        required: &["page"],
    },
    Tool {
        name: "set_pages",
        title: "Set the pages",
        about: "Which pages a layout shows, in what order and for how long. For one page's seconds, update_page is safer. Every page to show must be in the list; the others are switched off and keep their settings.",
        change: true,
        args: || {
            json!({
                "layout": layout(),
                "pages": {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "type": "object",
                        "properties": {
                            "page": { "type": "string", "description": "Such as NOW." },
                            "seconds": { "type": "integer", "minimum": MIN_DWELL_SECS, "maximum": MAX_DWELL_SECS, "description": "How long it stays up. As it was, when left out." },
                            "colour": { "type": ["string", "null"], "description": "The page's background, such as sky; null for its own." },
                        },
                        "required": ["page"],
                    },
                },
            })
        },
        required: &["pages"],
    },
    Tool {
        name: "update_layout",
        title: "Change a layout",
        about: "Changes a layout: theme, clock and date formats, units, home place, tickers, widgets and their options, calendar settings. Every screen with the layout follows within seconds. describe_options lists the fields.",
        change: true,
        args: || {
            json!({
                "layout": layout(),
                "change": change(),
                "summary": { "type": "string", "description": "A few words for the history, such as \"12-hour clock\"." },
            })
        },
        required: &["change"],
    },
    Tool {
        name: "create_layout",
        title: "Make a layout",
        about: "Makes a new layout from another layout or from a template; from neither, it starts with the usual pages. Give it to a screen with update_screen.",
        change: true,
        args: || {
            json!({
                "name": { "type": "string" },
                "from_layout": { "type": "string", "description": "The layout to copy." },
                "from_template": { "type": "string", "description": "The template to start from." },
            })
        },
        required: &["name"],
    },
    Tool {
        name: "send_message",
        title: "Send a message",
        about: "Puts a short message over the pages, on every screen or on some. It goes away by itself.",
        change: true,
        args: || {
            json!({
                "text": { "type": "string", "description": "Plain text, no emoji." },
                "title": { "type": "string", "description": "A word or two above it, such as Dinner." },
                "screens": { "type": "array", "items": { "type": "string" }, "description": "Names of screens. Every screen, when left out." },
                "seconds": { "type": "integer", "minimum": vesper_types::MESSAGE_SECS_MIN, "maximum": vesper_types::MESSAGE_SECS_MAX, "description": "How long it stays: a minute, when left out." },
            })
        },
        required: &["text"],
    },
    Tool {
        name: "end_messages",
        title: "End messages",
        about: "Takes one message off the screens, or all of them.",
        change: true,
        args: || json!({ "id": { "type": "integer", "description": "From list_messages. All of them, when left out." } }),
        required: &[],
    },
    Tool {
        name: "undo_change",
        title: "Undo a change",
        about: "Puts a layout back to how it was before its last change, or to any earlier version. This is a change too, so it can be undone.",
        change: true,
        args: || {
            json!({
                "layout": layout(),
                "version": { "type": "integer", "description": "An id from list_changes: the layout goes back to that version." },
            })
        },
        required: &[],
    },
];

fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

pub fn exists(name: &str) -> bool {
    tool(name).is_some()
}

/// The tools a key sees, always in the same order: those that change something only when it may.
pub fn list(changes: bool) -> Vec<Value> {
    TOOLS
        .iter()
        .filter(|t| changes || !t.change)
        .map(|t| {
            json!({
                "name": t.name,
                "title": t.title,
                "description": t.about,
                "inputSchema": {
                    "type": "object",
                    "properties": (t.args)(),
                    "required": t.required,
                    "additionalProperties": false,
                },
                "annotations": {
                    "title": t.title,
                    "readOnlyHint": !t.change,
                    // History has every version, so nothing here is lost for good.
                    "destructiveHint": false,
                    "openWorldHint": false,
                },
            })
        })
        .collect()
}

/// The hub's own API, called as the agent.
pub struct Api<'a> {
    state: &'a AppState,
    auth: HeaderValue,
}

/// A path segment or a query value, escaped.
fn enc(s: &str) -> String {
    use std::fmt::Write;
    s.bytes().fold(String::new(), |mut o, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            let _ = write!(o, "%{b:02X}");
        }
        o
    })
}

impl<'a> Api<'a> {
    pub fn new(state: &'a AppState, headers: &HeaderMap) -> Self {
        Self {
            state,
            auth: headers
                .get(header::AUTHORIZATION)
                .cloned()
                .unwrap_or(HeaderValue::from_static("")),
        }
    }

    /// The answer's bytes, or in words what went wrong and where.
    async fn call(&self, m: Method, uri: &str, body: Option<&Value>) -> Said<(u16, Vec<u8>)> {
        let mut b = Request::builder()
            .method(m)
            .uri(uri)
            .header(header::AUTHORIZATION, self.auth.clone())
            .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))));
        if body.is_some() {
            b = b.header(header::CONTENT_TYPE, "application/json");
        }
        let req = b
            .body(body.map_or(Body::empty(), |v| Body::from(v.to_string())))
            .map_err(|e| e.to_string())?;
        let res = crate::routes::router(self.state.clone())
            .oneshot(req)
            .await
            .unwrap_or_else(|e| match e {});
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .map_err(|e| e.to_string())?;
        if status.is_success() {
            return Ok((status.as_u16(), bytes.to_vec()));
        }
        let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let what = v["error"]
            .as_str()
            .map_or_else(|| format!("the hub answered {status}"), str::to_owned);
        let said = match v["key"].as_str() {
            Some(k) => format!("{k}: {what}"),
            None => what,
        };
        Err(if status == 409 {
            format!("{CONFLICT}{said}")
        } else {
            said
        })
    }

    async fn json(&self, m: Method, uri: &str, body: Option<&Value>) -> Said<Value> {
        let (_, b) = self.call(m, uri, body).await?;
        Ok(serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    async fn get(&self, uri: &str) -> Said<Value> {
        self.json(Method::GET, uri, None).await
    }

    /// Every item of a list the API hands out a page at a time.
    async fn all(&self, uri: &str) -> Said<(Vec<Value>, Value)> {
        let mut items = Vec::new();
        for page in 1.. {
            let mut v = self.get(&format!("{uri}?page={page}")).await?;
            let got = v["items"].as_array_mut().map(std::mem::take);
            let got = got.unwrap_or_default();
            let done = got.is_empty();
            items.extend(got);
            if done || items.len() as u64 >= v["total"].as_u64().unwrap_or(0) {
                return Ok((items, v));
            }
        }
        unreachable!("the pages end")
    }

    /// The slug of the `kind` ("screen", "layout") called `name`.
    async fn find(&self, kind: &str, name: Option<&str>) -> Said<String> {
        let (items, _) = self.all(&format!("/api/v1/{kind}s")).await?;
        let known = |i: &Value, n: &str| {
            [&i["slug"], &i["name"]]
                .iter()
                .any(|v| v.as_str().is_some_and(|v| v.eq_ignore_ascii_case(n)))
        };
        let hit = match name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => items.iter().find(|i| known(i, n)),
            None if items.len() == 1 => items.first(),
            None => None,
        };
        if let Some(slug) = hit.and_then(|i| i["slug"].as_str()) {
            return Ok(slug.to_owned());
        }
        let names: Vec<&str> = items.iter().filter_map(|i| i["name"].as_str()).collect();
        Err(match (name, names.is_empty()) {
            (_, true) => format!("there is no {kind} yet"),
            (Some(n), _) => format!("no {kind} is called {n:?}; there is {}", names.join(", ")),
            (None, _) => format!("say which {kind}: {}", names.join(", ")),
        })
    }
}

/// Marks an error that is only another change landing first.
const CONFLICT: &str = "\u{0}";

fn text(v: &Value) -> Said<Vec<Content>> {
    Ok(vec![Content::Text(v.to_string())])
}

fn words(s: impl Into<String>) -> Said<Vec<Content>> {
    Ok(vec![Content::Text(s.into())])
}

/// Some keys of an object, those it has.
fn pick(v: &Value, keys: &[&str]) -> Value {
    let kept: Map<String, Value> = keys
        .iter()
        .filter(|k| !v[**k].is_null())
        .map(|k| ((*k).to_owned(), v[*k].clone()))
        .collect();
    Value::Object(kept)
}

/// JSON merge patch (RFC 7386): objects merge, `null` removes, anything else replaces.
fn merge(target: &mut Value, patch: &Value) {
    let Some(p) = patch.as_object() else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = json!({});
    }
    let t = target.as_object_mut().expect("made an object above");
    for (k, v) in p {
        if v.is_null() {
            t.remove(k);
        } else {
            merge(t.entry(k.clone()).or_insert(Value::Null), v);
        }
    }
}

/// The fields a layout has, by where they sit. Reading a layout skips what it does not know (a
/// newer hub's), but an agent's slip should come back as one, not as nothing.
const FIELDS: [(&str, &[&str]); 7] = [
    (
        "",
        &[
            "rotation", "theme", "formats", "zones", "markets", "money", "units", "home", "pages",
            "custom", "calendar", "bar",
        ],
    ),
    (
        "formats",
        &[
            "date",
            "clock",
            "temperature",
            "weekday",
            "year",
            "seconds",
            "meridiem",
            "leadingZero",
        ],
    ),
    ("units", &["wind", "rain"]),
    ("zones", &["home", "strip"]),
    (
        "calendar",
        &["rhythm", "instead", "prayer", "hijri", "holidays"],
    ),
    ("calendar.prayer", &["method", "school", "highLatitude"]),
    (
        "calendar.holidays",
        &["countries", "public", "islamic", "christian", "markets"],
    ),
];

fn check_fields(change: &Value) -> Said<()> {
    let Some(top) = change.as_object() else {
        return Err(
            "change: an object with only what changes, such as {\"theme\": \"night\"}".into(),
        );
    };
    if top.is_empty() {
        return Err("change: say what changes, such as {\"theme\": \"night\"}".into());
    }
    for (at, fields) in FIELDS {
        let here = at
            .split('.')
            .filter(|s| !s.is_empty())
            .fold(change, |v, k| &v[k]);
        for k in here.as_object().into_iter().flat_map(Map::keys) {
            if !fields.contains(&k.as_str()) {
                let dot = if at.is_empty() { "" } else { "." };
                return Err(format!(
                    "{at}{dot}{k}: no such field; there is {}",
                    fields.join(", ")
                ));
            }
        }
    }
    Ok(())
}

/// A page's id from its id or its name, in any capitals.
fn page_id(catalog: &Value, layout: &Value, name: &str) -> Said<String> {
    let built = catalog["pages"].as_array().into_iter().flatten();
    let own = layout["custom"].as_array().into_iter().flatten();
    let pages: Vec<&Value> = built.chain(own).collect();
    let n = name.trim();
    pages
        .iter()
        .find(|p| {
            [&p["id"], &p["name"]]
                .iter()
                .any(|v| v.as_str().is_some_and(|v| v.eq_ignore_ascii_case(n)))
        })
        .and_then(|p| p["id"].as_str().map(str::to_owned))
        .ok_or_else(|| {
            let names: Vec<&str> = pages.iter().filter_map(|p| p["name"].as_str()).collect();
            format!("no page is called {n:?}; there is {}", names.join(", "))
        })
}

/// A layout with `change` in it. A part given options but no widget keeps the widget it has, the
/// page's usual one when nobody chose another.
fn changed(catalog: &Value, layout: &Value, change: &Value) -> Said<Value> {
    check_fields(change)?;
    let mut change = change.clone();
    // Pages go by name too.
    if let Some(pages) = change["pages"].as_object().cloned() {
        let mut by_id = Map::new();
        for (k, v) in pages {
            by_id.insert(page_id(catalog, layout, &k)?, v);
        }
        change["pages"] = Value::Object(by_id);
    }
    let mut out = layout.clone();
    merge(&mut out, &change);
    for (page, spec) in out["pages"].as_object_mut().into_iter().flatten() {
        let usual = catalog["pages"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["id"] == page.as_str()));
        for (region, w) in spec["regions"].as_object_mut().into_iter().flatten() {
            let kind = usual.map(|p| &p["regions"][region]["kind"]);
            if let (Some(kind), Some(w)) = (kind.filter(|k| k.is_string()), w.as_object_mut()) {
                w.entry("kind").or_insert_with(|| kind.clone());
            }
        }
    }
    let l: Layout = serde_path_to_error::deserialize(&out).map_err(|e| {
        let at = e.path().to_string();
        format!("{at}: {}", e.into_inner())
    })?;
    serde_json::to_value(l).map_err(|e| e.to_string())
}

/// Change a layout and save it, starting again if another change lands in between.
async fn save(
    api: &Api<'_>,
    slug: &str,
    summary: Option<&str>,
    edit: impl Fn(&Value) -> Said<Value>,
) -> Said<Vec<Content>> {
    let uri = format!("/api/v1/layouts/{}", enc(slug));
    let mut tries = 0;
    let (was, saved) = loop {
        let l = api.get(&uri).await?;
        let mut body = json!({ "layout": edit(&l["layout"])?, "baseRev": l["rev"] });
        if let Some(s) = summary {
            body["summary"] = json!(s);
        }
        match api.json(Method::PUT, &uri, Some(&body)).await {
            Ok(v) => break (l, v),
            Err(e) if e.starts_with(CONFLICT) && tries < 3 => tries += 1,
            Err(e) => return Err(e.trim_start_matches(CONFLICT).to_owned()),
        }
    };
    let name = was["name"].as_str().unwrap_or(slug);
    if saved["rev"] == was["rev"] {
        return words(format!("Nothing to change: {name} is like that already."));
    }
    words(match saved["appliedTo"].as_u64().unwrap_or(0) {
        0 => format!("Saved {name}. No screen shows it yet."),
        1 => format!("Saved {name}. 1 screen follows within seconds."),
        n => format!("Saved {name}. {n} screens follow within seconds."),
    })
}

/// The pages a layout shows, in order: `[{ page, name, seconds }]`.
fn shown(layout: &Value) -> Value {
    let name = |id: &Value| {
        layout["custom"]
            .as_array()
            .and_then(|a| a.iter().find(|c| c["id"] == *id))
            .map_or(Value::Null, |c| c["name"].clone())
    };
    layout["rotation"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["enabled"] == true)
        .map(|s| {
            let mut v = json!({ "page": s["page"], "seconds": s["dwell"] });
            let n = name(&s["page"]);
            if !n.is_null() {
                v["name"] = n;
            }
            v
        })
        .collect()
}

/// Set these fields; a null is a value here, not a wish to drop the field.
fn merge_all(target: &mut Value, fields: &Map<String, Value>) {
    for (k, v) in fields {
        target[k] = v.clone();
    }
}

/// The rotation with `pages` on, in that order, and the rest off behind them.
fn rotation(catalog: &Value, layout: &Value, pages: &[Value]) -> Said<Value> {
    let old = layout["rotation"].as_array().cloned().unwrap_or_default();
    let mut slots: Vec<Value> = Vec::new();
    for p in pages {
        // "weather" does as well as {"page": "weather"}.
        let name = p.as_str().or(p["page"].as_str()).unwrap_or_default();
        let id = page_id(catalog, layout, name)?;
        if slots.iter().any(|s| s["page"] == id.as_str()) {
            return Err(format!("pages: {name} is in the list twice"));
        }
        let mut slot = old
            .iter()
            .find(|s| s["page"] == id.as_str())
            .cloned()
            .unwrap_or_else(|| json!({ "page": id, "dwell": DEFAULT_DWELL_SECS, "colour": null }));
        slot["enabled"] = json!(true);
        if let Some(n) = p.get("seconds").filter(|n| !n.is_null()) {
            slot["dwell"] = n.clone();
        }
        if let Some(c) = p.get("colour") {
            slot["colour"] = c.clone();
        }
        slots.push(slot);
    }
    for mut s in old {
        if !slots.iter().any(|t| t["page"] == s["page"]) {
            s["enabled"] = json!(false);
            slots.push(s);
        }
    }
    Ok(Value::Array(slots))
}

/// What `describe_options` says of the layout itself.
fn layout_fields(catalog: &Value, templates: &Value) -> Value {
    let list = |v: &Value, k: &str| -> Vec<Value> {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|x| x[k].clone())
            .collect()
    };
    json!({
        "fields": {
            "rotation": "the pages in order; change them with set_pages",
            "theme": "auto (follows the sun), day, night, deep",
            "formats": {
                "clock": "24h, 12h",
                "date": "weekday-day-month (22 October 2026), day-mon-year (22 Oct 2026), day-month-year (22/10/2026), month-day-slash (10/22/2026), month-day-year (October 22, 2026), day-month-dot (22.10.2026), iso (2026-10-22)",
                "temperature": "c, f",
                "weekday": "off, short, full: before a date on one line",
                "year": "true, false",
                "seconds": "true, false: on clocks that follow the layout",
                "meridiem": "upper, lower: PM or pm",
                "leadingZero": "true, false: on the hours",
            },
            "units": { "wind": "kmh, mph", "rain": "mm, in" },
            "home": "the place for the clock, sun, weather and prayers: a result of search with what=place, whole",
            "zones": { "home": "a time zone such as Europe/London, used when there is no home place", "strip": "a list of time zones: the other cities on WORLD" },
            "markets": "a list of tickers for MARKETS, from search with what=symbol",
            "money": "a list of tickers for MONEY",
            "pages": "the widget in each part of a page: {\"now\": {\"regions\": {\"clock\": {\"kind\": \"clock\", \"options\": {}}}}}; ask about \"pages\" for the parts, and about a widget for its options",
            "custom": "pages made by the owner: [{\"id\": \"custom-1\", \"name\": \"DESK\", \"template\": \"hero-3\"}]; ask about \"templates\" for their parts",
            "calendar": { "rhythm": "prayer, sun, off", "instead": "what stands in for the prayers when off", "prayer": "method, school, highLatitude", "hijri": "true, false, or null to follow the rhythm", "holidays": "countries, public, islamic, christian, markets" },
            "bar": "the options of the top-bar widget, on every page",
        },
        "pages": list(&catalog["pages"], "name"),
        "widgets": list(&catalog["widgets"], "kind"),
        "templates": list(&catalog["templates"], "id"),
        "startFrom": list(templates, "name"),
    })
}

async fn describe(api: &Api<'_>, about: &str) -> Said<Vec<Content>> {
    let c = api.get("/api/v1/catalog").await?;
    match about.trim().to_ascii_lowercase().as_str() {
        "" | "layout" => text(&layout_fields(&c, &api.get("/api/v1/templates").await?)),
        "pages" => text(&c["pages"]),
        "templates" => text(&c["templates"]),
        "calendar" => text(&pick(
            &c["calendar"],
            &[
                "methods",
                "methodDefault",
                "methodByCountry",
                "highLatitude",
                "instead",
                "maxCountries",
                "closures",
            ],
        )),
        kind => {
            let widgets = c["widgets"].as_array().cloned().unwrap_or_default();
            match widgets.iter().find(|w| w["kind"] == kind) {
                Some(w) => text(w),
                None => Err(format!(
                    "about: layout, pages, templates, calendar, or a widget: {}",
                    widgets
                        .iter()
                        .filter_map(|w| w["kind"].as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            }
        }
    }
}

/// Run one tool. What went wrong comes back in words the agent can act on.
pub async fn run(api: &Api<'_>, name: &str, args: Value) -> Said<Vec<Content>> {
    let t = tool(name).ok_or_else(|| format!("no tool is called {name}"))?;
    let takes = (t.args)();
    let given = args.as_object().ok_or("arguments: an object")?;
    if let Some(k) = given.keys().find(|k| takes.get(k.as_str()).is_none()) {
        let names: Vec<&String> = takes.as_object().into_iter().flat_map(Map::keys).collect();
        return Err(format!("{name} takes no {k:?}; it takes {names:?}"));
    }
    if let Some(k) = t.required.iter().find(|k| args[**k].is_null()) {
        return Err(format!("{k}: needed"));
    }
    let s = |k: &str| args[k].as_str().filter(|v| !v.trim().is_empty());
    match name {
        "list_screens" => {
            let (items, last) = api.all("/api/v1/screens").await?;
            let screens: Vec<Value> = items
                .iter()
                .map(|i| {
                    let mut v = pick(i, &["name", "online", "page", "lastSeenAt", "version"]);
                    v["layout"] = i["layout"]["name"].clone();
                    if i["behind"] == true {
                        v["behind"] = json!(true);
                    }
                    v
                })
                .collect();
            let waiting: Vec<Value> = last["pending"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| pick(p, &["code", "suggestedName", "address", "firstSeenAt"]))
                .collect();
            text(&json!({ "screens": screens, "waiting": waiting }))
        }
        "see_screen" => {
            let slug = api.find("screen", s("screen")).await?;
            let mut uri = format!("/api/v1/screens/{}/mirror.png", enc(&slug));
            if let Some(p) = s("page") {
                let l = api.get(&format!("/api/v1/screens/{}", enc(&slug))).await?;
                let of = l["layout"]["slug"].as_str().unwrap_or_default();
                let l = api.get(&format!("/api/v1/layouts/{}", enc(of))).await?;
                let c = api.get("/api/v1/catalog").await?;
                uri += &format!("?page={}", enc(&page_id(&c, &l["layout"], p)?));
            }
            let (_, png) = api.call(Method::GET, &uri, None).await?;
            Ok(vec![Content::Png(png)])
        }
        "list_layouts" => {
            let (items, _) = api.all("/api/v1/layouts").await?;
            let mut layouts = Vec::new();
            for i in &items {
                let mut v = pick(i, &["name", "screens", "updatedAt"]);
                let slug = i["slug"].as_str().unwrap_or_default();
                let l = api.get(&format!("/api/v1/layouts/{}", enc(slug))).await?;
                v["pages"] = shown(&l["layout"]);
                layouts.push(v);
            }
            let templates: Vec<Value> = api
                .get("/api/v1/templates")
                .await?
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| t["name"].clone())
                .collect();
            text(&json!({ "layouts": layouts, "templates": templates }))
        }
        "get_layout" => {
            let slug = api.find("layout", s("layout")).await?;
            let l = api.get(&format!("/api/v1/layouts/{}", enc(&slug))).await?;
            text(&pick(&l, &["name", "screens", "updatedAt", "layout"]))
        }
        "preview_layout" => {
            let slug = api.find("layout", s("layout")).await?;
            let base = format!("/api/v1/layouts/{}", enc(&slug));
            let mut l = api.get(&base).await?["layout"].take();
            let c = api.get("/api/v1/catalog").await?;
            if !args["change"].is_null() {
                l = changed(&c, &l, &args["change"])?;
            }
            let page = match s("page") {
                Some(p) => page_id(&c, &l, p)?,
                None => shown(&l)[0]["page"].as_str().unwrap_or("now").to_owned(),
            };
            let mut uri = format!("{base}/preview.png?page={}", enc(&page));
            if let Some(n) = s("screen") {
                uri += &format!("&screen={}", enc(&api.find("screen", Some(n)).await?));
            }
            let (_, png) = api.call(Method::POST, &uri, Some(&l)).await?;
            Ok(vec![Content::Png(png)])
        }
        "describe_options" => describe(api, s("about").unwrap_or("layout")).await,
        "search" => {
            let what = s("what").unwrap_or_default();
            if !["place", "symbol", "country"].contains(&what) {
                return Err("what: place, symbol or country".into());
            }
            let q = enc(s("text").unwrap_or_default());
            let v = api.get(&format!("/api/v1/search/{what}?q={q}")).await?;
            let hits: Vec<Value> = v
                .as_array()
                .into_iter()
                .flatten()
                .take(20)
                .cloned()
                .collect();
            if hits.is_empty() {
                return words("Nothing by that name.");
            }
            text(&json!(hits))
        }
        "list_messages" => {
            let v = api.get("/api/v1/messages").await?;
            if v.as_array().is_none_or(Vec::is_empty) {
                return words("No message is up.");
            }
            text(&v)
        }
        "list_changes" => {
            let mut uri = format!(
                "/api/v1/versions?page={}",
                args["page"].as_u64().unwrap_or(1)
            );
            if let Some(l) = s("layout") {
                uri += &format!("&layout={}", enc(&api.find("layout", Some(l)).await?));
            }
            let v = api.get(&uri).await?;
            let items: Vec<Value> = v["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|i| {
                    let mut o = pick(i, &["id", "summary", "createdAt", "agent", "snapshot"]);
                    o["layout"] = i["layout"]["name"].clone();
                    o
                })
                .collect();
            text(&json!({ "changes": items, "total": v["total"] }))
        }
        "identify_screen" => {
            let slug = api.find("screen", s("screen")).await?;
            let uri = format!("/api/v1/screens/{}/identify", enc(&slug));
            api.call(Method::POST, &uri, None).await?;
            words("Its name is on it for ten seconds.")
        }
        "add_screen" => {
            let layout = api.find("layout", s("layout")).await?;
            let code = s("code")
                .unwrap_or_default()
                .to_uppercase()
                .replace(' ', "");
            let mut body = json!({ "code": code, "layout": layout });
            if let Some(n) = s("name") {
                body["name"] = json!(n);
            }
            let v = api
                .json(Method::POST, "/api/v1/screens/claim", Some(&body))
                .await?;
            words(format!(
                "{} is added. It shows {} in a moment.",
                v["name"].as_str().unwrap_or("The screen"),
                v["layout"]["name"].as_str().unwrap_or("its layout"),
            ))
        }
        "update_screen" => {
            let slug = api.find("screen", s("screen")).await?;
            let mut body = pick(&args, &["name", "display"]);
            if let Some(l) = s("layout") {
                body["layout"] = json!(api.find("layout", Some(l)).await?);
            }
            if body.as_object().is_none_or(Map::is_empty) {
                return Err("say what changes: name, layout or display".into());
            }
            let uri = format!("/api/v1/screens/{}", enc(&slug));
            let v = api.json(Method::PATCH, &uri, Some(&body)).await?;
            let mut o = pick(&v, &["name", "displaySettings"]);
            o["layout"] = v["layout"]["name"].clone();
            text(&o)
        }
        "update_page" => {
            let mut to = Map::new();
            for (arg, field) in [
                ("seconds", "dwell"),
                ("show", "enabled"),
                ("colour", "colour"),
            ] {
                if let Some(v) = args.get(arg) {
                    to.insert(field.into(), v.clone());
                }
            }
            if to.is_empty() {
                return Err("say what changes: seconds, show or colour".into());
            }
            let slug = api.find("layout", s("layout")).await?;
            let c = api.get("/api/v1/catalog").await?;
            let page = s("page").unwrap_or_default();
            save(api, &slug, None, |l| {
                let id = page_id(&c, l, page)?;
                let mut out = l.clone();
                let slots = out["rotation"].as_array_mut();
                let slots = slots.ok_or("this layout has no pages")?;
                if !slots.iter().any(|p| p["page"] == id.as_str()) {
                    slots.push(json!({
                        "page": id, "enabled": true, "dwell": DEFAULT_DWELL_SECS, "colour": null,
                    }));
                }
                for p in slots.iter_mut().filter(|p| p["page"] == id.as_str()) {
                    merge_all(p, &to);
                }
                Ok(out)
            })
            .await
        }
        "set_pages" => {
            let slug = api.find("layout", s("layout")).await?;
            let c = api.get("/api/v1/catalog").await?;
            let pages = args["pages"]
                .as_array()
                .filter(|p| !p.is_empty())
                .ok_or("pages: a list with at least one page")?;
            save(api, &slug, None, |l| {
                let mut out = l.clone();
                out["rotation"] = rotation(&c, l, pages)?;
                Ok(out)
            })
            .await
        }
        "update_layout" => {
            let slug = api.find("layout", s("layout")).await?;
            let c = api.get("/api/v1/catalog").await?;
            save(api, &slug, s("summary"), |l| {
                changed(&c, l, &args["change"])
            })
            .await
        }
        "create_layout" => {
            let mut body = json!({ "name": args["name"] });
            match (s("from_layout"), s("from_template")) {
                (Some(_), Some(_)) => return Err("from_layout or from_template, not both".into()),
                (Some(l), None) => {
                    body["from"] = json!({ "layout": api.find("layout", Some(l)).await? })
                }
                (None, Some(t)) => {
                    let all = api.get("/api/v1/templates").await?;
                    let hit = all.as_array().into_iter().flatten().find(|x| {
                        [&x["slug"], &x["name"]]
                            .iter()
                            .any(|v| v.as_str().is_some_and(|v| v.eq_ignore_ascii_case(t)))
                    });
                    let Some(hit) = hit else {
                        return Err(format!("no template is called {t:?}; see list_layouts"));
                    };
                    body["from"] = json!({ "template": hit["slug"] });
                }
                (None, None) => {}
            }
            let v = api
                .json(Method::POST, "/api/v1/layouts", Some(&body))
                .await?;
            words(format!(
                "Made {}. Give it to a screen with update_screen.",
                v["name"].as_str().unwrap_or("the layout")
            ))
        }
        "send_message" => {
            let v = api
                .json(Method::POST, "/api/v1/messages", Some(&args))
                .await?;
            text(&v)
        }
        "end_messages" => match args["id"].as_i64() {
            Some(id) => {
                let uri = format!("/api/v1/messages/{id}");
                api.call(Method::DELETE, &uri, None).await?;
                words("It is off the screens.")
            }
            None => {
                let v = api.json(Method::DELETE, "/api/v1/messages", None).await?;
                words(match v["ended"].as_u64().unwrap_or(0) {
                    0 => "No message was up.".to_owned(),
                    1 => "1 message is off the screens.".to_owned(),
                    n => format!("{n} messages are off the screens."),
                })
            }
        },
        "undo_change" => {
            let id = match args["version"].as_i64() {
                Some(id) => id,
                None => {
                    let slug = api.find("layout", s("layout")).await?;
                    let v = api
                        .get(&format!("/api/v1/versions?layout={}", enc(&slug)))
                        .await?;
                    v["items"][1]["id"]
                        .as_i64()
                        .ok_or("there is nothing to undo: this is its first version")?
                }
            };
            let was = api.get(&format!("/api/v1/versions/{id}")).await?;
            let uri = format!("/api/v1/versions/{id}/restore");
            api.json(Method::POST, &uri, None).await?;
            words(format!(
                "{} is back to how it was on {} ({}).",
                was["layout"]["name"].as_str().unwrap_or("The layout"),
                was["createdAt"].as_str().unwrap_or("that day"),
                was["summary"].as_str().unwrap_or("that version"),
            ))
        }
        _ => Err(format!("no tool is called {name}")),
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
