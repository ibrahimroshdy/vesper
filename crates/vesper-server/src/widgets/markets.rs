//! The markets widget: the board on the MARKETS and MONEY pages. Yahoo Finance's chart endpoint, keyless
//! and unofficial, one request per symbol (range=1d: `chartPreviousClose` is then the previous
//! session's close, which is what the day's change is measured from). Prices are as delayed as
//! Yahoo makes them; each quote carries the time the upstream stamped on it.
//!
//! A symbol that fails is left off the board (the screen shows "no reading"); only when every
//! symbol fails does the read fail, and the cache then keeps the last good board marked stale.

use crate::cache::{ok_widget, Clock, WidgetDef};
use crate::http::{pct, Http};
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use vesper_types::{MarketsPayload, Quote};

pub const PROVENANCE: &str = "Yahoo Finance chart API (unofficial, delayed)";

/// (Yahoo symbol, label on the screen, market).
pub const BOARD: [(&str, &str, &str); 13] = [
    ("^GSPC", "S&P 500", "US"),
    ("^DJI", "DOW", "US"),
    ("^IXIC", "NASDAQ", "US"),
    ("^RUT", "RUSSELL 2000", "US"),
    ("^VIX", "VIX", "US"),
    ("^TNX", "US 10Y", "US"),
    ("DX-Y.NYB", "DOLLAR INDEX", "US"),
    ("^CASE30", "EGX30", "EGX"),
    ("EGP=X", "USD/EGP", "FX"),
    ("GC=F", "GOLD", "METAL"),
    ("SI=F", "SILVER", "METAL"),
    ("BZ=F", "BRENT", "OIL"),
    ("CL=F", "WTI", "OIL"),
];

#[derive(Deserialize)]
struct Response {
    chart: Chart,
}
#[derive(Deserialize)]
struct Chart {
    result: Option<Vec<Item>>,
}
#[derive(Deserialize)]
struct Item {
    meta: Meta,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    regular_market_price: f64,
    chart_previous_close: f64,
    regular_market_time: Option<f64>,
    currency: Option<String>,
    current_trading_period: Option<Periods>,
}
#[derive(Deserialize)]
struct Periods {
    regular: Span,
}
#[derive(Deserialize)]
struct Span {
    start: f64,
    end: f64,
}

pub fn chart_url(symbol: &str) -> String {
    format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{}?interval=1d&range=1d",
        pct(symbol)
    )
}

/// One symbol's response to a quote. `now_s` decides open or closed from the exchange's own
/// regular-session window.
pub fn parse_quote(
    body: &str,
    symbol: &str,
    label: &str,
    market: &str,
    now_s: f64,
) -> Result<Quote, String> {
    let r: Response = serde_json::from_str(body)
        .map_err(|e| format!("Yahoo response for {symbol} failed validation: {e}"))?;
    let m = r
        .chart
        .result
        .and_then(|v| v.into_iter().next())
        .ok_or_else(|| format!("Yahoo returned no result for {symbol}"))?
        .meta;
    let (last, prev) = (m.regular_market_price, m.chart_previous_close);
    if !(last.is_finite() && prev.is_finite() && last > 0.0 && prev > 0.0) {
        return Err(format!("Yahoo returned an unusable price for {symbol}"));
    }
    let is_closed = m
        .current_trading_period
        .map(|p| now_s < p.regular.start || now_s > p.regular.end)
        .unwrap_or(false);
    Ok(Quote {
        symbol: symbol.to_owned(),
        market: market.to_owned(),
        last,
        change_abs: last - prev,
        change_pct: (last / prev - 1.0) * 100.0,
        is_closed,
        label: label.to_owned(),
        as_of: m.regular_market_time,
        currency: m.currency,
    })
}

/// The words today's boards give a symbol: (label, market), or empty for any other symbol (the
/// screen names it).
pub fn board_words(symbol: &str) -> (&'static str, &'static str) {
    BOARD
        .iter()
        .find(|(s, _, _)| *s == symbol)
        .map(|(_, l, m)| (*l, *m))
        .unwrap_or(("", ""))
}

/// What a tile is called: today's boards' word; a currency pair as "EUR/USD"; else the symbol
/// picker's name. Empty for any other symbol (the screen shows the symbol).
pub fn label_of(symbol: &str) -> String {
    let (label, _) = board_words(symbol);
    if !label.is_empty() {
        return label.to_owned();
    }
    if let Some(pair) = symbol.strip_suffix("=X") {
        // Yahoo leaves the dollar out when it comes first: "JPY=X" is yen for one dollar.
        return match (pair.is_ascii(), pair.len()) {
            (true, 3) => format!("USD/{pair}"),
            (true, 6) => format!("{}/{}", &pair[..3], &pair[3..]),
            _ => String::new(),
        };
    }
    crate::search::catalogue()
        .iter()
        .find(|e| e.symbol == symbol)
        .map(|e| e.name.clone())
        .unwrap_or_default()
}

/// Whether a symbol is on today's boards (the default set reads those every minute anyway).
pub fn on_board(symbol: &str) -> bool {
    BOARD.iter().any(|(s, _, _)| *s == symbol)
}

/// One symbol's quote, read now.
pub async fn read_quote(http: &dyn Http, symbol: &str, now_s: f64) -> Result<Quote, String> {
    let (_, market) = board_words(symbol);
    let label = label_of(symbol);
    let res = http.get(&chart_url(symbol)).await?;
    if !(200..300).contains(&res.status) {
        return Err(format!("Yahoo responded {} for {symbol}", res.status));
    }
    parse_quote(&res.body, symbol, &label, market, now_s)
}

/// The symbols to fetch: today's boards by default. A shared list, so a caller can change it
/// between reads. (The hub leaves it alone: a ticker off the boards is read per symbol by
/// `crate::data`, only while a screen shows it.)
#[derive(Clone)]
pub struct Tickers(Arc<std::sync::RwLock<Vec<String>>>);

impl Default for Tickers {
    fn default() -> Self {
        Self(Arc::new(std::sync::RwLock::new(
            BOARD.iter().map(|(s, _, _)| (*s).to_owned()).collect(),
        )))
    }
}

impl Tickers {
    pub fn get(&self) -> Vec<String> {
        self.0.read().unwrap().clone()
    }

    /// Replace the list; true when it changed.
    pub fn set(&self, list: Vec<String>) -> bool {
        let mut cur = self.0.write().unwrap();
        if *cur == list {
            return false;
        }
        *cur = list;
        true
    }
}

pub fn widget(http: Arc<dyn Http>, now: Clock) -> WidgetDef {
    widget_with(http, now, Tickers::default())
}

/// The markets widget over a ticker list that can change between reads. A symbol on today's
/// boards keeps its label and market; any other has the picker's name, when it is in there.
pub fn widget_with(http: Arc<dyn Http>, now: Clock, tickers: Tickers) -> WidgetDef {
    // A minute: a dozen small requests, and the figures are no fresher than Yahoo's own delay anyway.
    WidgetDef::new(
        "markets",
        "Yahoo Finance",
        Duration::from_secs(60),
        move || {
            let (http, now, list) = (http.clone(), now.clone(), tickers.get());
            async move {
                let now_s = now().timestamp() as f64;
                let tasks: Vec<_> = list
                    .into_iter()
                    .map(|sym| {
                        let http = http.clone();
                        tokio::spawn(async move { read_quote(&*http, &sym, now_s).await })
                    })
                    .collect();
                let mut quotes = Vec::new();
                let mut last_err = String::new();
                for t in tasks {
                    match t.await {
                        Ok(Ok(q)) => quotes.push(q),
                        Ok(Err(e)) => last_err = e,
                        Err(e) => last_err = format!("quote task failed: {e}"),
                    }
                }
                if quotes.is_empty() {
                    return Err(last_err);
                }
                ok_widget(
                    "markets",
                    "Yahoo Finance",
                    now(),
                    MarketsPayload {
                        provenance: PROVENANCE.to_owned(),
                        is_fixture: false,
                        quotes,
                    },
                )
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::system_clock;
    use crate::http::fake::FakeHttp;
    use crate::http::HttpResponse;

    fn body(price: f64, prev: f64, start: f64, end: f64) -> String {
        format!(
            r#"{{"chart":{{"result":[{{"meta":{{"currency":"USD","regularMarketPrice":{price},"chartPreviousClose":{prev},"regularMarketTime":1000,"currentTradingPeriod":{{"regular":{{"start":{start},"end":{end}}}}}}}}}],"error":null}}}}"#
        )
    }

    #[test]
    fn urls_encode_the_symbols() {
        assert!(chart_url("^GSPC").contains("/chart/%5EGSPC?"));
        assert!(chart_url("EGP=X").contains("/chart/EGP%3DX?"));
    }

    #[test]
    fn change_is_measured_from_the_previous_close() {
        let q = parse_quote(&body(110.0, 100.0, 0.0, 2000.0), "X", "X", "US", 1000.0).unwrap();
        assert_eq!(q.change_abs, 10.0);
        assert!((q.change_pct - 10.0).abs() < 1e-9);
        assert!(!q.is_closed);
        assert_eq!(q.as_of, Some(1000.0));
        assert_eq!(q.currency.as_deref(), Some("USD"));
    }

    #[test]
    fn outside_the_regular_session_is_closed() {
        let b = body(110.0, 100.0, 100.0, 200.0);
        assert!(parse_quote(&b, "X", "X", "US", 300.0).unwrap().is_closed);
        assert!(parse_quote(&b, "X", "X", "US", 50.0).unwrap().is_closed);
        assert!(!parse_quote(&b, "X", "X", "US", 150.0).unwrap().is_closed);
    }

    #[test]
    fn a_missing_result_or_zero_price_is_an_error_not_a_quote() {
        assert!(parse_quote(r#"{"chart":{"result":null}}"#, "X", "X", "US", 0.0).is_err());
        assert!(parse_quote(&body(0.0, 100.0, 0.0, 1.0), "X", "X", "US", 0.0).is_err());
        assert!(parse_quote("not json", "X", "X", "US", 0.0).is_err());
    }

    #[tokio::test]
    async fn it_fetches_whatever_the_ticker_list_says_now() {
        let http = FakeHttp::new(|_| {
            Ok(HttpResponse {
                status: 200,
                body: body(110.0, 100.0, 0.0, 9e12),
            })
        });
        let tickers = Tickers::default();
        assert_eq!(tickers.get().len(), 13, "today's boards");
        assert!(tickers.set(vec!["AAPL".into(), "^GSPC".into()]));
        assert!(
            !tickers.set(vec!["AAPL".into(), "^GSPC".into()]),
            "no change"
        );
        let def = widget_with(Arc::new(http.clone()), system_clock(), tickers.clone());
        let d = (def.fetch)().await.unwrap();
        let quotes = d.payload["quotes"].as_array().unwrap();
        assert_eq!(quotes.len(), 2);
        let aapl = quotes.iter().find(|q| q["symbol"] == "AAPL").unwrap();
        assert_eq!(
            (aapl["label"].as_str(), aapl["market"].as_str()),
            (Some("Apple"), Some(""))
        );
        let gspc = quotes.iter().find(|q| q["symbol"] == "^GSPC").unwrap();
        assert_eq!(gspc["label"], "S&P 500", "known symbols keep their words");
        assert_eq!(http.urls.lock().unwrap().len(), 2);
    }

    /// A tile says what the picker called the symbol, never Yahoo's code for a pair.
    #[test]
    fn a_symbol_off_the_boards_is_named_in_words() {
        for (symbol, want) in [
            ("EURUSD=X", "EUR/USD"),
            ("JPY=X", "USD/JPY"),
            ("EGP=X", "USD/EGP"),
            ("TSLA", "Tesla"),
            ("BTC-USD", "Bitcoin"),
            ("^GSPC", "S&P 500"),
            // Not in the catalogue, nor a pair: the screen shows the symbol itself.
            ("VOD.L", ""),
            ("X=X", ""),
        ] {
            assert_eq!(label_of(symbol), want, "{symbol}");
        }
    }

    #[tokio::test]
    async fn one_failing_symbol_leaves_a_shorter_board_and_all_failing_is_an_error() {
        let ok = FakeHttp::new(|url| {
            if url.contains("CASE30") {
                Ok(HttpResponse {
                    status: 503,
                    body: String::new(),
                })
            } else {
                Ok(HttpResponse {
                    status: 200,
                    body: body(110.0, 100.0, 0.0, 9e12),
                })
            }
        });
        let d = (widget(Arc::new(ok), system_clock()).fetch)()
            .await
            .unwrap();
        assert_eq!(d.payload["quotes"].as_array().unwrap().len(), 12);
        assert_eq!(d.payload["isFixture"], false);

        let bad = FakeHttp::status(500);
        assert!((widget(Arc::new(bad), system_clock()).fetch)()
            .await
            .is_err());
    }
}
