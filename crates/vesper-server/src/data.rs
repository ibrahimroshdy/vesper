//! Data per screen (plan C5): one cached read per [`DataKey`], shared by every screen that needs it.
//!
//! The default set is the registry the server always had: the config's weather and prayer
//! times, today's boards, the homelab, the calendar. A caller with no screen key (the Pi's legacy
//! path) reads exactly that, and so does a screen whose layout needs nothing else. What a layout
//! needs beyond it (weather and prayer times at its own place, weather in other units, tickers
//! off today's boards) is read here: once per key however many screens want it, on the key's own
//! schedule, with the same stale-on-error rules as every widget (it is a one-widget
//! [`Registry`]), and dropped after an hour nobody asked for it. A screen's data is the default set
//! with its own keys in place of the defaults, so a screen at home in London never draws Cairo's
//! weather under its own name.
//!
//! Which keys a layout needs comes from vesper-core (`widgets::needs`: every enabled page's
//! widgets, with their options); [`needs`] maps those onto what a screen's `WidgetSet` can carry.

use crate::cache::{next_in, ok_widget, Clock, Registry, WidgetDef};
use crate::config::Config;
use crate::http::Http;
use crate::widgets::{holidays, markets, prayer, weather};
use chrono_tz::Tz;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use vesper_core::widgets as registry;
use vesper_types::{DataKey, Layout, Spot, Units, WidgetData};

/// A key nobody asked for in this long is dropped (its reads stop).
pub const UNUSED: Duration = Duration::from_secs(3600);
/// How often the hub tells the keyed reads which keys its claimed screens need, so a screen that
/// is switched off for a while still has fresh data when it comes back.
pub const KEEP_ALIVE: Duration = Duration::from_secs(600);
/// How often an idle key checks whether it is still wanted.
const CHECK_EVERY: Duration = Duration::from_secs(60);
/// How long a request waits for a new key's first read before answering without it.
const FIRST_READ_WAIT: Duration = Duration::from_secs(8);

/// What the hub reads with, and which sources its config switched on. The layout picks the
/// place; the config decides whether there is weather or prayer at all (both are keyless, so
/// they are on unless `sources` switches them off) and which place the default set reads.
#[derive(Clone)]
pub struct Sources {
    pub http: Arc<dyn Http>,
    pub now: Clock,
    /// Weather is read at all (`sources.weather`).
    pub weather_on: bool,
    /// Prayer times are read at all (`sources.prayer`).
    pub prayer_on: bool,
    /// The configured weather's place and zone (the default set's); `None`: no configured place.
    pub weather: Option<(Spot, Tz)>,
    /// The configured prayer times' zone (the default set's, by city); `None`: none configured.
    pub prayer: Option<Tz>,
    /// The configured prayer times' method (what the default set asks for, by city).
    pub prayer_method: u32,
}

impl Sources {
    pub fn from_config(cfg: &Config, http: Arc<dyn Http>, now: Clock) -> Self {
        let on = cfg.sources;
        Self {
            http,
            now,
            weather_on: on.weather,
            prayer_on: on.prayer,
            weather: cfg
                .widgets
                .weather
                .as_ref()
                .filter(|_| on.weather)
                .map(|w| (Spot::new(w.latitude, w.longitude), w.timezone.0)),
            prayer: cfg
                .widgets
                .prayer
                .as_ref()
                .filter(|_| on.prayer)
                .map(|p| p.timezone.0),
            prayer_method: cfg.widgets.prayer.as_ref().map(|p| p.method).unwrap_or(5),
        }
    }

    /// Whether the default set already reads `key`: the configured weather in the default units,
    /// and every symbol on today's boards. Prayer times by coordinates are never the default (the
    /// configured ones are asked for by city), nor are holidays (a layout names its countries).
    /// Every kind is listed: one taken for a default that nothing reads would never be read.
    pub fn is_default(&self, key: &DataKey) -> bool {
        match key {
            DataKey::Weather { at, units } => {
                *units == Units::default() && self.weather.is_some_and(|(s, _)| s == *at)
            }
            DataKey::Quote { symbol } => markets::on_board(symbol),
            DataKey::Prayer { .. } => false,
            // Each layout's own: the config names no country and no holidays.
            DataKey::Holidays { .. } | DataKey::IslamicHolidays => false,
            DataKey::Calendar
            | DataKey::Events
            | DataKey::Checks
            | DataKey::Cluster
            | DataKey::Host => true,
        }
    }
}

/// A key, and the zone its place keeps: prayer times are asked for by the date there and the
/// forecast is told in its hours. One spot has one zone, so the zone is not part of the key.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub key: DataKey,
    pub zone: Option<Tz>,
}

impl Want {
    fn new(key: DataKey, zone: Option<Tz>) -> Self {
        Self { key, zone }
    }
}

/// What `layout` reads beyond the always-on sources, from vesper-core's `widgets::needs` (every
/// enabled page's widgets, with their options), mapped onto what a screen's data holds: one
/// weather and one set of prayer times, at the layout's place, and any number of quotes.
///
/// - The place is the layout's `home`; without one, the city of its home zone; with neither (a
///   zone of UTC) there is no weather and there are no prayer times. The hub's configured place
///   reads the default set: weather in the default units at the configured coordinates, and
///   prayer times by the configured city.
/// - Weather comes in the layout's units when a widget there asks for them, else in the units
///   the first one asks for.
/// - No weather or prayer widget has a place of its own (decisions W1): the place is set once,
///   on the layout, and `widgets::validate` refuses a widget that brings one.
/// - Sources the hub's config switches off (`sources`) are never read, whatever the layout asks.
pub fn needs(layout: &Layout, src: &Sources) -> Vec<Want> {
    let keys = registry::needs(layout);
    let core_home = registry::home_spot(layout);
    // The layout's place and zone.
    let place: Option<(Spot, Tz)> = core_home.and_then(|at| {
        let zone = layout.home.as_ref().map_or(&layout.zones.home, |p| &p.zone);
        Some((at, zone.parse().ok()?))
    });
    let own = |configured: Tz| match place {
        Some((at, zone)) if !(layout.home.is_none() && zone == configured) => Some((at, zone)),
        _ => None,
    };
    let mut out = Vec::new();
    let units: Vec<Units> = keys
        .iter()
        .filter_map(|k| match k {
            DataKey::Weather { at, units } if Some(*at) == core_home => Some(*units),
            _ => None,
        })
        .collect();
    if let (true, Some(first)) = (src.weather_on, units.first()) {
        let units = if units.contains(&layout.units) {
            layout.units
        } else {
            *first
        };
        let at = match src.weather {
            Some((spot, zone)) => Some(own(zone).unwrap_or((spot, zone))),
            None => place,
        };
        if let Some((at, zone)) = at {
            out.push(Want::new(DataKey::Weather { at, units }, Some(zone)));
        }
    }
    let prayer = keys.iter().find_map(|k| match k {
        DataKey::Prayer {
            at,
            method,
            school,
            latitude,
        } if Some(*at) == core_home => Some((*at, *method, *school, *latitude)),
        _ => None,
    });
    if let (true, Some((home, method, school, latitude))) = (src.prayer_on, prayer) {
        let key = |at| DataKey::Prayer {
            at,
            method,
            school,
            latitude,
        };
        match src.prayer {
            Some(configured) => match own(configured) {
                Some((at, zone)) => out.push(Want::new(key(at), Some(zone))),
                // The configured place with other settings (a method, school or high-latitude
                // rule of the layout's own): read by coordinates there.
                None if (method, school, latitude) != (src.prayer_method, 0, 0) => {
                    out.push(Want::new(key(home), Some(configured)));
                }
                None => {}
            },
            // No configured city: always by coordinates, at the layout's place.
            None => {
                if let Some((at, zone)) = place {
                    out.push(Want::new(key(at), Some(zone)));
                }
            }
        }
    }
    out.extend(
        keys.iter()
            .filter(|k| matches!(k, DataKey::Holidays { .. } | DataKey::IslamicHolidays))
            .cloned()
            .map(|k| Want::new(k, None)),
    );
    out.extend(
        keys.into_iter()
            .filter(|k| matches!(k, DataKey::Quote { .. }))
            .map(|k| Want::new(k, None)),
    );
    out
}

struct Entry {
    reg: Arc<Registry>,
    id: String,
    used: Mutex<Instant>,
    primed: watch::Sender<bool>,
}

/// The reads beyond the default set, one per key.
pub struct Keyed {
    src: Sources,
    entries: Mutex<HashMap<DataKey, Arc<Entry>>>,
}

impl Keyed {
    pub fn new(src: Sources) -> Arc<Self> {
        Arc::new(Self {
            src,
            entries: Mutex::new(HashMap::new()),
        })
    }

    /// The keys read now.
    pub fn keys(&self) -> Vec<DataKey> {
        let mut k: Vec<DataKey> = self.entries.lock().unwrap().keys().cloned().collect();
        k.sort();
        k
    }

    /// The last read of `key`, if it is read here.
    pub fn current(&self, key: &DataKey) -> Option<WidgetData<Value>> {
        let e = self.entries.lock().unwrap().get(key).cloned()?;
        e.reg.one(&e.id)
    }

    /// Mark `wants` as used now, and start reading the ones not read yet (each starts with a
    /// read straight away). Keys the default set reads are skipped. Call inside the runtime.
    pub fn want(self: &Arc<Self>, wants: &[Want]) -> Vec<watch::Receiver<bool>> {
        let now = Instant::now();
        let mut map = self.entries.lock().unwrap();
        let mut out = Vec::new();
        for w in wants {
            if self.src.is_default(&w.key) {
                continue;
            }
            if let Some(e) = map.get(&w.key) {
                *e.used.lock().unwrap() = now;
                out.push(e.primed.subscribe());
                continue;
            }
            let Some(def) = self.def_for(w) else {
                continue;
            };
            let (refresh, day) = (def.refresh, def.day);
            let (tx, rx) = watch::channel(false);
            let e = Arc::new(Entry {
                id: def.id.clone(),
                reg: Registry::with_clock(vec![def], self.src.now.clone()),
                used: Mutex::new(now),
                primed: tx,
            });
            map.insert(w.key.clone(), e.clone());
            self.spawn(w.key.clone(), e, refresh, day);
            out.push(rx);
        }
        out
    }

    /// [`Keyed::want`], then wait (bounded) for every first read, so a screen or a picture asking
    /// for a new place does not get "not read yet".
    pub async fn ensure(self: &Arc<Self>, wants: &[Want]) {
        let rxs = self.want(wants);
        let _ = tokio::time::timeout(FIRST_READ_WAIT, async {
            for mut rx in rxs {
                let _ = rx.wait_for(|primed| *primed).await;
            }
        })
        .await;
    }

    fn spawn(self: &Arc<Self>, key: DataKey, e: Arc<Entry>, refresh: Duration, day: Option<Tz>) {
        let me = Arc::clone(self);
        // Never a busy loop, whatever a def says.
        let refresh = refresh.max(Duration::from_secs(1));
        tokio::spawn(async move {
            let mut failures = 0u32;
            loop {
                let ok = e.reg.refresh(&e.id).await.is_some_and(|w| w.ok);
                e.primed.send_replace(true);
                failures = if ok { 0 } else { failures.saturating_add(1) };
                let due = Instant::now() + next_in(refresh, day, failures, (me.src.now)());
                loop {
                    let now = Instant::now();
                    let used = *e.used.lock().unwrap();
                    if now.duration_since(used) >= UNUSED {
                        let mut map = me.entries.lock().unwrap();
                        if map.get(&key).is_some_and(|x| Arc::ptr_eq(x, &e)) {
                            map.remove(&key);
                        }
                        return;
                    }
                    if now >= due {
                        break;
                    }
                    tokio::time::sleep((due - now).min(CHECK_EVERY)).await;
                }
            }
        });
    }

    /// How to read a key this module reads; `None` for the ones only the default set has.
    fn def_for(&self, w: &Want) -> Option<WidgetDef> {
        let (http, now) = (self.src.http.clone(), self.src.now.clone());
        match &w.key {
            DataKey::Weather { at, units } => {
                let zone = w.zone?;
                let url = weather::forecast_url_at(at.lat(), at.lon(), zone.name(), *units);
                // Ten minutes, as the configured widget.
                Some(WidgetDef::new(
                    "weather",
                    "Open-Meteo",
                    Duration::from_secs(600),
                    move || {
                        let (http, url, now) = (http.clone(), url.clone(), now.clone());
                        async move { weather::fetch(&*http, &url, &now).await }
                    },
                ))
            }
            DataKey::Prayer {
                at,
                method,
                school,
                latitude,
            } => {
                let (zone, at, settings) = (w.zone?, *at, (*method, *school, *latitude));
                let hour = Duration::from_secs(3600);
                let def = WidgetDef::new("prayer", "Aladhan", hour, move || {
                    let (http, now) = (http.clone(), now.clone());
                    async move {
                        let t = now();
                        let url = prayer::timings_at_url(
                            at.lat(),
                            at.lon(),
                            settings,
                            zone.name(),
                            &prayer::zoned_date(t, zone),
                        );
                        prayer::fetch(&*http, &url, t).await
                    }
                });
                Some(def.daily(zone))
            }
            DataKey::Holidays { country } => {
                let country = country.clone();
                // Holidays move once a year: a day keeps the request count low.
                Some(WidgetDef::new(
                    "holidays-public",
                    holidays::NAGER,
                    Duration::from_secs(86_400),
                    move || {
                        let (http, now, country) = (http.clone(), now.clone(), country.clone());
                        async move { holidays::fetch_public(&*http, &country, now()).await }
                    },
                ))
            }
            DataKey::IslamicHolidays => Some(WidgetDef::new(
                "holidays-islamic",
                holidays::ALADHAN,
                Duration::from_secs(86_400),
                move || {
                    let (http, now) = (http.clone(), now.clone());
                    async move { holidays::fetch_islamic(&*http, now()).await }
                },
            )),
            DataKey::Quote { symbol } => {
                let symbol = symbol.clone();
                Some(WidgetDef::new(
                    "quote",
                    "Yahoo Finance",
                    Duration::from_secs(60),
                    move || {
                        let (http, now, symbol) = (http.clone(), now.clone(), symbol.clone());
                        async move {
                            let t = now();
                            let q =
                                markets::read_quote(&*http, &symbol, t.timestamp() as f64).await?;
                            ok_widget("quote", "Yahoo Finance", t, q)
                        }
                    },
                ))
            }
            _ => None,
        }
    }
}

/// Everything the hub reads on request: the keyed reads and the place search.
pub struct Data {
    pub src: Sources,
    pub keyed: Arc<Keyed>,
    pub places: crate::search::Places,
    pub coverage: crate::search::Coverage,
}

impl Data {
    pub fn new(src: Sources) -> Self {
        Self {
            keyed: Keyed::new(src.clone()),
            places: crate::search::Places::new(src.http.clone()),
            coverage: crate::search::Coverage::new(src.http.clone()),
            src,
        }
    }

    /// The data `layout` draws from, as `/api/v1/widgets` answers it: `base` (the default set,
    /// in its order) with the layout's own reads in place of the defaults. New keys are read
    /// first (bounded wait).
    pub async fn widgets_for(
        &self,
        base: Vec<WidgetData<Value>>,
        layout: &Layout,
    ) -> Vec<WidgetData<Value>> {
        let wants = needs(layout, &self.src);
        self.keyed.ensure(&wants).await;
        let mut list = assemble(base, &wants, &self.src, |k| self.keyed.current(k));
        // A layout with no place has no weather, and never the configured place's.
        if registry::home_spot(layout).is_none() {
            list.retain(|w| !matches!(w.id.as_str(), "weather" | "prayer"));
        }
        if let Some(c) = list.iter_mut().find(|x| x.id == "calendar") {
            self.calendar_at(c, layout);
        }
        if let Some(h) = self.holidays_for(layout) {
            match list.iter_mut().find(|x| x.id == "holidays") {
                Some(slot) => *slot = h,
                None => list.push(h),
            }
        }
        list
    }

    /// The calendar's dates and times in the layout's own zone: the hub reads every feed once,
    /// in its config's, and a screen draws them on its place's clock.
    fn calendar_at(&self, c: &mut WidgetData<Value>, layout: &Layout) {
        let Ok(to) = layout.home_zone().parse::<Tz>() else {
            return;
        };
        let Ok(p) = serde_json::from_value(c.payload.clone()) else {
            return; // Not read yet: no payload.
        };
        let p = crate::widgets::calendar::in_zone(p, to, (self.src.now)());
        // Only what moved: a payload with no feeds says so in words serde would leave out (W34).
        c.payload["zone"] = json!(p.zone);
        c.payload["today"] = json!(p.today);
        c.payload["items"] = json!(p.items);
    }

    /// The layout's holidays, when one of its pages draws them: its countries' public
    /// holidays, the Islamic days, the Christian days and its boards' exchanges' closures, as
    /// one list (`widgets::holidays::assemble`).
    pub fn holidays_for(&self, layout: &Layout) -> Option<WidgetData<Value>> {
        if !registry::shows_holidays(layout) {
            return None;
        }
        let h = &layout.calendar.holidays;
        let now = (self.src.now)();
        let zone: Tz = layout
            .home_zone()
            .parse()
            .unwrap_or(chrono_tz::Africa::Cairo);
        let today = now.with_timezone(&zone).format("%Y-%m-%d").to_string();
        let countries = vesper_core::calendar::holiday_countries(layout)
            .into_iter()
            .map(|c| {
                let read = self
                    .keyed
                    .current(&DataKey::Holidays { country: c.clone() });
                (c, read)
            })
            .collect();
        let mut exchanges: Vec<&'static str> = Vec::new();
        for k in registry::needs(layout) {
            if let DataKey::Quote { symbol } = k {
                let (_, market) = markets::board_words(&symbol);
                if let Some(e) = holidays::exchange_of_market(market) {
                    if !exchanges.contains(&e) {
                        exchanges.push(e);
                    }
                }
            }
        }
        Some(holidays::assemble(holidays::Parts {
            today: &today,
            public: h.public,
            islamic: h.islamic,
            christian: h.christian,
            markets: h.markets,
            countries,
            islamic_read: self.keyed.current(&DataKey::IslamicHolidays),
            exchanges,
            now,
        }))
    }

    /// Keep reading what these layouts need (the claimed screens'): start new keys now and mark
    /// the rest used.
    pub fn keep(&self, layouts: &[Layout]) {
        let wants: Vec<Want> = layouts.iter().flat_map(|l| needs(l, &self.src)).collect();
        self.keyed.want(&wants);
    }
}

/// `base` with the layout's own reads in: its weather and prayer times replace the defaults
/// (a key never read yet replaces them with "not read yet", never with the default place's
/// figures), and its extra tickers join the markets board.
fn assemble(
    mut list: Vec<WidgetData<Value>>,
    wants: &[Want],
    src: &Sources,
    get: impl Fn(&DataKey) -> Option<WidgetData<Value>>,
) -> Vec<WidgetData<Value>> {
    let mut quotes = Vec::new();
    for w in wants.iter().filter(|w| !src.is_default(&w.key)) {
        let (id, source) = match &w.key {
            DataKey::Weather { .. } => ("weather", "Open-Meteo"),
            DataKey::Prayer { .. } => ("prayer", "Aladhan"),
            DataKey::Quote { .. } => {
                quotes.extend(get(&w.key).filter(|d| !d.payload.is_null()));
                continue;
            }
            _ => continue,
        };
        let mut d =
            get(&w.key).unwrap_or_else(|| WidgetData::failed(id, source, None, "not read yet"));
        d.id = id.to_owned();
        match list.iter_mut().find(|x| x.id == id) {
            Some(slot) => *slot = d,
            None => list.push(d),
        }
    }
    if !quotes.is_empty() {
        add_quotes(&mut list, quotes);
    }
    list
}

/// Join single-symbol reads to the markets board. The board is as old as its oldest part and
/// stale when any part is.
fn add_quotes(list: &mut Vec<WidgetData<Value>>, quotes: Vec<WidgetData<Value>>) {
    let i = match list.iter().position(|x| x.id == "markets") {
        Some(i) => i,
        None => {
            list.push(WidgetData::failed(
                "markets",
                "Yahoo Finance",
                None,
                "not read yet",
            ));
            list.len() - 1
        }
    };
    let board = &mut list[i];
    let had_board = !board.payload.is_null();
    if !had_board {
        board.payload = json!({
            "provenance": markets::PROVENANCE,
            "isFixture": false,
            "quotes": [],
        });
    }
    let mut oldest = had_board.then(|| board.updated_at.clone());
    let mut stale = had_board && board.stale;
    let mut error = if stale { board.error.clone() } else { None };
    for q in quotes {
        if oldest.as_ref().is_none_or(|o| q.updated_at < *o) {
            oldest = Some(q.updated_at.clone());
        }
        if q.stale {
            stale = true;
            error = error.or(q.error.clone());
        }
        if let Some(arr) = board.payload["quotes"].as_array_mut() {
            arr.push(q.payload);
        }
    }
    board.updated_at = oldest.unwrap_or_else(|| board.updated_at.clone());
    board.stale = stale;
    board.ok = !stale;
    board.error = error;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::system_clock;
    use crate::config::parse_config;
    use crate::http::fake::FakeHttp;
    use crate::http::HttpResponse;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use vesper_types::{Place, RainUnit, WidgetSpec, WindUnit};

    const LONDON_WEATHER: &str = include_str!("../fixtures/open-meteo-london-mph-inch.json");
    const LONDON_PRAYER: &str = include_str!("../fixtures/aladhan-london-coords.json");

    fn cfg(extra: &str) -> Config {
        parse_config(&format!(
            "timezone: Africa/Cairo\nzones: {{home: Africa/Cairo}}\n{extra}"
        ))
        .unwrap()
    }

    const ON: &str = "widgets:\n  weather: {latitude: 30.0444, longitude: 31.2357, timezone: Africa/Cairo}\n  prayer: {city: Cairo, country: Egypt, timezone: Africa/Cairo, method: 5}\n";

    fn london() -> Place {
        Place {
            name: "London".into(),
            country: "United Kingdom".into(),
            admin: Some("England".into()),
            lat: 51.50853,
            lon: -0.12574,
            zone: "Europe/London".into(),
            country_code: Some("GB".into()),
        }
    }

    fn src(c: &Config, http: FakeHttp) -> Sources {
        Sources::from_config(c, Arc::new(http), system_clock())
    }

    fn quote_body() -> HttpResponse {
        HttpResponse {
            status: 200,
            body: r#"{"chart":{"result":[{"meta":{"currency":"USD","regularMarketPrice":110.0,"chartPreviousClose":100.0,"regularMarketTime":1000}}],"error":null}}"#.into(),
        }
    }

    #[test]
    fn a_layout_with_no_place_needs_only_the_default_set() {
        let s = src(&cfg(ON), FakeHttp::status(500));
        let w = needs(&Layout::default(), &s);
        // But for its holidays, which are never the config's.
        let own: Vec<&DataKey> = w
            .iter()
            .map(|w| &w.key)
            .filter(|k| !s.is_default(k))
            .collect();
        assert_eq!(
            own,
            [
                &DataKey::Holidays {
                    country: "EG".into()
                },
                &DataKey::IslamicHolidays
            ]
        );
        assert_eq!(
            w[0].key,
            DataKey::Weather {
                at: Spot::new(30.0444, 31.2357),
                units: Units::default()
            }
        );
        assert!(
            !w.iter().any(|w| matches!(w.key, DataKey::Prayer { .. })),
            "the configured prayer times are the default"
        );
        assert_eq!(
            w.iter()
                .filter(|w| matches!(w.key, DataKey::Quote { .. }))
                .count(),
            13
        );
    }

    #[test]
    fn a_home_place_moves_weather_and_prayer_and_units_join_the_weather_key() {
        let s = src(&cfg(ON), FakeHttp::status(500));
        let l = Layout {
            home: Some(london()),
            units: Units {
                wind: WindUnit::Mph,
                rain: RainUnit::In,
            },
            ..Layout::default()
        };
        let w = needs(&l, &s);
        let at = Spot::of(&london());
        assert_eq!(
            w[0],
            Want::new(
                DataKey::Weather { at, units: l.units },
                Some(chrono_tz::Europe::London)
            )
        );
        assert_eq!(
            w[1],
            Want::new(
                // The United Kingdom's method (the Muslim World League) and, at 51 degrees
                // north, the high-latitude rule.
                DataKey::Prayer {
                    at,
                    method: 3,
                    school: 0,
                    latitude: 3
                },
                Some(chrono_tz::Europe::London)
            )
        );
        // Units alone, at the configured place, are a key of their own too.
        let mph = Layout {
            units: l.units,
            ..Layout::default()
        };
        assert!(!s.is_default(&needs(&mph, &s)[0].key));
    }

    /// Open-Meteo and Aladhan need no key, so they are on without a block in the config: a
    /// layout with a place reads its weather and prayer times there. Only `sources` switches
    /// them off, and then nothing reads them, whatever the layout asks.
    #[test]
    fn keyless_sources_are_on_without_a_block_and_off_only_when_switched_off() {
        let l = Layout {
            home: Some(london()),
            ..Layout::default()
        };
        let at = Spot::of(&london());
        let s = src(&cfg(""), FakeHttp::status(500));
        let w = needs(&l, &s);
        assert!(
            w.iter()
                .any(|w| matches!(w.key, DataKey::Weather { at: a, .. } if a == at)),
            "{w:?}"
        );
        assert!(
            w.iter()
                .any(|w| matches!(w.key, DataKey::Prayer { at: a, .. } if a == at)),
            "{w:?}"
        );
        // A layout with no place, in a zone the screen knows: that city.
        let mut paris = Layout::default();
        paris.zones.home = "Europe/Paris".into();
        assert!(needs(&paris, &s)
            .iter()
            .any(|w| matches!(w.key, DataKey::Weather { .. })));
        // Switched off: never read.
        let s = src(
            &cfg("sources: {weather: false, prayer: false}\n"),
            FakeHttp::status(500),
        );
        // Holidays have no switch in the config: a layout reads them wherever it is.
        assert!(needs(&l, &s).iter().all(|w| matches!(
            w.key,
            DataKey::Quote { .. } | DataKey::Holidays { .. } | DataKey::IslamicHolidays
        )));
        // Off wins over a block that names the default place.
        let off = cfg(&format!("sources: {{weather: false, prayer: false}}\n{ON}"));
        let s = src(&off, FakeHttp::status(500));
        assert!(!needs(&Layout::default(), &s)
            .iter()
            .any(|w| matches!(w.key, DataKey::Weather { .. } | DataKey::Prayer { .. })));
        let ids: Vec<String> =
            crate::widgets::build_widgets(&off, Arc::new(FakeHttp::status(500)), system_clock())
                .into_iter()
                .map(|d| d.id)
                .collect();
        assert!(!ids.contains(&"weather".to_string()) && !ids.contains(&"prayer".to_string()));
    }

    fn quotes(l: &Layout, s: &Sources) -> Vec<String> {
        needs(l, s)
            .into_iter()
            .filter_map(|w| match w.key {
                DataKey::Quote { symbol } => Some(symbol),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn tickers_come_from_the_pages_that_show_them() {
        let s = src(&cfg(ON), FakeHttp::status(500));
        let mut l = Layout {
            markets: vec!["^GSPC".into(), "AAPL".into()],
            money: vec!["BTC-USD".into()],
            ..Layout::default()
        };
        let q = quotes(&l, &s);
        assert!(q.contains(&"AAPL".to_string()) && q.contains(&"BTC-USD".to_string()));
        assert_eq!(q.len(), 3);
        // MONEY switched off: its board needs nothing.
        l.rotation
            .iter_mut()
            .find(|s| s.page == "money")
            .unwrap()
            .enabled = false;
        assert_eq!(quotes(&l, &s), ["AAPL", "^GSPC"]);
        // A board with its own symbols reads those instead of the layout's list.
        let mut opts = serde_json::Map::new();
        opts.insert("symbols".into(), json!(["MSFT", "NVDA"]));
        let mut spec = vesper_types::PageSpec::default();
        spec.regions.insert(
            "hero".into(),
            WidgetSpec {
                kind: "ticker-board".into(),
                options: opts,
            },
        );
        l.pages.insert("markets".into(), spec);
        assert_eq!(quotes(&l, &s), ["MSFT", "NVDA"]);
    }

    #[test]
    fn a_home_zone_moves_the_weather_to_its_city() {
        let s = src(&cfg(ON), FakeHttp::status(500));
        let mut l = Layout::default();
        for (zone, tz) in [
            ("Europe/London", chrono_tz::Europe::London),
            ("Asia/Tehran", chrono_tz::Asia::Tehran),
        ] {
            l.zones.home = zone.into();
            let w = needs(&l, &s);
            assert_eq!(w[0].zone, Some(tz));
            assert!(!s.is_default(&w[0].key));
            assert!(matches!(w[1].key, DataKey::Prayer { .. }));
        }
    }

    /// A zone with no city has no place: nothing is read for one, and the configured place's
    /// weather and prayer times (Cairo's, here) never reach its screen.
    #[tokio::test]
    async fn a_zone_with_no_city_never_gets_the_configured_places_figures() {
        let l = {
            let mut l = Layout::default();
            l.zones.home = "UTC".into();
            l
        };
        let hub = Data::new(src(&cfg(ON), FakeHttp::status(500)));
        assert!(!needs(&l, &hub.src)
            .iter()
            .any(|w| matches!(w.key, DataKey::Weather { .. } | DataKey::Prayer { .. })));
        let base = ["weather", "prayer", "calendar"]
            .map(|id| WidgetData::failed(id, "x", None, "x"))
            .to_vec();
        let ids: Vec<String> = hub
            .widgets_for(base, &l)
            .await
            .into_iter()
            .map(|w| w.id)
            .collect();
        assert!(ids.contains(&"calendar".to_owned()), "{ids:?}");
        assert!(
            !ids.iter().any(|i| i == "weather" || i == "prayer"),
            "{ids:?}"
        );
    }

    #[test]
    fn the_place_is_the_layouts_and_a_widget_with_a_place_of_its_own_is_refused() {
        // One place per screen (decisions W1): the layout's home London is what the screen's
        // weather and prayer times are read for.
        let s = src(&cfg(ON), FakeHttp::status(500));
        let l = Layout {
            home: Some(london()),
            ..Layout::default()
        };
        let at = Spot::of(&london());
        assert_eq!(registry::home_spot(&l), Some(at));
        let w = needs(&l, &s);
        assert_eq!(
            w[0],
            Want::new(
                DataKey::Weather {
                    at,
                    units: Units::default()
                },
                Some(chrono_tz::Europe::London)
            )
        );
        assert!(
            !s.is_default(&w[0].key),
            "London is not the configured Cairo"
        );
        // No weather widget has a place option: one sent with one is refused, by its dotted key.
        let mut opts = serde_json::Map::new();
        opts.insert("place".into(), serde_json::to_value(london()).unwrap());
        let mut spec = vesper_types::PageSpec::default();
        spec.regions.insert(
            "now".into(),
            WidgetSpec {
                kind: "weather-now".into(),
                options: opts,
            },
        );
        let mut own = Layout::default();
        own.pages.insert("weather".into(), spec);
        let e = registry::validate(&own).unwrap_err();
        assert_eq!(e.key, "pages.weather.regions.now.options.place");
    }

    #[tokio::test]
    async fn one_key_is_read_once_however_many_want_it() {
        let http = FakeHttp::new(|_| Ok(quote_body()));
        let k = Keyed::new(src(&cfg(ON), http.clone()));
        let w = [Want::new(
            DataKey::Quote {
                symbol: "AAPL".into(),
            },
            None,
        )];
        k.ensure(&w).await;
        k.ensure(&w).await;
        k.ensure(&[w[0].clone(), w[0].clone()]).await;
        assert_eq!(http.requested().len(), 1);
        let d = k.current(&w[0].key).unwrap();
        assert!(d.ok);
        assert_eq!(d.payload["symbol"], "AAPL");
        assert_eq!(
            d.payload["label"], "Apple",
            "a symbol off the boards has the picker's name"
        );
    }

    #[tokio::test]
    async fn keys_the_default_set_reads_are_never_read_twice() {
        let http = FakeHttp::new(|_| Ok(quote_body()));
        let s = src(&cfg(ON), http.clone());
        let k = Keyed::new(s.clone());
        let mut l = Layout::default();
        l.calendar.holidays.public = false;
        l.calendar.holidays.islamic = false;
        k.ensure(&needs(&l, &s)).await;
        assert!(k.keys().is_empty());
        assert!(http.requested().is_empty());
    }

    #[tokio::test]
    async fn a_key_nobody_asks_for_in_an_hour_is_dropped_and_a_used_one_kept() {
        tokio::time::pause();
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let http = FakeHttp::new(move |_| {
            c.fetch_add(1, Ordering::SeqCst);
            Ok(quote_body())
        });
        let k = Keyed::new(src(&cfg(ON), http));
        let (a, b) = (
            Want::new(
                DataKey::Quote {
                    symbol: "AAPL".into(),
                },
                None,
            ),
            Want::new(
                DataKey::Quote {
                    symbol: "MSFT".into(),
                },
                None,
            ),
        );
        k.ensure(&[a.clone(), b.clone()]).await;
        assert_eq!(k.keys().len(), 2);
        // Only MSFT is asked for again, every ten minutes.
        for _ in 0..7 {
            tokio::time::sleep(Duration::from_secs(600)).await;
            k.want(std::slice::from_ref(&b));
        }
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert_eq!(
            k.keys(),
            vec![b.key.clone()],
            "AAPL went after an hour unused"
        );
        assert!(k.current(&a.key).is_none());
        // Read on its own schedule meanwhile: once a minute for both, then MSFT alone.
        assert!(
            calls.load(Ordering::SeqCst) > 70,
            "{}",
            calls.load(Ordering::SeqCst)
        );
        // Wanted again, it comes back with a fresh read.
        k.ensure(std::slice::from_ref(&a)).await;
        assert!(k.current(&a.key).unwrap().ok);
    }

    #[tokio::test]
    async fn a_layout_that_shows_holidays_reads_them() {
        let http = FakeHttp::new(|url| {
            Ok(HttpResponse {
                status: if url.contains("nagerholidays.com") {
                    204
                } else {
                    503
                },
                body: String::new(),
            })
        });
        let k = Keyed::new(src(&cfg(ON), http.clone()));
        let wants = needs(&Layout::default(), &k.src);
        let holidays: Vec<DataKey> = wants
            .iter()
            .map(|w| w.key.clone())
            .filter(|k| matches!(k, DataKey::Holidays { .. } | DataKey::IslamicHolidays))
            .collect();
        assert_eq!(holidays.len(), 2, "{holidays:?}");
        k.ensure(&wants).await;
        assert_eq!(k.keys(), holidays, "read here: no other widget reads them");
        assert!(k.current(&holidays[0]).unwrap().ok);
        let urls = http.requested();
        assert!(urls.iter().any(|u| u.contains("/Holidays/EG/")), "{urls:?}");
        assert!(urls.iter().any(|u| u.contains("aladhan.com")), "{urls:?}");
    }

    #[tokio::test]
    async fn a_key_whose_first_read_fails_is_tried_again_within_a_minute() {
        tokio::time::pause();
        let n = Arc::new(AtomicUsize::new(0));
        let c = n.clone();
        let http = FakeHttp::new(move |_| {
            let failed = c.fetch_add(1, Ordering::SeqCst) == 0;
            Ok(HttpResponse {
                status: if failed { 503 } else { 204 },
                body: String::new(),
            })
        });
        let k = Keyed::new(src(&cfg(ON), http));
        // Read once a day: without a retry its holidays would be missing until tomorrow.
        let w = Want::new(
            DataKey::Holidays {
                country: "GB".into(),
            },
            None,
        );
        k.ensure(std::slice::from_ref(&w)).await;
        assert!(!k.current(&w.key).unwrap().ok);
        tokio::time::sleep(Duration::from_secs(31)).await;
        assert!(k.current(&w.key).unwrap().ok);
        tokio::time::sleep(Duration::from_secs(1800)).await;
        assert_eq!(n.load(Ordering::SeqCst), 2, "then once a day again");
    }

    #[tokio::test]
    async fn a_failing_key_keeps_its_last_good_read_marked_stale() {
        let n = Arc::new(AtomicUsize::new(0));
        let c = n.clone();
        let http = FakeHttp::new(move |_| {
            if c.fetch_add(1, Ordering::SeqCst) == 0 {
                Ok(quote_body())
            } else {
                Ok(HttpResponse {
                    status: 503,
                    body: String::new(),
                })
            }
        });
        let k = Keyed::new(src(&cfg(ON), http));
        let w = Want::new(
            DataKey::Quote {
                symbol: "AAPL".into(),
            },
            None,
        );
        k.ensure(std::slice::from_ref(&w)).await;
        let first = k.current(&w.key).unwrap();
        let e = k.entries.lock().unwrap().get(&w.key).cloned().unwrap();
        e.reg.refresh(&e.id).await;
        let now = k.current(&w.key).unwrap();
        assert!(now.stale && !now.ok);
        assert_eq!(now.updated_at, first.updated_at);
        assert_eq!(now.payload, first.payload);
    }

    #[tokio::test]
    async fn a_london_layout_gets_london_weather_and_prayer_in_place_of_the_defaults() {
        let http = FakeHttp::new(|url| {
            Ok(HttpResponse {
                status: 200,
                body: if url.contains("open-meteo") {
                    LONDON_WEATHER
                } else {
                    LONDON_PRAYER
                }
                .into(),
            })
        });
        let d = Data::new(src(&cfg(ON), http.clone()));
        let base = vec![
            WidgetData::ok(
                "weather",
                "Open-Meteo",
                "2026-11-12T10:00:00.000Z",
                json!({"timezone": "Africa/Cairo"}),
            ),
            WidgetData::ok(
                "prayer",
                "Aladhan",
                "2026-11-12T10:00:00.000Z",
                json!({"timezone": "Africa/Cairo"}),
            ),
        ];
        // A screen with no calendar any more is told so in words the conversion must not lose.
        let none = json!({"zone": "Africa/Cairo", "today": "2026-11-12", "horizonDays": 7, "items": [], "feeds": []});
        let c = WidgetData::ok(
            "calendar",
            "calendar",
            "2026-11-12T10:00:00.000Z",
            none.clone(),
        );
        let ldn = Layout {
            home: Some(london()),
            ..Layout::default()
        };
        let got = d.widgets_for(vec![c], &ldn).await;
        assert_eq!(got[0].payload["zone"], "Europe/London");
        assert_eq!(
            got[0].payload["feeds"],
            json!([]),
            "named, though empty (W34)"
        );
        let mut got = d.widgets_for(base.clone(), &Layout::default()).await;
        // Your calendar: the default layout shows holidays (AHEAD, NOW's line), a widget of its
        // own; the default set is otherwise as it is.
        let h = got.pop().unwrap();
        assert_eq!(h.id, "holidays");
        assert_eq!(
            got, base,
            "a layout with no place keeps the default set as it is"
        );
        let l = Layout {
            home: Some(london()),
            ..Layout::default()
        };
        let out = d.widgets_for(base, &l).await;
        assert_eq!(
            out.len(),
            3,
            "replaced, not added (the third is the holidays)"
        );
        assert_eq!(out[2].id, "holidays");
        assert_eq!(out[0].id, "weather");
        assert_eq!(out[0].payload["timezone"], "Europe/London");
        assert_eq!(out[1].id, "prayer");
        assert_eq!(out[1].payload["timezone"], "Europe/London");
        let urls = http.requested();
        assert!(urls
            .iter()
            .any(|u| u.contains("latitude=51.5085&longitude=-0.1257")
                && u.contains("timezone=Europe%2FLondon")));
        assert!(urls
            .iter()
            .any(|u| u.starts_with("https://api.aladhan.com/v1/timings/")
                && u.contains("latitude=51.5085")));
    }

    #[test]
    fn a_place_not_read_yet_is_never_the_default_places_figures() {
        let s = src(&cfg(ON), FakeHttp::status(500));
        let base = vec![WidgetData::ok(
            "weather",
            "Open-Meteo",
            "2026-11-12T10:00:00.000Z",
            json!({"timezone": "Africa/Cairo"}),
        )];
        let l = Layout {
            home: Some(london()),
            ..Layout::default()
        };
        let out = assemble(base, &needs(&l, &s), &s, |_| None);
        let w = out.iter().find(|w| w.id == "weather").unwrap();
        assert!(!w.ok && w.stale && w.payload.is_null());
        assert_eq!(w.error.as_deref(), Some("not read yet"));
    }

    #[test]
    fn extra_tickers_join_the_board_which_is_as_old_as_its_oldest_part() {
        let s = src(&cfg(ON), FakeHttp::status(500));
        let board = WidgetData::ok(
            "markets",
            "Yahoo Finance",
            "2026-11-12T10:01:00.000Z",
            json!({"provenance": "p", "isFixture": false, "quotes": [{"symbol": "^GSPC"}]}),
        );
        let l = Layout {
            markets: vec!["^GSPC".into(), "AAPL".into(), "MSFT".into()],
            ..Layout::default()
        };
        let aapl = WidgetData::ok(
            "quote",
            "Yahoo Finance",
            "2026-11-12T10:00:30.000Z",
            json!({"symbol": "AAPL"}),
        );
        let out = assemble(vec![board], &needs(&l, &s), &s, |k| match k {
            DataKey::Quote { symbol } if symbol == "AAPL" => Some(aapl.clone()),
            // MSFT never read: left off the board ("no reading" on the screen).
            DataKey::Quote { symbol } if symbol == "MSFT" => Some(WidgetData::failed(
                "quote",
                "Yahoo Finance",
                None,
                "not read yet",
            )),
            _ => None,
        });
        let m = &out[0];
        let syms: Vec<&str> = m.payload["quotes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q["symbol"].as_str().unwrap())
            .collect();
        assert_eq!(syms, ["^GSPC", "AAPL"]);
        assert_eq!(m.updated_at, "2026-11-12T10:00:30.000Z");
        assert!(m.ok && !m.stale);
    }
}
