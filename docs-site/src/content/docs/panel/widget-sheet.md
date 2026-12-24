---
title: Widget sheet
description: One part of a page - its widget's options, drawn from the catalog, applied with Undo.
---

A part's options: one control per option, from the hub's catalog. Nothing to type except names
and searches.

<div class="vd-pair">

![The Tiles widget on a desktop, in the right pane: Show (Humidity, Wind, Rain, High low), wind and rain units with Same as layout first](../../../assets/panel/widget-1440.webp)

![The Tiles widget sheet on a phone](../../../assets/panel/widget-390.webp)

</div>

| Option type | Control |
|---|---|
| Switch | A toggle |
| One of | Segmented up to four choices; a list for more |
| Several of | Tiles |
| Count | A stepper with preset chips, never a number box |
| Place, Places | The [place picker](/docs/panel/pickers/); places are chips held to move |
| Market, Markets | The [market picker](/docs/panel/pickers/) |
| Checks, Machines | Picked from what the hub's widgets report now |
| Prayers | Chips |
| Date format | Cards showing today's date |
| Text | A field with its limit said |

**Same as layout** comes first where an option follows a layout setting; picking it unsets the
option. A value that breaks a rule is said at the field and not applied.

The sheet ends in **Apply to N screens** and **Cancel**. The toast says what changed, in History's
words, with **Undo** for ten seconds.

An edit is safe until you apply it or throw it away. Every way out of an edited sheet asks first:
Cancel, Back, a tap outside, a link. When someone else changes the layout meanwhile, your edit
stays and now sits on top of theirs: press Apply again. When the panel signs you out, the edit is
there again after you sign in, in the same tab.

![The toast on a phone: WEATHER: Rain off, applied to 1 screen, with Undo](../../../assets/panel/applied-390.webp)

Every widget's options, defaults and limits: [Widgets](/docs/widgets/).
