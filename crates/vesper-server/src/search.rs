//! The panel's pickers (plan C6): places by name, and market symbols from a curated catalogue.
//!
//! Places come from Open-Meteo's geocoding API, read from its docs and a live answer on
//! 2026-11-12: `GET https://geocoding-api.open-meteo.com/v1/search?name=&count=&language=&format=json`
//! answers `{ results: [{ name, latitude, longitude, timezone, country, admin1, ... }] }`, leaves
//! out empty fields (no `results` at all when nothing matches) and matches nothing under two
//! characters. Answers are cached for a day.
//!
//! Symbols come from `symbols.yaml` in this crate, every one checked live (see its header): never
//! a symbol nobody verified, never an upstream search we have not read.

use crate::http::{pct, Http};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::time::Instant;
use vesper_types::Place;

/// Fewer characters than this find nothing (the geocoder agrees: one character matches nothing).
pub const MIN_CHARS: usize = 2;
/// How many places one search returns.
pub const PLACE_COUNT: u32 = 10;
/// How long a place search's answer is reused.
const PLACE_TTL: Duration = Duration::from_secs(24 * 3600);
/// How many answers are kept; the oldest goes first.
const PLACE_CACHE_MAX: usize = 512;

/// The geocoding request for `q`.
pub fn geocode_url(q: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count={PLACE_COUNT}&language=en&format=json",
        pct(q)
    )
}

#[derive(Deserialize)]
struct GeoAnswer {
    #[serde(default)]
    results: Vec<GeoHit>,
}

#[derive(Deserialize)]
struct GeoHit {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    admin1: Option<String>,
    /// ISO 3166-1 alpha-2 (`"GB"`): kept on the place for its holidays and prayer method.
    #[serde(default)]
    country_code: Option<String>,
}

/// A geocoder answer as places. A result with no time zone the screen knows is left out: a place
/// the screen cannot keep the time of is no use on it.
pub fn parse_places(body: &str) -> Result<Vec<Place>, String> {
    let a: GeoAnswer = serde_json::from_str(body)
        .map_err(|e| format!("Open-Meteo geocoding answer failed validation: {e}"))?;
    Ok(a.results
        .into_iter()
        .filter_map(|h| {
            let p = Place {
                name: h.name,
                country: h.country.unwrap_or_default(),
                admin: h.admin1.filter(|a| !a.trim().is_empty()),
                lat: h.latitude,
                lon: h.longitude,
                zone: h.timezone?,
                country_code: h
                    .country_code
                    .map(|c| c.to_uppercase())
                    .filter(|c| vesper_types::is_country_code(c)),
            };
            p.check().is_ok().then_some(p)
        })
        .collect())
}

/// Place search with its cache.
pub struct Places {
    http: Arc<dyn Http>,
    cache: Mutex<HashMap<String, (Instant, Vec<Place>)>>,
}

impl Places {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self {
            http,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Places called `q`, best first as the geocoder ranks them. Under two characters: none,
    /// without asking. A failed search is not cached.
    pub async fn search(&self, q: &str) -> Result<Vec<Place>, String> {
        let q = q.split_whitespace().collect::<Vec<_>>().join(" ");
        if q.chars().count() < MIN_CHARS {
            return Ok(Vec::new());
        }
        let key = q.to_lowercase();
        if let Some((at, hit)) = self.cache.lock().unwrap().get(&key) {
            if at.elapsed() < PLACE_TTL {
                return Ok(hit.clone());
            }
        }
        let res = self.http.get(&geocode_url(&q)).await?;
        if !(200..300).contains(&res.status) {
            return Err(format!("Open-Meteo geocoding responded {}", res.status));
        }
        let places = parse_places(&res.body)?;
        let mut cache = self.cache.lock().unwrap();
        if cache.len() >= PLACE_CACHE_MAX && !cache.contains_key(&key) {
            if let Some(oldest) = cache
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(k, _)| k.clone())
            {
                cache.remove(&oldest);
            }
        }
        cache.insert(key, (Instant::now(), places.clone()));
        Ok(places)
    }
}

/// Which countries Nager.Date has public holidays for (`Countries/Available`), read when first
/// asked and kept a day; a failed read is not kept, and says nothing either way.
pub struct Coverage {
    http: Arc<dyn Http>,
    cache: Mutex<Option<(Instant, std::collections::BTreeSet<String>)>>,
}

/// How long the coverage list is kept.
pub const COVERAGE_TTL: Duration = Duration::from_secs(86_400);

impl Coverage {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self {
            http,
            cache: Mutex::new(None),
        }
    }

    /// The covered country codes, or `None` when Nager.Date cannot be read.
    pub async fn covered(&self) -> Option<std::collections::BTreeSet<String>> {
        if let Some((at, set)) = self.cache.lock().unwrap().as_ref() {
            if at.elapsed() < COVERAGE_TTL {
                return Some(set.clone());
            }
        }
        let res = self
            .http
            .get(crate::widgets::holidays::NAGER_COUNTRIES)
            .await
            .ok()?;
        if !(200..300).contains(&res.status) {
            return None;
        }
        let set = parse_coverage(&res.body).ok()?;
        *self.cache.lock().unwrap() = Some((Instant::now(), set.clone()));
        Some(set)
    }
}

/// `[{ countryCode, name }]` as the set of codes.
pub fn parse_coverage(body: &str) -> Result<std::collections::BTreeSet<String>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct C {
        country_code: String,
    }
    let list: Vec<C> = serde_json::from_str(body)
        .map_err(|e| format!("Nager.Date countries failed validation: {e}"))?;
    Ok(list.into_iter().map(|c| c.country_code).collect())
}

/// One country for the panel's picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryHit {
    pub code: String,
    pub name: String,
    /// Whether Nager.Date has its public holidays; `None` when that could not be read.
    pub public_holidays: Option<bool>,
}

/// Countries whose name or code starts a word with `q` (any case), name order; empty `q`: all.
pub fn search_countries(
    q: &str,
    covered: Option<&std::collections::BTreeSet<String>>,
) -> Vec<CountryHit> {
    let q = q.trim().to_lowercase();
    let mut out: Vec<CountryHit> = vesper_core::calendar::countries()
        .iter()
        .filter(|(code, name)| {
            q.is_empty()
                || code.to_lowercase() == q
                || name
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w.starts_with(&q))
                || name.to_lowercase().starts_with(&q)
        })
        .map(|(code, name)| CountryHit {
            code: (*code).to_owned(),
            name: (*name).to_owned(),
            public_holidays: covered.map(|c| c.contains(*code)),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The symbol picker's chip groups, in order.
pub const GROUPS: [&str; 5] = ["us", "egypt", "currency", "metals", "energy"];

/// One symbol of the curated catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SymbolEntry {
    /// Yahoo Finance's symbol, as layouts hold it.
    pub symbol: String,
    /// Plain English.
    pub name: String,
    /// One word: Index, Stock, Fund, Currency, Metal, Oil...
    pub kind: String,
    /// Where it trades or is published, in plain words.
    pub exchange: String,
    /// One of [`GROUPS`].
    pub group: String,
}

/// The catalogue, in the order the picker lists it.
pub fn catalogue() -> &'static [SymbolEntry] {
    static CAT: OnceLock<Vec<SymbolEntry>> = OnceLock::new();
    CAT.get_or_init(|| {
        serde_yaml::from_str(include_str!("symbols.yaml"))
            .expect("symbols.yaml is checked by the tests")
    })
}

fn fold(s: &str) -> String {
    s.to_lowercase()
}

/// Catalogue symbols for `q` in `group` (both optional): with no words, the whole catalogue or
/// the group's. A symbol matching exactly comes first, then names and symbols that start with
/// the words, then the rest that hold them; catalogue order within each.
pub fn search_symbols(q: &str, group: Option<&str>) -> Vec<&'static SymbolEntry> {
    let n = fold(q.trim());
    let in_group = |e: &&SymbolEntry| group.is_none_or(|g| e.group == g);
    if n.is_empty() {
        return catalogue().iter().filter(in_group).collect();
    }
    let rank = |e: &SymbolEntry| -> Option<u8> {
        let (sym, name, kind) = (fold(&e.symbol), fold(&e.name), fold(&e.kind));
        if sym == n {
            Some(0)
        } else if name.starts_with(&n)
            || sym.starts_with(&n)
            || sym.trim_start_matches('^').starts_with(&n)
        {
            Some(1)
        } else if name.contains(&n) || sym.contains(&n) || kind.starts_with(&n) {
            Some(2)
        } else {
            None
        }
    };
    let mut hits: Vec<(u8, usize, &'static SymbolEntry)> = catalogue()
        .iter()
        .enumerate()
        .filter(|(_, e)| in_group(e))
        .filter_map(|(i, e)| rank(e).map(|r| (r, i, e)))
        .collect();
    hits.sort_by_key(|(r, i, _)| (*r, *i));
    hits.into_iter().map(|(_, _, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::fake::FakeHttp;
    use crate::http::HttpResponse;

    const LONDON: &str = include_str!("../fixtures/open-meteo-geocoding-london.json");

    #[test]
    fn the_request_is_the_documented_one() {
        assert_eq!(
            geocode_url("São Paulo"),
            "https://geocoding-api.open-meteo.com/v1/search?name=S%C3%A3o%20Paulo&count=10&language=en&format=json"
        );
    }

    #[test]
    fn a_recorded_answer_maps_to_places_in_the_geocoders_order() {
        // Recorded 2026-11-12: name=London&count=3&language=en&format=json.
        let p = parse_places(LONDON).unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(
            p[0],
            Place {
                name: "London".into(),
                country: "United Kingdom".into(),
                admin: Some("England".into()),
                lat: 51.50853,
                lon: -0.12574,
                zone: "Europe/London".into(),
                country_code: Some("GB".into()),
            }
        );
        assert_eq!(
            (
                p[1].country.as_str(),
                p[1].admin.as_deref(),
                p[1].zone.as_str()
            ),
            ("Canada", Some("Ontario"), "America/Toronto")
        );
    }

    #[test]
    fn nothing_found_is_an_empty_list_and_a_place_without_a_known_zone_is_left_out() {
        // The geocoder leaves `results` out when nothing matches (seen live 2026-11-12).
        assert_eq!(
            parse_places(r#"{"generationtime_ms":0.13}"#).unwrap(),
            vec![]
        );
        let body = r#"{"results":[
            {"name":"Nowhere","latitude":1.0,"longitude":2.0,"country":"X"},
            {"name":"Bad","latitude":1.0,"longitude":2.0,"timezone":"Mars/Olympus"},
            {"name":"Lagos","latitude":6.45,"longitude":3.39,"timezone":"Africa/Lagos","country":"Nigeria","admin1":""}
        ]}"#;
        let p = parse_places(body).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].name.as_str(), p[0].admin.as_deref()), ("Lagos", None));
        assert!(parse_places("nope").unwrap_err().contains("geocoding"));
    }

    #[tokio::test]
    async fn search_needs_two_letters_and_reuses_its_answers() {
        let http = FakeHttp::ok(LONDON);
        let p = Places::new(Arc::new(http.clone()));
        assert!(p.search("").await.unwrap().is_empty());
        assert!(p.search(" l ").await.unwrap().is_empty());
        assert!(http.requested().is_empty(), "never asked under two letters");
        assert_eq!(p.search("London").await.unwrap().len(), 3);
        assert_eq!(p.search("  london ").await.unwrap().len(), 3);
        assert_eq!(
            http.requested().len(),
            1,
            "the second answer came from the cache"
        );
    }

    #[tokio::test]
    async fn a_failed_search_says_so_and_is_not_cached() {
        let http = FakeHttp::new(|_| {
            Ok(HttpResponse {
                status: 503,
                body: String::new(),
            })
        });
        let p = Places::new(Arc::new(http.clone()));
        assert_eq!(
            p.search("Paris").await.unwrap_err(),
            "Open-Meteo geocoding responded 503"
        );
        let _ = p.search("Paris").await;
        assert_eq!(http.requested().len(), 2);
    }

    #[test]
    fn the_catalogue_is_well_formed() {
        let c = catalogue();
        assert!(c.len() >= 13);
        for (i, e) in c.iter().enumerate() {
            assert!(GROUPS.contains(&e.group.as_str()), "{e:?}");
            assert!(
                !e.symbol.is_empty() && !e.symbol.chars().any(char::is_whitespace),
                "{e:?}"
            );
            assert!(!e.name.is_empty() && !e.kind.is_empty() && !e.exchange.is_empty());
            assert!(
                !c[..i].iter().any(|p| p.symbol == e.symbol),
                "{} twice",
                e.symbol
            );
            assert!(!format!("{e:?}").contains('\u{b7}'), "no middle dots");
        }
        // Every symbol the screen's boards draw today is in it, in its group.
        for (sym, _, _) in crate::widgets::markets::BOARD {
            assert!(c.iter().any(|e| e.symbol == sym), "{sym} missing");
        }
        for g in GROUPS {
            assert!(c.iter().any(|e| e.group == g), "group {g} is empty");
        }
    }

    #[test]
    fn symbol_search_by_words_and_group() {
        let syms = |q: &str, g: Option<&str>| -> Vec<&str> {
            search_symbols(q, g)
                .iter()
                .map(|e| e.symbol.as_str())
                .collect()
        };
        assert_eq!(syms("", None).len(), catalogue().len());
        assert_eq!(
            syms("", Some("metals")),
            ["GC=F", "SI=F", "PL=F", "PA=F", "HG=F"]
        );
        assert_eq!(syms("gold", None), ["GC=F"]);
        assert_eq!(syms("GOLD", Some("energy")), Vec::<&str>::new());
        // An exact symbol first, then what starts with the words, then what holds them.
        assert_eq!(syms("spy", None)[0], "SPY");
        let sp = syms("s&p", None);
        assert_eq!(sp, ["^GSPC", "SPY"]);
        assert_eq!(syms("gspc", None), ["^GSPC"]);
        assert_eq!(syms("egp", None)[0], "EGP=X");
        assert!(syms("egyptian", None).contains(&"EUREGP=X"));
        assert!(syms("metal", None).len() == 5, "a kind finds its members");
    }

    /// Every catalogue symbol answers a live Yahoo chart request through the hub's own quote
    /// client with a usable price stamped within the last week. Run by hand before changing
    /// symbols.yaml: `cargo test -p vesper-server -- --ignored every_catalogue_symbol_is_live`.
    #[tokio::test]
    #[ignore = "reads Yahoo Finance over the network"]
    async fn every_catalogue_symbol_is_live() {
        let http = crate::http::ReqwestHttp::new();
        let now = chrono::Utc::now().timestamp() as f64;
        let mut bad = Vec::new();
        for e in catalogue() {
            match crate::widgets::markets::read_quote(&http, &e.symbol, now).await {
                Ok(q) => {
                    let age_days = q.as_of.map(|t| (now - t) / 86_400.0);
                    println!(
                        "{:10} {:>12.4} {:>8.2}% as of {:.1} days ago  {}",
                        e.symbol,
                        q.last,
                        q.change_pct,
                        age_days.unwrap_or(f64::NAN),
                        e.name
                    );
                    if age_days.is_none_or(|d| d > 7.0) {
                        bad.push(format!("{}: price not stamped within a week", e.symbol));
                    }
                }
                Err(err) => bad.push(format!("{}: {err}", e.symbol)),
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn countries_are_found_by_name_or_code_and_say_their_coverage() {
        let covered =
            parse_coverage(include_str!("../fixtures/nager-countries-available.json")).unwrap();
        assert!(covered.contains("EG") && covered.contains("GB"));
        assert!(
            !covered.contains("SA"),
            "Saudi Arabia answered 204 on 2026-11-12"
        );
        let hits = search_countries("egy", Some(&covered));
        assert_eq!(
            hits,
            [CountryHit {
                code: "EG".into(),
                name: "Egypt".into(),
                public_holidays: Some(true)
            }]
        );
        let sa = search_countries("saudi", Some(&covered));
        assert_eq!(sa[0].public_holidays, Some(false));
        assert_eq!(search_countries("gb", None)[0].name, "United Kingdom");
        assert_eq!(search_countries("kingdom", None)[0].code, "GB");
        assert!(search_countries("", None).len() > 240);
    }
}
