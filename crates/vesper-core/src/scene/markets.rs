//! MARKETS (US) and MONEY (Egypt, metals, oil): big tiles. Each carries the price, the day's change
//! (a triangle and a percentage) and the time Yahoo stamped on it. A symbol with no reading says so;
//! nothing is ever filled in.
//!
//! Which symbols, and in what order, is the layout's (`markets`, `money`); the defaults are the
//! boards below. A symbol the wall has no words for is named by its quote's label (else the
//! symbol itself) and its unit line says the currency it is priced in.

use super::{names, stack, Ctx, Row, Screen};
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

/// The decimal place of a number's first figure: 4 for 0.0001, 0 from 1 up.
fn place(v: f64) -> usize {
    (1..8)
        .find(|d| v.abs() * 10f64.powi(*d) >= 0.9999)
        .filter(|_| v.abs() < 1.0)
        .unwrap_or(if v.abs() < 1.0 { 8 } else { 0 }) as usize
}

/// The decimals a price needs to say anything: none from 1,000 up, four for a pair of
/// currencies under 10 (EUR/USD 1.0834), three figures under 1 (0.000123), else two.
fn decimals(sym: &str, v: f64) -> usize {
    let v = v.abs();
    let pair = sym.ends_with("=X") && v < 10.0;
    if v >= 999.995 {
        0
    } else if pair || v > 0.0 && v < 1.0 {
        // 0.0001, not 0.000100.
        let d = (place(v) + 2).clamp(4, 8);
        let s = format!("{v:.d$}");
        let least = if pair { 4 } else { 2 };
        (s.trim_end_matches('0').len().saturating_sub(2)).max(least)
    } else {
        2
    }
}

/// `v` with `d` decimals and its thousands grouped, its minus sign if it has one.
fn figure(v: f64, d: usize) -> String {
    let s = format!("{:.d$}", v.abs());
    let (whole, rest) = s.split_at(s.find('.').unwrap_or(s.len()));
    let sign = if v < 0.0 { "-" } else { "" };
    format!("{sign}{}{rest}", grouped(whole.parse().unwrap_or(0)))
}

/// A tile's price with the decimals its ticker asks for: `auto` (what the price needs), `0`, `2`.
fn price(sp: &Tile, v: f64) -> String {
    let d = match sp.decimals.as_str() {
        "0" => 0,
        "2" => 2,
        _ => decimals(&sp.sym, v),
    };
    format!("{}{}", figure(v, d), sp.suffix)
}

/// The move in the price's own unit, signed: as fine as the price, and never "0.00" for a move
/// that was one.
fn moved(sp: &Tile, q: &Quote) -> String {
    let (v, last) = (q.change_abs, q.last);
    if v.abs() < 5e-9 {
        return figure(0.0, decimals(&sp.sym, last).clamp(2, 4));
    }
    let d = if v.abs() >= 99.995 {
        0
    } else {
        let d = decimals(&sp.sym, last).max(2);
        let shown = v.abs() * 10f64.powi(d as i32) >= 0.5;
        if shown {
            d
        } else {
            place(v)
        }
    };
    format!("{}{}", if v < 0.0 { "" } else { "+" }, figure(v, d))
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
        let (name, label) = label_fit(cx, name_w, label);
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
            &label,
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
        let text = price(sp, q.last);
        let mut size = 80.0;
        while size > 24.0 && cx.cv.measure(cx.fonts, Face::Black, size, -1.0, &text) > tw - 40.0 {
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
        let (up, down) = direction(sp, q);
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
        let (pct, lines) = change_words(cx, sp, q);
        let size = cx.fit_size(Face::Black, 52.0, 26.0, 0.0, tw - 76.0, &pct);
        cx.t(
            Face::Black,
            size,
            0.0,
            Anchor::Left,
            x + 70.0,
            y + 246.0,
            col,
            1.0,
            &pct,
        );
        // The move in points beside the time it was struck, with its day where that fits:
        // smaller where the time is long (a 12-hour clock), then without its own day, and left
        // out where even that does not fit, as in `compact_tile`.
        let width = |cx: &mut Ctx, s: &str| cx.cv.measure(cx.fonts, Face::Bold, 22.0, 0.0, s);
        let (mut line, mut time, mut room) = (lines[0].clone(), None, inner);
        if let Some((day, hm)) = times(cx, q) {
            let pairs = [
                (&lines[0], &day),
                (&lines[0], &hm),
                (&lines[1], &day),
                (&String::new(), &day),
            ];
            for (l, t) in pairs {
                (line, room) = (l.clone(), inner - width(cx, t) - 12.0);
                time = Some(t.clone());
                if width(cx, l) <= room {
                    break;
                }
            }
        }
        let size = cx.fit_size(Face::Bold, 28.0, 22.0, 0.0, room, &line);
        if !line.is_empty() && cx.cv.measure(cx.fonts, Face::Bold, size, 0.0, &line) <= room {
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
        if let Some(t) = &time {
            cx.t(
                Face::Bold,
                22.0,
                0.0,
                Anchor::Right,
                x + tw - 20.0,
                y + 294.0,
                p.mute,
                1.0,
                t,
            );
        }
    }
}

/// A tile's name in `width`: 34 down to 22, then as many of its words as fit.
fn label_fit(cx: &mut Ctx, width: f32, label: &str) -> (f32, String) {
    // The names are tracked a unit a letter.
    let z = cx.fit_size(Face::Black, 34.0, 22.0, 1.0, width, label);
    if cx.cv.measure(cx.fonts, Face::Black, z, 1.0, label) <= width {
        return (z, label.to_string());
    }
    let width = width - label.chars().count() as f32;
    let (z, name) = names::fit(cx, Face::Black, (22.0, 22.0), width, 1, label, &[]);
    (z, name.concat())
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

/// The change line's words: "0.21%" (or "0.03 pts" for a rate), and the day's move with its day
/// ("+16.40 today", "+16.40 Fri" once that day is over), long and short.
fn change_words(cx: &Ctx, sp: &Tile, q: &Quote) -> (String, [String; 2]) {
    let day = day_struck(cx, q);
    if sp.rate {
        let line = day.map_or("vs yesterday".to_string(), |d| format!("on {d}"));
        let pts = format!("{:.2} pts", q.change_abs.abs());
        return (pts, [line, String::new()]);
    }
    let (day, by) = (day.unwrap_or("today".into()), moved(sp, q));
    (
        format!("{}%", figure(q.change_pct.abs(), 2)),
        [format!("{by} {day}"), by],
    )
}

/// The day a quote is from when that is not today, by its exchange's calendar (else the
/// wall's): "Fri", or "2 Oct" once the weekday would not tell.
fn day_struck(cx: &Ctx, q: &Quote) -> Option<String> {
    let tz = exchange_of(&q.market).map_or(cx.tz, |(_, zone)| timez::zone(zone));
    let (now, then) = (timez::local(cx.m.now, tz), timez::local(q.as_of?, tz));
    let date = |l: &timez::Local| chrono::NaiveDate::from_ymd_opt(l.year, l.month, l.day);
    match (date(&now)? - date(&then)?).num_days() {
        ..=0 => None,
        1..=6 => Some(super::now::cap(timez::weekday_short(then.weekday))),
        _ => Some(crate::format::short_date(cx.m.formats().date, &then)),
    }
}

/// When a quote was struck, in the wall's time: with its day ("Fri 23:00") and without.
fn times(cx: &Ctx, q: &Quote) -> Option<(String, String)> {
    let t = timez::local(q.as_of?, cx.tz);
    let hm = cx.hm(&t);
    // A price from ahead of the wall's clock is no other day's.
    let day = if q.as_of? > cx.m.now {
        hm.clone()
    } else {
        crate::format::when(cx.m.formats(), &timez::local(cx.m.now, cx.tz), &t)
    };
    Some((day, hm))
}

/// The first pair of `left` and `right` words that fit side by side, at `max` or, failing that,
/// smaller: words are given up before the size goes under 22.
fn side_by_side(
    cx: &mut Ctx,
    (max, min): (f32, f32),
    width: f32,
    pairs: &[(&str, &str)],
) -> (f32, String, String) {
    let mut last = (min, String::new(), String::new());
    for (l, r) in pairs {
        let gap = if l.is_empty() || r.is_empty() {
            0.0
        } else {
            14.0
        };
        let mut s = max;
        loop {
            let w = cx.cv.measure(cx.fonts, Face::Bold, s, 0.0, l)
                + cx.cv.measure(cx.fonts, Face::Bold, s, 0.0, r);
            last = (s, l.to_string(), r.to_string());
            if w + gap <= width {
                return last;
            }
            if s <= min {
                break;
            }
            s = (s - 1.0).max(min);
        }
    }
    last
}

/// Up, down or neither, by what the change line shows.
fn direction(sp: &Tile, q: &Quote) -> (bool, bool) {
    let v = if sp.rate { q.change_abs } else { q.change_pct };
    (v > 0.005, v < -0.005)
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
    let (name, label) = label_fit(cx, name_w, &sp.label);
    let Some(q) = q else {
        let mut rows = vec![
            Row::new(label, Face::Black, name, 22.0),
            Row::new("no reading", Face::Black, 44.0, 26.0),
        ];
        let at = cx.stack_in(inner, th, 18.0, 10.0, &mut rows);
        draw_rows(cx, x + 18.0, y, &rows, &at, &[p.ink, p.mute], &[1.0, 0.0]);
        return;
    };
    let price = price(sp, q.last);
    let (pct, lines) = change_words(cx, sp, q);
    // CLOSED goes before the time when it has no room beside the name.
    let before = |t: &str| match (closed && !closed_up, t.is_empty()) {
        (true, false) => format!("CLOSED {t}"),
        (true, true) => "CLOSED".to_string(),
        (false, _) => t.to_string(),
    };
    let (day, hm) = times(cx, q).unwrap_or_default();
    let (day, hm) = (before(&day), before(&hm));
    let price_max = cx.fit_size(Face::Black, 80.0, 24.0, -1.0, inner, &price);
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
        Row::new(label.clone(), Face::Black, name, 22.0),
        Row::new(
            price.clone(),
            Face::Black,
            price_max,
            36.0f32.min(price_max),
        ),
        Row::new(pct.clone(), Face::Black, pct_max, 26.0),
        Row::new(day.clone(), Face::Bold, 24.0, 22.0),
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
    let (up, down) = direction(sp, q);
    let col = {
        let c = if up {
            p.ok
        } else if down {
            p.red
        } else {
            p.mute
        };
        p.legible(c, p.paper)
    };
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
            &label,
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
        let pairs = [
            (lines[0].as_str(), day.as_str()),
            (&lines[0], &hm),
            (&lines[1], &day),
            ("", &day),
            ("", &hm),
        ];
        let (s, left, right) = side_by_side(cx, (s, 22.0), inner, &pairs);
        cx.t(
            Face::Bold,
            s,
            0.0,
            Anchor::Right,
            x + tw - 18.0,
            y + b,
            p.mute,
            1.0,
            &right,
        );
        if !left.is_empty() {
            cx.t(
                Face::Bold,
                s,
                0.0,
                Anchor::Left,
                lx,
                y + b,
                p.ink,
                1.0,
                &left,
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
    let price = price(sp, q.last);
    let last = format!("Last {price}");
    let (day, hm) = times(cx, q).unwrap_or_default();
    let label = label_fit(cx, inner, &sp.label).1;
    let mut rows = vec![
        Row::new(label, Face::Black, 34.0, 22.0),
        Row::new("Closed today", Face::Black, 52.0, 26.0),
        Row::new(why, Face::Bold, 28.0, 22.0),
        Row::new(format!("{last}  {day}"), Face::Bold, 24.0, 22.0).optional(),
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
                let pairs = [(&last, &day), (&last, &hm), (&price, &day), (&price, &hm)];
                let pairs = pairs.map(|(l, t)| (l.as_str(), t.as_str()));
                let (s, left, right) = side_by_side(cx, (*s, 22.0), inner, &pairs);
                cx.t(
                    Face::Bold,
                    s,
                    0.0,
                    Anchor::Left,
                    lx,
                    y + b,
                    p.mute,
                    1.0,
                    &left,
                );
                cx.t(
                    Face::Bold,
                    s,
                    0.0,
                    Anchor::Right,
                    x + tw - 18.0,
                    y + b,
                    p.mute,
                    1.0,
                    &right,
                );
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
