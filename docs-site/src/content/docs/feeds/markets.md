---
title: Market prices
description: Show stock indices, currencies, gold, oil and Bitcoin on a screen. The markets you can pick, where prices come from, and exchange holidays.
---

Two pages, MARKETS and MONEY, are boards of markets. The **Ticker** widget puts one market in a small
tile on any page. Every price has its move and its time beside it.

| Page | As Vesper ships it |
|---|---|
| MARKETS | S&P 500, Dow, Nasdaq, Russell 2000, VIX, the US 10-year yield, the dollar index |
| MONEY | EGX30, the dollar in Egyptian pounds, gold, silver, Brent, WTI |

You choose the markets on each layout's boards with the [market picker](/docs/panel/pickers/#markets).
Both pages start switched off ([layouts](/docs/panel/layouts/#the-rotation)).

## Where prices come from

Prices come from Yahoo Finance's chart endpoint, one request a minute for each symbol a screen shows. It
needs no key, but it is unofficial: Yahoo does not offer it as a public API, prices are as delayed as
Yahoo makes them, and it may change or stop working without notice. It is for personal use
([licence and credits](/docs/project/licence/)).

The day's move is measured from the close of the previous session. A market says **closed** outside its
exchange's regular session, as Yahoo gives it for that symbol. A board can leave closed markets out
(its **Closed** switch). When one symbol fails, its tile says **no reading** and the rest of the board
is unaffected. Only when every symbol fails does the whole board stay as it was, marked stale.

## The curated list

You pick markets from a fixed list and cannot type a symbol of your own. The list is
`crates/vesper-server/src/symbols.yaml`: each symbol has a plain name and its exchange, and was checked
against Yahoo by the hub's own code before it went in.

| Group | What is in it |
|---|---|
| US | The main indices, the VIX, the 10-year yield, the dollar index, the S&P 500 and Nasdaq 100 funds, seven large stocks |
| Egypt | EGX30 |
| Currency | The dollar, the euro and sterling in Egyptian pounds; the euro and sterling in dollars; the dollar in yen, Saudi riyals and UAE dirhams; Bitcoin and Ether |
| Metals | Gold, silver, platinum, palladium, copper |
| Energy | Brent, WTI, natural gas, gasoline, heating oil |

Single EGX shares are left out on purpose: their Yahoo prices were stuck at an old date when checked. To
add a symbol, add it to `symbols.yaml` and check that it is live (`cargo test -p vesper-server --
--ignored every_catalogue_symbol_is_live`).

## Closed for a holiday

When an exchange is shut for a holiday, its tiles say **Closed today** with the holiday's name, and the
last close under it. The closures are copied by hand into `crates/vesper-server/src/closures.yaml` from
each exchange's own page:

| Exchange | Years |
|---|---|
| NYSE | 2026 and 2027 |
| EGX | 2026; 2027 once EGX publishes it |

Days with an early close are not in the list. AHEAD can show the closures too, among the layout's
holidays ([your calendar](/docs/panel/your-calendar/#holidays)).
