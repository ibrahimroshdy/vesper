---
title: Your calendar
description: What the day is measured by (prayer times, the sun or nothing), how prayer times are worked out where you live, and which holidays the screen shows.
---

A layout's calendar has three parts: the **daily rhythm**, the **prayer settings** and the
**holidays**. They sit under the rotation on the [layout page](/docs/panel/layouts/), in
**Your calendar**. Every change applies at once, with **Undo** for ten seconds.

## Daily rhythm

What NOW's card and SKY measure the day by.

| Choice | NOW's card | SKY |
|---|---|---|
| **Prayer times** | The next prayer, its time, how long until it | The five prayers as ticks on the sun's path and as a list, the next one lit |
| **Sun times** | The next of sunrise, golden hour and sunset, then the daylight left while the sun is up | Dawn, sunrise, golden hour, sunset and dusk as ticks and as a list |
| **Off** | What you pick instead (Countdown by default; Weather, Moon, Date, Sun or Agenda) | What you pick instead in the next prayer's card (Countdown by default), and what is ahead, holidays included, in the list |

A new hub's layouts start on **Sun times**. A layout saved before 2026-12-06 keeps what it had:
**Prayer times** unless it picked another.

On a page's page these parts keep their names, **Next prayer** and **Prayers**. Without prayer
times each says what it shows there, such as "Shows the next sun time".

Sun times are worked out on the screen from the place's position: nothing is fetched. Dawn and
dusk are when the sun is 6 degrees below the horizon; golden hour starts when it sinks under
6 degrees above it. Far north and far south, a day the sun never sets says "Sun up all day" and
one it never rises says "No sun today".

Prayer times are the day's. Just after midnight yesterday's stand in until the hub has read the
new ones; older than that, the screen says it has none.

## Prayer settings

Shown when the rhythm is prayer times.

| Setting | Choices |
|---|---|
| Method | **Auto** first, which says what it picks and why ("Auto: Egyptian General Authority of Survey for Egypt"); then every method Aladhan has |
| Asr | Standard (Shafi, Maliki, Hanbali) or Hanafi |
| High latitude | Auto (from 48 degrees north or south), Middle of the night, One seventh of the night, Angle based |

Auto picks by the place's country: Egypt's own authority in Egypt, the Islamic Society of North
America in the USA and Canada, Umm al-Qura in Saudi Arabia, Diyanet in Turkey, and the Muslim
World League everywhere else, most of Europe included. In London, Paris or Stockholm that is the
Muslim World League with the high-latitude rule on, which is what to choose in Europe.

The high-latitude rule matters where the summer twilight never ends, so Fajr and Isha have no
time of their own. Nearer the equator it changes nothing.

**Hijri date** puts the Hijri date under the date on NOW. It is on with prayer times and off
otherwise until you set it; a date widget can still set its own. It is only ever today's: just
after midnight it is gone until the hub has read the new day's.

## Holidays

| Part | What it is |
|---|---|
| Countries | Your place's country first; **Add a country** searches by name, six at most. A country with no public holiday list says so ("No public holiday list for Saudi Arabia"); its Islamic and Christian days still show |
| Public holidays | Each country's national public holidays, from Nager.Date |
| Islamic days | The first of Ramadan, Eid al-Fitr, Eid al-Adha, the Islamic new year and the Mawlid, from the Hijri calendar. Marked expected: the moon can move them a day |
| Christian days | Christmas (25 December), Coptic Christmas (7 January), Easter and Orthodox Easter, worked out on the hub |
| Market closures | The days NYSE and EGX are shut for a holiday, for the exchanges on the layout's boards |

The same holiday from two places is one line: Christmas in the United Kingdom and the USA,
Egypt's Orthodox Christmas and Coptic Christmas. A holiday of several days is one line with its
length.

Where they show:

| On the screen | |
|---|---|
| AHEAD | Each holiday with its countdown, where it is a public holiday under its name |
| NOW | "Today: Coptic Christmas" at the end of the place line, on the day |
| Countdown | The next holiday, when nothing else comes first |
| MARKETS, MONEY | "Closed today" and the holiday on a tile whose exchange is shut, the last close under it |

Market closures are kept by hand from each exchange's own page: NYSE for 2026 and 2027, EGX for
2026. EGX had not published 2027 on 12 November 2026, so its 2027 closures are not on the screen
until it does; the panel says so beside the switch.

## Where the dates come from

| Source | For |
|---|---|
| [Nager.Date](https://nagerholidays.com/api) | Public holidays, read once a day per country |
| [Aladhan](https://aladhan.com/prayer-times-api) | Prayer times by method, Asr school and high-latitude rule; the Islamic days by their Hijri date |
| The hub itself | Sun times, Easter both ways, Christmas |
| nyse.com and egx.com.eg | Market closures, curated in the hub |
