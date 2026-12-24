//! Config: one YAML file, validated at load. The process refuses to start on
//! anything invalid, naming the offending key (a half-configured page is
//! worse than no page); a key it does not know is ignored, with a warning.

use chrono_tz::Tz;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use std::path::Path;
use std::str::FromStr;
use vesper_types::MarkerColour;

/// An invalid config. `key` is the dotted path of the offending key.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("config error at {key}: {message}")]
pub struct ConfigError {
    pub key: String,
    pub message: String,
}

impl ConfigError {
    fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            message: message.into(),
        }
    }
}

/// A real IANA zone, checked against the compiled tz database. `Africa/Cairo`
/// resolves; `America/Atlanta` does not, which is exactly the mistake this guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone(pub Tz);

impl<'de> Deserialize<'de> for Zone {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Tz::from_str(&s)
            .map(Zone)
            .map_err(|_| de::Error::custom(format!("not a valid IANA time zone: \"{s}\"")))
    }
}
impl Serialize for Zone {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0.name())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zones {
    /// The home zone drives the hero clock and the sky arc.
    pub home: Zone,
    #[serde(default)]
    pub strip: Vec<Zone>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherCfg {
    /// What to call the place; else the prayer block's city, else the zone's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: Zone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerCfg {
    pub city: String,
    pub country: String,
    pub timezone: Zone,
    /// Aladhan calculation method id (5 = Egyptian General Authority of Survey).
    pub method: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsCfg {
    pub timezone: Zone,
    pub past_days: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomelabCfg {
    /// Which check keys to show, in footnote order. Empty = every check returned.
    #[serde(default)]
    pub show: Vec<String>,
    /// Base URL of a Gatus instance. Absent = the labelled-empty v1 behaviour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gatus_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HostCfg {}

/// Photos (decisions D41 to D47): from Immich albums, a folder the hub can read, or both. The
/// hub lists them, prepares each at the screen's size and keeps the prepared pictures on disk
/// under `DATA_DIR`, at most `cacheMb` of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhotosCfg {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immich: Option<ImmichCfg>,
    /// A folder inside the hub (a read-only mount): its JPEG, PNG and WebP files, in every
    /// folder below it, hidden ones skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// The disk the prepared pictures may take, in megabytes; the least recently shown go first.
    #[serde(default = "default_cache_mb")]
    pub cache_mb: u32,
}

fn default_cache_mb() -> u32 {
    200
}

/// The least and most `cacheMb`.
pub const CACHE_MB_MIN: u32 = 16;
pub const CACHE_MB_MAX: u32 = 100_000;
/// The most albums one Immich source reads.
pub const ALBUMS_MAX: usize = 32;

/// Immich albums. The API key comes from the environment variable `apiKeyEnv` names, read once
/// at start; it never leaves the hub (not in `/api/v1/config`, a log line, an error or the panel).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImmichCfg {
    /// The server's address, as its web page is opened (`https://immich.example.com`); the API
    /// is under `/api` there.
    pub url: String,
    pub api_key_env: String,
    /// Album ids (the last part of an album's address in Immich).
    pub albums: Vec<String>,
    /// The key in use: the value of `apiKeyEnv` read at load. Never serialized or printed.
    #[serde(skip)]
    pub api_key: String,
}

impl std::fmt::Debug for ImmichCfg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImmichCfg")
            .field("url", &redact_url(&self.url))
            .field("api_key_env", &self.api_key_env)
            .field("albums", &self.albums)
            .finish_non_exhaustive()
    }
}

/// An album id as Immich writes it: 8-4-4-4-12 hexadecimal digits.
pub fn is_album_id(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn env_name_ok(var: &str) -> bool {
    !var.is_empty()
        && var.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !var.as_bytes()[0].is_ascii_digit()
}

/// The cluster widget. Built only when `prometheusUrl` is set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClusterCfg {
    /// Base URL of the Prometheus server, e.g.
    /// `http://kube-prometheus-stack-prometheus.monitoring.svc.cluster.local:9090`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prometheus_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarCfg {
    /// The ICS feed's URL. GET /config serves its origin only: the path may be the secret.
    pub url: String,
    pub home_zone: Zone,
    #[serde(default = "default_horizon")]
    pub horizon_days: u32,
}

fn default_horizon() -> u32 {
    7
}

/// Several ICS feeds (decision W17). Each is read on its own; one that fails keeps its last good
/// events, marked stale, and never blanks the others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarsCfg {
    pub home_zone: Zone,
    #[serde(default = "default_horizon")]
    pub horizon_days: u32,
    pub feeds: Vec<FeedCfg>,
}

/// One feed. Its URL comes from `url`, or from the environment variable `urlEnv` names (read
/// once at start), so a private feed's link can live in a secret rather than the config file.
/// Neither ever leaves the hub: `/api/v1/config` drops `url`, and the screen gets only the name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FeedCfg {
    /// Short, shown on the screen next to the feed's events.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_env: Option<String>,
    /// Marker colour; unset, the first of `MarkerColour::ALL` no other feed has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<MarkerColour>,
    /// The URL in use: `url`, or the value of `urlEnv` read at load. Never serialized.
    #[serde(skip)]
    pub resolved: String,
}

/// The longest feed name the screen has room for, and the most feeds the hub reads.
pub const FEED_NAME_MAX: usize = 16;
pub const FEEDS_MAX: usize = 8;

/// A feed as the calendar widget reads it, from either form of the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Feed {
    pub name: String,
    pub url: String,
    pub colour: MarkerColour,
}

/// Every calendar feed and how to read them, from either form of the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Calendars {
    pub home_zone: Tz,
    pub horizon_days: u32,
    pub feeds: Vec<Feed>,
    /// `widgets.calendar` (one feed, before several): why it failed is said without its name.
    pub single: bool,
}

/// The host a URL names, for the old one-feed form's feed name.
fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest[..end].rsplit('@').next().unwrap_or("").to_owned()
}

impl Widgets {
    /// The calendar feeds, from `widgets.calendars` or the old `widgets.calendar`.
    pub fn calendars(&self) -> Option<Calendars> {
        if let Some(c) = &self.calendars {
            // A feed with no colour takes the first of the set no feed has yet.
            let mut used: Vec<MarkerColour> = c.feeds.iter().filter_map(|f| f.colour).collect();
            let feeds = c
                .feeds
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let colour = f.colour.unwrap_or_else(|| {
                        let pick = MarkerColour::ALL
                            .into_iter()
                            .find(|m| !used.contains(m))
                            .unwrap_or(MarkerColour::nth(i));
                        used.push(pick);
                        pick
                    });
                    Feed {
                        name: f.name.trim().to_owned(),
                        url: f.resolved.clone(),
                        colour,
                    }
                })
                .collect();
            return Some(Calendars {
                home_zone: c.home_zone.0,
                horizon_days: c.horizon_days,
                feeds,
                single: false,
            });
        }
        let c = self.calendar.as_ref()?;
        Some(Calendars {
            home_zone: c.home_zone.0,
            horizon_days: c.horizon_days,
            feeds: vec![Feed {
                name: host_of(&c.url),
                url: c.url.clone(),
                colour: MarkerColour::nth(0),
            }],
            single: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Widgets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prayer: Option<PrayerCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<EventsCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homelab: Option<HomelabCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<HostCfg>,
    /// One feed, the form before several. Still read exactly as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<CalendarCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendars: Option<CalendarsCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cluster: Option<ClusterCfg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photos: Option<PhotosCfg>,
}

/// The keyless sources the hub reads at each layout's place: on unless switched off here.
/// `widgets.weather` and `widgets.prayer` only name the default set's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SourcesCfg {
    /// Weather from Open-Meteo.
    pub weather: bool,
    /// Prayer times from Aladhan.
    pub prayer: bool,
}

impl Default for SourcesCfg {
    fn default() -> Self {
        Self {
            weather: true,
            prayer: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub timezone: Zone,
    pub zones: Zones,
    #[serde(default)]
    pub sources: SourcesCfg,
    #[serde(default)]
    pub widgets: Widgets,
}

/// The config as `GET /api/v1/config` serves it: the resolved config with the old one-feed
/// calendar URL reduced to its origin (a private feed's path is itself the secret), and the URLs
/// of `widgets.calendars` left out altogether (the name of an environment variable stays).
pub fn public_json(cfg: &Config) -> serde_json::Value {
    let mut c = cfg.clone();
    if let Some(cal) = c.widgets.calendar.as_mut() {
        cal.url = format!(
            "{}://{}/",
            cal.url.split_once("://").map_or("https", |(s, _)| s),
            host_of(&cal.url)
        );
    }
    if let Some(cals) = c.widgets.calendars.as_mut() {
        for f in &mut cals.feeds {
            f.url = None;
            f.resolved.clear();
        }
    }
    if let Some(u) = c
        .widgets
        .cluster
        .as_mut()
        .and_then(|k| k.prometheus_url.as_mut())
    {
        *u = redact_url(u);
    }
    // The key is never serialized; the address keeps its host and path only.
    if let Some(i) = c.widgets.photos.as_mut().and_then(|p| p.immich.as_mut()) {
        i.url = redact_url(&i.url);
        i.api_key.clear();
    }
    serde_json::to_value(&c).unwrap_or(serde_json::Value::Null)
}

/// `scheme://host/path` with userinfo, query and fragment removed.
pub fn redact_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return String::new();
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (auth, tail) = rest.split_at(end);
    let host = auth.rsplit('@').next().unwrap_or(auth);
    let path = tail.split(['?', '#']).next().unwrap_or("");
    format!("{scheme}://{host}{path}")
}

fn http_url_ok(u: &str) -> bool {
    match u.split_once("://") {
        Some((s, rest)) if s == "http" || s == "https" => {
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let auth = &rest[..end];
            let host = auth.rsplit('@').next().unwrap_or("");
            !host.is_empty() && !host.contains(char::is_whitespace)
        }
        _ => false,
    }
}

impl Config {
    /// The checks serde cannot express: ranges, non-empty lists, URLs.
    fn validate(&self) -> Result<(), ConfigError> {
        if let Some(w) = &self.widgets.weather {
            if w.name.as_ref().is_some_and(|n| n.trim().is_empty()) {
                return Err(ConfigError::new(
                    "widgets.weather.name",
                    "must not be empty",
                ));
            }
            if !(-90.0..=90.0).contains(&w.latitude) {
                return Err(ConfigError::new(
                    "widgets.weather.latitude",
                    "must be between -90 and 90",
                ));
            }
            if !(-180.0..=180.0).contains(&w.longitude) {
                return Err(ConfigError::new(
                    "widgets.weather.longitude",
                    "must be between -180 and 180",
                ));
            }
        }
        if let Some(p) = &self.widgets.prayer {
            if p.city.trim().is_empty() {
                return Err(ConfigError::new("widgets.prayer.city", "must not be empty"));
            }
            if p.country.trim().is_empty() {
                return Err(ConfigError::new(
                    "widgets.prayer.country",
                    "must not be empty",
                ));
            }
            if p.method < 1 {
                return Err(ConfigError::new(
                    "widgets.prayer.method",
                    "must be an integer >= 1",
                ));
            }
        }
        if let Some(e) = &self.widgets.events {
            if e.past_days > 30 {
                return Err(ConfigError::new(
                    "widgets.events.pastDays",
                    "must be between 0 and 30",
                ));
            }
        }
        if let Some(h) = &self.widgets.homelab {
            if let Some(u) = &h.gatus_url {
                if !http_url_ok(u) {
                    return Err(ConfigError::new(
                        "widgets.homelab.gatusUrl",
                        "expected an http(s) URL",
                    ));
                }
            }
        }
        if let Some(u) = self
            .widgets
            .cluster
            .as_ref()
            .and_then(|c| c.prometheus_url.as_ref())
        {
            if !http_url_ok(u) {
                return Err(ConfigError::new(
                    "widgets.cluster.prometheusUrl",
                    "expected an http(s) URL",
                ));
            }
        }
        if let Some(c) = &self.widgets.calendar {
            if !http_url_ok(&c.url) {
                return Err(ConfigError::new(
                    "widgets.calendar.url",
                    "expected an http(s) URL",
                ));
            }
            if c.horizon_days > 14 {
                return Err(ConfigError::new(
                    "widgets.calendar.horizonDays",
                    "must be between 0 and 14",
                ));
            }
        }
        if let Some(c) = &self.widgets.calendars {
            if self.widgets.calendar.is_some() {
                return Err(ConfigError::new(
                    "widgets.calendars",
                    "use widgets.calendars or widgets.calendar, not both",
                ));
            }
            if c.horizon_days > 14 {
                return Err(ConfigError::new(
                    "widgets.calendars.horizonDays",
                    "must be between 0 and 14",
                ));
            }
            if c.feeds.is_empty() || c.feeds.len() > FEEDS_MAX {
                return Err(ConfigError::new(
                    "widgets.calendars.feeds",
                    format!("expected 1 to {FEEDS_MAX} feeds"),
                ));
            }
            for (i, f) in c.feeds.iter().enumerate() {
                let key = |k: &str| format!("widgets.calendars.feeds[{i}].{k}");
                let name = f.name.trim();
                if name.is_empty() || name.chars().count() > FEED_NAME_MAX {
                    return Err(ConfigError::new(
                        key("name"),
                        format!("expected 1 to {FEED_NAME_MAX} characters"),
                    ));
                }
                if c.feeds[..i]
                    .iter()
                    .any(|o| o.name.trim().eq_ignore_ascii_case(name))
                {
                    return Err(ConfigError::new(
                        key("name"),
                        format!("{name} names another feed too"),
                    ));
                }
                match (&f.url, &f.url_env) {
                    (Some(_), Some(_)) => {
                        return Err(ConfigError::new(key("url"), "give url or urlEnv, not both"))
                    }
                    (None, None) => return Err(ConfigError::new(key("url"), "give url or urlEnv")),
                    (Some(u), None) if !http_url_ok(u) => {
                        return Err(ConfigError::new(key("url"), "expected an http(s) URL"))
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Check `widgets.photos` and read the Immich key from the environment (`lookup`): fails on
    /// a source that cannot work, naming the key (and the variable, never its value), and on a
    /// folder that does not exist.
    fn resolve_photos(
        &mut self,
        lookup: &dyn Fn(&str) -> Option<String>,
    ) -> Result<(), ConfigError> {
        let Some(p) = self.widgets.photos.as_mut() else {
            return Ok(());
        };
        if p.immich.is_none() && p.folder.is_none() {
            return Err(ConfigError::new(
                "widgets.photos",
                "give immich, folder or both",
            ));
        }
        if !(CACHE_MB_MIN..=CACHE_MB_MAX).contains(&p.cache_mb) {
            return Err(ConfigError::new(
                "widgets.photos.cacheMb",
                format!("must be {CACHE_MB_MIN} to {CACHE_MB_MAX} megabytes"),
            ));
        }
        if let Some(i) = p.immich.as_mut() {
            i.url = i.url.trim().trim_end_matches('/').to_owned();
            if !http_url_ok(&i.url) || i.url.contains(['?', '#']) {
                return Err(ConfigError::new(
                    "widgets.photos.immich.url",
                    "expected the server's http(s) address, like https://immich.example.com",
                ));
            }
            if i.albums.is_empty() || i.albums.len() > ALBUMS_MAX {
                return Err(ConfigError::new(
                    "widgets.photos.immich.albums",
                    format!("list 1 to {ALBUMS_MAX} album ids"),
                ));
            }
            for (k, a) in i.albums.iter_mut().enumerate() {
                *a = a.trim().to_ascii_lowercase();
                if !is_album_id(a) {
                    return Err(ConfigError::new(
                        format!("widgets.photos.immich.albums[{k}]"),
                        "expected an album id, like 00000000-0000-4000-8000-000000000001 (the \
                         last part of the album's address in Immich)",
                    ));
                }
            }
            let key = "widgets.photos.immich.apiKeyEnv";
            let var = i.api_key_env.trim().to_owned();
            if !env_name_ok(&var) {
                return Err(ConfigError::new(
                    key,
                    "expected an environment variable name",
                ));
            }
            let v = lookup(&var)
                .map(|v| v.trim().to_owned())
                .unwrap_or_default();
            if v.is_empty() {
                return Err(ConfigError::new(
                    key,
                    format!("environment variable {var} is not set"),
                ));
            }
            i.api_key_env = var;
            i.api_key = v;
        }
        if let Some(f) = p.folder.as_mut() {
            *f = f.trim().to_owned();
            let path = Path::new(f.as_str());
            if f.is_empty() || !path.is_absolute() {
                return Err(ConfigError::new(
                    "widgets.photos.folder",
                    "expected an absolute path inside the hub, like /photos",
                ));
            }
            if !path.is_dir() {
                return Err(ConfigError::new(
                    "widgets.photos.folder",
                    format!("{f} does not exist or is not a folder"),
                ));
            }
        }
        Ok(())
    }

    /// Read each `urlEnv` from the environment (`lookup`), failing on the first that is unset,
    /// empty or not an http(s) URL. The error names the key and the variable, never its value.
    fn resolve_feeds(
        &mut self,
        lookup: &dyn Fn(&str) -> Option<String>,
    ) -> Result<(), ConfigError> {
        let Some(c) = self.widgets.calendars.as_mut() else {
            return Ok(());
        };
        for (i, f) in c.feeds.iter_mut().enumerate() {
            let key = format!("widgets.calendars.feeds[{i}].urlEnv");
            f.resolved = match (&f.url, &f.url_env) {
                (Some(u), _) => u.trim().to_owned(),
                (None, Some(var)) => {
                    let ok_name = !var.is_empty()
                        && var.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        && !var.as_bytes()[0].is_ascii_digit();
                    if !ok_name {
                        return Err(ConfigError::new(
                            key,
                            "expected an environment variable name",
                        ));
                    }
                    let v = lookup(var).map(|v| v.trim().to_owned()).unwrap_or_default();
                    if v.is_empty() {
                        return Err(ConfigError::new(
                            key,
                            format!("environment variable {var} is not set"),
                        ));
                    }
                    if !http_url_ok(&v) {
                        return Err(ConfigError::new(
                            key,
                            format!("environment variable {var} does not hold an http(s) URL"),
                        ));
                    }
                    v
                }
                (None, None) => String::new(),
            };
        }
        Ok(())
    }
}

/// Parse and validate a config document. `ConfigError.key` names the first
/// offending key, e.g. `zones.strip[0]` or `widgets.weather.latitude`. A calendar feed's `urlEnv`
/// is read from the process environment.
pub fn parse_config(text: &str) -> Result<Config, ConfigError> {
    parse_config_with(text, &|name| std::env::var(name).ok())
}

/// `parse_config` with the environment given (`lookup`), for tests.
pub fn parse_config_with(
    text: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<Config, ConfigError> {
    let doc: serde_yaml::Value = serde_yaml::from_str(text)
        .map_err(|e| ConfigError::new("(yaml)", format!("cannot parse YAML: {e}")))?;
    if doc.is_null() {
        return Err(ConfigError::new("(root)", "config file is empty"));
    }
    let cfg: Config = serde_path_to_error::deserialize(doc).map_err(|e| {
        let path = e.path().to_string();
        let key = if path == "." {
            "(root)".to_owned()
        } else {
            path
        };
        ConfigError::new(key, e.inner().to_string())
    })?;
    let mut cfg = cfg;
    cfg.validate()?;
    cfg.resolve_feeds(lookup)?;
    cfg.resolve_photos(lookup)?;
    Ok(cfg)
}

/// The keys each part of the config reads, where its type ignores any other. The rest (`sources`,
/// `widgets.calendars`, `widgets.photos`) refuse a key they do not know.
const KEYS: [(&str, &[&str]); 9] = [
    ("", &["timezone", "zones", "sources", "widgets"]),
    ("zones", &["home", "strip"]),
    (
        "widgets",
        &[
            "weather",
            "prayer",
            "events",
            "homelab",
            "host",
            "calendar",
            "calendars",
            "cluster",
            "photos",
        ],
    ),
    (
        "widgets.weather",
        &["name", "latitude", "longitude", "timezone"],
    ),
    ("widgets.prayer", &["city", "country", "timezone", "method"]),
    ("widgets.events", &["timezone", "pastDays"]),
    ("widgets.homelab", &["show", "gatusUrl"]),
    ("widgets.calendar", &["url", "homeZone", "horizonDays"]),
    ("widgets.cluster", &["prometheusUrl"]),
];

/// Blocks older configs still have: ignored on purpose.
const OLD_KEYS: [&str; 2] = ["markets", "widgets.markets"];

/// Each key the hub does not read, in words: its path, and the real key it looks like. Ignoring
/// one is not refusing to start: that would stop a hub whose config worked until it was updated.
fn ignored_keys(text: &str) -> Vec<String> {
    let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(text) else {
        return Vec::new(); // `parse_config` says why.
    };
    let path = |at: &str, key: &str| match at {
        "" => key.to_owned(),
        _ => format!("{at}.{key}"),
    };
    let known = |at: &str| KEYS.iter().find(|(p, _)| *p == at).map(|(_, keys)| *keys);
    let mut out = Vec::new();
    // `host` is read and has no keys.
    for (at, keys) in KEYS.into_iter().chain([("widgets.host", &[][..])]) {
        let part = at
            .split('.')
            .filter(|k| !k.is_empty())
            .try_fold(&doc, |v, k| v.get(k));
        for key in part.and_then(|v| v.as_mapping()).into_iter().flatten() {
            let Some(key) = key.0.as_str() else { continue };
            let full = path(at, key);
            if keys.contains(&key) || OLD_KEYS.contains(&full.as_str()) {
                continue;
            }
            // Misspelled here, else the one place this key does belong (a line badly indented).
            let near = known(at)
                .into_iter()
                .flatten()
                .map(|k| (distance(key, k), path(at, k)))
                .filter(|(d, k)| *d <= 2 && *d * 2 < k.len() - at.len())
                .min()
                .map(|(_, k)| k)
                .or_else(|| {
                    let mut real = KEYS
                        .iter()
                        .filter(|(_, keys)| keys.contains(&key))
                        .map(|(at, _)| path(at, key));
                    real.next().filter(|_| real.next().is_none())
                });
            let near = near.map_or(String::new(), |n| format!(" Did you mean {n}?"));
            out.push(format!(
                "{full} is not a key this hub reads, so it is ignored.{near}"
            ));
        }
    }
    out
}

/// How many letters to add, drop or change to turn one key into the other, capitals, hyphens
/// and underscores aside.
fn distance(a: &str, b: &str) -> usize {
    let plain = |s: &str| -> Vec<char> {
        s.chars()
            .filter(|c| !matches!(c, '_' | '-'))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let (a, b) = (plain(a), plain(b));
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = change.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

/// Load, parse and validate a config file, saying in the log which of its keys do nothing.
pub fn load_config(path: &Path) -> Result<Config, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        ConfigError::new(
            path.display().to_string(),
            format!("cannot read config file: {e}"),
        )
    })?;
    for said in ignored_keys(&text) {
        crate::log::warn_!("config: {said}");
    }
    parse_config(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
timezone: Africa/Cairo
zones: { home: Africa/Cairo, strip: [America/New_York] }
widgets: {}
"#;

    fn with(edit: impl Fn(&str) -> String) -> Result<Config, ConfigError> {
        parse_config(&edit(VALID))
    }

    #[test]
    fn accepts_a_well_formed_config() {
        let c = parse_config(VALID).unwrap();
        assert_eq!(c.timezone.0, Tz::Africa__Cairo);
        assert_eq!(c.zones.strip.len(), 1);
    }

    #[test]
    fn applies_defaults_for_optional_keys() {
        let c = parse_config("timezone: Africa/Cairo\nzones: {home: Africa/Cairo}\n").unwrap();
        assert!(c.zones.strip.is_empty());
        assert_eq!(c.widgets, Widgets::default());
    }

    #[test]
    fn bad_timezone_names_the_key() {
        let e =
            with(|s| s.replace("timezone: Africa/Cairo", "timezone: America/Atlanta")).unwrap_err();
        assert_eq!(e.key, "timezone");
        assert!(e.message.contains("valid IANA"), "{e}");
        assert!(e.to_string().starts_with("config error at timezone:"));
    }

    #[test]
    fn bad_strip_zone_names_the_indexed_key() {
        let e = with(|s| s.replace("[America/New_York]", "[Nope/Zone]")).unwrap_err();
        assert_eq!(e.key, "zones.strip[0]");
    }

    #[test]
    fn missing_required_key_is_named() {
        let e = parse_config("timezone: Africa/Cairo\n").unwrap_err();
        assert!(e.message.contains("zones"), "{e}");
    }

    #[test]
    fn an_ignored_key_is_said_with_its_path_and_the_nearest_real_one() {
        let said = |extra: &str| {
            ignored_keys(&format!(
                "timezone: Europe/London\nzones: {{home: Europe/London}}\n{extra}"
            ))
        };
        let none = said(
            "sources: {weather: true}\nwidgets:\n  weather: {latitude: 51.5, longitude: -0.1, \
             timezone: Europe/London, name: London}\n  homelab: {show: []}\n  host: {}\n",
        );
        assert!(none.is_empty(), "{none:?}");
        // Misspelled, with capitals or underscores of its own, and nothing like a real key.
        for (extra, key, near) in [
            (
                "widgets: {wether: {}}",
                "widgets.wether",
                Some("widgets.weather"),
            ),
            (
                "widgets: {events: {timezone: UTC, pastDays: 3, past_days: 4}}",
                "widgets.events.past_days",
                Some("widgets.events.pastDays"),
            ),
            (
                "widgets: {homelab: {gatusURL: 'http://x'}}",
                "widgets.homelab.gatusURL",
                Some("widgets.homelab.gatusUrl"),
            ),
            ("colour: blue", "colour", None),
            ("widgets: {host: {cpu: 1}}", "widgets.host.cpu", None),
            // Badly indented: a real key, one level out or in.
            (
                "widgets:\n  homelab:\n  gatusUrl: http://x\n",
                "widgets.gatusUrl",
                Some("widgets.homelab.gatusUrl"),
            ),
            ("homelab: {}", "homelab", Some("widgets.homelab")),
        ] {
            let got = said(extra);
            assert_eq!(got.len(), 1, "{extra}: {got:?}");
            assert!(
                got[0].starts_with(&format!("{key} is not a key this hub reads")),
                "{got:?}"
            );
            match near {
                Some(n) => assert!(got[0].ends_with(&format!("Did you mean {n}?")), "{got:?}"),
                None => assert!(!got[0].contains("mean"), "{got:?}"),
            }
        }
        // It starts all the same, and the old blocks older configs still have stay quiet.
        let old = "timezone: Europe/London\nzones: {home: Europe/London}\nmarkets: {a: 1}\n\
                   widgets: {markets: {b: 2}}\n";
        assert!(ignored_keys(old).is_empty());
        parse_config(old).unwrap();
        parse_config("timezone: Europe/London\nzones: {home: Europe/London}\ncolour: blue\n")
            .unwrap();
    }

    /// `KEYS` is written by hand: a config with everything in it, read and written again, must
    /// have exactly those keys.
    #[test]
    fn the_known_keys_are_the_ones_the_types_read() {
        let full = "timezone: UTC\nzones: {home: UTC, strip: [UTC]}\n\
            sources: {weather: true, prayer: true}\nwidgets:\n  \
            weather: {name: A, latitude: 1, longitude: 2, timezone: UTC}\n  \
            prayer: {city: A, country: B, timezone: UTC, method: 3}\n  \
            events: {timezone: UTC, pastDays: 3}\n  \
            homelab: {show: [a], gatusUrl: 'http://x'}\n  host: {}\n  \
            cluster: {prometheusUrl: 'http://x'}\n  \
            calendar: {url: 'http://x', homeZone: UTC, horizonDays: 3}\n  \
            calendars: {homeZone: UTC, horizonDays: 3, feeds: []}\n  \
            photos: {immich: {url: 'http://x', apiKeyEnv: A, albums: []}, folder: /x, cacheMb: 20}\n";
        // The types alone: the checks refuse both forms of the calendar at once.
        let c: Config = serde_yaml::from_str(full).unwrap();
        let doc = serde_yaml::to_value(&c).unwrap();
        for (at, keys) in KEYS {
            let mut v = &doc;
            for k in at.split('.').filter(|k| !k.is_empty()) {
                v = &v[k];
            }
            let mut got: Vec<&str> = v
                .as_mapping()
                .unwrap()
                .keys()
                .map(|k| k.as_str().unwrap())
                .collect();
            let mut want = keys.to_vec();
            got.sort_unstable();
            want.sort_unstable();
            assert_eq!(got, want, "{at}");
        }
        for own in ["sources", "widgets.calendars", "widgets.photos"] {
            assert!(
                !KEYS.iter().any(|(at, _)| *at == own),
                "{own} refuses a key itself"
            );
        }
    }

    #[test]
    fn widget_slices_fail_fast_with_dotted_keys() {
        let w = |extra: &str| parse_config(&format!("{VALID}\n{extra}")).unwrap_err().key;
        let base = VALID.replace("widgets: {}", "");
        let bad = |y: &str| {
            parse_config(&format!("{base}widgets:\n{y}"))
                .unwrap_err()
                .key
        };
        let _ = w;
        assert_eq!(
            bad("  weather: {latitude: 99, longitude: 31, timezone: Africa/Cairo}\n"),
            "widgets.weather.latitude"
        );
        assert_eq!(
            bad("  weather: {latitude: 30, longitude: 31, timezone: Nowhere/Land}\n"),
            "widgets.weather.timezone"
        );
        assert_eq!(
            bad("  prayer: {city: '', country: Egypt, timezone: Africa/Cairo, method: 5}\n"),
            "widgets.prayer.city"
        );
        assert_eq!(
            bad("  prayer: {city: Cairo, country: Egypt, timezone: Africa/Cairo, method: 0}\n"),
            "widgets.prayer.method"
        );
        assert_eq!(
            bad("  events: {timezone: America/New_York, pastDays: 99}\n"),
            "widgets.events.pastDays"
        );
        assert_eq!(
            bad("  homelab: {gatusUrl: 'not a url'}\n"),
            "widgets.homelab.gatusUrl"
        );
        assert_eq!(
            bad("  cluster: {prometheusUrl: 'prometheus:9090'}\n"),
            "widgets.cluster.prometheusUrl"
        );
        assert_eq!(
            bad("  cluster: {prometheusUrl: 'ftp://prometheus'}\n"),
            "widgets.cluster.prometheusUrl"
        );
        assert_eq!(
            bad("  cluster: {prometheusUrl: 'http://'}\n"),
            "widgets.cluster.prometheusUrl"
        );
        assert_eq!(
            bad("  calendar: {url: 'nope', homeZone: Africa/Cairo}\n"),
            "widgets.calendar.url"
        );
        assert_eq!(
            bad(
                "  calendar: {url: 'https://a.b/c.ics', homeZone: Africa/Cairo, horizonDays: 99}\n"
            ),
            "widgets.calendar.horizonDays"
        );
        assert_eq!(
            bad("  calendar: {url: 'https://a.b/c.ics', homeZone: Mars/Base}\n"),
            "widgets.calendar.homeZone"
        );
    }

    #[test]
    fn calendar_horizon_defaults_to_seven() {
        let base = VALID.replace("widgets: {}", "");
        let c = parse_config(&format!(
            "{base}widgets:\n  calendar: {{url: 'https://a.b/c.ics', homeZone: Africa/Cairo}}\n"
        ))
        .unwrap();
        assert_eq!(c.widgets.calendar.unwrap().horizon_days, 7);
    }

    #[test]
    fn empty_and_malformed_documents_are_named() {
        assert_eq!(parse_config("").unwrap_err().key, "(root)");
        assert_eq!(parse_config("a: [").unwrap_err().key, "(yaml)");
    }

    #[test]
    fn missing_file_names_the_path() {
        let e = load_config(Path::new("/nonexistent/vesper.yaml")).unwrap_err();
        assert_eq!(e.key, "/nonexistent/vesper.yaml");
        assert!(e.message.contains("cannot read"));
    }

    /// Two blocks older configs have and nothing reads: the market session and the markets list.
    /// They are passed over, whatever is in them, and never served.
    #[test]
    fn the_old_market_blocks_are_passed_over() {
        let c = parse_config(&VALID.replace(
            "widgets: {}",
            "markets: {session: {open: \"9am\"}}\nwidgets:\n  markets: {markets: [EGX30, SPX]}\n",
        ))
        .unwrap();
        assert_eq!(c, parse_config(VALID).unwrap());
        assert!(public_json(&c).get("markets").is_none());
    }

    #[test]
    fn keyless_sources_are_on_unless_switched_off_and_a_typo_is_named() {
        let c = parse_config(VALID).unwrap();
        assert_eq!(
            c.sources,
            SourcesCfg {
                weather: true,
                prayer: true
            }
        );
        let c = parse_config(&format!("{VALID}sources: {{prayer: false}}\n")).unwrap();
        assert_eq!(
            c.sources,
            SourcesCfg {
                weather: true,
                prayer: false
            }
        );
        let e = parse_config(&format!("{VALID}sources: {{wether: false}}\n")).unwrap_err();
        assert!(e.key.starts_with("sources"), "{e:?}");
        let e = parse_config(&format!("{VALID}sources: {{weather: no}}\n")).unwrap_err();
        assert_eq!(e.key, "sources.weather", "{e:?}");
    }

    /// The image's own config and the one the Compose and Kubernetes files mount: every key is
    /// read, and WORLD starts with cities beside home.
    #[test]
    fn the_shipped_configs_have_no_ignored_key_and_give_world_its_cities() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for f in ["config/dashboard.example.yaml", "deploy/dashboard.yaml"] {
            let text = std::fs::read_to_string(repo.join(f)).unwrap();
            assert_eq!(ignored_keys(&text), Vec::<String>::new(), "{f}");
            let l = crate::layout_from_config(&parse_config(&text).unwrap());
            assert_eq!(
                l.zones.strip,
                ["America/New_York", "Asia/Tokyo", "Australia/Sydney"],
                "{f}"
            );
            assert_eq!(l.home.unwrap().name, "London", "{f}");
        }
    }

    #[test]
    fn the_committed_example_config_loads() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/dashboard.example.yaml");
        let c = load_config(&p).unwrap();
        // Nobody's own: no cluster, no calendar.
        assert!(c.widgets.weather.is_some());
        assert!(c.widgets.cluster.is_none() && c.widgets.calendar.is_none());
        let text = std::fs::read_to_string(&p).unwrap();
        for own in ["Cairo", "EGX", "EGP", "192.168.", "svc.cluster.local"] {
            assert!(!text.contains(own), "the example names {own}");
        }
    }

    #[test]
    fn public_json_has_the_node_shape() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/dashboard.example.yaml");
        let j = public_json(&load_config(&p).unwrap());
        assert_eq!(j["timezone"], "Europe/London");
        assert_eq!(j["zones"]["strip"][0], "America/New_York");
        assert_eq!(
            j["sources"],
            serde_json::json!({"weather": true, "prayer": true})
        );
        assert_eq!(j["widgets"]["weather"]["latitude"], 51.5074);
        assert_eq!(j["widgets"]["homelab"]["show"], serde_json::json!([]));
        assert!(j["widgets"]["homelab"].get("gatusUrl").is_none());
    }

    #[test]
    fn the_one_feed_form_shows_its_origin_and_never_the_path_of_a_secret_link() {
        let c = parse_config_with(
            "timezone: Europe/London\nzones: {home: Europe/London, strip: []}\nwidgets:\n  calendar: {url: 'https://calendar.example.com:8443/ical/family/private-5f1e9c/basic.ics?x=1', homeZone: Europe/London}\n",
            &|_| None,
        )
        .unwrap();
        let j = public_json(&c);
        assert_eq!(
            j["widgets"]["calendar"]["url"],
            "https://calendar.example.com:8443/"
        );
        assert!(!j.to_string().contains("private-5f1e9c"), "{j}");
    }

    #[test]
    fn public_json_never_leaks_a_calendar_token() {
        let base = VALID.replace("widgets: {}", "");
        let c = parse_config(&format!(
            "{base}widgets:\n  calendar: {{url: 'https://u:p@cal.example.com/f.ics?token=sekrit#x', homeZone: Africa/Cairo}}\n"
        ))
        .unwrap();
        let j = public_json(&c).to_string();
        assert!(!j.contains("sekrit") && !j.contains("u:p"), "{j}");
        assert!(j.contains("https://cal.example.com/"), "{j}");
    }

    /// A config with `widgets.calendars` as given, read with `vars` as the environment.
    fn calendars(block: &str, vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let base = VALID.replace("widgets: {}", "");
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        parse_config_with(&format!("{base}widgets:\n{block}"), &move |name| {
            vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
        })
    }

    const FEEDS: &str = "  calendars:
    homeZone: Europe/London
    horizonDays: 10
    feeds:
      - {name: Family, url: 'https://calendar.example.com/family.ics'}
      - {name: School, urlEnv: SCHOOL_FEED_URL, colour: green}
      - {name: Work, url: 'https://calendar.example.com/work.ics?key=sekrit'}
";

    #[test]
    fn the_old_one_feed_form_still_reads_as_one_feed_named_by_its_host() {
        let base = VALID.replace("widgets: {}", "");
        let c = parse_config(&format!(
            "{base}widgets:\n  calendar: {{url: 'https://calendar.example.com/f.ics?token=x', homeZone: Africa/Cairo}}\n"
        ))
        .unwrap();
        let cals = c.widgets.calendars().unwrap();
        assert!(cals.single);
        assert_eq!((cals.home_zone, cals.horizon_days), (Tz::Africa__Cairo, 7));
        assert_eq!(
            cals.feeds,
            [Feed {
                name: "calendar.example.com".into(),
                url: "https://calendar.example.com/f.ics?token=x".into(),
                colour: MarkerColour::Blue,
            }]
        );
        assert!(parse_config(VALID).unwrap().widgets.calendars().is_none());
    }

    #[test]
    fn several_feeds_read_with_names_colours_and_a_url_from_the_environment() {
        let c = calendars(
            FEEDS,
            &[(
                "SCHOOL_FEED_URL",
                " https://calendar.example.com/school.ics?t=abc ",
            )],
        )
        .unwrap();
        let cals = c.widgets.calendars().unwrap();
        assert!(!cals.single);
        assert_eq!(
            (cals.home_zone, cals.horizon_days),
            (Tz::Europe__London, 10)
        );
        let got: Vec<(&str, &str, MarkerColour)> = cals
            .feeds
            .iter()
            .map(|f| (f.name.as_str(), f.url.as_str(), f.colour))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "Family",
                    "https://calendar.example.com/family.ics",
                    MarkerColour::Blue
                ),
                (
                    "School",
                    "https://calendar.example.com/school.ics?t=abc",
                    MarkerColour::Green
                ),
                // A feed with no colour takes the first one free: green is School's.
                (
                    "Work",
                    "https://calendar.example.com/work.ics?key=sekrit",
                    MarkerColour::Orange
                ),
            ]
        );
    }

    #[test]
    fn a_url_env_that_is_unset_or_wrong_fails_naming_the_key_never_the_value() {
        let e = calendars(FEEDS, &[]).unwrap_err();
        assert_eq!(e.key, "widgets.calendars.feeds[1].urlEnv");
        assert!(e.message.contains("SCHOOL_FEED_URL is not set"), "{e}");
        let e = calendars(FEEDS, &[("SCHOOL_FEED_URL", "  ")]).unwrap_err();
        assert_eq!(e.key, "widgets.calendars.feeds[1].urlEnv");
        let e = calendars(FEEDS, &[("SCHOOL_FEED_URL", "sekrit-token-value")]).unwrap_err();
        assert_eq!(e.key, "widgets.calendars.feeds[1].urlEnv");
        assert!(!e.to_string().contains("sekrit"), "{e}");
        let e = calendars(
            "  calendars: {homeZone: Europe/London, feeds: [{name: A, urlEnv: 'not a name'}]}\n",
            &[],
        )
        .unwrap_err();
        assert_eq!(e.key, "widgets.calendars.feeds[0].urlEnv");
    }

    #[test]
    fn each_feed_is_checked_by_its_own_key() {
        let one = |feed: &str| {
            calendars(
                &format!("  calendars: {{homeZone: Europe/London, feeds: [{{name: Family, url: 'https://calendar.example.com/a.ics'}}, {feed}]}}\n"),
                &[("X_URL", "https://calendar.example.com/x.ics")],
            )
            .unwrap_err()
            .key
        };
        let k = |s: &str| format!("widgets.calendars.feeds[1].{s}");
        assert_eq!(
            one("{name: '', url: 'https://calendar.example.com/b.ics'}"),
            k("name")
        );
        assert_eq!(
            one("{name: 'A name far too long for the screen', url: 'https://calendar.example.com/b.ics'}"),
            k("name")
        );
        assert_eq!(
            one("{name: family, url: 'https://calendar.example.com/b.ics'}"),
            k("name")
        );
        assert_eq!(one("{name: School}"), k("url"));
        assert_eq!(
            one("{name: School, url: 'https://calendar.example.com/b.ics', urlEnv: X_URL}"),
            k("url")
        );
        assert_eq!(
            one("{name: School, url: 'webcal://calendar.example.com/b.ics'}"),
            k("url")
        );
        assert_eq!(
            one("{name: School, url: 'https://calendar.example.com/b.ics', colour: '#00ff00'}"),
            k("colour")
        );
        assert_eq!(
            one("{name: School, url: 'https://calendar.example.com/b.ics', colour: teal2}"),
            k("colour")
        );
        assert!(
            one("{name: School, url: 'https://calendar.example.com/b.ics', color: blue}")
                .starts_with("widgets.calendars.feeds[1]")
        );
    }

    #[test]
    fn the_calendars_block_is_checked_as_a_whole() {
        let key = |block: &str| calendars(block, &[]).unwrap_err().key;
        assert_eq!(
            key("  calendars: {homeZone: Europe/London, feeds: []}\n"),
            "widgets.calendars.feeds"
        );
        let nine: Vec<String> = (0..9)
            .map(|i| format!("{{name: F{i}, url: 'https://calendar.example.com/{i}.ics'}}"))
            .collect();
        assert_eq!(
            key(&format!(
                "  calendars: {{homeZone: Europe/London, feeds: [{}]}}\n",
                nine.join(", ")
            )),
            "widgets.calendars.feeds"
        );
        assert_eq!(
            key("  calendars: {homeZone: Europe/London, horizonDays: 15, feeds: [{name: A, url: 'https://calendar.example.com/a.ics'}]}\n"),
            "widgets.calendars.horizonDays"
        );
        assert_eq!(
            key("  calendars: {homeZone: Mars/Base, feeds: [{name: A, url: 'https://calendar.example.com/a.ics'}]}\n"),
            "widgets.calendars.homeZone"
        );
        assert_eq!(
            key("  calendar: {url: 'https://calendar.example.com/a.ics', homeZone: Europe/London}\n  calendars: {homeZone: Europe/London, feeds: [{name: A, url: 'https://calendar.example.com/a.ics'}]}\n"),
            "widgets.calendars"
        );
    }

    #[test]
    fn public_json_never_carries_a_feed_url_or_what_an_env_holds() {
        let c = calendars(
            FEEDS,
            &[(
                "SCHOOL_FEED_URL",
                "https://calendar.example.com/private/abc123/basic.ics",
            )],
        )
        .unwrap();
        let j = public_json(&c);
        let s = j.to_string();
        for secret in [
            "family.ics",
            "work.ics",
            "sekrit",
            "abc123",
            "calendar.example.com",
        ] {
            assert!(!s.contains(secret), "{secret} in {s}");
        }
        let feeds = &j["widgets"]["calendars"]["feeds"];
        assert_eq!(feeds[0], serde_json::json!({"name": "Family"}));
        assert_eq!(
            feeds[1],
            serde_json::json!({"name": "School", "urlEnv": "SCHOOL_FEED_URL", "colour": "green"})
        );
    }

    #[test]
    fn a_valid_prometheus_url_loads_and_an_empty_cluster_section_is_allowed() {
        let base = VALID.replace("widgets: {}", "");
        let c = parse_config(&format!(
            "{base}widgets:\n  cluster: {{prometheusUrl: 'http://prom.monitoring.svc:9090'}}\n"
        ))
        .unwrap();
        assert_eq!(
            c.widgets.cluster.unwrap().prometheus_url.as_deref(),
            Some("http://prom.monitoring.svc:9090")
        );
        let c = parse_config(&format!("{base}widgets:\n  cluster: {{}}\n")).unwrap();
        assert_eq!(c.widgets.cluster.unwrap().prometheus_url, None);
    }

    #[test]
    fn public_json_shows_the_prometheus_url_without_userinfo_or_query() {
        let base = VALID.replace("widgets: {}", "");
        let c = parse_config(&format!(
            "{base}widgets:\n  cluster: {{prometheusUrl: 'https://u:pw@prom.example.com:9090/p?token=sekrit'}}\n"
        ))
        .unwrap();
        let j = public_json(&c);
        let s = j.to_string();
        assert!(!s.contains("sekrit") && !s.contains("u:pw"), "{s}");
        assert_eq!(
            j["widgets"]["cluster"]["prometheusUrl"],
            "https://prom.example.com:9090/p"
        );
    }

    /// A config with `widgets.photos` set to `block` (YAML flow), read with `vars` as the
    /// environment.
    fn photos(block: &str, vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let base = VALID.replace("widgets: {}", "");
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        parse_config_with(
            &format!("{base}widgets:\n  photos: {block}\n"),
            &move |name| vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()),
        )
    }

    const ALBUM: &str = "00000000-0000-4000-8000-000000000001";
    const KEY: &str = "test-key-not-a-real-one-0123456789";

    fn a_folder() -> String {
        let d = std::env::temp_dir().join(format!("vesper-photos-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.display().to_string()
    }

    #[test]
    fn photos_read_immich_and_a_folder_with_the_key_from_the_environment() {
        let dir = a_folder();
        let c = photos(
            &format!(
                "{{immich: {{url: 'https://immich.example.com/', apiKeyEnv: IMMICH_KEY, albums: ['{ALBUM}']}}, folder: '{dir}'}}"
            ),
            &[("IMMICH_KEY", KEY)],
        )
        .unwrap();
        let p = c.widgets.photos.as_ref().unwrap();
        let i = p.immich.as_ref().unwrap();
        assert_eq!(i.url, "https://immich.example.com");
        assert_eq!(i.api_key, KEY);
        assert_eq!(i.albums, [ALBUM]);
        assert_eq!(p.folder.as_deref(), Some(dir.as_str()));
        assert_eq!(p.cache_mb, 200, "the default cache");
        // Printing the config never prints the key.
        assert!(!format!("{c:?}").contains(KEY));
    }

    #[test]
    fn the_immich_key_never_reaches_the_public_config() {
        let c = photos(
            &format!(
                "{{immich: {{url: 'https://user:pw@immich.example.com/base?x=1', apiKeyEnv: IMMICH_KEY, albums: ['{ALBUM}']}}}}"
            ),
            &[("IMMICH_KEY", KEY)],
        );
        // An address with a query is refused outright.
        assert_eq!(c.unwrap_err().key, "widgets.photos.immich.url");
        let c = photos(
            &format!(
                "{{immich: {{url: 'https://user:pw@immich.example.com/base', apiKeyEnv: IMMICH_KEY, albums: ['{ALBUM}']}}}}"
            ),
            &[("IMMICH_KEY", KEY)],
        )
        .unwrap();
        let j = public_json(&c);
        let text = j.to_string();
        assert!(!text.contains(KEY), "{text}");
        assert!(!text.contains("pw@"), "{text}");
        let i = &j["widgets"]["photos"]["immich"];
        assert_eq!(i["url"], "https://immich.example.com/base");
        assert_eq!(i["apiKeyEnv"], "IMMICH_KEY");
        assert!(i.get("apiKey").is_none());
    }

    #[test]
    fn photos_fail_fast_naming_the_key() {
        let imm = |albums: &str, env: &str| {
            format!("{{immich: {{url: 'https://immich.example.com', apiKeyEnv: {env}, albums: {albums}}}}}")
        };
        let e = photos(&imm(&format!("['{ALBUM}']"), "IMMICH_KEY"), &[]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.immich.apiKeyEnv");
        assert!(e.message.contains("IMMICH_KEY is not set"), "{e:?}");
        let e = photos(
            &imm(&format!("['{ALBUM}']"), "IMMICH_KEY"),
            &[("IMMICH_KEY", "  ")],
        )
        .unwrap_err();
        assert_eq!(e.key, "widgets.photos.immich.apiKeyEnv", "empty is unset");
        let e = photos(&imm(&format!("['{ALBUM}']"), "'9BAD'"), &[]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.immich.apiKeyEnv");
        let e = photos(&imm("[]", "IMMICH_KEY"), &[("IMMICH_KEY", KEY)]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.immich.albums");
        let e = photos(&imm("['holiday']", "IMMICH_KEY"), &[("IMMICH_KEY", KEY)]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.immich.albums[0]");
        let e = photos("{}", &[]).unwrap_err();
        assert_eq!(e.key, "widgets.photos");
        let e = photos("{folder: /no/such/folder/for/vesper}", &[]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.folder");
        assert!(e.message.contains("does not exist"), "{e:?}");
        let e = photos("{folder: photos}", &[]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.folder", "relative");
        let e = photos(&format!("{{folder: '{}', cacheMb: 1}}", a_folder()), &[]).unwrap_err();
        assert_eq!(e.key, "widgets.photos.cacheMb");
        let e = photos(&format!("{{folder: '{}', videos: true}}", a_folder()), &[]).unwrap_err();
        assert!(e.key.starts_with("widgets.photos"), "{e:?}");
    }
}
