---
title: Markets
description: The MARKETS and MONEY boards and the Ticker - the curated list of symbols, where prices come from, when a market reads as closed, and the holiday closures.
---

Two screens are boards of markets, MARKETS and MONEY, and the **Ticker** puts one market in a small
tile of any screen. Every price carries its move and the time it was struck.

| Screen | As Vesper ships it |
|---|---|
| MARKETS | S&P 500, Dow, Nasdaq, Russell 2000, VIX, the US 10-year yield, the dollar index |
| MONEY | EGX30, the dollar in Egyptian pounds, gold, silver, Brent, WTI |

Each layout picks its own boards in the [market picker](/docs/panel/pickers/#markets).

## Where prices come from

Yahoo Finance's chart endpoint, one request per symbol, every minute for each symbol a wall shows.
It is unofficial and keyless: Yahoo does not offer it as a public API, prices are as delayed as
Yahoo makes them, and it may change or stop working without notice. For personal use
([licence and credits](/docs/project/licence/)).

The day's move is measured from the previous session's close. A market reads **closed** outside its
exchange's regular session, as Yahoo gives it for that symbol; a board can leave closed markets out
(its **Closed** switch). A symbol that fails shows **no reading** on its tile; the rest of the
board stands. Only when every symbol fails is the whole board kept as it was, marked stale.

## The curated list

The picker offers a curated list, not free text: `crates/vesper-server/src/symbols.yaml`, each
symbol with a plain name and its exchange, every one checked live against Yahoo through the hub's
own quote client before it went in.

| Group | What is in it |
|---|---|
| US | The main indices, the VIX, the 10-year yield, the dollar index, the S&P 500 and Nasdaq 100 funds, seven large stocks |
| Egypt | EGX30 |
| Currency | The dollar, the euro and sterling in Egyptian pounds; the euro and sterling in dollars; the dollar in yen, Saudi riyals and UAE dirhams; Bitcoin and Ether |
| Metals | Gold, silver, platinum, palladium, copper |
| Energy | Brent, WTI, natural gas, gasoline, heating oil |

Left out on purpose: single EGX shares, whose Yahoo prices were frozen at an old date when checked.
To add a symbol, add it to `symbols.yaml` with a live check (`cargo test -p vesper-server --
--ignored every_catalogue_symbol_is_live`).

## Closed for a holiday

A board tile whose exchange is shut for a holiday says **Closed today** with the holiday's name,
and the last close under it. The closures are kept by hand in
`crates/vesper-server/src/closures.yaml`, from each exchange's own page:

| Exchange | Years |
|---|---|
| NYSE | 2026 and 2027 |
| EGX | 2026; 2027 once EGX publishes it |

Early closes are not closures and are left out. The layout's holidays can list the closures on
AHEAD too ([your calendar](/docs/panel/your-calendar/#holidays)).
