//! HOMELAB: the machines (CPU, memory, disk), a black "needs a look" band listing whatever is
//! faulty, and every Gatus check as a chip, grouped. The poster colour is the verdict. The top bar
//! shows it on every screen only when something is wrong; then this screen comes round more often.

use super::{names, old_at, stack, Ctx, Link, Model, Row, Screen};
use crate::font::{Anchor, Face};
use crate::palette::{Palette, Rgb};
use crate::timez;
use crate::widgets::{OnField, Opts, Region, Scope, Widget};
use vesper_types::{
    Choice, ClusterPayload, DataKey, HomelabCheck, Layout, NodeStat, OptionSpec, Size, WidgetSet,
};

/// The most machines the band holds.
const MAX_MACHINES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Unknown,
    Ok,
    Warn,
    Bad,
}

pub struct Status {
    pub level: Level,
    /// For the top-bar chip.
    pub short: String,
}

/// How long a reading may go unread before it is no longer news, in seconds.
const OLD: f64 = 300.0;

/// When `w` was read ("Mon 14:05") and who has not answered since, once it is too old to vouch
/// for anything: its own source (or `what`, unnamed), or the hub when the wall has lost it.
fn silent<P>(
    m: &Model,
    w: Option<&vesper_types::WidgetData<P>>,
    what: &str,
) -> Option<(String, String)> {
    let w = w?;
    // By the minute, as the screens are drawn, so a tick never disagrees with the frame.
    let now = (m.now / 60.0).floor() * 60.0;
    let mut t = old_at(&Model { now, ..*m }, w, OLD)?;
    let mut who = if w.source.is_empty() { what } else { &w.source };
    if let (Link::Offline { last_ok }, false) = (m.link, w.stale) {
        who = "the hub";
        t = last_ok.unwrap_or(t);
    }
    let local = |t: f64| timez::local(t, timez::zone(m.layout.home_zone()));
    let when = crate::format::when(m.formats(), &local(now), &local(t));
    Some((who.to_string(), when))
}

/// What the homelab's readings can vouch for at `m.now`.
struct News<'a> {
    /// The service checks and the cluster's figures, when they are not too old.
    checks: Option<&'a [HomelabCheck]>,
    cluster: Option<&'a ClusterPayload>,
    /// Who has not answered, and since when, for each when they are.
    no_checks: Option<(String, String)>,
    no_cluster: Option<(String, String)>,
}

impl News<'_> {
    /// Who stopped answering, in as few sentences as say it.
    fn unheard(&self, services: bool, pods: bool) -> Vec<String> {
        let (c, k) = (
            self.no_checks.as_ref().filter(|_| services),
            self.no_cluster.as_ref().filter(|_| pods),
        );
        let say = |who: &str, when: &str| format!("No answer from {who} since {when}");
        match (c, k) {
            (Some((a, t)), Some((b, u))) if t == u && a != b => {
                vec![say(&format!("{a} or {b}"), t)]
            }
            (Some(a), Some(b)) if a == b => vec![say(&a.0, &a.1)],
            _ => c.into_iter().chain(k).map(|(a, t)| say(a, t)).collect(),
        }
    }
}

fn news<'a>(m: &Model<'a>) -> News<'a> {
    let gatus = m.widgets.homelab.as_ref();
    let gatus = gatus.filter(|h| !h.payload.is_fixture && !h.payload.checks.is_empty());
    let cluster = m.widgets.cluster.as_ref();
    let no_checks = silent(m, gatus, "the service checks");
    let no_cluster = silent(m, cluster, "the cluster");
    News {
        checks: gatus
            .filter(|_| no_checks.is_none())
            .map(|h| &h.payload.checks[..]),
        cluster: cluster.filter(|_| no_cluster.is_none()).map(|c| &c.payload),
        no_checks,
        no_cluster,
    }
}

/// A service check's last result. One that has none yet is neither up nor down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Check {
    Down,
    Waiting,
    Up,
}

fn result(c: &HomelabCheck) -> Check {
    match &c.status {
        s if s.eq_ignore_ascii_case("up") => Check::Up,
        s if s.eq_ignore_ascii_case("down") => Check::Down,
        _ => Check::Waiting,
    }
}

/// The verdict on the homelab: the worst of `issues`, so the colour of the field and the rows
/// under NEEDS A LOOK cannot disagree. Good only on something read and nothing silent.
pub fn status(m: &Model) -> Status {
    let iss = issues(m);
    let n = news(m);
    let level = match iss.first() {
        Some(i) => i.level,
        None if n.checks.is_some() || n.cluster.is_some() => Level::Ok,
        None => Level::Unknown,
    };
    let count = |what: What| iss.iter().filter(|i| i.what == what).count();
    let s = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let pods = n.cluster.map_or(0, |c| c.pods_unhealthy as usize);
    let short = match level {
        Level::Ok => "All good".to_string(),
        Level::Unknown => "No data".to_string(),
        Level::Bad if count(What::Down) > 0 => format!("{} down", count(What::Down)),
        Level::Bad => "Alert".to_string(),
        Level::Warn if count(What::Alert) > 0 => s(count(What::Alert), "alert"),
        Level::Warn if pods > 0 => s(pods, "pod"),
        Level::Warn => [
            (What::Hot, "Hub hot"),
            (What::Disk, "Disk full"),
            (What::Memory, "Memory full"),
        ]
        .iter()
        .find(|(w, _)| count(*w) > 0)
        .map_or("CPU busy", |(_, s)| s)
        .to_string(),
    };
    Status { level, short }
}

/// No Gatus and no Prometheus: only the machine the hub runs on, and it is not too hot.
pub fn hub_alone(w: &WidgetSet) -> bool {
    w.cluster.is_none() && real_checks(w).is_none_or(|h| h.checks.is_empty()) && !hub_too_hot(w)
}

/// The hub's own machine is over 80 °C (no sensor is no verdict).
fn hub_too_hot(w: &WidgetSet) -> bool {
    w.host
        .as_ref()
        .is_some_and(|h| h.payload.cpu_temp_c.is_some_and(|t| t > 80.0))
}

/// The leading part every node's name shares, to leave off on the wall: whole parts (cut at
/// `-`, `_` or `.`), only when there are two names or more, and never so much that a name is
/// left with fewer than two parts (`site-homelab-01` and `site-homelab-02` drop `site-` and
/// show `homelab-01` and `homelab-02`; `node-a` and `node-b` stay whole).
fn shared_prefix<'a>(names: &[&'a str]) -> &'a str {
    let Some(first) = names.first().filter(|_| names.len() >= 2) else {
        return "";
    };
    let is_sep = |c: char| matches!(c, '-' | '_' | '.');
    let mut best = "";
    for (i, c) in first.char_indices().filter(|(_, c)| is_sep(*c)) {
        let p = &first[..i + c.len_utf8()];
        let ok = names
            .iter()
            .all(|n| n.strip_prefix(p).is_some_and(|rest| rest.contains(is_sep)));
        if !ok {
            break;
        }
        best = p;
    }
    best
}

/// A node's name as the wall shows it: without the prefix every node shares.
fn short_name(n: &str, prefix: &str) -> String {
    n.strip_prefix(prefix).unwrap_or(n).to_string()
}

/// The prefix of the cluster's node names (`shared_prefix`).
fn node_prefix(c: &ClusterPayload) -> &str {
    let names: Vec<&str> = c.nodes.iter().map(|n| n.name.as_str()).collect();
    shared_prefix(&names)
}

fn uptime(s: f64) -> String {
    let d = (s / 86400.0).floor() as i64;
    if d >= 2 {
        format!("up {d} days")
    } else {
        format!("up {} h", (s / 3600.0).round() as i64)
    }
}

struct Machine {
    /// "CPU" from Prometheus; "LOAD" when only the hub machine's load average is known.
    cpu_label: &'static str,
    /// The name the widgets route reports (a node's full name, the Proxmox host's name), which
    /// the panel's machines picker lists; the `machines` option matches it or `name`.
    id: String,
    name: String,
    sub: String,
    cpu: Option<f64>,
    mem: Option<f64>,
    disk: Option<f64>,
    /// Its figures are from a while ago (`sub` says when), so none of them is a warning.
    old: bool,
}

impl Machine {
    /// The colour of a figure's bar, and of the figure.
    fn colours(&self, v: f64, p: Palette) -> (Rgb, Rgb) {
        match v {
            _ if self.old => (p.mute, p.mute),
            v if v >= 90.0 => (p.red, p.ink),
            v if v >= 75.0 => (p.amber, p.ink),
            _ => (p.ink, p.ink),
        }
    }
}

fn join(parts: Vec<Option<String>>) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

fn machines(m: &Model) -> Vec<Machine> {
    let w = m.widgets;
    let mut out = Vec::new();
    if let Some(c) = &w.cluster {
        let prefix = node_prefix(&c.payload);
        for n in &c.payload.nodes {
            out.push(from_node(n, prefix));
        }
        if let Some(h) = &c.payload.proxmox {
            out.push(Machine {
                cpu_label: "CPU",
                id: h.name.clone(),
                name: "Proxmox host".into(),
                sub: join(vec![
                    h.guests_running
                        .zip(h.guests_total)
                        .map(|(r, t)| format!("{r}/{t} VMs")),
                    h.uptime_s.map(uptime),
                ]),
                cpu: h.cpu_pct,
                mem: h.mem_pct,
                disk: h.disk_pct,
                old: false,
            });
        }
    } else if let Some(h) = &w.host {
        let p = &h.payload;
        out.push(Machine {
            cpu_label: "LOAD",
            // The host widget is the machine the hub runs on, not a wall.
            id: "Hub".into(),
            name: "Hub".into(),
            sub: join(vec![
                p.cpu_temp_c.map(|t| format!("{t:.0}°C")),
                p.uptime_s.map(uptime),
            ]),
            cpu: p
                .load1
                .zip(p.core_count)
                .map(|(l, c)| (l / c as f64 * 100.0).min(100.0)),
            mem: p
                .mem_used_bytes
                .zip(p.mem_total_bytes)
                .map(|(u, t)| u as f64 / t as f64 * 100.0),
            disk: None,
            old: false,
        });
    }
    let since = silent(m, w.cluster.as_ref(), "")
        .or_else(|| silent(m, w.host.as_ref().filter(|_| w.cluster.is_none()), ""));
    if let Some((_, when)) = since {
        for m in &mut out {
            m.sub = format!("as of {when}");
            m.old = true;
        }
    }
    out
}

fn from_node(n: &NodeStat, prefix: &str) -> Machine {
    Machine {
        cpu_label: "CPU",
        id: n.name.clone(),
        name: short_name(&n.name, prefix),
        sub: join(vec![
            n.temp_c.map(|t| format!("{t:.0}°C")),
            n.uptime_s.map(uptime),
        ]),
        cpu: n.cpu_pct,
        mem: n.mem_pct,
        disk: n.disk_pct,
        old: false,
    }
}

/// A machine card's width and height as HOMELAB draws three of them; a smaller card stacks its
/// lines to fit (`compact_card`).
const CARD_W: f32 = 380.0;

/// A machine card smaller than HOMELAB's (a bigger text size): the name, the readings line, then
/// each bar with its figure, the bars as tall as there is room for. The readings line goes first.
fn compact_card(
    cx: &mut Ctx,
    (x, y, w, h): (f32, f32, f32, f32),
    m: &Machine,
    others: &[String],
    bars: &[&str],
) {
    let p = cx.pal;
    cx.block(x, y, w, h, p.paper);
    let pad = 18.0;
    let inner = w - 2.0 * pad;
    let (size, name) = names::fit(cx, Face::Black, (32.0, 22.0), inner, 2, &m.name, others);
    let mut rows: Vec<Row> = name
        .iter()
        .map(|n| Row::new(n.clone(), Face::Black, size, 22.0))
        .collect();
    // The second line: the readings, when they fit.
    let second = (!m.sub.is_empty())
        .then(|| {
            let s = cx.fit_size(Face::Bold, 24.0, 22.0, 0.0, inner, &m.sub);
            let fits = cx.cv.measure(cx.fonts, Face::Bold, s, 0.0, &m.sub) <= inner;
            fits.then(|| Row::new(m.sub.clone(), Face::Bold, s, 22.0).optional())
        })
        .flatten();
    let has_second = second.is_some();
    rows.extend(second);
    let vals = bars
        .iter()
        .map(|k| match *k {
            "cpu" => (m.cpu_label, m.cpu),
            "mem" => ("MEM", m.mem),
            _ => ("DISK", m.disk),
        })
        .collect::<Vec<_>>();
    for (lab, _) in &vals {
        rows.push(Row::new(*lab, Face::Black, 44.0, 24.0));
    }
    let at = stack(&rows, h, 14.0, 6.0);
    let first_bar = name.len() + has_second as usize;
    if at[first_bar..].iter().any(Option::is_none) {
        // Not every bar fits under the name: the figures side by side instead, under their
        // labels, so none is dropped.
        return compact_columns(cx, (x, y, w, h), m, others, &vals);
    }
    for (n, at) in name.iter().zip(&at) {
        if let Some((b, s)) = *at {
            cx.t(
                Face::Black,
                s,
                0.0,
                Anchor::Left,
                x + pad,
                y + b,
                p.ink,
                1.0,
                n,
            );
        }
    }
    if let (true, Some((b, s))) = (has_second, at[first_bar - 1]) {
        cx.t(
            Face::Bold,
            s,
            0.0,
            Anchor::Left,
            x + pad,
            y + b,
            p.mute,
            1.0,
            &m.sub,
        );
    }
    let prog = cx.prog();
    for (j, (lab, v)) in vals.iter().enumerate() {
        let Some((b, s)) = at[first_bar + j] else {
            continue;
        };
        let ls = (s * 0.55).clamp(22.0, 24.0);
        cx.t(
            Face::Black,
            ls,
            1.0,
            Anchor::Left,
            x + pad,
            y + b,
            p.mute,
            1.0,
            lab,
        );
        let num_w = cx.cv.measure(cx.fonts, Face::Black, s, 0.0, "100");
        let bx = x + pad + cx.cv.measure(cx.fonts, Face::Black, 24.0, 1.0, "DISK") + 14.0;
        let bw = (x + w - pad - num_w - 12.0 - bx).max(0.0);
        let bh = (0.6 * s).min(28.0);
        cx.block(bx, y + b - bh, bw, bh, p.paper.mix(p.ink, 0.14));
        let (text, colour) = match v {
            Some(v) => {
                let (c, figure) = m.colours(*v, p);
                cx.block(
                    bx,
                    y + b - bh,
                    (bw * (*v as f32 / 100.0) * prog).max(0.0),
                    bh,
                    c,
                );
                (format!("{}", (*v * prog as f64).round() as i64), figure)
            }
            None => ("–".to_string(), p.mute),
        };
        cx.t(
            Face::Black,
            s,
            0.0,
            Anchor::Right,
            x + w - pad,
            y + b,
            colour,
            1.0,
            &text,
        );
    }
}

/// A machine card too short for a row per bar: the name, then the labels side by side and each
/// figure under its label.
fn compact_columns(
    cx: &mut Ctx,
    (x, y, w, h): (f32, f32, f32, f32),
    m: &Machine,
    others: &[String],
    vals: &[(&str, Option<f64>)],
) {
    let p = cx.pal;
    cx.block(x, y, w, h, p.paper);
    let pad = 16.0;
    let inner = w - 2.0 * pad;
    let n = vals.len().max(1) as f32;
    let col = inner / n;
    let figure = vals
        .iter()
        .map(|(_, v)| v.map_or("–".to_string(), |v| format!("{}", v.round() as i64)))
        .fold(44.0f32, |s, t| {
            s.min(cx.fit_size(Face::Black, 44.0, 26.0, 0.0, col - 10.0, &t))
        });
    // A long name on two lines, when the figures still fit under it.
    let (mut name, mut at) = (Vec::new(), Vec::new());
    for lines in [2, 1] {
        let size;
        (size, name) = names::fit(cx, Face::Black, (32.0, 22.0), inner, lines, &m.name, others);
        let mut rows: Vec<Row> = name
            .iter()
            .map(|n| Row::new(n.clone(), Face::Black, size, 22.0))
            .collect();
        rows.push(Row::new("CPU", Face::Black, 22.0, 22.0));
        rows.push(Row::new("100", Face::Black, figure, 26.0));
        at = stack(&rows, h, 10.0, 5.0);
        if at.iter().all(Option::is_some) {
            break;
        }
    }
    for (n, at) in name.iter().zip(&at) {
        if let Some((b, s)) = *at {
            cx.t(
                Face::Black,
                s,
                0.0,
                Anchor::Left,
                x + pad,
                y + b,
                p.ink,
                1.0,
                n,
            );
        }
    }
    let prog = cx.prog();
    for (j, (lab, v)) in vals.iter().enumerate() {
        let cx0 = x + pad + j as f32 * col;
        if let Some((b, _)) = at[name.len()] {
            cx.t(
                Face::Black,
                22.0,
                1.0,
                Anchor::Left,
                cx0,
                y + b,
                p.mute,
                1.0,
                lab,
            );
        }
        if let Some((b, s)) = at[name.len() + 1] {
            let (text, c) = match v {
                Some(v) => {
                    // The figure carries the warning the bar would: red over 90, amber over 75,
                    // where that colour reads on the card.
                    let c = match m.colours(*v, p) {
                        (c, _) if m.old => c,
                        (c, _) => p.legible(c, p.paper),
                    };
                    (format!("{}", (*v * prog as f64).round() as i64), c)
                }
                None => ("–".to_string(), p.mute),
            };
            cx.t(Face::Black, s, 0.0, Anchor::Left, cx0, y + b, c, 1.0, &text);
        }
    }
}

/// One usage row: label, a flat bar, the number. Red above 90 %.
fn row(cx: &mut Ctx, x: f32, y: f32, m: &Machine, label: &str, v: Option<f64>) {
    let p = cx.pal;
    let prog = cx.prog();
    cx.t(
        Face::Black,
        24.0,
        1.0,
        Anchor::Left,
        x,
        y,
        p.mute,
        1.0,
        label,
    );
    let (bx, bw, bh) = (x + 112.0, 164.0, 28.0);
    cx.block(bx, y - 24.0, bw, bh, p.paper.mix(p.ink, 0.14));
    match v {
        Some(v) => {
            let (c, figure) = m.colours(v, p);
            cx.block(
                bx,
                y - 24.0,
                (bw * (v as f32 / 100.0) * prog).max(0.0),
                bh,
                c,
            );
            let shown = (v * prog as f64).round() as i64;
            cx.t(
                Face::Black,
                44.0,
                0.0,
                Anchor::Right,
                x + 352.0,
                y + 4.0,
                figure,
                1.0,
                &format!("{shown}"),
            );
        }
        None => {
            cx.t(
                Face::Black,
                44.0,
                0.0,
                Anchor::Right,
                x + 352.0,
                y + 4.0,
                p.mute,
                1.0,
                "–",
            );
        }
    }
}

/// What an issue is about, for the words on the top bar's chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Down,
    Alert,
    Pods,
    Hot,
    Disk,
    Memory,
    Cpu,
    Silent,
}

/// One thing that needs a look: how bad, and a sentence around the name it is about, which is
/// the part that may be shortened.
struct Issue {
    level: Level,
    what: What,
    before: &'static str,
    name: String,
    after: String,
}

/// Everything that needs a look, worst first: services down, alerts firing, unhealthy pods, the
/// hub machine's heat, any machine close to the limit, and whoever has stopped answering.
fn issues(m: &Model) -> Vec<Issue> {
    let n = news(m);
    let mut out = Vec::new();
    let mut add = |level, what, before, name: &str, after: String| {
        out.push(Issue {
            level,
            what,
            before,
            name: name.to_string(),
            after,
        })
    };
    let checks = n.checks.unwrap_or_default();
    for c in checks.iter().filter(|c| result(c) == Check::Down) {
        add(Level::Bad, What::Down, "", &c.label, " is down".into());
    }
    if let Some(c) = n.cluster {
        for a in &c.alerts {
            let level = if a.severity.eq_ignore_ascii_case("critical") {
                Level::Bad
            } else {
                Level::Warn
            };
            add(level, What::Alert, "Alert: ", &a.name, String::new());
        }
        if c.pods_unhealthy > 0 {
            let s = if c.pods_unhealthy == 1 { "" } else { "s" };
            let after = format!("{} pod{s} not healthy", c.pods_unhealthy);
            add(Level::Warn, What::Pods, "", "", after);
        }
        let prefix = node_prefix(c);
        let mut full = |name: &str, what, word: &str, v: Option<f64>| {
            if let Some(v) = v.filter(|v| *v >= 90.0) {
                let after = format!(" {word} at {}%", v.round() as i64);
                add(Level::Warn, what, "", name, after);
            }
        };
        for n in &c.nodes {
            let name = short_name(&n.name, prefix);
            full(&name, What::Disk, "disk", n.disk_pct);
            full(&name, What::Memory, "memory", n.mem_pct);
            full(&name, What::Cpu, "CPU", n.cpu_pct);
        }
        if let Some(h) = &c.proxmox {
            full("Proxmox", What::Disk, "disk", h.disk_pct);
            full("Proxmox", What::Memory, "memory", h.mem_pct);
        }
    }
    if hub_too_hot(m.widgets) && silent(m, m.widgets.host.as_ref(), "").is_none() {
        add(Level::Warn, What::Hot, "", "", "Hub is too hot".to_string());
    }
    for after in n.unheard(true, true) {
        add(Level::Unknown, What::Silent, "", "", after);
    }
    if !checks.is_empty() && checks.iter().all(|c| result(c) == Check::Waiting) {
        let after = "The service checks have no results yet".to_string();
        add(Level::Unknown, What::Silent, "", "", after);
    }
    out.sort_by_key(|i| match i.level {
        Level::Bad => 0,
        Level::Warn => 1,
        Level::Unknown | Level::Ok => 2,
    });
    out
}

/// Gatus keys are `group_name`; the group is what comes before the first underscore.
fn group_of(key: &str) -> &str {
    key.split('_').next().unwrap_or(key)
}

const NO_RESULT: &str = "No result yet";

/// One thing on the services lines, laid out before it is drawn.
enum Chip {
    Title {
        y: f32,
        text: &'static str,
    },
    Check {
        x: f32,
        y: f32,
        w: f32,
        name: String,
        state: Check,
        /// Says that it has no result yet.
        note: bool,
    },
    More {
        x: f32,
        y: f32,
        w: f32,
        text: String,
    },
}

/// The groups the checks are shown in, by option id and title, in the wall's default order.
const GROUPS: [(&str, &str); 3] = [
    ("apps", "APPS"),
    ("platform", "PLATFORM"),
    ("watching", "WATCHING"),
];

fn group_title(g: &str) -> &'static str {
    match g {
        "tools" => "APPS",
        "monitoring" => "WATCHING",
        _ => "PLATFORM",
    }
}

/// The Gatus checks, when there are real ones (not the fixture).
fn real_checks(w: &WidgetSet) -> Option<&vesper_types::HomelabPayload> {
    w.homelab
        .as_ref()
        .filter(|h| !h.payload.is_fixture)
        .map(|h| &h.payload)
}

/// The services and the pods in a sentence: how many are up, or who has not said for how long.
fn headline(m: &Model, services: bool, pods: bool) -> String {
    let n = news(m);
    let mut out = n.unheard(services, pods);
    if let [_, second] = &mut out[..] {
        *second = second.replacen("No answer", "none", 1);
    }
    if let (Some(checks), true) = (n.checks, services) {
        let of = |r: Check| checks.iter().filter(|c| result(c) == r).count();
        let (up, down, waiting) = (of(Check::Up), of(Check::Down), of(Check::Waiting));
        let s = |n: usize| if n == 1 { "" } else { "s" };
        if waiting == 0 {
            out.push(format!("{up} of {} services up", checks.len()));
        } else if waiting == checks.len() {
            out.push(format!("{waiting} service{} not checked yet", s(waiting)));
        } else {
            // "3 of 4 up" would sound like a failure.
            out.push(format!("{up} service{} up", s(up)));
            if down > 0 {
                out.push(format!("{down} down"));
            }
            out.push(format!("{waiting} not checked yet"));
        }
    } else if services && real_checks(m.widgets).is_some_and(|h| h.checks.is_empty()) {
        out.push("No checks yet".into());
    }
    if let (Some(c), true) = (n.cluster, pods) {
        if c.pods_total > 0 {
            out.push(format!(
                "{} of {} pods running",
                c.pods_running, c.pods_total
            ));
        } else if out.is_empty() {
            let s = if c.nodes.len() == 1 { "" } else { "s" };
            out.push(format!("{} machine{s}", c.nodes.len()));
        }
    }
    out.join(", ")
}

/// The headline: the two counts that matter, big, straight on the status field. The screen's
/// name is in the top bar.
pub struct HomelabStatus;

impl Widget for HomelabStatus {
    fn kind(&self) -> &'static str {
        "homelab-status"
    }
    fn name(&self) -> &'static str {
        "Status"
    }
    fn icon(&self) -> &'static str {
        "status"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Strip]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 64.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![OptionSpec::multi(
            "parts",
            "Parts",
            &["services", "pods"],
            vec![
                Choice::new("services", "Services").icon("checks"),
                Choice::new("pods", "Pods").icon("server"),
            ],
            1,
            2,
        )]
    }
    fn needs(&self, o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        let mut out = Vec::new();
        if o.has("parts", "services") {
            out.push(DataKey::Checks);
        }
        if o.has("parts", "pods") {
            out.push(DataKey::Cluster);
        }
        out
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        real_checks(s.widgets).is_some() || s.widgets.cluster.is_some()
    }
    fn on_field(&self, p: &Palette) -> Vec<(Rgb, OnField)> {
        vec![(p.ink, OnField::PickedText)]
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let fg = cx.on(cx.field);
        let text = headline(cx.m, o.has("parts", "services"), o.has("parts", "pods"));
        let width = r.w - 32.0;
        let fits =
            |cx: &mut Ctx, s: f32| cx.cv.measure(cx.fonts, Face::Black, s, -1.0, &text) <= width;
        let fit = cx.fit_size(Face::Black, 52.0, 28.0, -1.0, width, &text);
        if r.h < 69.5 || !fits(cx, fit) {
            // A shorter strip (a bigger text size) or a long sentence: as big as its height and
            // width allow, wrapping onto a second line rather than under 28, or under 28 when
            // the strip has no room for a second line.
            // Room for a comma's tail under the line, too.
            let tallest = ((r.h - 20.0) / 0.98).max(22.0);
            let mut size = fit.min(tallest);
            let two = 20.0 + 2.0 + 1.72 * 22.0;
            if !fits(cx, size) && r.h < two {
                size = cx.fit_size(Face::Black, size, 22.0, -1.0, width, &text);
            }
            let (lines, pad) = if fits(cx, size) {
                (vec![text.clone()], 10.0)
            } else {
                let pad = 10.0 - (two - r.h).clamp(0.0, 16.0) / 2.0;
                (super::wrap(cx, Face::Black, size, width, &text), pad)
            };
            let rows: Vec<Row> = lines
                .iter()
                .map(|l| Row::new(l.clone(), Face::Black, size, 22.0))
                .collect();
            let at = stack(&rows, r.h, pad, 2.0);
            for (row, a) in rows.iter().zip(at) {
                if let Some((b, s)) = a {
                    cx.t(
                        Face::Black,
                        s,
                        -1.0,
                        Anchor::Left,
                        r.x + 16.0,
                        r.y + b,
                        fg,
                        1.0,
                        &row.text,
                    );
                }
            }
            return r.h;
        }
        cx.t(
            Face::Black,
            fit,
            -1.0,
            Anchor::Left,
            r.x + 16.0,
            r.y + 52.0,
            fg,
            1.0,
            &text,
        );
        r.h
    }
}

/// The machines: a card each, name and readings side by side.
pub struct Machines;

impl Widget for Machines {
    fn kind(&self) -> &'static str {
        "machines"
    }
    fn name(&self) -> &'static str {
        "Machines"
    }
    fn icon(&self) -> &'static str {
        "server"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::L]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        // Up to three machine cards side by side, each with its bars and figures.
        (1000.0, 190.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::machines("machines", "Machines", MAX_MACHINES as i64),
            OptionSpec::multi(
                "bars",
                "Bars",
                &["cpu", "mem", "disk"],
                vec![
                    Choice::new("cpu", "CPU"),
                    Choice::new("mem", "Memory"),
                    Choice::new("disk", "Disk"),
                ],
                1,
                3,
            ),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Cluster, DataKey::Host]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets.cluster.is_some() || s.widgets.host.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let mut ms = machines(cx.m);
        if let Some(names) = o.strs("machines") {
            ms.retain(|m| names.contains(&m.id) || names.contains(&m.name));
        }
        ms.truncate(MAX_MACHINES);
        let (gy, mh) = (r.y, r.h);
        let n = ms.len().max(1) as f32;
        let w = (r.w - 12.0 * (n - 1.0)) / n;
        let bars: Vec<&str> = ["cpu", "mem", "disk"]
            .into_iter()
            .filter(|k| o.has("bars", k))
            .collect();
        for (i, m) in ms.iter().enumerate() {
            let x = r.x + i as f32 * (w + 12.0);
            let others: Vec<String> = ms
                .iter()
                .filter(|o| o.id != m.id)
                .map(|o| o.name.clone())
                .collect();
            if mh < 199.5 || w < CARD_W {
                compact_card(cx, (x, gy, w, mh), m, &others, &bars);
                continue;
            }
            cx.block(x, gy, w, mh, p.paper);
            let (size, name) =
                names::fit(cx, Face::Black, (32.0, 22.0), w - 44.0, 2, &m.name, &others);
            // A name on two lines takes a little from the readings under it.
            let (first, sub, sub_size) = match name.len() {
                1 => (40.0, 70.0, 24.0),
                _ => (30.0, 79.0, 22.0),
            };
            for (k, n) in name.iter().enumerate() {
                cx.t(
                    Face::Black,
                    size,
                    0.0,
                    Anchor::Left,
                    x + 22.0,
                    gy + first + 25.0 * k as f32,
                    p.ink,
                    1.0,
                    n,
                );
            }
            cx.t(
                Face::Bold,
                sub_size,
                0.0,
                Anchor::Left,
                x + 22.0,
                gy + sub,
                p.mute,
                1.0,
                &m.sub,
            );
            for (j, (_, lab, v)) in [
                ("cpu", m.cpu_label, m.cpu),
                ("mem", "MEM", m.mem),
                ("disk", "DISK", m.disk),
            ]
            .into_iter()
            .filter(|(k, _, _)| o.has("bars", k))
            .enumerate()
            {
                row(cx, x + 22.0, gy + 110.0 + j as f32 * 38.0, m, lab, v);
            }
        }
        if ms.is_empty() {
            cx.block(r.x, gy, r.w, mh, p.paper);
            cx.t(
                Face::Black,
                36.0,
                0.0,
                Anchor::Center,
                r.x + r.w / 2.0,
                gy + 106.0,
                p.mute,
                1.0,
                "No machine data yet",
            );
        }
        r.h
    }
}

/// What needs a look: the faulty things, in a black band so it cannot be missed. Calm when
/// nothing does. Its height follows what it has to say (the checks below follow it).
pub struct NeedsALook;

impl Widget for NeedsALook {
    fn kind(&self) -> &'static str {
        "needs-a-look"
    }
    fn name(&self) -> &'static str {
        "Attention"
    }
    fn icon(&self) -> &'static str {
        "alert"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Strip]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (500.0, 142.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![OptionSpec::count("lines", "Lines", 2, 1, 3).presets(&[1, 2, 3])]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Checks, DataKey::Cluster, DataKey::Host]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        s.widgets.cluster.is_some() || real_checks(s.widgets).is_some() || s.widgets.host.is_some()
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let iss = issues(cx.m);
        let (x0, ny, cw) = (r.x, r.y, r.w);
        // As many lines as asked for, and as the region has room for.
        let room = (((r.h - 58.0) / 42.0).floor() as usize).max(1);
        let max_lines = (o.int("lines").unwrap_or(2).clamp(1, 3) as usize).min(room);
        let shown = iss.len().min(max_lines);
        let nh = if iss.is_empty() {
            64.0
        } else {
            58.0 + shown as f32 * 42.0
        };
        cx.block(x0, ny, cw, nh, p.black);
        if iss.is_empty() {
            cx.block(x0 + 22.0, ny + 20.0, 24.0, 24.0, p.ok);
            cx.t(
                Face::Black,
                34.0,
                1.0,
                Anchor::Left,
                x0 + 62.0,
                ny + 43.0,
                p.white,
                1.0,
                "NOTHING NEEDS A LOOK",
            );
        } else {
            // The title and the count are two words apart, never joined by a dot.
            let title = "NEEDS A LOOK";
            cx.t(
                Face::Black,
                26.0,
                2.0,
                Anchor::Left,
                x0 + 22.0,
                ny + 38.0,
                p.accent,
                1.0,
                title,
            );
            let tw = cx.cv.measure(cx.fonts, Face::Black, 26.0, 2.0, title);
            cx.t(
                Face::Black,
                26.0,
                2.0,
                Anchor::Left,
                x0 + 22.0 + tw + 20.0,
                ny + 38.0,
                p.accent,
                1.0,
                &iss.len().to_string(),
            );
            for (k, it) in iss.iter().take(shown).enumerate() {
                let y = ny + 58.0 + k as f32 * 42.0;
                let dot = match it.level {
                    Level::Bad => p.red,
                    Level::Warn => p.amber,
                    _ => p.white,
                };
                cx.block(x0 + 22.0, y + 4.0, 26.0, 26.0, dot);
                let mut after = it.after.clone();
                if k + 1 == shown && iss.len() > shown {
                    after = format!("{after}   + {} more", iss.len() - shown);
                }
                // The name gives way, never what is said about it.
                let around = cx.cv.measure(cx.fonts, Face::Black, 32.0, 0.0, it.before)
                    + cx.cv.measure(cx.fonts, Face::Black, 32.0, 0.0, &after);
                let (_, name) = names::fit(
                    cx,
                    Face::Black,
                    (32.0, 32.0),
                    (cw - 88.0) * 32.0 / 22.0 - around - 8.0,
                    1,
                    &it.name,
                    &[],
                );
                let text = format!("{}{}{after}", it.before, name.concat());
                let size = cx.fit_size(Face::Black, 32.0, 22.0, 0.0, cw - 88.0, &text);
                cx.t(
                    Face::Black,
                    size,
                    0.0,
                    Anchor::Left,
                    x0 + 66.0,
                    y + 30.0,
                    p.white,
                    1.0,
                    &text,
                );
            }
        }
        nh
    }
}

/// Every Gatus check as a chip, one line per group: its name, then a chip per check (the
/// faulty first).
pub struct ServiceChecks;

impl Widget for ServiceChecks {
    fn kind(&self) -> &'static str {
        "service-checks"
    }
    fn name(&self) -> &'static str {
        "Services"
    }
    fn icon(&self) -> &'static str {
        "checks"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::L]
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::checks("checks", "Checks"),
            OptionSpec::multi(
                "groups",
                "Groups",
                &GROUPS.map(|g| g.0),
                GROUPS
                    .iter()
                    .map(|(id, title)| Choice::new(id, &super::now::cap(title)))
                    .collect(),
                1,
                3,
            ),
        ]
    }
    fn needs(&self, _o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        vec![DataKey::Checks]
    }
    fn has_data(&self, _o: &Opts, s: Scope) -> bool {
        real_checks(s.widgets).is_some()
    }
    /// The group names, in ink or white, whichever reads on the field.
    fn on_field(&self, p: &Palette) -> Vec<(Rgb, OnField)> {
        vec![(p.ink, OnField::PickedText)]
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let p = cx.pal;
        let fg = cx.on(cx.field);
        let mut groups: Vec<(&'static str, Vec<(String, Check)>)> = Vec::new();
        let old = news(cx.m).no_checks;
        let picked = o.strs("checks");
        if let Some(h) = real_checks(cx.m.widgets) {
            for c in h.checks.iter().filter(|c| {
                picked.as_ref().is_none_or(|p| {
                    p.iter()
                        .any(|k| *k == c.key || k.as_str() == group_of(&c.key))
                })
            }) {
                let t = group_title(group_of(&c.key));
                // An old result is none.
                let state = if old.is_some() {
                    Check::Waiting
                } else {
                    result(c)
                };
                let item = (c.label.clone(), state);
                match groups.iter_mut().find(|g| g.0 == t) {
                    Some(g) => g.1.push(item),
                    None => groups.push((t, vec![item])),
                }
            }
        }
        // The layout's groups, in its order; a group left out is not shown.
        let order: Vec<&str> = o
            .strs("groups")
            .unwrap_or_default()
            .iter()
            .filter_map(|id| GROUPS.iter().find(|g| g.0 == id).map(|g| g.1))
            .collect();
        groups.retain(|g| order.contains(&g.0));
        groups.sort_by_key(|g| order.iter().position(|o| *o == g.0).unwrap_or(9));
        // Lay the chips out first, then draw them: when they do not all fit, the last line ends
        // in a "+N more" chip, never a silent cut.
        let total: usize = groups.iter().map(|g| g.1.len()).sum();
        let mut y = r.y;
        let lh = 42.0;
        let label_w = 160.0;
        let (left, right, bottom) = (r.x, r.x + r.w, r.y + r.h);
        let mut ops: Vec<Chip> = Vec::new();
        let mut shown = 0usize;
        // Old results say when they are from, unless a widget beside them does.
        let said = crate::widgets::placements(cx.m.layout, cx.sch.screen)
            .iter()
            .any(|w| matches!(w.widget.kind(), "homelab-status" | "needs-a-look"));
        let is_old = old.is_some();
        let mut since = old
            .filter(|_| !said)
            .map(|(_, when)| format!("as of {when}"));
        // Two checks with no result yet say so; after a restart they all would.
        let waiting = groups.iter().flat_map(|g| &g.1);
        let waiting = waiting.filter(|c| c.1 == Check::Waiting).count();
        let note = if waiting <= 2 && !is_old {
            cx.cv.measure(cx.fonts, Face::Bold, 22.0, 0.0, NO_RESULT) + 10.0
        } else {
            0.0
        };
        'outer: for (title, mut items) in groups {
            items.sort_by_key(|c| c.1);
            let mut x = left + label_w;
            let mut titled = false;
            if let Some(text) = since.take() {
                let w = cx.cv.measure(cx.fonts, Face::Black, 22.0, 0.0, &text) + 40.0;
                ops.push(Chip::More { x, y, w, text });
                x += w + 6.0;
            }
            for (name, state) in items {
                let note = if state == Check::Waiting { note } else { 0.0 };
                let room = right - left - label_w - 52.0 - note;
                let (_, name) = names::fit(cx, Face::Black, (22.0, 22.0), room, 1, &name, &[]);
                let name = name.concat();
                let cw = cx.cv.measure(cx.fonts, Face::Black, 22.0, 0.0, &name) + 52.0 + note;
                if x + cw > right {
                    y += lh + 6.0;
                    x = left + label_w;
                }
                if y + lh > bottom {
                    break 'outer;
                }
                if !titled {
                    ops.push(Chip::Title { y, text: title });
                    titled = true;
                }
                ops.push(Chip::Check {
                    x,
                    y,
                    w: cw,
                    name,
                    state,
                    note: note > 0.0,
                });
                shown += 1;
                x += cw + 6.0;
            }
            y += lh + 10.0;
        }
        while shown < total {
            let text = format!("+{} more", total - shown);
            let mw = cx.cv.measure(cx.fonts, Face::Black, 22.0, 0.0, &text) + 40.0;
            let last = ops.iter().rev().find_map(|c| match c {
                Chip::Check { x, y, w, .. } => Some((x + w + 6.0, *y)),
                _ => None,
            });
            let (mx, my) = last.unwrap_or((left + label_w, r.y));
            if mx + mw <= right || last.is_none() {
                ops.push(Chip::More {
                    x: mx,
                    y: my,
                    w: mw,
                    text,
                });
                break;
            }
            // Take the last chip back to make room, and its group's name if it was alone.
            while let Some(c) = ops.pop() {
                if matches!(c, Chip::Check { .. }) {
                    shown -= 1;
                    if matches!(ops.last(), Some(Chip::Title { .. })) {
                        ops.pop();
                    }
                    break;
                }
            }
        }
        for c in ops {
            match c {
                Chip::Title { y, text } => {
                    cx.t(
                        Face::Black,
                        22.0,
                        2.0,
                        Anchor::Left,
                        left + 6.0,
                        y + 29.0,
                        fg,
                        1.0,
                        text,
                    );
                }
                Chip::Check {
                    x,
                    y,
                    w,
                    name,
                    state,
                    note,
                } => {
                    let (tbg, tfg, dot) = match state {
                        Check::Up => (p.paper, p.ink, p.ok),
                        Check::Waiting => (p.paper.mix(p.ink, 0.14), p.ink, p.mute),
                        Check::Down => (p.red, p.white, p.white),
                    };
                    cx.block(x, y, w, lh, tbg);
                    cx.block(x + 12.0, y + 12.0, 18.0, 18.0, dot);
                    let end = cx.t(
                        Face::Black,
                        22.0,
                        0.0,
                        Anchor::Left,
                        x + 40.0,
                        y + 29.0,
                        tfg,
                        1.0,
                        &name,
                    );
                    if note {
                        cx.t(
                            Face::Bold,
                            22.0,
                            0.0,
                            Anchor::Left,
                            x + 50.0 + end,
                            y + 29.0,
                            tfg,
                            1.0,
                            NO_RESULT,
                        );
                    }
                }
                Chip::More { x, y, w, text } => {
                    cx.block(x, y, w, lh, p.black);
                    cx.t(
                        Face::Black,
                        22.0,
                        0.0,
                        Anchor::Left,
                        x + 20.0,
                        y + 29.0,
                        p.white,
                        1.0,
                        &text,
                    );
                }
            }
        }
        r.h
    }
}

#[cfg(test)]
mod tests {
    use super::shared_prefix;

    #[test]
    fn node_names_lose_only_the_part_they_all_share() {
        assert_eq!(
            shared_prefix(&["site-homelab-01", "site-homelab-02"]),
            "site-"
        );
        assert_eq!(shared_prefix(&["k8s-worker-1", "k8s-master-1"]), "k8s-");
        assert_eq!(
            shared_prefix(&["node-a", "node-b"]),
            "",
            "each keeps two parts"
        );
        assert_eq!(
            shared_prefix(&["one-node-01"]),
            "",
            "a lone node keeps its name"
        );
        assert_eq!(shared_prefix(&["pve", "pve-2"]), "");
        assert_eq!(shared_prefix(&["a.lan.x", "b.lan.x"]), "");
        assert_eq!(shared_prefix(&["home_lab_1", "home_lab_2"]), "home_");
        assert_eq!(shared_prefix(&[]), "");
    }
}
