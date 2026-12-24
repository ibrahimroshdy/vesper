//! Build the widget list from a validated config. Deterministic order, same as
//! the Node server: the always-on set first (clock, host, markets, homelab,
//! events), then the configured network widgets (weather, prayer, calendar).
//! Calendar exists only when configured.

use super::{calendar, clock, cluster, events, homelab, host, markets, prayer, weather};
use crate::cache::{Clock, WidgetDef};
use crate::config::{Config, EventsCfg, Zone};
use crate::http::Http;
use std::sync::Arc;

pub fn build_widgets(cfg: &Config, http: Arc<dyn Http>, now: Clock) -> Vec<WidgetDef> {
    build_widgets_with(cfg, http, now, markets::Tickers::default())
}

/// The same, with the markets widget fetching `tickers` (today's boards unless a caller says
/// otherwise; the hub reads any other ticker a screen shows on its own, see `crate::data`).
pub fn build_widgets_with(
    cfg: &Config,
    http: Arc<dyn Http>,
    now: Clock,
    tickers: markets::Tickers,
) -> Vec<WidgetDef> {
    let mut defs = vec![
        clock::widget(clock::ClockConfig::from_config(cfg), now.clone()),
        host::widget(host::HostSources::default(), now.clone()),
        markets::widget_with(http.clone(), now.clone(), tickers),
        homelab::widget(
            cfg.widgets.homelab.clone().unwrap_or_default(),
            http.clone(),
            now.clone(),
        ),
        // Without an explicit slice, events measures "today" in the app's own zone, one week back.
        events::widget(
            cfg.widgets.events.clone().unwrap_or(EventsCfg {
                timezone: Zone(cfg.timezone.0),
                past_days: 7,
            }),
            now.clone(),
        ),
    ];
    // The default set's weather and prayer times, at the place the config names, unless the
    // config switched the source off.
    if let Some(w) = cfg.widgets.weather.as_ref().filter(|_| cfg.sources.weather) {
        defs.push(weather::widget(w.clone(), http.clone(), now.clone()));
    }
    if let Some(p) = cfg.widgets.prayer.as_ref().filter(|_| cfg.sources.prayer) {
        defs.push(prayer::widget(p.clone(), http.clone(), now.clone()));
    }
    // One widget for every feed, from `widgets.calendars` or the old `widgets.calendar`.
    if let Some(c) = cfg.widgets.calendars() {
        defs.push(calendar::widget(c, http.clone(), now.clone()));
    }
    if let Some(def) = cfg
        .widgets
        .cluster
        .clone()
        .and_then(|c| cluster::widget(c, http, now))
    {
        defs.push(def);
    }
    defs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::system_clock;
    use crate::config::parse_config;
    use crate::http::fake::FakeHttp;

    fn ids(extra: &str) -> Vec<String> {
        let cfg = parse_config(&format!(
            "timezone: Africa/Cairo\nzones: {{home: Africa/Cairo}}\n{extra}"
        ))
        .unwrap();
        build_widgets(&cfg, Arc::new(FakeHttp::status(500)), system_clock())
            .into_iter()
            .map(|d| d.id)
            .collect()
    }

    /// The whole pipeline against recorded upstream responses: every widget the
    /// server serves must parse into the kiosk's typed `WidgetSet`.
    #[tokio::test]
    async fn every_served_widget_parses_into_the_kiosk_widget_set() {
        let cfg = parse_config(
            "timezone: Africa/Cairo\nzones: {home: Africa/Cairo, strip: [America/New_York]}\n\
widgets:\n  weather: {latitude: 30.0444, longitude: 31.2357, timezone: Africa/Cairo}\n  \
prayer: {city: Cairo, country: Egypt, timezone: Africa/Cairo, method: 5}\n  \
homelab: {gatusUrl: 'http://gatus:8080'}\n  \
calendar: {url: 'https://cal.example.com/f.ics', homeZone: Africa/Cairo}\n",
        )
        .unwrap();
        let http = FakeHttp::new(|url| {
            let body = if url.contains("open-meteo") {
                include_str!("../../fixtures/open-meteo-v2.json")
            } else if url.contains("aladhan") {
                include_str!("../../fixtures/aladhan-cairo.json")
            } else if url.contains("finance.yahoo") {
                r#"{"chart":{"result":[{"meta":{"currency":"USD","regularMarketPrice":110.0,"chartPreviousClose":100.0,"regularMarketTime":1000}}],"error":null}}"#
            } else if url.contains("/api/v1/endpoints/statuses") {
                include_str!("../../fixtures/gatus-statuses.json")
            } else {
                include_str!("../../fixtures/sample.ics")
            };
            Ok(crate::http::HttpResponse {
                status: 200,
                body: body.to_owned(),
            })
        });
        let reg = crate::cache::Registry::new(build_widgets(&cfg, Arc::new(http), system_clock()));
        for id in reg.ids() {
            reg.refresh(&id).await;
        }
        let json = serde_json::to_value(reg.snapshot()).unwrap();
        let set = vesper_types::WidgetSet::from_json(&json);
        assert!(
            set.clock.is_some()
                && set.host.is_some()
                && set.weather.is_some()
                && set.prayer.is_some()
        );
        assert!(
            set.events.is_some()
                && set.markets.is_some()
                && set.homelab.is_some()
                && set.calendar.is_some()
        );
        assert_eq!(set.weather.unwrap().payload.hourly.unwrap().len(), 24);
        assert_eq!(set.homelab.unwrap().payload.checks.len(), 5);
    }

    #[test]
    fn cluster_exists_only_with_a_prometheus_url_and_comes_last() {
        assert_eq!(
            ids("widgets:\n  cluster: {}\n"),
            ["clock", "host", "markets", "homelab", "events"]
        );
        let all = ids("widgets:\n  cluster: {prometheusUrl: 'http://prom:9090'}\n  weather: {latitude: 30, longitude: 31, timezone: Africa/Cairo}\n");
        assert_eq!(
            all,
            ["clock", "host", "markets", "homelab", "events", "weather", "cluster"]
        );
    }

    #[test]
    fn a_bare_config_builds_only_the_offline_set() {
        assert_eq!(ids(""), ["clock", "host", "markets", "homelab", "events"]);
    }

    #[test]
    fn network_widgets_exist_only_when_configured_in_a_fixed_order() {
        let all = ids(
            "widgets:\n  calendar: {url: 'https://a.b/c.ics', homeZone: Africa/Cairo}\n  prayer: {city: Cairo, country: Egypt, timezone: Africa/Cairo, method: 5}\n  weather: {latitude: 30, longitude: 31, timezone: Africa/Cairo}\n",
        );
        assert_eq!(
            all,
            ["clock", "host", "markets", "homelab", "events", "weather", "prayer", "calendar"]
        );
        assert_eq!(
            ids("widgets:\n  weather: {latitude: 30, longitude: 31, timezone: Africa/Cairo}\n")
                .len(),
            6
        );
    }
}
