---
title: Layouts and rotation
description: Choose which pages your Vesper screens show, in what order and for how long, and set the place, units, date format and colours they share.
---

A layout is everything a screen shows: which pages, in what order, for how long, and what is on each.
Screens that share a layout change together.

## Layouts

<div class="vd-pair">

![The Layouts page on a desktop: Living room, the screen it is on, and when it last changed](../../../assets/panel/layouts-1440.webp)

![The Layouts page on a phone](../../../assets/panel/layouts-390.webp)

</div>

**New layout** starts from a template or a copy of another layout. **Templates** is on this page too.

## The rotation

`/layouts/<name>` shows every page as the hub draws it, numbered in order, with how long it stays. A
picture the hub could not draw says **Could not draw this**, with **Retry**. A page with nothing to
show yet, such as HOMELAB before a homelab is connected, says **Nothing to show yet, so screens skip
it**, and does not count in the length of the loop.

<div class="vd-pair">

![A layout's rotation on a desktop: six page thumbnails in their order with 14 s each, the Off tray with MARKETS, MONEY and New page, then the theme and the place](../../../assets/panel/rotation-1440.webp)

![The rotation on a phone](../../../assets/panel/rotation-390.webp)

</div>

| Do | How |
|---|---|
| Move a page | Hold it with a finger (300 ms), drag it with a mouse (6 px), or use Space and the arrow keys; then drop it |
| Switch a page off or on | Drop it in **Off**. Drag it out of **Off** to switch it on |
| Edit a page | Tap it. The [page editor](/docs/panel/page-editor/) opens |
| Watch the loop | **Play** shows the rotation four times as fast, with the slide between pages |
| Make a page | **New page**, in **Off**, starts one from a [template](/docs/templates/) |

Every move applies at once, with **Undo** for ten seconds. You can make quick changes in a row; none
is lost. If someone changed the layout first, on another phone or in another tab, your change is not
made: the panel says so and shows the latest layout.

**Undo** brings back the layout from before your change. When someone has changed it again since, the
panel asks first, because their changes would go too ([History](/docs/panel/history/) keeps them).

On a new hub **MARKETS** and **MONEY** start in **Off**: drag them out to show them. Their prices come
from Yahoo Finance through an unofficial endpoint, for personal use only; the data is not licensed for
redistribution.

On a new hub AHEAD lists the calendar and the holidays. It can also list US economic releases (Fed rate
decisions, CPI, jobs reports): pick **Curated** in the sources of its Events widget. That list is
checked by hand against the Fed's and the BLS's own schedules. AHEAD says it is due for a review 30
days after the last check.

## What the pages share

These are under the rotation, and apply to the whole layout:

| Setting | Choices |
|---|---|
| Theme | Follow the sun, Day, Night, Deep |
| Place | One city for the weather, the prayers, the home clock and the sun ("London, 14:03 there now"). It brings its time zone. A layout without a place says **Set this layout's place**. Until you do, it uses the city of its home zone; a zone with no city, such as `UTC`, shows "No place set" |
| Date and time | How dates and times are written, picked from examples that show today; the weekday, the year, the leading zero ([date and time](/docs/panel/date-and-time/)) |
| Temperature, wind, rain | °C or °F, km/h or mph, mm or in |
| Your calendar | The daily rhythm (prayer times, sun times or off), the prayer method and Asr school, the holidays ([your calendar](/docs/panel/your-calendar/)) |

A widget option marked **Same as layout** follows these settings until you set it on the widget.

The layout's menu has **Rename**, **Save snapshot**, **Save as template**, **Apply a template**, **History** and **Delete layout**.
