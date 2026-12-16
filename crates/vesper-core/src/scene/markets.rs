//! MARKETS (US) and MONEY (Egypt, metals, oil): big tiles. Each carries the price, the day's change
//! (a triangle and a percentage) and the time Yahoo stamped on it. A symbol with no reading says so;
//! nothing is ever filled in.
//!
//! Which symbols, and in what order, is the layout's (`markets`, `money`); the defaults are the
//! boards below. A symbol the wall has no words for is named by its quote's label (else the
//! symbol itself) and its unit line says the currency it is priced in.

use super::{stack, Ctx, Row, Screen};
use crate::font::{Anchor, Face};
use crate::timez;
use crate::widgets::{Opts, Region, Scope, Widget};
use vesper_types::{
    Choice, DataKey, HolidayKind, Layout, OptionSpec, Quote, Size, WidgetSet, MAX_TICKERS,
};

/// One tile: Yahoo symbol, label, the line under the price, a suffix on the price, and whether the
/// price is a rate (its change is shown in points, not percent).
struct Spec {
    sym: &'static str,
    label: &'static str,
    unit: &'static str,
    suffix: &'static str,
    rate: bool,
}

const fn spec(sym: &'static str, label: &'static str, unit: &'static str) -> Spec {
    Spec {
        sym,
        label,
        unit,
        suffix: "",
        rate: false,
    }
}

/// US: the big indices, then volatility, the 10-year yield and the dollar.
const US: [Spec; 7] = [
    spec("^GSPC", "S&P 500", "index points"),
    spec("^DJI", "DOW", "index points"),
    spec("^IXIC", "NASDAQ", "index points"),
    spec("^RUT", "RUSSELL 2000", "index points"),
    spec("^VIX", "VIX", "fear gauge"),
    Spec {
        sym: "^TNX",
        label: "US 10Y",
        unit: "ten-year yield",
        suffix: "%",
        rate: true,
    },
    spec("DX-Y.NYB", "DOLLAR INDEX", "vs other majors"),
];

/// Egypt, metals and oil.
const MONEY: [Spec; 6] = [
    spec("^CASE30", "EGX30", "index points"),
    spec("EGP=X", "USD/EGP", "EGP per US dollar"),
    spec("GC=F", "GOLD", "US dollars an ounce"),
    spec("SI=F", "SILVER", "US dollars an ounce"),
    spec("BZ=F", "BRENT", "US dollars a barrel"),
    spec("CL=F", "WTI", "US dollars a barrel"),
];

/// 49281.2 -> "49,281"; 56.04 -> "56.04". Big index levels drop the decimals.
fn price(v: f64) -> String {
    if v >= 1000.0 {
        grouped(v.round() as i64)
    } else {
        format!("{v:.2}")
    }
}

/// 49281 -> "49,281".
fn grouped(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A price with the decimals a ticker asks for: `auto` (none from 1,000 up, else two), `0`, `2`.
fn price_with(v: f64, decimals: &str) -> String {
    match decimals {
        "0" => grouped(v.round() as i64),
        "2" => {
            let cents = (v.abs() * 100.0).round() as i64;
            let sign = if v < 0.0 { "-" } else { "" };
            format!("{sign}{}.{:02}", grouped(cents / 100), cents % 100)
        }
        _ => price(v),
    }
}

/// The board's symbols on this screen: MONEY's list on MONEY, MARKETS's everywhere else.
fn board_symbols(layout: &Layout, screen: Screen) -> &[String] {
    if screen == Screen::Money {
        &layout.money
    } else {
        &layout.markets
    }
}

/// A board's symbols: its own, else the screen's list in the layout.
fn symbols(o: &Opts, l: &Layout, s: Screen) -> Vec<String> {
    o.strs("symbols")
        .unwrap_or_else(|| board_symbols(l, s).to_vec())
}

/// Quotes the wall can show: real ones (never the fixture).
fn live_quotes(w: &WidgetSet) -> Vec<&Quote> {
    w.markets
        .as_ref()
        .filter(|m| !m.payload.is_fixture)
        .map(|m| m.payload.quotes.iter().collect())
        .unwrap_or_default()
}

/// Up to eight tiles in a four by two grid, and a note on where the prices come from.
pub struct TickerBoard;

impl Widget for TickerBoard {
    fn kind(&self) -> &'static str {
        "ticker-board"
    }
    fn name(&self) -> &'static str {
        "Board"
    }
    fn icon(&self) -> &'static str {
        "board"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::Hero]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        // Four tiles across, each wide enough for "RUSSELL 2000" and a five-figure price.
        (1240.0, 600.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::symbols("symbols", "Symbols", MAX_TICKERS as i64).inherit("markets"),
            OptionSpec::toggle("closed", "Closed", true),
        ]
    }
    fn needs(&self, o: &Opts, l: &Layout, s: Screen) -> Vec<DataKey> {
        symbols(o, l, s)
            .into_iter()
            .map(|symbol| DataKey::Quote { symbol })
            .collect()
    }
    fn has_data(&self, o: &Opts, s: Scope) -> bool {
        !symbols(o, s.layout, s.screen).is_empty() && !live_quotes(s.widgets).is_empty()
    }
    fn shows_holidays(&self, _o: &Opts, l: &Layout, _s: Screen) -> bool {
        l.calendar.holidays.markets
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let mut syms = symbols(o, cx.m.layout, cx.sch.screen);
        if !o.flag("closed") {
            let quotes = live_quotes(cx.m.widgets);
            syms.retain(|s| !quotes.iter().any(|q| q.symbol == *s && q.is_closed));
        }
        board(cx, r, &syms);
        r.h
    }
}

/// One symbol's tile.
pub struct Ticker;

impl Widget for Ticker {
    fn kind(&self) -> &'static str {
        "ticker"
    }
    fn name(&self) -> &'static str {
        "Ticker"
    }
    fn icon(&self) -> &'static str {
        "ticker"
    }
    fn sizes(&self) -> &'static [Size] {
        &[Size::S]
    }
    fn min_size(&self, _size: Size) -> (f32, f32) {
        (300.0, 300.0)
    }
    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::symbol("symbol", "Symbol", "^GSPC"),
            OptionSpec::text("label", "Label", 14),
            OptionSpec::choice(
                "decimals",
                "Decimals",
                "auto",
                vec![
                    Choice::new("auto", "Auto").example("49,281"),
                    Choice::new("0", "None").example("56"),
                    Choice::new("2", "Two").example("56.04"),
                ],
            ),
        ]
    }
    fn needs(&self, o: &Opts, _l: &Layout, _s: Screen) -> Vec<DataKey> {
        o.str("symbol")
            .map(|s| DataKey::Quote { symbol: s.into() })
            .into_iter()
            .collect()
    }
    fn shows_holidays(&self, _o: &Opts, l: &Layout, _s: Screen) -> bool {
        l.calendar.holidays.markets
    }
    fn has_data(&self, o: &Opts, s: Scope) -> bool {
        o.str("symbol")
            .is_some_and(|sym| live_quotes(s.widgets).iter().any(|q| q.symbol == sym))
    }
    fn draw(&self, cx: &mut Ctx, r: &Region, o: &Opts) -> f32 {
        let sym = o.str("symbol").unwrap_or("^GSPC").to_string();
        let quotes = live_quotes(cx.m.widgets)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let refs: Vec<&Quote> = quotes.iter().collect();
        let mut t = tile(&sym, &refs);
        if let Some(label) = o.str("label").map(str::trim).filter(|l| !l.is_empty()) {
            t.label = label.to_uppercase();
        }
        t.decimals = o.str("decimals").unwrap_or("auto").into();
        draw_tile(cx, r.x, r.y, r.w, r.h, &t, &refs);
        r.h
    }
}

/// One tile's words, from the known boards or, for any other symbol, from its quote.
struct Tile {
    sym: String,
    label: String,
    unit: String,
    suffix: &'static str,
    rate: bool,
    /// `auto`, `0` or `2`.
    decimals: String,
}

fn tile(sym: &str, quotes: &[&Quote]) -> Tile {
    if let Some(sp) = US.iter().chain(MONEY.iter()).find(|s| s.sym == sym) {
        return Tile {
            sym: sp.sym.into(),
            label: sp.label.into(),
            unit: sp.unit.into(),
            suffix: sp.suffix,
            rate: sp.rate,
            decimals: "auto".into(),
        };
    }
    let q = quotes.iter().find(|q| q.symbol == sym);
    Tile {
        sym: sym.into(),
        label: q
            .map(|q| q.label.trim())
            .filter(|l| !l.is_empty())
            .unwrap_or(sym)
            .to_uppercase(),
        unit: q
            .and_then(|q| q.currency.as_deref())
            .map(|c| format!("price in {c}"))
            .unwrap_or_default(),
        suffix: "",
        rate: false,
        decimals: "auto".into(),
    }
}

/// A tile's size on the boards it was drawn for (MARKETS's four by two): a smaller tile lays
/// itself out to fit (`compact_tile`).
const TILE_W: f32 = 300.0;
const TILE_H: f32 = 321.0;
/// The narrowest a board's tile gets before the board drops to fewer columns.
const TILE_MIN_W: f32 = 250.0;

fn board(cx: &mut Ctx, reg: &Region, syms: &[String]) {
    let all: Vec<Quote> = live_quotes(cx.m.widgets).into_iter().cloned().collect();
    let quotes: Vec<&Quote> = all.iter().collect();
    let specs: Vec<Tile> = syms.iter().map(|s| tile(s, &quotes)).collect();
    let gap = 8.0f32;
    // Four across as designed; a narrower board (a bigger text size) takes three or two, and
    // the symbols that no longer fit are counted in the note tile ("+2 more").
    let cols = [4usize, 3, 2]
        .into_iter()
        .find(|c| (reg.w - gap * (*c as f32 - 1.0)) / *c as f32 >= TILE_MIN_W)
        .unwrap_or(2);
    let tw = (reg.w - gap * (cols as f32 - 1.0)) / cols as f32;
    let th = (reg.h - gap) / 2.0;
    let cells = cols * 2;
    let shown = if specs.len() > cells {
        cells - 1
    } else {
        specs.len()
    };
    let more = specs.len() - shown;
    let mut i = 0usize;
    while i < cells {
        let (c, r) = (i % cols, i / cols);
        let (x, y) = (reg.x + c as f32 * (tw + gap), reg.y + r as f32 * (th + gap));
        let Some(sp) = specs.get(i).filter(|_| i < shown) else {
            // The note tile takes every remaining cell of the row.
            let span = (cols - c) as f32;
            info(cx, x, y, tw * span + gap * (span - 1.0), th, more);
            break;
        };
        i += 1;
        draw_tile(cx, x, y, tw, th, sp, &quotes);
    }
}

/// One tile: the name, the price as big as it fits, the unit, the day's change, the time.
#[allow(clippy::too_many_arguments)]
fn draw_tile(cx: &mut Ctx, x: f32, y: f32, tw: f32, th: f32, sp: &Tile, quotes: &[&Quote]) {
    let p = cx.pal;
    if let Some(q) = quotes.iter().find(|q| q.symbol == sp.sym) {
        if let Some(name) = closed_today(cx, q) {
            return closed_tile(cx, (x, y, tw, th), sp, q, &name);
        }
    }
    if th < TILE_H - 0.5 || tw < TILE_W {
        return compact_tile(cx, x, y, tw, th, sp, quotes);
    }
    {
        let label = sp.label.as_str();
        let q = quotes.iter().find(|q| q.symbol == sp.sym);
        let inner = tw - 40.0;
        // CLOSED beside the name when both fit with the name near its size, else at the end of
        // the unit's line.
        let sign_w = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, "CLOSED") + 12.0;
        let closed_up = q.is_some_and(|q| q.is_closed)
            && cx.cv.measure(cx.fonts, Face::Black, 30.0, 1.0, label) + sign_w <= inner;
        let name_w = if closed_up { inner - sign_w } else { tw - 28.0 };
        let name = cx.fit_size(Face::Black, 34.0, 22.0, 1.0, name_w, label);
        cx.block(x, y, tw, th, p.paper);
        cx.t(
            Face::Black,
            name,
            1.0,
            Anchor::Left,
            x + 20.0,
            y + 52.0,
            p.ink,
            1.0,
            label,
        );
        let Some(q) = q else {
            cx.t(
                Face::Black,
                44.0,
                0.0,
                Anchor::Left,
                x + 20.0,
                y + 150.0,
                p.mute,
                1.0,
                "no reading",
            );
            return;
        };
        if q.is_closed {
            cx.t(
                Face::Black,
                22.0,
                1.5,
                Anchor::Right,
                x + tw - 20.0,
                y + if closed_up { 50.0 } else { 184.0 },
                p.mute,
                1.0,
                "CLOSED",
            );
        }
        // The price, as big as the tile lets it be.
        let text = format!("{}{}", price_with(q.last, &sp.decimals), sp.suffix);
        let mut size = 80.0;
        while size > 40.0 && cx.cv.measure(cx.fonts, Face::Black, size, -1.0, &text) > tw - 40.0 {
            size -= 4.0;
        }
        cx.t(
            Face::Black,
            size,
            -1.0,
            Anchor::Left,
            x + 18.0,
            y + 148.0,
            p.ink,
            1.0,
            &text,
        );
        // The unit gives its line up to a CLOSED it would run into.
        let unit_w = cx.cv.measure(cx.fonts, Face::Bold, 24.0, 0.0, &sp.unit);
        if !q.is_closed || closed_up || unit_w + sign_w <= inner {
            cx.t(
                Face::Bold,
                24.0,
                0.0,
                Anchor::Left,
                x + 20.0,
                y + 184.0,
                p.mute,
                1.0,
                &sp.unit,
            );
        }
        // The day's change.
        let up = q.change_pct > 0.005;
        let down = q.change_pct < -0.005;
        let col = if up {
            p.ok
        } else if down {
            p.red
        } else {
            p.mute
        };
        // The signal colour where it reads on the tile, else ink: a fall was dark red on dark
        // paper at night (1.29:1). The triangle's direction says up or down at every hour.
        let col = p.legible(col, p.paper);
        let (tx, ty) = (x + 38.0, y + 232.0);
        if up {
            cx.cv.polygon(
                &[
                    (tx - 18.0, ty + 14.0),
                    (tx + 18.0, ty + 14.0),
                    (tx, ty - 22.0),
                ],
                col,
                1.0,
            );
        } else if down {
            cx.cv.polygon(
                &[
                    (tx - 18.0, ty - 22.0),
                    (tx + 18.0, ty - 22.0),
                    (tx, ty + 14.0),
                ],
                col,
                1.0,
            );
        }
        cx.t(
            Face::Black,
            52.0,
            0.0,
            Anchor::Left,
            x + 70.0,
            y + 246.0,
            col,
            1.0,
            &if sp.rate {
                format!("{:.2} pts", q.change_abs.abs())
            } else {
                format!("{:.2}%", q.change_pct.abs())
            },
        );
        let sign = if q.change_abs < 0.0 { "-" } else { "+" };
        let abs = if q.change_abs.abs() >= 100.0 {
            format!("{:.0}", q.change_abs.abs())
        } else {
            format!("{:.2}", q.change_abs.abs())
        };
        let line = if sp.rate {
            "vs yesterday".to_string()
        } else {
            format!("{sign}{abs} today")
        };
        // The move in points beside the time it was struck: smaller where the time is long (a
        // 12-hour clock), and left out where even that does not fit, as in `compact_tile`.
        let time = q.as_of.map(|t| cx.hm(&timez::local(t, cx.tz)));
        let time_w = time.as_ref().map_or(0.0, |t| {
            cx.cv.measure(cx.fonts, Face::Bold, 22.0, 0.0, t) + 12.0
        });
        let size = cx.fit_size(Face::Bold, 28.0, 22.0, 0.0, inner - time_w, &line);
        if cx.cv.measure(cx.fonts, Face::Bold, size, 0.0, &line) <= inner - time_w {
            cx.t(
                Face::Bold,
                size,
                0.0,
                Anchor::Left,
                x + 20.0,
                y + 294.0,
                p.ink,
                1.0,
                &line,
            );
        }
        if let Some(t) = time {
            cx.t(
                Face::Bold,
                22.0,
                0.0,
                Anchor::Right,
                x + tw - 20.0,
                y + 294.0,
                p.mute,
                1.0,
                &t,
            );
        }
    }
}

/// Where the prices come from, in the cells the board leaves over: titled with the screen's own
/// name, the times in the home place's zone.
fn info(cx: &mut Ctx, x: f32, y: f32, w: f32, h: f32, more: usize) {
    let p = cx.pal;
    cx.block(x, y, w, h, p.black);
    let title = cx.sch.screen.title(cx.m.layout);
    if h < TILE_H - 0.5 || more > 0 {
        return compact_info(cx, (x, y, w, h), &title, more);
    }
    cx.t(
        Face::Black,
        26.0,
        2.0,
        Anchor::Left,
        x + 20.0,
        y + 50.0,
        p.accent,
        1.0,
        &title,
    );
    let city = cx
        .home_place_name()
        .unwrap_or_else(|| super::now::cap(&crate::geo::label_for_zone(&cx.m.layout.zones.home)));
    // The board's own line breaks, which read best; a longer city name wraps afresh.
    let lines: Vec<String> = if w > 400.0 {
        vec![
            "Checked every minute. Times are when".into(),
            format!("the price was struck, in {city} time."),
            "Source: Yahoo Finance.".into(),
        ]
    } else {
        vec![
            "Checked every".into(),
            "minute. Times are".into(),
            "when the price was".into(),
            format!("struck, in {city}"),
            "time. Source:".into(),
            "Yahoo Finance.".into(),
        ]
    };
    let width = w - 40.0;
    let fits = lines
        .iter()
        .all(|l| cx.cv.measure(cx.fonts, Face::Bold, 26.0, 0.0, l) <= width);
    let lines = if fits {
        lines
    } else {
        super::wrap(
            cx,
            Face::Bold,
            26.0,
            width,
            &format!(
                "Checked every minute. Times are when the price was struck, in {city} time. \
                 Source: Yahoo Finance."
            ),
        )
    };
    for (i, line) in lines.iter().enumerate() {
        cx.t(
            Face::Bold,
            26.0,
            0.0,
            Anchor::Left,
            x + 20.0,
            y + 100.0 + i as f32 * 36.0,
            p.white,
            1.0,
            line,
        );
    }
}

/// The change line's words: "0.21%" (or "0.03 pts" for a rate) and the day's move in points.
fn change_words(sp: &Tile, q: &Quote) -> (String, String) {
    let pct = if sp.rate {
        format!("{:.2} pts", q.change_abs.abs())
    } else {
        format!("{:.2}%", q.change_pct.abs())
    };
    let sign = if q.change_abs < 0.0 { "-" } else { "+" };
    let abs = if q.change_abs.abs() >= 100.0 {
        format!("{:.0}", q.change_abs.abs())
    } else {
        format!("{:.2}", q.change_abs.abs())
    };
    let line = if sp.rate {
        "vs yesterday".to_string()
    } else {
        format!("{sign}{abs} today")
    };
    (pct, line)
}

/// A tile smaller than the board's (a bigger text size): the same readings stacked to fit. The
/// unit line goes first, then the day's move in points; the name, the price, the change and the
/// time it was struck stay (every number keeps its time).
#[allow(clippy::too_many_arguments)]
fn compact_tile(cx: &mut Ctx, x: f32, y: f32, tw: f32, th: f32, sp: &Tile, quotes: &[&Quote]) {
    let p = cx.pal;
    cx.block(x, y, tw, th, p.paper);
    let inner = tw - 36.0;
    let q = quotes.iter().find(|q| q.symbol == sp.sym);
    let label_w = cx.cv.measure(cx.fonts, Face::Black, 22.0, 1.5, "CLOSED") + 12.0;
    let closed = q.is_some_and(|q| q.is_closed);
    // CLOSED beside the name when both fit, else on the time line.
    let closed_up =
        closed && cx.cv.measure(cx.fonts, Face::Black, 24.0, 1.0, &sp.label) + label_w <= inner;
    let name_w = if closed_up { inner - label_w } else { inner };
    let name = cx.fit_size(Face::Black, 34.0, 22.0, 1.0, name_w, &sp.label);
    let Some(q) = q else {
        let mut rows = vec![
            Row::new(sp.label.clone(), Face::Black, name, 22.0),
            Row::new("no reading", Face::Black, 44.0, 26.0),
        ];
        let at = cx.stack_in(inner, th, 18.0, 10.0, &mut rows);
        draw_rows(cx, x + 18.0, y, &rows, &at, &[p.ink, p.mute], &[1.0, 0.0]);
        return;
    };
    let price = format!("{}{}", price_with(q.last, &sp.decimals), sp.suffix);
    let (pct, today) = change_words(sp, q);
    let time = q.as_of.map(|t| cx.hm(&timez::local(t, cx.tz)));
    let bottom = match (&time, closed && !closed_up) {
        (Some(t), true) => format!("CLOSED {t}"),
        (Some(t), false) => t.clone(),
        (None, true) => "CLOSED".to_string(),
        (None, false) => String::new(),
    };
    let price_max = cx.fit_size(Face::Black, 80.0, 36.0, -1.0, inner, &price);
    let pct_max = cx.fit_size(Face::Black, 52.0, 26.0, 0.0, inner - 52.0, &pct);
    // The unit line only where it fits across at 22 or more.
    let unit_size = cx.fit_size(Face::Bold, 24.0, 22.0, 0.0, inner, &sp.unit);
    let unit = (!sp.unit.is_empty()
        && cx
            .cv
            .measure(cx.fonts, Face::Bold, unit_size, 0.0, &sp.unit)
            <= inner)
        .then_some(unit_size);
    let mut rows = vec![
        Row::new(sp.label.clone(), Face::Black, name, 22.0),
        Row::new(price.clone(), Face::Black, price_max, 36.0),
        Row::new(pct.clone(), Face::Black, pct_max, 26.0),
        Row::new(bottom.clone(), Face::Bold, 24.0, 22.0),
    ];
    if let Some(us) = unit {
        rows.insert(
            3,
            Row::new(sp.unit.clone(), Face::Bold, us, 22.0).optional(),
        );
    }
    let at = stack(&rows, th, 16.0, 8.0);
    let (unit_at, bottom_at) = if unit.is_some() {
        (at[3], at[4])
    } else {
        (None, at[3])
    };
    let col = {
        let c = if q.change_pct > 0.005 {
            p.ok
        } else if q.change_pct < -0.005 {
            p.red
        } else {
            p.mute
        };
        p.legible(c, p.paper)
    };
    let up = q.change_pct > 0.005;
    let down = q.change_pct < -0.005;
    let lx = x + 18.0;
    if let Some((b, s)) = at[0] {
        cx.t(
            Face::Black,
            s,
            1.0,
            Anchor::Left,
            lx,
            y + b,
            p.ink,
            1.0,
            &sp.label,
        );
        if closed_up {
            cx.t(
                Face::Black,
                22.0,
                1.5,
                Anchor::Right,
                x + tw - 18.0,
                y + b,
                p.mute,
                1.0,
                "CLOSED",
            );
        }
    }
    if let Some((b, s)) = at[1] {
        cx.t(
            Face::Black,
            s,
            -1.0,
            Anchor::Left,
            lx - 2.0,
            y + b,
            p.ink,
            1.0,
            &price,
        );
    }
    if let Some((b, s)) = at[2] {
        // The triangle beside the figure, as tall as its capitals.
        let (h, tx) = (0.7 * s, lx + 0.35 * s);
        let (top, foot) = (y + b - h, y + b);
        let half = 0.35 * s;
        if up {
            cx.cv
                .polygon(&[(tx - half, foot), (tx + half, foot), (tx, top)], col, 1.0);
        } else if down {
            cx.cv
                .polygon(&[(tx - half, top), (tx + half, top), (tx, foot)], col, 1.0);
        }
        let px = if up || down { lx + 0.85 * s } else { lx };
        cx.t(Face::Black, s, 0.0, Anchor::Left, px, y + b, col, 1.0, &pct);
    }
    if let Some((b, s)) = unit_at {
        cx.t(
            Face::Bold,
            s,
            0.0,
            Anchor::Left,
            lx,
            y + b,
            p.mute,
            1.0,
            &sp.unit,
        );
    }
    if let Some((b, s)) = bottom_at {
        // The time on the right; the day's move in points on the left where it fits.
        let tw_right = cx.cv.measure(cx.fonts, Face::Bold, s, 0.0, &bottom);
        cx.t(
            Face::Bold,
            s,
            0.0,
            Anchor::Right,
            x + tw - 18.0,
            y + b,
            p.mute,
            1.0,
            &bottom,
        );
        if cx.cv.measure(cx.fonts, Face::Bold, s, 0.0, &today) + tw_right + 16.0 <= inner {
            cx.t(
                Face::Bold,
                s,
                0.0,
                Anchor::Left,
                lx,
                y + b,
                p.ink,
                1.0,
                &today,
            );
        }
    }
}

/// The exchange a quote's market trades on and that exchange's zone, for its closures.
fn exchange_of(market: &str) -> Option<(&'static str, &'static str)> {
    match market {
        "US" => Some(("NYSE", "America/New_York")),
        "EGX" => Some(("EGX", "Africa/Cairo")),
        _ => None,
    }
}

/// The holiday the quote's exchange is closed for today (by the exchange's own date), when the
/// layout shows market closures.
fn closed_today(cx: &Ctx, q: &Quote) -> Option<String> {
    if !cx.m.layout.calendar.holidays.markets {
        return None;
    }
    let (ex, zone) = exchange_of(&q.market)?;
    let h = cx.m.widgets.holidays.as_ref()?;
    let today = timez::local(cx.m.now, timez::zone(zone)).date();
    h.payload
        .items
        .iter()
        .find(|x| {
            x.kind == HolidayKind::Market && x.exchange.as_deref() == Some(ex) && x.covers(&today)
        })
        .map(|x| x.name.clone())
}

/// A tile whose exchange is closed for a holiday: the name, "Closed today" where the price was,
/// the holiday, and the last close quieter beneath with the time it was struck.
fn closed_tile(
    cx: &mut Ctx,
    (x, y, tw, th): (f32, f32, f32, f32),
    sp: &Tile,
    q: &Quote,
    why: &str,
) {
    let p = cx.pal;
    cx.block(x, y, tw, th, p.paper);
    let inner = tw - 36.0;
    let last = format!("Last {}{}", price_with(q.last, &sp.decimals), sp.suffix);
    let time = q
        .as_of
        .map(|t| cx.hm(&timez::local(t, cx.tz)))
        .unwrap_or_default();
    let mut rows = vec![
        Row::new(sp.label.clone(), Face::Black, 34.0, 22.0),
        Row::new("Closed today", Face::Black, 52.0, 26.0),
        Row::new(why, Face::Bold, 28.0, 22.0),
        Row::new(format!("{last}  {time}"), Face::Bold, 24.0, 22.0).optional(),
    ];
    let at = cx.stack_in(inner, th, 18.0, 10.0, &mut rows);
    // Spread over the tile as the price's tile is: the name at the top, the closure in the
    // middle, the last close at the foot.
    let used = at.iter().flatten().map(|(b, _)| *b).fold(0.0f32, f32::max) + 18.0;
    let spare = (th - used).max(0.0);
    let lx = x + 18.0;
    for (i, (row, a)) in rows.iter().zip(&at).enumerate() {
        let Some((b, s)) = a else { continue };
        let b = &(b + match i {
            0 => 0.0,
            3 => spare,
            _ => spare / 2.0,
        });
        match i {
            3 => {
                cx.t(
                    Face::Bold,
                    *s,
                    0.0,
                    Anchor::Left,
                    lx,
                    y + b,
                    p.mute,
                    1.0,
                    &last,
                );
                if !time.is_empty() {
                    cx.t(
                        Face::Bold,
                        *s,
                        0.0,
                        Anchor::Right,
                        x + tw - 18.0,
                        y + b,
                        p.mute,
                        1.0,
                        &time,
                    );
                }
            }
            _ => {
                let (c, track) = match i {
                    0 => (p.ink, 1.0),
                    1 => (p.ink, -1.0),
                    _ => (p.mute, 0.0),
                };
                cx.t(
                    row.face,
                    *s,
                    track,
                    Anchor::Left,
                    lx,
                    y + b,
                    c,
                    1.0,
                    &row.text,
                );
            }
        }
    }
}

/// Rows `stack` placed, drawn left at `x` from the box's top `y`, each in its colour and
/// tracking (the last colour and tracking for the rest).
fn draw_rows(
    cx: &mut Ctx,
    x: f32,
    y: f32,
    rows: &[Row],
    at: &[Option<(f32, f32)>],
    colours: &[crate::palette::Rgb],
    tracks: &[f32],
) {
    for (i, (r, a)) in rows.iter().zip(at).enumerate() {
        let Some((b, s)) = a else { continue };
        let c = colours[i.min(colours.len() - 1)];
        let t = tracks[i.min(tracks.len() - 1)];
        cx.t(r.face, *s, t, Anchor::Left, x, y + b, c, 1.0, &r.text);
    }
}

/// The note tile, smaller than the board's or counting symbols that did not fit: the screen's
/// name, "+N more", and where the prices come from and in which zone their times are, wrapped
/// to fit (the source is never dropped).
fn compact_info(cx: &mut Ctx, (x, y, w, h): (f32, f32, f32, f32), title: &str, more: usize) {
    let p = cx.pal;
    let city = cx
        .home_place_name()
        .unwrap_or_else(|| super::now::cap(&crate::geo::label_for_zone(&cx.m.layout.zones.home)));
    let inner = w - 36.0;
    let mut rows = vec![Row::new(title, Face::Black, 26.0, 22.0).optional()];
    if more > 0 {
        rows.push(Row::new(format!("+{more} more"), Face::Black, 44.0, 26.0));
    }
    let note = format!("Yahoo Finance, checked every minute. Times in {city} time.");
    let mut size = 26.0;
    let lines = loop {
        let lines = super::wrap(cx, Face::Bold, size, inner, &note);
        let rows_h: f32 = lines.len() as f32 * size * 1.2;
        if rows_h <= h - 40.0 || size <= 22.0 {
            break lines;
        }
        size -= 2.0;
    };
    for l in &lines {
        rows.push(Row::new(l.clone(), Face::Bold, size, size));
    }
    let at = cx.stack_in(inner, h, 16.0, 6.0, &mut rows);
    for (i, (r, a)) in rows.iter().zip(&at).enumerate() {
        let Some((b, s)) = a else { continue };
        let (c, t) = match i {
            0 => (p.accent, 2.0),
            1 if more > 0 => (p.white, 0.0),
            _ => (p.white, 0.0),
        };
        cx.t(
            r.face,
            *s,
            t,
            Anchor::Left,
            x + 18.0,
            y + b,
            c,
            1.0,
            &r.text,
        );
    }
}
