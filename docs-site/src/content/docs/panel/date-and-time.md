---
title: Date, time and the top bar
description: Pick the date format, 12 or 24-hour clock and leading zeros for your dashboard, and set up the top bar with a second clock.
---

**Date and time**, on the [layout page](/docs/panel/layouts/), sets how a screen writes every date and
time: in the top bar, on NOW, the city clocks, prayer and sun times, AHEAD, the countdown, the holiday
lines and the price times on the boards. A widget can have its own format instead; its first choice is
**Same as layout**. The date in the top bar has a weekday and a year setting of its own
([below](#the-top-bar)). Every change applies at once, with **Undo** for ten seconds.

## Picked by example

There is no pattern to type. Each choice is a card with today's date, written that way.

| Date cards | |
|---|---|
| Thursday 12 November 2026 | The weekday, the day, the month, the year |
| Thu 12 Nov 2026 | All short |
| 12 November 2026 | The one Vesper has used since its first version |
| 12 November, 12 Nov | No year |
| 12/11/2026, 11/12/2026 | Day first, month first |
| 2026-11-12 | ISO, always with its year |
| 12.11.2026 | With dots |
| Thursday, November 12 | Month first, the weekday before it |

Under the cards, **Weekday** (none, short, full) and **Year** change the one you picked.

| Time cards | |
|---|---|
| 14:09, 14:09:05 | 24 hours, with or without the seconds |
| 2:09 PM, 2:09:05 PM | 12 hours, with or without the seconds |
| 2:09 pm | 12 hours in small letters |

**Leading zero** writes the hours with two digits (09:05, 02:09 PM) or as they are (9:05,
2:09 PM). Seconds show on the clocks that follow the layout; prayer times and the like never
have them.

Layouts saved before these choices existed keep the formats they had.

## The top bar

The black bar is at the top of every page. In the [page editor](/docs/panel/page-editor/) it is the
part marked **Bar**, above the numbered ones, and the row **Top bar** under the picture. Its options
belong to the layout, so a change shows on every page.

By default the date is beside the clock, in the layout's date format, with the short weekday and no
year: **Fri 13 November 11:30:05**. It is as big, as bold and as white as the clock, on the same line.

| Option | Choices |
|---|---|
| Clock, Seconds | On or off |
| Format | Same as layout, 24-hour, 12-hour |
| Date | On beside the clock (the default), or off |
| Date format | Same as layout, or the bar's own |
| Weekday | Short (the default), off or full |
| Year | Off (the default) or on |
| Second clock | Off, or a city picked by name ("London 14:09") |
| Alerts | On or off: a small label with HOMELAB's verdict, shown on every page while something is wrong |
| Version | On or off: the version, in small type after the name |
| Left side | Vesper (its mark and name), the screen's name, or the page's name |

The screen's name shows on that screen and in its mirror. The picture in the page editor belongs to no
one screen, so it shows Vesper there.

Things in the bar never run into each other, at any display shape or text size. When there is too little
room, they give way in this order:

1. The date gets shorter: first the month ("Fri 13 Nov"), then the weekday goes ("13 Nov").
2. The second clock goes.
3. The date goes.
4. The version goes.
5. The name shrinks, and at last leaves only the mark.

The date is never smaller than the clock, and nothing is ever smaller than 22 units ([text and
contrast](/docs/design/text-and-contrast/)).

A layout saved before the date was on by default shows it now, unless the date had been turned off in
it.
