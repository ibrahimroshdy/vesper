//! `vesper screens`, `vesper message`, `vesper mcp`...: a hub from the command line.
//!
//! Each command is one call of a tool the hub offers agents (`POST /mcp`, see
//! `vesper_server::hub_routes`), so a person's command and an agent's tool do the same thing with
//! the same checks. `vesper mcp` hands the tools themselves to an agent that starts a program
//! instead of opening an address: JSON-RPC lines in and out, passed on to the hub.
//!
//! In the hub's own container there is nothing to set up: the hub leaves a key for it beside its
//! database. Anywhere else, the hub's address and an agent key come from `--hub` and `--key` or
//! from `VESPER_HUB_URL` and `VESPER_KEY`.

use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use serde_json::{json, Map, Value};
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Duration;

pub const HELP: &str = "\
Vesper: a dashboard for any screen.

Screens
  vesper screens                          every screen, and those waiting to be added
  vesper see [SCREEN] [OUT.png]           a picture of a screen (- for standard output)
      --page NAME                         one of its pages
  vesper add CODE                         add the screen showing this code
      --name NAME --layout LAYOUT
  vesper identify [SCREEN]                show a screen's name on it for ten seconds

Messages
  vesper message \"TEXT\"                   on every screen, for a minute
      --screen NAME --title TITLE --minutes N
  vesper messages                         the messages up now
  vesper end [ID]                         take one off, or all of them

Layouts
  vesper layouts                          every layout and its pages
  vesper pages [now,weather:30,...]       a layout's pages, or which to show (page:seconds)
  vesper layout                           a layout as JSON
      --set theme=night                   change a field; again for more
  vesper history                          what changed, when, and who did it
  vesper undo [VERSION]                   take the last change back
      --layout LAYOUT                     for all of these, with more than one layout

Agents
  vesper mcp                              the hub's MCP server on standard input and output
  vesper key add NAME [--read-only]       a key for an agent, shown once
  vesper key list | remove ID
  vesper tools                            the tools an agent has
  vesper call TOOL [JSON]                 call one

The hub
  vesper password                         a new password for the panel, in the hub's own
                                          container; every browser signs in again

Programs
  vesper serve | kiosk | preview OUT.png | probe | hash-password | notices | version

  --hub URL --key KEY                     the hub (or VESPER_HUB_URL and VESPER_KEY);
                                          not needed in the hub's own container
  --json                                  answers as JSON

Docs: https://ibrahimroshdy.com/vesper/";

const COMMANDS: [&str; 18] = [
    "screens", "see", "add", "identify", "message", "messages", "end", "layouts", "pages",
    "layout", "history", "undo", "mcp", "key", "keys", "tools", "call", "password",
];

pub fn takes(command: &str) -> bool {
    COMMANDS.contains(&command)
}

/// The words of a command and its flags.
#[derive(Debug, Default, PartialEq)]
struct Parsed {
    words: Vec<String>,
    values: Vec<(String, String)>,
    switches: Vec<String>,
}

impl Parsed {
    /// Flags of every command, and those `values` and `switches` add; anything else starting
    /// with `--` is a slip and is said so.
    fn new(args: &[String], values: &[&str], switches: &[&str]) -> Result<Self> {
        let mut p = Parsed::default();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let Some(name) = a.strip_prefix("--") else {
                p.words.push(a.clone());
                continue;
            };
            if name.is_empty() {
                p.words.extend(it.by_ref().cloned());
                break;
            }
            let (name, inline) = match name.split_once('=') {
                Some((n, v)) if name != "set" => (n, Some(v.to_owned())),
                _ => (name, None),
            };
            if switches.contains(&name) || name == "json" {
                p.switches.push(name.to_owned());
            } else if values.contains(&name) || ["hub", "key"].contains(&name) {
                let v = inline
                    .or_else(|| it.next().cloned())
                    .ok_or_else(|| anyhow!("--{name} wants a value"))?;
                p.values.push((name.to_owned(), v));
            } else {
                bail!("there is no --{name} here; see vesper help");
            }
        }
        Ok(p)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn all(&self, name: &str) -> Vec<&str> {
        self.values
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    fn on(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }

    /// At most `n` words after the command.
    fn at_most(&self, n: usize) -> Result<()> {
        match self.words.get(n + 1) {
            Some(w) => bail!("{w:?} is one word too many; put quotes around text with spaces"),
            None => Ok(()),
        }
    }
}

/// How an answer is written for a person.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Show {
    Said,
    Json,
    Screens,
    Layouts,
    Pages,
    Messages,
    History,
}

/// A tool to call, with what.
#[derive(Debug, PartialEq)]
struct Call {
    tool: &'static str,
    args: Value,
    show: Show,
}

fn call(tool: &'static str, args: Value, show: Show) -> Call {
    Call { tool, args, show }
}

/// `key: value` for every value there is.
fn some(pairs: &[(&str, Option<&str>)]) -> Value {
    let m: Map<String, Value> = pairs
        .iter()
        .filter_map(|(k, v)| v.map(|v| ((*k).to_owned(), json!(v))))
        .collect();
    Value::Object(m)
}

/// `formats.clock=12h` as `{"formats": {"clock": "12h"}}`. A value that reads as JSON is JSON.
fn set(into: &mut Value, expr: &str) -> Result<()> {
    let (path, v) = expr
        .split_once('=')
        .ok_or_else(|| anyhow!("--set wants field=value, such as --set theme=night"))?;
    let v = serde_json::from_str(v).unwrap_or_else(|_| json!(v));
    let mut at = into;
    for k in path.split('.') {
        if k.is_empty() {
            bail!("--set {path}: a field is missing its name");
        }
        if !at.is_object() {
            *at = json!({});
        }
        at = &mut at[k];
    }
    *at = v;
    Ok(())
}

/// `now,weather:30` as the tool takes it.
fn page_list(s: &str) -> Result<Value> {
    s.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once(':') {
            None => Ok(json!({ "page": p })),
            Some((p, n)) => match n.trim_end_matches('s').parse::<u32>() {
                Ok(n) => Ok(json!({ "page": p, "seconds": n })),
                Err(_) => bail!("{p}:{n}: whole seconds, such as {p}:30"),
            },
        })
        .collect::<Result<Vec<_>>>()
        .map(Value::Array)
}

/// The tool a command calls.
fn plan(args: &[String]) -> Result<(Call, Parsed)> {
    let command = args.first().map(String::as_str).unwrap_or_default();
    let flags: &[&str] = match command {
        "see" => &["page"],
        "add" => &["name", "layout"],
        "message" => &["screen", "title", "minutes", "seconds"],
        "pages" | "history" | "undo" => &["layout"],
        "layout" => &["layout", "set", "summary"],
        _ => &[],
    };
    let p = Parsed::new(args, flags, &[])?;
    let word = |i: usize| p.words.get(i).map(String::as_str);
    let need = |i: usize, what: &str| {
        word(i).ok_or_else(|| anyhow!("vesper {command} {what}: say it; see vesper help"))
    };
    let c = match command {
        "screens" => {
            p.at_most(0)?;
            call("list_screens", json!({}), Show::Screens)
        }
        "see" => {
            p.at_most(2)?;
            // One word that names a file is the file: there may be only one screen.
            let screen = word(1).filter(|w| !file(w));
            let a = some(&[("screen", screen), ("page", p.value("page"))]);
            call("see_screen", a, Show::Said)
        }
        "add" => {
            p.at_most(1)?;
            let a = some(&[
                ("code", Some(need(1, "CODE")?)),
                ("name", p.value("name")),
                ("layout", p.value("layout")),
            ]);
            call("add_screen", a, Show::Said)
        }
        "identify" => {
            p.at_most(1)?;
            call("identify_screen", some(&[("screen", word(1))]), Show::Said)
        }
        "message" => {
            p.at_most(1)?;
            let mut a = some(&[
                ("text", Some(need(1, "\"TEXT\"")?)),
                ("title", p.value("title")),
            ]);
            let screens = p.all("screen");
            if !screens.is_empty() {
                a["screens"] = json!(screens);
            }
            let number = |k: &str| {
                p.value(k)
                    .map(|v| {
                        v.parse::<u64>()
                            .map_err(|_| anyhow!("--{k} wants a whole number, got {v:?}"))
                    })
                    .transpose()
            };
            match (number("minutes")?, number("seconds")?) {
                (Some(_), Some(_)) => bail!("--minutes or --seconds, not both"),
                (Some(m), None) => a["seconds"] = json!(m.saturating_mul(60)),
                (None, Some(s)) => a["seconds"] = json!(s),
                (None, None) => {}
            }
            call("send_message", a, Show::Messages)
        }
        "messages" => {
            p.at_most(0)?;
            call("list_messages", json!({}), Show::Messages)
        }
        "end" => {
            p.at_most(1)?;
            let mut a = json!({});
            if let Some(id) = word(1) {
                a["id"] = json!(id
                    .parse::<i64>()
                    .map_err(|_| anyhow!("vesper end ID: a number from vesper messages"))?);
            }
            call("end_messages", a, Show::Said)
        }
        "layouts" => {
            p.at_most(0)?;
            call("list_layouts", json!({}), Show::Layouts)
        }
        "pages" => {
            p.at_most(1)?;
            let mut a = some(&[("layout", p.value("layout"))]);
            match word(1) {
                None => call("get_layout", a, Show::Pages),
                Some(list) => {
                    a["pages"] = page_list(list)?;
                    call("set_pages", a, Show::Said)
                }
            }
        }
        "layout" => {
            p.at_most(1)?;
            let mut a = some(&[("layout", p.value("layout").or(word(1)))]);
            let sets = p.all("set");
            if sets.is_empty() {
                call("get_layout", a, Show::Json)
            } else {
                let mut change = json!({});
                for s in sets {
                    set(&mut change, s)?;
                }
                a["change"] = change;
                if let Some(s) = p.value("summary") {
                    a["summary"] = json!(s);
                }
                call("update_layout", a, Show::Said)
            }
        }
        "history" => {
            p.at_most(0)?;
            let a = some(&[("layout", p.value("layout"))]);
            call("list_changes", a, Show::History)
        }
        "undo" => {
            p.at_most(1)?;
            let mut a = some(&[("layout", p.value("layout"))]);
            if let Some(v) = word(1) {
                a["version"] = json!(v
                    .parse::<i64>()
                    .map_err(|_| anyhow!("vesper undo VERSION: a number from vesper history"))?);
            }
            call("undo_change", a, Show::Said)
        }
        c => bail!("there is no command {c:?}; see vesper help"),
    };
    Ok((c, p))
}

fn file(w: &str) -> bool {
    w == "-" || w.to_ascii_lowercase().ends_with(".png")
}

/// The hub and the key to it.
#[derive(Debug, PartialEq)]
struct Hub {
    url: String,
    key: String,
}

impl Hub {
    fn find(p: &Parsed, env: impl Fn(&str) -> Option<String>) -> Result<Hub> {
        let env = |k: &str| env(k).filter(|v| !v.trim().is_empty());
        let key = p
            .value("key")
            .map(str::to_owned)
            .or_else(|| env("VESPER_KEY"));
        // Beside the hub, its own key and port, unless told otherwise.
        if let (None, None, Some(dir)) = (p.value("hub"), &key, env("DATA_DIR")) {
            let file = Path::new(&dir).join(vesper_server::hub_routes::agents::LOCAL_KEY);
            let key = std::fs::read_to_string(&file)
                .with_context(|| format!("{}: is the hub running here?", file.display()))?;
            let port = env("PORT").unwrap_or_else(|| "8080".into());
            return Ok(Hub {
                url: format!("http://127.0.0.1:{port}"),
                key: key.trim().to_owned(),
            });
        }
        let url = p
            .value("hub")
            .map(str::to_owned)
            .or_else(|| env("VESPER_HUB_URL"))
            .ok_or_else(|| anyhow!("which hub? --hub http://ADDRESS:7900, or VESPER_HUB_URL"))?;
        if !url.starts_with("http://") && !url.starts_with("https://") {
            bail!("--hub wants an address such as http://192.168.1.21:7900, got {url:?}");
        }
        let key = key.ok_or_else(|| {
            anyhow!(
                "which key? --key vsp_..., or VESPER_KEY; make one in the panel, Settings, Agents"
            )
        })?;
        Ok(Hub {
            url: url.trim().trim_end_matches('/').to_owned(),
            key: key.trim().to_owned(),
        })
    }

    async fn send(
        &self,
        http: &reqwest::Client,
        m: reqwest::Method,
        path: &str,
        headers: &[(&str, String)],
        body: Option<String>,
    ) -> Result<(u16, String)> {
        let mut r = http
            .request(m, format!("{}{path}", self.url))
            .bearer_auth(&self.key);
        for (k, v) in headers {
            r = r.header(*k, v);
        }
        if let Some(b) = body {
            r = r.header("content-type", "application/json").body(b);
        }
        // reqwest's own error names the address, never the key.
        let res = r
            .send()
            .await
            .map_err(|_| anyhow!("no hub answers at {}", self.url))?;
        let status = res.status().as_u16();
        let text = res
            .text()
            .await
            .map_err(|_| anyhow!("the hub at {} stopped mid-answer", self.url))?;
        Ok((status, text))
    }

    /// One tool's answer: its text, and its picture when it has one.
    async fn tool(
        &self,
        http: &reqwest::Client,
        name: &str,
        args: &Value,
    ) -> Result<(String, Option<Vec<u8>>)> {
        let r = self
            .rpc(
                http,
                "tools/call",
                json!({ "name": name, "arguments": args }),
            )
            .await?;
        let part = &r["content"][0];
        let said = part["text"].as_str().unwrap_or_default().to_owned();
        if r["isError"] == true {
            bail!("{said}");
        }
        let png = part["data"]
            .as_str()
            .and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok());
        Ok((said, png))
    }

    async fn rpc(&self, http: &reqwest::Client, method: &str, params: Value) -> Result<Value> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let (status, text) = self
            .send(
                http,
                reqwest::Method::POST,
                "/mcp",
                &[],
                Some(body.to_string()),
            )
            .await?;
        let v = answer(status, &text)?;
        if let Some(m) = v["error"]["message"].as_str() {
            bail!("{m}");
        }
        Ok(v["result"].clone())
    }
}

/// The hub's JSON, or what it said instead.
fn answer(status: u16, text: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    match status {
        200..=299 => Ok(v),
        404 | 405 if v.is_null() => bail!("this hub is older than 0.7 and knows no agents"),
        _ if v["jsonrpc"].is_string() => Ok(v),
        _ => match v["error"].as_str() {
            Some(e) => bail!("{e}"),
            None => bail!("the hub answered {status}"),
        },
    }
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| anyhow!("{e}"))
}

pub fn run(args: &[String]) -> Result<()> {
    let env = |k: &str| std::env::var(k).ok();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            match args[0].as_str() {
                "mcp" => {
                    let p = Parsed::new(args, &[], &[])?;
                    p.at_most(0)?;
                    let hub = Hub::find(&p, env)?;
                    bridge(&hub, std::io::stdin().lock(), &mut std::io::stdout()).await
                }
                "key" | "keys" => key(args, env).await,
                "password" => password(args, env).await,
                "tools" => {
                    let p = Parsed::new(args, &[], &[])?;
                    p.at_most(0)?;
                    let v = Hub::find(&p, env)?
                        .rpc(&client()?, "tools/list", json!({}))
                        .await?;
                    if p.on("json") {
                        return print(&pretty(&v["tools"]));
                    }
                    let rows = each(&v["tools"], |t| vec![s(&t["name"]), s(&t["description"])]);
                    print(&table(&rows))
                }
                "call" => {
                    let p = Parsed::new(args, &[], &[])?;
                    p.at_most(2)?;
                    let name = p
                        .words
                        .get(1)
                        .ok_or_else(|| anyhow!("vesper call TOOL: one of vesper tools"))?;
                    let a = match p.words.get(2) {
                        Some(j) => serde_json::from_str(j)
                            .map_err(|e| anyhow!("the arguments are not JSON: {e}"))?,
                        None => json!({}),
                    };
                    let (said, png) = Hub::find(&p, env)?.tool(&client()?, name, &a).await?;
                    match png {
                        Some(b) => save(&b, &format!("{name}.png")),
                        None => print(&said),
                    }
                }
                _ => {
                    let (c, p) = plan(args)?;
                    let hub = Hub::find(&p, env)?;
                    let (said, png) = hub.tool(&client()?, c.tool, &c.args).await?;
                    if let Some(b) = png {
                        let named = p.words[1..].iter().find(|w| file(w)).cloned();
                        let screen = c.args["screen"].as_str().unwrap_or("screen");
                        let name = named.unwrap_or_else(|| {
                            format!("{}.png", screen.to_lowercase().replace([' ', '/'], "-"))
                        });
                        return save(&b, &name);
                    }
                    if p.on("json") {
                        return print(&said);
                    }
                    print(&show(c.show, &said))
                }
            }
        })
}

fn print(s: &str) -> Result<()> {
    match writeln!(std::io::stdout().lock(), "{}", s.trim_end()) {
        // `vesper history | head` closes the pipe early: that is not an error.
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(()),
    }
}

fn save(png: &[u8], to: &str) -> Result<()> {
    if to == "-" {
        return Ok(std::io::stdout().lock().write_all(png)?);
    }
    std::fs::write(to, png).with_context(|| {
        format!("{to} cannot be written (- writes it to standard output: vesper see - > {to})")
    })?;
    print(&format!("Wrote {to}"))
}

/// `vesper key add NAME [--read-only] | list | remove ID`: the owner's, so it needs the hub's own
/// container (an agent's key makes no others).
async fn password(args: &[String], env: impl Fn(&str) -> Option<String>) -> Result<()> {
    let p = Parsed::new(args, &[], &[])?;
    p.at_most(0)?;
    let hub = Hub::find(&p, &env)?;
    let body = json!({ "password": crate::password::ask()? }).to_string();
    let post = reqwest::Method::POST;
    let (st, t) = hub
        .send(&client()?, post, "/api/v1/auth/password", &[], Some(body))
        .await?;
    answer(st, &t)?;
    print("The password is changed. Every browser signs in again.")
}

async fn key(args: &[String], env: impl Fn(&str) -> Option<String>) -> Result<()> {
    let p = Parsed::new(args, &[], &["read-only"])?;
    p.at_most(2)?;
    let word = |i: usize| p.words.get(i).map(String::as_str);
    let http = client()?;
    let hub = || Hub::find(&p, &env);
    match (word(1).unwrap_or("list"), word(2)) {
        ("add", Some(name)) => {
            let body = json!({ "name": name, "canChange": !p.on("read-only") });
            let (st, t) = hub()?
                .send(
                    &http,
                    reqwest::Method::POST,
                    "/api/v1/keys",
                    &[],
                    Some(body.to_string()),
                )
                .await?;
            let v = answer(st, &t)?;
            if p.on("json") {
                return print(&t);
            }
            print(&format!(
                "{}\n\n{} {}. The key is shown this once.",
                s(&v["key"]),
                s(&v["name"]),
                if v["canChange"] == true {
                    "may look and change"
                } else {
                    "may look, not change"
                },
            ))
        }
        ("list", None) => {
            let (st, t) = hub()?
                .send(&http, reqwest::Method::GET, "/api/v1/keys", &[], None)
                .await?;
            let v = answer(st, &t)?;
            if p.on("json") {
                return print(&t);
            }
            if v.as_array().is_none_or(Vec::is_empty) {
                return print("No agent has a key yet: vesper key add NAME");
            }
            let mut rows = vec![head(&["ID", "NAME", "MAY", "LAST USED"])];
            rows.extend(each(&v, |k| {
                vec![
                    s(&k["id"]),
                    s(&k["name"]),
                    if k["canChange"] == true {
                        "change"
                    } else {
                        "look"
                    }
                    .into(),
                    k["lastUsedAt"].as_str().map_or("never".into(), when),
                ]
            }));
            print(&table(&rows))
        }
        ("remove", Some(id)) => {
            let id: i64 = id
                .parse()
                .map_err(|_| anyhow!("vesper key remove ID: a number from vesper key list"))?;
            let (st, t) = hub()?
                .send(
                    &http,
                    reqwest::Method::DELETE,
                    &format!("/api/v1/keys/{id}"),
                    &[],
                    None,
                )
                .await?;
            answer(st, &t)?;
            print("Removed. Whatever used it is signed out.")
        }
        _ => bail!("vesper key add NAME [--read-only] | list | remove ID"),
    }
}

/// The headers a request of the current protocol mirrors from its body.
fn mirrored(msg: &Value) -> Vec<(&'static str, String)> {
    let params = &msg["params"];
    let Some(v) = params["_meta"]["io.modelcontextprotocol/protocolVersion"].as_str() else {
        return Vec::new();
    };
    // A name that is not plain ASCII travels encoded.
    let plain = |s: &str| {
        if s.bytes().all(|b| (0x20..0x7f).contains(&b)) && s.trim() == s && !s.starts_with("=?") {
            s.to_owned()
        } else {
            let b = base64::engine::general_purpose::STANDARD.encode(s);
            format!("=?base64?{b}?=")
        }
    };
    let method = msg["method"].as_str().unwrap_or_default();
    let mut h = vec![
        ("mcp-protocol-version", plain(v)),
        ("mcp-method", plain(method)),
    ];
    if let Some(n) = params["name"].as_str().filter(|_| method == "tools/call") {
        h.push(("mcp-name", plain(n)));
    }
    h
}

/// MCP over standard input and output: each line goes to the hub, each answer comes back as one
/// line. Only messages go to `out`; the hub being away is an answer too, so the agent can say so.
async fn bridge(hub: &Hub, input: impl BufRead, out: &mut impl Write) -> Result<()> {
    let http = client()?;
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let headers = mirrored(&msg);
        let sent = hub
            .send(&http, reqwest::Method::POST, "/mcp", &headers, Some(line))
            .await
            .and_then(|(st, t)| answer(st, &t));
        let reply = match sent {
            Ok(v) => v,
            Err(e) => json!({
                "jsonrpc": "2.0",
                "id": msg["id"],
                "error": { "code": -32603, "message": e.to_string() },
            }),
        };
        // A notification gets no answer, and neither does one that failed.
        if reply.is_null() || msg["id"].is_null() && !msg.is_null() {
            continue;
        }
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

// ── answers as text ─────────────────────────────────────────────────────────

fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn head(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

fn each(v: &Value, row: impl Fn(&Value) -> Vec<String>) -> Vec<Vec<String>> {
    v.as_array().into_iter().flatten().map(row).collect()
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// "2026-10-22T07:00:00Z" as "2026-10-22 07:00".
fn when(iso: &str) -> String {
    iso.get(..16).unwrap_or(iso).replace('T', " ") + " UTC"
}

/// Columns as wide as their widest cell, two spaces apart.
fn table(rows: &[Vec<String>]) -> String {
    let n = rows.iter().map(Vec::len).max().unwrap_or(0);
    let wide: Vec<usize> = (0..n)
        .map(|i| {
            rows.iter()
                .filter_map(|r| r.get(i))
                .map(|c| c.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for r in rows {
        let mut line = String::new();
        for (c, w) in r.iter().zip(&wide) {
            line.push_str(c);
            line.extend(std::iter::repeat_n(' ', w + 2 - c.chars().count()));
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// A tool's answer for a person. One that is not JSON is already in words.
fn show(how: Show, said: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(said) else {
        return said.to_owned();
    };
    let pages = |l: &Value, id: &str, name: &str| -> String {
        each(l, |p| {
            vec![s(if p[name].is_null() { &p[id] } else { &p[name] })]
        })
        .concat()
        .join(", ")
    };
    match how {
        Show::Said => said.to_owned(),
        Show::Json => pretty(&v),
        Show::Screens => {
            let mut rows = vec![head(&["SCREEN", "", "PAGE", "LAYOUT"])];
            rows.extend(each(&v["screens"], |x| {
                let on = x["online"] == true;
                vec![
                    s(&x["name"]),
                    if on { "online" } else { "offline" }.into(),
                    if on { s(&x["page"]) } else { String::new() },
                    s(&x["layout"]),
                ]
            }));
            let mut out = if rows.len() > 1 {
                table(&rows)
            } else {
                "No screen yet: open http://YOUR-HUB:7900/display in a browser.\n".into()
            };
            for w in each(&v["waiting"], |w| {
                vec![s(&w["code"]), s(&w["suggestedName"])]
            }) {
                out += &format!("Waiting: {} {}\n", w[0], w[1]);
            }
            out
        }
        Show::Layouts => {
            let mut rows = vec![head(&["LAYOUT", "SCREENS", "PAGES"])];
            rows.extend(each(&v["layouts"], |l| {
                vec![
                    s(&l["name"]),
                    each(&l["screens"], |x| vec![s(x)]).concat().join(", "),
                    pages(&l["pages"], "page", "name"),
                ]
            }));
            table(&rows)
        }
        Show::Pages => {
            let l = &v["layout"];
            let name = |id: &Value| {
                each(&l["custom"], |c| vec![s(&c["id"]), s(&c["name"])])
                    .into_iter()
                    .find(|c| c[0] == s(id))
                    .map_or_else(|| s(id), |c| format!("{} ({})", c[0], c[1]))
            };
            let mut rows = vec![head(&["PAGE", "SECONDS", ""])];
            rows.extend(each(&l["rotation"], |p| {
                vec![
                    name(&p["page"]),
                    s(&p["dwell"]),
                    if p["enabled"] == true { "" } else { "off" }.into(),
                ]
            }));
            table(&rows)
        }
        Show::Messages => {
            let one = [v.clone()];
            let list = v.as_array().map_or(&one[..], Vec::as_slice);
            let mut rows = vec![head(&["ID", "UNTIL", "SCREENS", "MESSAGE"])];
            rows.extend(list.iter().map(|m| {
                vec![
                    s(&m["id"]),
                    when(&s(&m["until"])),
                    if m["everyScreen"] == true {
                        "all".into()
                    } else {
                        pages(&m["screens"], "name", "name")
                    },
                    [s(&m["title"]), s(&m["text"])]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join(": "),
                ]
            }));
            table(&rows)
        }
        Show::History => {
            let mut rows = vec![head(&["VERSION", "WHEN", "LAYOUT", "BY", "CHANGE"])];
            rows.extend(each(&v["changes"], |c| {
                vec![
                    s(&c["id"]),
                    when(&s(&c["createdAt"])),
                    s(&c["layout"]),
                    c["agent"].as_str().unwrap_or("you").to_owned(),
                    s(&c["summary"]),
                ]
            }));
            table(&rows)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    fn planned(words: &[&str]) -> (&'static str, Value) {
        let (c, _) = plan(&a(words)).unwrap();
        (c.tool, c.args)
    }

    #[test]
    fn a_command_is_one_tool_call() {
        for (words, tool, args) in [
            (&["screens"][..], "list_screens", json!({})),
            (&["see"], "see_screen", json!({})),
            (&["see", "out.png"], "see_screen", json!({})),
            (
                &["see", "Kitchen", "-", "--page", "weather"],
                "see_screen",
                json!({"screen": "Kitchen", "page": "weather"}),
            ),
            (
                &["add", "KQ7DXM", "--name=Hall"],
                "add_screen",
                json!({"code": "KQ7DXM", "name": "Hall"}),
            ),
            (
                &[
                    "message",
                    "Dinner is ready",
                    "--screen",
                    "Kitchen",
                    "--screen",
                    "Hall",
                    "--minutes",
                    "5",
                ],
                "send_message",
                json!({"text": "Dinner is ready", "screens": ["Kitchen", "Hall"], "seconds": 300}),
            ),
            (&["end"], "end_messages", json!({})),
            (&["end", "4"], "end_messages", json!({"id": 4})),
            (&["pages"], "get_layout", json!({})),
            (
                &["pages", "now, weather:30", "--layout", "Bedroom"],
                "set_pages",
                json!({"layout": "Bedroom", "pages": [{"page": "now"}, {"page": "weather", "seconds": 30}]}),
            ),
            (
                &["layout", "Bedroom"],
                "get_layout",
                json!({"layout": "Bedroom"}),
            ),
            (
                &[
                    "layout",
                    "--set",
                    "theme=night",
                    "--set",
                    "formats.clock=12h",
                    "--set",
                    "formats.seconds=true",
                    "--set",
                    "markets=[\"AAPL\"]",
                ],
                "update_layout",
                json!({"change": {"theme": "night", "formats": {"clock": "12h", "seconds": true}, "markets": ["AAPL"]}}),
            ),
            (&["undo", "12"], "undo_change", json!({"version": 12})),
        ] {
            assert_eq!(planned(words), (tool, args), "{words:?}");
            assert!(takes(words[0]));
        }
    }

    #[test]
    fn a_slip_is_said_before_anything_is_sent() {
        for (words, want) in [
            (&["message", "Dinner", "is", "ready"][..], "quotes"),
            (&["message"], "say it"),
            (&["message", "x", "--minutes", "soon"], "whole number"),
            (
                &["message", "x", "--minutes", "1", "--seconds", "5"],
                "not both",
            ),
            (&["screens", "--al"], "no --al"),
            (&["see", "--page"], "wants a value"),
            (&["pages", "now:soon"], "whole seconds"),
            (&["layout", "--set", "theme"], "field=value"),
        ] {
            let e = plan(&a(words)).unwrap_err().to_string();
            assert!(e.contains(want), "{words:?}: {e}");
        }
    }

    #[test]
    fn beside_the_hub_there_is_nothing_to_set() {
        let dir = std::env::temp_dir().join(format!("vesper-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let data = dir.to_str().unwrap().to_owned();
        let env = |k: &str| match k {
            "DATA_DIR" => Some(data.clone()),
            "PORT" => Some("7900".to_owned()),
            "VESPER_HUB_URL" => Some("http://192.168.1.21:7900".to_owned()),
            _ => None,
        };
        let none = Parsed::default();
        assert!(Hub::find(&none, env)
            .unwrap_err()
            .to_string()
            .contains("running here"));
        std::fs::write(dir.join("local-key"), "vsp_local\n").unwrap();
        assert_eq!(
            Hub::find(&none, env).unwrap(),
            Hub {
                url: "http://127.0.0.1:7900".into(),
                key: "vsp_local".into()
            }
        );
        // Told of another hub, it goes there and never with this one's key.
        let p = Parsed::new(&a(&["x", "--hub", "https://vesper.example.com/"]), &[], &[]).unwrap();
        assert!(Hub::find(&p, env)
            .unwrap_err()
            .to_string()
            .contains("which key"));
        let p = Parsed::new(
            &a(&[
                "x",
                "--hub",
                "https://vesper.example.com/",
                "--key",
                "vsp_a",
            ]),
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(
            Hub::find(&p, env).unwrap(),
            Hub {
                url: "https://vesper.example.com".into(),
                key: "vsp_a".into()
            }
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(Hub::find(&none, |_| None)
            .unwrap_err()
            .to_string()
            .contains("which hub"));
    }

    #[test]
    fn the_answers_read_as_tables() {
        let t = show(
            Show::Screens,
            r#"{"screens":[{"name":"Kitchen","online":true,"page":"now","layout":"Living room"},{"name":"Hall","online":false,"page":"sky","layout":"Bedroom"}],"waiting":[{"code":"KQ7DXM"}]}"#,
        );
        assert_eq!(
            t,
            "SCREEN            PAGE  LAYOUT\nKitchen  online   now   Living room\nHall     offline        Bedroom\nWaiting: KQ7DXM \n"
        );
        assert_eq!(
            show(Show::Messages, "No message is up."),
            "No message is up."
        );
        let t = show(
            Show::History,
            r#"{"changes":[{"id":3,"createdAt":"2026-10-22T07:00:00Z","layout":"Living room","agent":"Desk agent","summary":"Theme: night"}]}"#,
        );
        assert!(
            t.ends_with("3        2026-10-22 07:00 UTC  Living room  Desk agent  Theme: night\n"),
            "{t}"
        );
    }

    #[test]
    fn a_request_of_today_is_mirrored_in_headers() {
        let m = |name: &str| {
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name,
                "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}})
        };
        assert_eq!(
            mirrored(&m("list_screens")),
            [
                ("mcp-protocol-version", "2026-07-28".to_owned()),
                ("mcp-method", "tools/call".to_owned()),
                ("mcp-name", "list_screens".to_owned()),
            ]
        );
        assert_eq!(mirrored(&m("Zürich"))[2].1, "=?base64?WsO8cmljaA==?=");
        assert_eq!(mirrored(&json!({"method": "initialize"})), []);
    }

    /// The help names every command, and nothing that is not one.
    #[test]
    fn the_help_has_every_command() {
        for c in COMMANDS.iter().filter(|c| **c != "keys") {
            assert!(HELP.contains(&format!("vesper {c}")), "{c}");
        }
        assert!(HELP.lines().all(|l| l.chars().count() <= 92));
    }

    /// The whole way: a hub on a port of this machine, the command's own client, and an agent on
    /// the other side of `vesper mcp`.
    #[tokio::test]
    async fn the_command_and_an_agent_reach_a_running_hub() {
        use vesper_server::cache::Registry;
        use vesper_server::config::parse_config;
        use vesper_server::hub_routes::Hub as HubState;
        use vesper_server::routes::AppState;
        use vesper_server::store::Store;

        let cfg = parse_config("timezone: Europe/London\nzones: {home: Europe/London}\nwidgets:\n  homelab: {show: []}\n").unwrap();
        let store = Store::open_memory().unwrap();
        store.seed(&vesper_types::Layout::default()).unwrap();
        let key = "vsp_this-machine";
        let state = AppState::new(cfg, Registry::new(vec![]))
            .with_hub(HubState::new(store).with_local_key(key));
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let hub = Hub {
            url: format!("http://{}", l.local_addr().unwrap()),
            key: key.into(),
        };
        let app = vesper_server::router(state)
            .into_make_service_with_connect_info::<std::net::SocketAddr>();
        tokio::spawn(async move { axum::serve(l, app).await });

        let http = client().unwrap();
        let (c, _) = plan(&a(&["layout", "--set", "theme=night"])).unwrap();
        let (said, _) = hub.tool(&http, c.tool, &c.args).await.unwrap();
        assert_eq!(said, "Saved Living room. No screen shows it yet.");
        let e = hub.tool(&http, "see_screen", &json!({})).await.unwrap_err();
        assert_eq!(e.to_string(), "there is no screen yet");

        let lines = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_layouts","arguments":{}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#,
            "\n",
        );
        let mut out = Vec::new();
        bridge(&hub, lines.as_bytes(), &mut out).await.unwrap();
        let got: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(
            got.iter().map(|v| v["id"].clone()).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(got[0]["result"]["serverInfo"]["name"], "vesper");
        assert!(got[1]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Living room"));
        assert_eq!(got[2]["result"]["resultType"], "complete");

        // A wrong key and a hub that is away are answers, not silence.
        for (bad, want) in [
            (
                Hub {
                    url: hub.url.clone(),
                    key: "vsp_no".into(),
                },
                "not known",
            ),
            (
                Hub {
                    url: "http://127.0.0.1:9".into(),
                    key: key.into(),
                },
                "no hub answers",
            ),
        ] {
            let mut out = Vec::new();
            bridge(
                &bad,
                &br#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#[..],
                &mut out,
            )
            .await
            .unwrap();
            let v: Value = serde_json::from_slice(&out).unwrap();
            assert_eq!(v["id"], 9);
            assert!(
                v["error"]["message"].as_str().unwrap().contains(want),
                "{v}"
            );
        }
    }
}
