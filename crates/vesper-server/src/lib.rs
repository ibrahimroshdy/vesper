//! The Vesper widget API server (v2, Rust). Same routes and JSON as the Node
//! server it replaces, so either side can be swapped independently:
//!
//! * `GET /api/v1/health`, `/api/v1/health/ready`
//! * `GET /api/v1/widgets`, `/api/v1/widgets/{id}`
//! * `GET /api/v1/config`
//! * `GET /install`, `/kiosk/vesper[?arch=]`, `/kiosk/vesper.sha256[?arch=]` (see [`install`])
//! * with `DATA_DIR` set, the hub: sign-in, screens, layouts, history (see [`hub_routes`]), and
//!   the browser screen's page at `/display` (see [`display_page`])
//!
//! No static serving: the caller merges extra routes (`/frame.png`, …) into
//! [`router`]. Every upstream is read server-side, on its own schedule, with
//! stale-on-error caching (see [`cache`]).

pub mod auth;
pub mod backup;
pub mod cache;
pub mod caldav;
pub mod catalog;
pub mod config;
pub mod data;
pub mod display_page;
mod events_data;
pub mod http;
pub mod hub_routes;
pub mod ics;
pub mod install;
pub mod keys;
mod log;
pub mod photos;
pub mod render;
pub mod routes;
pub mod rrule;
pub mod search;
pub mod secret;
pub mod session;
pub mod store;
pub mod widgets;

pub use cache::{Registry, WidgetDef};
pub use config::{load_config, Config, ConfigError};
pub use routes::{router, AppState};

use std::sync::Arc;

/// Spawn one background task per widget on its own refresh interval. Call once,
/// inside a tokio runtime, before serving. With the hub on, also keep reading what every
/// claimed screen's layout needs beyond the default set (now, then every ten minutes).
pub async fn start_refreshers(state: &AppState) {
    state.registry.start();
    if let Some(p) = state.hub.as_ref().and_then(|h| h.photos.as_ref()) {
        p.start();
    }
    if let Some(c) = state.calendars() {
        c.start();
    }
    if state.hub.is_some() {
        let s = state.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(data::KEEP_ALIVE);
            loop {
                every.tick().await;
                if let Err(e) = hub_routes::sync_data(&s).await {
                    log::warn_!("hub: cannot list the screens' layouts: {}", e.body);
                }
            }
        });
    }
}

/// The layout a fresh hub starts with (its Living room and its built-in template): neutral
/// (`vesper_core::widgets::fresh_layout`), at the config's place, with the strip of cities the
/// config names (none unless it names some).
pub fn layout_from_config(cfg: &Config) -> vesper_types::Layout {
    let mut l = vesper_core::widgets::fresh_layout(home_from_config(cfg), cfg.zones.home.0.name());
    l.zones.strip = cfg
        .zones
        .strip
        .iter()
        .map(|z| z.0.name().to_owned())
        .collect();
    l
}

/// The config's place, for a new hub's first layout: the weather's coordinates and zone when the
/// config has them, else the city of the home zone when the screen knows it, else none (the
/// panel then asks for the layout's place). Named as the weather block says, else by the prayer
/// block's city when it is for the same zone, else by the zone's city; the country is the zone's.
pub fn home_from_config(cfg: &Config) -> Option<vesper_types::Place> {
    let (lat, lon, zone) = match &cfg.widgets.weather {
        Some(w) => (w.latitude, w.longitude, w.timezone.0.name()),
        None => {
            let z = cfg.zones.home.0.name();
            let p = vesper_core::geo::place_for_zone(z)?;
            (p.lat, p.lon, z)
        }
    };
    let own = cfg.widgets.weather.as_ref().and_then(|w| w.name.as_ref());
    let city = cfg
        .widgets
        .prayer
        .as_ref()
        .filter(|p| p.timezone.0.name() == zone && !p.city.trim().is_empty())
        .map(|p| &p.city);
    let name = own
        .or(city)
        .map(|n| n.trim().to_owned())
        .unwrap_or_else(|| title(&vesper_core::geo::label_for_zone(zone)));
    let code = vesper_core::calendar::zone_country(zone);
    let country = code
        .and_then(vesper_core::calendar::country_name)
        .map(String::from)
        .or_else(|| cfg.widgets.prayer.as_ref().map(|p| p.country.clone()))
        .unwrap_or_default();
    let place = vesper_types::Place {
        name,
        country,
        admin: None,
        lat,
        lon,
        zone: zone.to_owned(),
        country_code: code.map(String::from),
    };
    place.check().is_ok().then_some(place)
}

/// "LOS ANGELES" as "Los Angeles".
fn title(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f
                    .to_uppercase()
                    .chain(c.flat_map(char::to_lowercase))
                    .collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// The hub, when `DATA_DIR` is set: reads `VESPER_PASSWORD_HASH` (refusing to start on one that is
/// not an argon2 PHC string), `VESPER_COOKIE_SECURE=1`, `VESPER_TRUSTED_PROXIES` (refusing
/// one that is not a list of addresses or ranges), `VESPER_PANEL_URL` (refusing one that is not
/// an http or https address; unset, `VESPER_HUB_URL` stands in) and `VESPER_MESSAGE_TOKEN`
/// (refusing one shorter than 32 characters, without repeating it), then opens (creating both) `$DATA_DIR/vesper.db` and seeds
/// an empty database from the config (its Living room and its built-in template:
/// `layout_from_config`). `None` without `DATA_DIR`: the server
/// then behaves exactly as before the hub existed.
pub fn hub_from_env(cfg: &Config) -> anyhow::Result<Option<hub_routes::Hub>> {
    let Some(dir) = std::env::var_os("DATA_DIR").filter(|d| !d.is_empty()) else {
        if cfg.widgets.photos.is_some() {
            anyhow::bail!(
                "widgets.photos: photos need the hub; set DATA_DIR (the prepared pictures are kept there)"
            );
        }
        return Ok(None);
    };
    let dir = std::path::PathBuf::from(dir);
    // Every variable is checked before the database is made, so a failed first start leaves
    // nothing behind.
    let hash = std::env::var("VESPER_PASSWORD_HASH")
        .ok()
        .filter(|h| !h.trim().is_empty());
    if let Some(h) = &hash {
        auth::check_hash(h.trim()).map_err(|e| anyhow::anyhow!(e))?;
    } else {
        log::info!(
            "hub: VESPER_PASSWORD_HASH is not set; the password is the one chosen in the panel"
        );
    }
    let secure = std::env::var("VESPER_COOKIE_SECURE").is_ok_and(|v| v == "1");
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let panel_url = hub_routes::panel_url_from(
        &env("VESPER_PANEL_URL"),
        &install::hub_url_from(|k| std::env::var(k).ok()).unwrap_or_default(),
        secure,
    )
    .map_err(|e| anyhow::anyhow!(e))?;
    match &panel_url {
        Some(u) => log::info!("hub: claim cards send the owner to {u}"),
        None => log::info!("hub: VESPER_PANEL_URL is not set; claim cards show the code alone"),
    }
    let proxies =
        auth::parse_trusted_proxies(&std::env::var("VESPER_TRUSTED_PROXIES").unwrap_or_default())
            .map_err(|e| anyhow::anyhow!(e))?;
    if !proxies.is_empty() {
        log::info!(
            "hub: X-Forwarded-For believed from {}",
            proxies
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    // The message token: refused at start when too short; never logged, only whether it is on.
    let message_token =
        hub_routes::parse_message_token(&std::env::var("VESPER_MESSAGE_TOKEN").unwrap_or_default())
            .map_err(|e| anyhow::anyhow!(e))?;
    log::info!(
        "hub: {}",
        if message_token.is_some() {
            "VESPER_MESSAGE_TOKEN is set; automations may send messages with it"
        } else {
            "VESPER_MESSAGE_TOKEN is not set; messages come from the panel only"
        }
    );
    // The key that seals the panel's calendar links and passwords (D49): a bad VESPER_SECRET_KEY
    // stops the start, naming the variable, never the value.
    // (`var_os`: a value that is not even text is refused too, not taken for unset.)
    let key = std::env::var_os("VESPER_SECRET_KEY").map(|v| v.to_string_lossy().into_owned());
    let secrets = secret::Secrets::load(key.as_deref(), &dir).map_err(|e| anyhow::anyhow!(e))?;
    log::info!("hub: calendar secrets: {}", secrets.describe());
    std::fs::create_dir_all(&dir)
        .map_err(|e| anyhow::anyhow!("DATA_DIR {}: cannot create it: {e}", dir.display()))?;
    let store = store::Store::open(&dir.join("vesper.db"))
        .map_err(|e| anyhow::anyhow!("DATA_DIR {}: {e}", dir.display()))?;
    let first = layout_from_config(cfg);
    if store.seed_with(&first, &first)? {
        log::info!(
            "hub: new database in {}, seeded from the config",
            dir.display()
        );
    }
    // Photos: the prepared pictures under DATA_DIR/photos; the sources are listed once the
    // refreshers start.
    let photos = match &cfg.widgets.photos {
        Some(p) => {
            let photos =
                photos::Photos::new(p, &dir.join("photos"), real_http(), cache::system_clock())
                    .map_err(|e| {
                        anyhow::anyhow!("widgets.photos: cannot keep pictures in DATA_DIR: {e}")
                    })?;
            log::info!(
                "hub: photos from {}, {} MB of prepared pictures at most",
                match (p.immich.is_some(), p.folder.is_some()) {
                    (true, true) => "Immich and a folder",
                    (true, false) => "Immich",
                    _ => "a folder",
                },
                p.cache_mb
            );
            Some(Arc::new(photos))
        }
        None => None,
    };
    // Calendars: the config's feeds and the panel's, read here so a change in the panel needs
    // no restart (W34).
    let calendars = widgets::calendar::Live::new(
        hub_calendars(cfg),
        Some(widgets::calendar::Panel {
            store: store.clone(),
            secrets,
        }),
        real_http(),
        cache::system_clock(),
    );
    // The `vesper` command beside the hub (`docker exec`) signs in with this.
    let local_key = hub_routes::agents::write_local_key(&dir)
        .map_err(|e| {
            log::warn_!(
                "hub: local-key cannot be written, so the vesper command here needs a key: {e}"
            )
        })
        .ok();
    let hub = hub_routes::Hub::new(store);
    let hub = match &local_key {
        Some(k) => hub.with_local_key(k),
        None => hub,
    };
    Ok(Some(
        hub.with_calendars(Some(Arc::new(calendars)))
            .with_photos(photos)
            .with_password_hash(hash.map(|h| h.trim().to_owned()))
            .with_cookie_secure(secure)
            .with_trusted_proxies(proxies)
            .with_panel_url(panel_url)
            .with_message_token(message_token),
    ))
}

/// The calendars the hub reads beside the panel's: the config's block, or, with none, no feed
/// and the config's own zone over the next 7 days (D48).
pub fn hub_calendars(cfg: &Config) -> config::Calendars {
    cfg.widgets
        .calendars()
        .unwrap_or_else(|| config::Calendars {
            home_zone: cfg.timezone.0,
            horizon_days: 7,
            feeds: Vec::new(),
            single: false,
        })
}

pub(crate) fn real_http() -> Arc<dyn http::Http> {
    Arc::new(http::ReqwestHttp::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse_config;

    const BASE: &str = "timezone: Europe/Lisbon\nzones: {home: Europe/Lisbon}\n";

    /// A newly seeded hub starts at the config's place, with nobody's own defaults
    /// (`fresh_layout`): no strip, the sun's rhythm, MARKETS and MONEY off.
    #[test]
    fn a_new_hub_seeds_its_first_layout_at_the_configured_place() {
        let cfg = parse_config(&format!(
            "{BASE}widgets:\n  weather: {{latitude: 38.7223, longitude: -9.1393, timezone: Europe/Lisbon}}\n"
        ))
        .unwrap();
        let l = layout_from_config(&cfg);
        let home = l.home.clone().expect("a place");
        assert_eq!(
            (
                home.name.as_str(),
                home.country.as_str(),
                home.zone.as_str()
            ),
            ("Lisbon", "Portugal", "Europe/Lisbon")
        );
        assert_eq!((home.lat, home.lon), (38.7223, -9.1393));
        assert_eq!(home.country_code.as_deref(), Some("PT"));
        assert!(l.zones.strip.is_empty());
        assert_eq!(l.calendar.rhythm, vesper_types::Rhythm::Sun);
        assert!(!l.slot("markets").unwrap().enabled && !l.slot("money").unwrap().enabled);
        vesper_core::widgets::validate(&l).unwrap();
        // The prayer block's city names the place.
        let cfg = parse_config(&format!(
            "{BASE}widgets:\n  weather: {{latitude: 38.7223, longitude: -9.1393, timezone: Europe/Lisbon}}\n  prayer: {{city: Lisboa, country: Portugal, timezone: Europe/Lisbon, method: 3}}\n"
        ))
        .unwrap();
        assert_eq!(layout_from_config(&cfg).home.unwrap().name, "Lisboa");
        // The weather's own name comes before both: Austin is in Chicago's zone.
        let cfg = parse_config(
            "timezone: America/Chicago\nzones: {home: America/Chicago}\nwidgets:\n  \
             weather: {name: ' Austin ', latitude: 30.2672, longitude: -97.7431, timezone: America/Chicago}\n  \
             prayer: {city: Houston, country: United States, timezone: America/Chicago, method: 2}\n",
        )
        .unwrap();
        let home = layout_from_config(&cfg).home.unwrap();
        assert_eq!(
            (home.name.as_str(), home.zone.as_str()),
            ("Austin", "America/Chicago")
        );
        // A strip the config names is kept: it is the owner's own.
        let cfg = parse_config(&BASE.replace(
            "{home: Europe/Lisbon}",
            "{home: Europe/London, strip: [Asia/Tokyo]}",
        ))
        .unwrap();
        let l = layout_from_config(&cfg);
        assert_eq!(l.zones.strip, ["Asia/Tokyo"]);
        // No coordinates: the city of the home zone when the screen knows it.
        let home = l.home.unwrap();
        assert_eq!(
            (home.name.as_str(), home.zone.as_str()),
            ("London", "Europe/London")
        );
        // Every zone's city is known; one with none (UTC) is no place, and the panel asks for one.
        let mut cfg = parse_config(BASE).unwrap();
        cfg.zones.home = crate::config::Zone(chrono_tz::Europe::Madrid);
        let home = layout_from_config(&cfg).home.unwrap();
        assert_eq!(
            (home.name.as_str(), home.country_code.as_deref()),
            ("Madrid", Some("ES"))
        );
        cfg.zones.home = crate::config::Zone(chrono_tz::UTC);
        let l = layout_from_config(&cfg);
        assert_eq!((l.home, l.zones.home.as_str()), (None, "UTC"));
    }
}
