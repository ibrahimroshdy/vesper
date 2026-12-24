//! Per-widget payloads, matching the Node server's JSON field for field.
//! Optional fields are the v2 additions (they are absent from v1 payloads and
//! skipped on the wire when unset, so v1 round-trips unchanged).

use serde::{Deserialize, Serialize};

fn none<T>(o: &Option<T>) -> bool {
    o.is_none()
}

// ── clock ───────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneTime {
    pub zone: String,
    pub hhmm: String,
    pub seconds: u32,
    pub offset_minutes: i32,
    pub date: String,
    /// 0 = Sunday … 6 = Saturday (JS `getDay`).
    pub weekday: u32,
    // `session` and `minutesUntilClose` (the NYSE session) went on 2026-12-06: nothing drew
    // them. A hub one release behind still sends them; they are ignored.
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClockPayload {
    pub home: ZoneTime,
    pub strip: Vec<ZoneTime>,
}

// ── host (the hub machine's own vitals) ─────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostPayload {
    pub hostname: String,
    pub cpu_temp_c: Option<f64>,
    pub load1: Option<f64>,
    pub mem_used_bytes: Option<u64>,
    pub mem_total_bytes: Option<u64>,
    pub uptime_s: Option<f64>,
    pub core_count: Option<u32>,
}

// ── weather ─────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherUnits {
    pub temperature: String,
    pub humidity: String,
    pub precipitation: String,
    pub wind: String,
}

/// One hour of the 24 h line. `time` is local ISO `YYYY-MM-DDTHH:MM` in the widget's zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HourlyPoint {
    pub time: String,
    pub temperature_c: f64,
    #[serde(default, skip_serializing_if = "none")]
    pub weather_code: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherPayload {
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
    pub temperature_c: f64,
    pub humidity_pct: f64,
    pub apparent_c: f64,
    pub is_day: bool,
    /// In `units.precipitation`: millimetres unless the hub fetched inches (`"inch"`). The
    /// name is from before units and stays for older hubs and screens.
    pub precipitation_mm: f64,
    pub weather_code: u32,
    /// In `units.wind`: km/h unless the hub fetched mph (`"mp/h"`). The name is from before
    /// units and stays for older hubs and screens.
    pub wind_kmh: f64,
    pub units: WeatherUnits,
    /// v2: next 24 hours, hour by hour, starting at the current hour.
    #[serde(default, skip_serializing_if = "none")]
    pub hourly: Option<Vec<HourlyPoint>>,
    /// v2: today's high and low.
    #[serde(default, skip_serializing_if = "none")]
    pub high_c: Option<f64>,
    #[serde(default, skip_serializing_if = "none")]
    pub low_c: Option<f64>,
}

// ── prayer ──────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hijri {
    pub date: String,
    pub month: String,
    pub year: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prayers {
    #[serde(rename = "Fajr")]
    pub fajr: String,
    #[serde(rename = "Dhuhr")]
    pub dhuhr: String,
    #[serde(rename = "Asr")]
    pub asr: String,
    #[serde(rename = "Maghrib")]
    pub maghrib: String,
    #[serde(rename = "Isha")]
    pub isha: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerMethod {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerPayload {
    /// `DD-MM-YYYY`, as Aladhan returns it.
    pub date: String,
    pub weekday: String,
    pub hijri: Hijri,
    pub prayers: Prayers,
    pub method: PrayerMethod,
    pub timezone: String,
}

// ── events (curated Fed/BLS calendar) ───────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventItem {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub date: String,
    pub time: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsPayload {
    pub today: String,
    pub check_after: String,
    pub unverified: bool,
    pub days_overdue: i64,
    pub timezone: String,
    pub events: Vec<EventItem>,
}

// ── markets ─────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub symbol: String,
    /// The market this quote belongs to, e.g. "EGX", "US".
    pub market: String,
    pub last: f64,
    pub change_abs: f64,
    pub change_pct: f64,
    /// Closed/previous-session price rather than a live one; the screen labels it.
    pub is_closed: bool,
    /// What to call it on the screen ("S&P 500"). Empty: show `symbol`.
    #[serde(default)]
    pub label: String,
    /// When the upstream says this price was struck (unix seconds).
    #[serde(default)]
    pub as_of: Option<f64>,
    /// ISO currency the price is in ("USD", "EGP").
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketsPayload {
    pub provenance: String,
    pub is_fixture: bool,
    pub quotes: Vec<Quote>,
}

// ── homelab ─────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomelabCheck {
    pub key: String,
    pub label: String,
    pub status: String,
    pub latency_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxmoxStatus {
    pub node: String,
    pub cpu_pct: Option<f64>,
    pub mem_pct: Option<f64>,
    pub running: u32,
    pub guests: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomelabPayload {
    pub provenance: String,
    pub is_fixture: bool,
    /// A placeholder no page draws (Proxmox is read by the cluster widget). Optional since
    /// 2026-12-06; the hub still sends it so a screen one release behind, which needs it to read
    /// the checks, keeps them. Drop it from the hub in the release after.
    #[serde(default, skip_serializing_if = "none")]
    pub proxmox: Option<ProxmoxStatus>,
    pub checks: Vec<HomelabCheck>,
    /// UP / DEGRADED / DOWN rollup.
    pub summary: String,
}

// ── calendar (ICS) ──────────────────────────────────────────────────────────
/// A calendar feed's marker on the screen: one of a small fixed set, by name, never free hex. Each
/// has a day, night and deep colour in vesper-core's palette (`Palette::marker`), and every one
/// clears 3:1 on the black it is drawn on at every hour (decision W18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkerColour {
    Blue,
    Orange,
    Green,
    Pink,
    Yellow,
    Purple,
    Teal,
    Red,
}

impl MarkerColour {
    /// In the order a feed with no colour of its own takes them (the first feed blue, the second
    /// orange, ...).
    pub const ALL: [MarkerColour; 8] = [
        MarkerColour::Blue,
        MarkerColour::Orange,
        MarkerColour::Green,
        MarkerColour::Pink,
        MarkerColour::Yellow,
        MarkerColour::Purple,
        MarkerColour::Teal,
        MarkerColour::Red,
    ];

    /// The wire and config name: `"blue"`.
    pub fn id(self) -> &'static str {
        match self {
            MarkerColour::Blue => "blue",
            MarkerColour::Orange => "orange",
            MarkerColour::Green => "green",
            MarkerColour::Pink => "pink",
            MarkerColour::Yellow => "yellow",
            MarkerColour::Purple => "purple",
            MarkerColour::Teal => "teal",
            MarkerColour::Red => "red",
        }
    }

    pub fn parse(s: &str) -> Option<MarkerColour> {
        Self::ALL.into_iter().find(|c| c.id() == s)
    }

    /// The colour the `n`th feed (from 0) takes when the config gives it none.
    pub fn nth(n: usize) -> MarkerColour {
        Self::ALL[n % Self::ALL.len()]
    }
}

/// One event, or one occurrence of a repeating one, between today and the horizon. Dates and
/// times are in the hub's `homeZone`. The fields after `recurring` came with several feeds
/// (2026-12); a hub before them sends none, and they stay off the wire when unset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarItem {
    pub uid: String,
    pub summary: String,
    pub start_date: String,
    pub start_time: Option<String>,
    pub all_day: bool,
    /// The event repeats in a way the hub does not work out (decision W19), so this is its first
    /// date only and the screen marks it "Repeats". An occurrence of a series the hub did work out
    /// is `false`.
    pub recurring: bool,
    /// The feed's name, as the config gives it.
    #[serde(default, skip_serializing_if = "none")]
    pub feed: Option<String>,
    #[serde(default, skip_serializing_if = "none")]
    pub colour: Option<MarkerColour>,
    /// The last day it covers, when that is not `startDate`: for an all-day event the day before
    /// its DTEND (which is exclusive), for a timed one the day its end falls on (the day before,
    /// when it ends at midnight: it runs into none of the day that midnight begins).
    #[serde(default, skip_serializing_if = "none")]
    pub last_date: Option<String>,
    /// When a timed event ends, `HH:MM` on `lastDate` (else on `startDate`); "00:00" is the
    /// midnight that closes that day (decision W28).
    #[serde(default, skip_serializing_if = "none")]
    pub end_time: Option<String>,
}

/// How one feed's reads are going, for the owner (the panel's Calendars section).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedStatus {
    pub name: String,
    pub colour: MarkerColour,
    /// The last good read; `None` when it has never read.
    #[serde(default, skip_serializing_if = "none")]
    pub updated_at: Option<String>,
    /// The last read failed (its last good events are still listed) or it never read.
    pub stale: bool,
    #[serde(default, skip_serializing_if = "none")]
    pub error: Option<String>,
    /// Events in the last good read (one moved or cancelled occurrence is not counted again).
    pub events: u32,
    /// Items from it between today and the horizon.
    pub upcoming: u32,
    /// Events left out: a time zone the hub does not know, or a value it cannot read (no
    /// DTSTART, a malformed date, duration or RRULE).
    pub skipped: u32,
    /// Repeating events shown on their first date only (a rule the hub does not work out).
    pub first_only: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarPayload {
    /// The time zone every date and time here is in. The hub sends each screen its layout's own;
    /// `None` from a hub before this field, whose times are in its config's zone.
    #[serde(default, skip_serializing_if = "none")]
    pub zone: Option<String>,
    pub today: String,
    pub horizon_days: u32,
    pub items: Vec<CalendarItem>,
    /// Every feed the hub reads, the config's first. Empty from a hub before several feeds. A
    /// payload that names its feeds and has none says there is no calendar (decision W34):
    /// `WidgetSet::merge_json` then holds none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feeds: Vec<FeedStatus>,
}

// ── cluster (the homelab, from Prometheus) ──────────────────────────────────
/// One machine in the cluster, from node_exporter. Every figure is optional: a missing series is
/// "no reading", never zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeStat {
    pub name: String,
    pub cpu_pct: Option<f64>,
    pub mem_pct: Option<f64>,
    pub disk_pct: Option<f64>,
    pub temp_c: Option<f64>,
    pub uptime_s: Option<f64>,
    pub load1: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertFiring {
    pub name: String,
    pub severity: String,
}

/// The Proxmox host, when its metrics exist in Prometheus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostStat {
    pub name: String,
    pub cpu_pct: Option<f64>,
    pub mem_pct: Option<f64>,
    pub disk_pct: Option<f64>,
    pub guests_running: Option<u32>,
    pub guests_total: Option<u32>,
    pub uptime_s: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClusterPayload {
    pub nodes: Vec<NodeStat>,
    pub pods_running: u32,
    pub pods_total: u32,
    pub pods_unhealthy: u32,
    /// Alerts firing right now (Watchdog and info-level noise excluded).
    pub alerts: Vec<AlertFiring>,
    #[serde(default, skip_serializing_if = "none")]
    pub proxmox: Option<HostStat>,
}
