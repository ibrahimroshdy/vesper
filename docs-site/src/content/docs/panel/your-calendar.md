---
title: Prayer times, sun times and holidays
description: Show prayer times, sunrise and sunset, the Hijri date and public holidays on your dashboard, for your own country and calculation method.
---

Every layout has a section called **Your calendar**, under the rotation on the [layout
page](/docs/panel/layouts/). It has three parts: the **daily rhythm**, the **prayer settings** and the
**holidays**. Every change applies at once, with **Undo** for ten seconds. For your own appointments,
see [calendar feeds](/docs/feeds/calendar/).

## Daily rhythm

This decides what the card on NOW, and the SKY page, show of the day.

| Choice | The card on NOW | SKY |
|---|---|---|
| **Prayer times** | The next prayer, its time, how long until it | The five prayers as ticks on the sun's path and as a list, the next one lit |
| **Sun times** | The next of sunrise, golden hour and sunset, then the daylight left while the sun is up | Dawn, sunrise, golden hour, sunset and dusk as ticks and as a list |
| **Off** | What you pick instead: Countdown by default, or Weather, Moon, Date, Sun or Agenda | In the card, what you pick instead (Countdown by default). In the list, what is ahead, holidays included |

A new hub's layouts start on **Sun times**. A layout saved before 2026-12-06 keeps what it had:
**Prayer times** unless it picked another.

In the page editor these parts keep their names, **Next prayer** and **Prayers**. Without prayer times
each says there what it shows instead, such as "Shows the next sun time".

Sun times are worked out from the place's position; nothing is fetched. Dawn and dusk are when the sun
is 6 degrees below the horizon. Golden hour starts when it sinks under 6 degrees above it. In the far
north and south, a day when the sun never sets says "Sun up all day", and one when it never rises says
"No sun today".

Prayer times are for one day. Just after midnight, yesterday's are shown until the hub has read the new
ones. When they are older than that, the screen says it has none.

## Prayer settings

These show when the daily rhythm is prayer times.

| Setting | Choices |
|---|---|
| Method | **Auto** first, which says what it picks and why ("Auto: Egyptian General Authority of Survey for Egypt"). Then every method Aladhan has |
| Asr | Standard (Shafi, Maliki, Hanbali) or Hanafi |
| High latitude | Auto (from 48 degrees north or south), Middle of the night, One seventh of the night, Angle based |

Auto picks by the place's country: Egypt's own authority in Egypt, the Islamic Society of North
America in the USA and Canada, Umm al-Qura in Saudi Arabia, Diyanet in Turkey, and the Muslim
World League everywhere else, most of Europe included. In London, Paris or Stockholm that is the
Muslim World League with the high-latitude rule on, which is what to choose in Europe.

The high-latitude rule matters where the summer twilight never ends, so Fajr and Isha have no
time of their own. Nearer the equator it changes nothing.

**Hijri date** puts the Hijri date under the date on NOW. Until you set it, it is on with prayer times
and off without them. A date widget can have its own setting. The Hijri date is never yesterday's: just
after midnight it is gone until the hub has read the new one.

## Holidays

| Part | What it is |
|---|---|
| Countries | Your place's country is there first. **Add a country** searches by name, for six at most. A country with no public holiday list says so ("No public holiday list for Saudi Arabia"); Islamic and Christian days still show |
| Public holidays | Each country's national public holidays, from Nager.Date |
| Islamic days | The first of Ramadan, Eid al-Fitr, Eid al-Adha, the Islamic new year and the Mawlid, from the Hijri calendar. They are marked as expected, because the moon can move them a day |
| Christian days | Christmas (25 December), Coptic Christmas (7 January), Easter and Orthodox Easter, worked out on the hub |
| Market closures | The days NYSE and EGX are shut for a holiday, when the layout's boards show markets from them |

The same holiday from two lists is one line, such as Christmas in the United Kingdom and in the USA, or
Egypt's Orthodox Christmas and Coptic Christmas. A holiday of several days is one line, with its
length.

Where they show:

| On the screen | |
|---|---|
| AHEAD | Each holiday with its countdown. Under its name, the countries where it is a public holiday |
| NOW | "Today: Coptic Christmas" at the end of the place line, on the day |
| Countdown | The next holiday, when nothing else comes sooner |
| MARKETS, MONEY | "Closed today" and the holiday, on a tile whose exchange is shut, with the last close under it |

Market closures are copied by hand from each exchange's own page: NYSE for 2026 and 2027, EGX for
2026. On 12 November 2026 EGX had not yet published 2027, so its 2027 closures are missing until it
does. The panel says so beside the switch.

## Where the dates come from

| Source | For |
|---|---|
| [Nager.Date](https://nagerholidays.com/api) | Public holidays, read once a day per country |
| [Aladhan](https://aladhan.com/prayer-times-api) | Prayer times by method, Asr school and high-latitude rule; the Islamic days by their Hijri date |
| The hub itself | Sun times, Easter both ways, Christmas |
| nyse.com and egx.com.eg | Market closures, copied by hand into the hub |
