---
title: Layouts and rotation
description: A layout is a whole wall - its rotation of screens, and what they share - the place, formats, units and theme.
---

A layout is a whole wall: which screens rotate, in what order, for how long, and what each shows.
Walls that share a layout change together.

## Layouts

<div class="vd-pair">

![The Layouts page on a desktop: Living room, used by one wall, changed at 14:02](../../../assets/panel/layouts-1440.webp)

![The Layouts page on a phone](../../../assets/panel/layouts-390.webp)

</div>

**New layout** starts from a template or a copy of another layout. **Templates** sits here too.

## The rotation

`/layouts/<name>`: every screen as the hub draws it, numbered in its order, with how long it stays.
A picture the hub could not draw says **Could not draw this**, with **Retry**. A screen with
nothing to show yet, HOMELAB before a homelab is connected for one, says **Nothing to show yet, so
walls skip it** and is left out of the loop's length.

<div class="vd-pair">

![A layout's rotation on a desktop: six screen thumbnails in their order with 14 s each, the Off tray with MARKETS, MONEY and New screen, then the theme and the place](../../../assets/panel/rotation-1440.webp)

![The rotation on a phone](../../../assets/panel/rotation-390.webp)

</div>

| Do | How |
|---|---|
| Move a screen | Hold it (a finger 300 ms, a mouse 6 px, or Space and the arrows) and drop it |
| Switch a screen off | Drop it in **Off**. Out of Off switches it on |
| Edit a screen | Tap it: the [screen editor](/docs/panel/screen-editor/) |
| Watch the loop | **Play**: the rotation four times as fast, with the wall's slide |
| A new screen | **New screen** in Off: start one from a [template](/docs/templates/) |

Every move applies at once, with **Undo** for ten seconds. Quick changes in a row go to the hub
one after the other, each on top of the last, so none is lost. Only a change made elsewhere first
(another phone, another tab) stops yours: the panel says so and shows the latest. **Undo** brings
back the layout from before your change; when someone changed it again since, the panel asks first,
because the later changes go as well ([History](/docs/panel/history/) keeps them).

A new hub's layouts start with **MARKETS** and **MONEY** in **Off**: drag them out to show them.
Their quotes come from Yahoo Finance through an unofficial endpoint, for personal use only; the
data is not licensed for redistribution.

AHEAD on a new hub lists the calendar and the holidays. The US economic releases (Fed rate
decisions, CPI, jobs reports) are its Events widget's **Curated** source: pick it in the widget's
sheet to show them. That list is checked by hand against the Fed's and the BLS's own schedules;
30 days after its last check AHEAD says it is due for a review.

## What the screens share

Under the rotation, for the whole layout:

| Setting | Choices |
|---|---|
| Theme | Follow the sun, Day, Night, Deep |
| Place | One city for the weather, the prayers, the home clock and the sun ("Cairo, 14:03 there now"). Its zone comes with it. A layout without one says **Set this layout's place**: until then its sun and weather are worked out for its home zone's city, and for Cairo when the wall does not know that city |
| Date and time | Dates and times picked by cards showing today, the weekday, the year, the leading zero: [Date and time](/docs/panel/date-and-time/) |
| Temperature, wind, rain | °C or °F, km/h or mph, mm or in |
| Your calendar | The daily rhythm (prayer times, sun times or off), the prayer method and Asr school, the holidays: [Your calendar](/docs/panel/your-calendar/) |

A widget option marked **Same as layout** follows these until it is set on the widget.

The menu: **Rename**, **Save snapshot**, **Save as template**, **Apply a template**, **History**, **Delete layout**.
