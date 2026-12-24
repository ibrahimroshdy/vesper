---
title: Date and time
description: How every date and time on the screen is written, picked by example, and the top bar with its clock, its date, a second clock and what it shows on the left.
---

Every date and time the screen prints follows the layout's **Date and time**, on the
[layout page](/docs/panel/layouts/): the top bar, NOW, the city clocks, prayer and sun times,
AHEAD, the countdown, the holiday lines and the boards' price times. A widget that sets its own
(**Same as layout** is its first choice) keeps its own. The top bar's date has its own weekday
and year ([below](#the-top-bar)). Every change applies at once, with **Undo** for ten seconds.

## Picked by example

Nothing is typed and no pattern is shown: each card is today, written that way.

| Date cards | |
|---|---|
| Thursday 12 November 2026 | The weekday, the day, the month, the year |
| Thu 12 Nov 2026 | All short |
| 12 November 2026 | The screen's own since the first version |
| 12 November, 12 Nov | No year |
| 12/11/2026, 11/12/2026 | Day first, month first |
| 2026-11-12 | ISO, always with its year |
| 12.11.2026 | Dots |
| Thursday, November 12 | Month first, the weekday before it |

Under them, **Weekday** (none, short, full) and **Year** change the card in force.

| Time cards | |
|---|---|
| 14:09, 14:09:05 | 24 hours, with or without the seconds |
| 2:09 PM, 2:09:05 PM | 12 hours, with or without the seconds |
| 2:09 pm | 12 hours in small letters |

**Leading zero** writes the hours with two digits (09:05, 02:09 PM) or as they are (9:05,
2:09 PM). Seconds show on the clocks that follow the layout; prayer times and the like never
have them.

Layouts saved before these choices read as they were, and write back the same way.

## The top bar

The black bar is on every page. In the [page editor](/docs/panel/page-editor/) it is the
part marked **Bar** above the numbered ones, and the row **Top bar** under the picture. Its
options belong to the layout, so a change shows on every page.

By default the date is beside the clock with the short weekday and no year, written in the
layout's date format: **Fri 13 November 11:30:05**. It is drawn as the clock is, as big, as bold,
the same white on the same line, with a clear gap and nothing between them.

| Option | Choices |
|---|---|
| Clock, Seconds | On or off |
| Format | Same as layout, 24-hour, 12-hour |
| Date | On beside the clock (the default), or off |
| Date format | Same as layout, or the bar's own |
| Weekday | Short (the default), off or full |
| Year | Off (the default) or on |
| Second clock | Off, or a city picked by name ("London 14:09") |
| Alerts | The HOMELAB page's verdict as a chip, shown while something is wrong, on or off |
| Version | The quiet version after the name, on or off |
| Left side | Vesper (the mark and the name), the screen's name, the page's name |

The screen's name shows on that screen and in its mirror; the layout editor's picture belongs to no
screen, so it shows Vesper.

The bar never lets two things run into each other, whatever the page and text size. The date
shortens first: the month short ("Fri 13 Nov"), then without the weekday ("13 Nov"). Then the
second clock goes, then the date, then the version, then the name shrinks and at last gives way
to the mark. The date is never smaller than the clock, and nothing is ever smaller than the screen's
22-unit floor.

A layout saved before the date was on by default shows it now, unless it turned the date off: one
that did keeps it off.
