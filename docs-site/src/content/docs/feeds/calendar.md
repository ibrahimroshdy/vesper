---
title: Calendar feeds
description: Show your Google, iCloud, Outlook or CalDAV calendar on a dashboard. Paste an iCal link or sign in, and see how events are read.
---

The hub reads your calendars and puts their events in **AHEAD**, the **Countdown** and the
**Agenda**, beside the holidays and the built-in release dates. You can have eight calendars, from any
of these:

| From | Where you add it |
|---|---|
| A link to the calendar in the iCalendar (ICS) format, which a calendar app gives you to share it or subscribe to it | In the panel, or in the config file |
| An iCloud account | In the panel |
| An account on another CalDAV server | In the panel |

## In the panel

**Settings**, **Calendars** lists every calendar: its colour, where it comes from, when it was last
read, how many events it holds and how many are coming up. It also says how many events were left out,
how many repeat but show their first date only, and whether the calendar is stale, and why.

**Add calendar** works in two ways, below. Either way the new calendar is read at once, and the screens
show it at their next update. Nothing is restarted. Calendars from the panel are kept in the hub's
database, so they need `DATA_DIR`, which the image sets ([environment](/docs/hub/environment/)).

<div class="vd-pair">

![The Add calendar sheet on a desktop: Sign in chosen, iCloud, the Apple ID and the app-specific password](../../../assets/panel/calendar-add-1440.webp)

![The same sheet on a phone](../../../assets/panel/calendar-add-390.webp)

</div>

### Paste a link

Copy the calendar's ICS or `webcal` link from its app's sharing settings and paste it. Give it a
colour and a name of 1 to 16 characters that no other calendar has; the screens show that name. The hub
reads the link before it saves it, and says how many events it found. When it is not a calendar, or
does not answer, nothing is saved and the sheet says why.

In Google Calendar the link is the **Secret address in iCal format**. On a computer, open Settings, the
calendar, **Integrate calendar** ([Google's
help](https://support.google.com/calendar/answer/37648)). Anyone with that link can read the calendar,
so treat it as a password; the hub does.

### Sign in

1. Choose **iCloud**, or **Other server** and type its CalDAV address.
2. Enter the username and the password.
3. Press **Find calendars** to list the account's calendars. Tick the ones you want on the screens,
   shorten any name over 16 characters, and add them. Nothing is stored before that.

For iCloud the username is your Apple ID, and the password is an **app-specific password**, never your
Apple Account's own. To make one, sign in at account.apple.com, go to **Sign-In and Security**, then
**App-Specific Passwords**, and name it Vesper ([Apple's
help](https://support.apple.com/en-us/102654)). The account needs two-factor authentication.

Vesper is signed out when you revoke that password, or when you change the account's own password, which
revokes them all. Then make a new one and use **Sign in again**.

| | |
|---|---|
| Address | `https://`. Plain `http://` is allowed only for a server at a private or loopback IP address (`http://192.168.1.20:5232`); the password then crosses your network unencrypted |
| Sign-in | HTTP Basic. A server that takes only Digest does not work |
| What is read | Each calendar by itself, from yesterday to two days past `horizonDays` ([config](#in-the-config-file)) |
| Where the password goes | Only to the host you typed, and for iCloud to hosts under `icloud.com`. If the server points to another host, that is an error and the panel names the host. A calendar it lists on another host is left out |
| When it is refused | "Did not accept the username or password" means the username or the password is wrong. "Refused the request (403)" means something else: check the address, or what the account may do on that server |
| How many it lists | At most 64 calendars on one account |

### Changing and removing

| In the calendar's menu | |
|---|---|
| **Name, colour or link** | A new link is read before it replaces the old one. An [Agenda](/docs/widgets/agenda/) that shows only some calendars knows them by name: after a rename, pick the calendar there again |
| **Sign in again** | Takes a new password for the account and checks it with the server before saving it. It is used for every calendar of that account |
| **Remove** | The calendar's events leave the screens at their next update. An account's password is deleted with its last calendar |

A calendar from the config file is listed too, but you can change it only in the file.

### What is stored

Links and passwords are kept in the hub's database, encrypted (XChaCha20-Poly1305) with a key
that is not in it: `secret.key` in `DATA_DIR`, made the first time one is needed, or
`VESPER_SECRET_KEY` when you set it ([environment](/docs/hub/environment/)). The key is **not in
the nightly backup**: keep a copy of it, or the restored hub cannot read them
([backups](/docs/hub/backups/#panel-calendars)).

The panel, the screens, the API, `/metrics` and the log never show a link or a password: a link
shows as its host, an account as its username. The YAML export carries nothing about panel
calendars.

When the key is lost, a calendar from the panel says "Can't read the saved link: add it again" or
"Can't read the saved password: sign in again". Calendars from the config file are not affected.

## In the config file

```yaml
widgets:
  calendars:
    homeZone: Europe/London
    horizonDays: 7        # 0 to 14: today and this many days after
    feeds:
      - { name: Family, url: https://calendar.example.com/family.ics, colour: blue }
      - { name: School, url: https://calendar.example.com/school.ics, colour: green }
      - { name: Work, urlEnv: WORK_CALENDAR_URL }
```

| | |
|---|---|
| Feeds | One to eight, counted with the panel's. Each has a `name`, which the screens and the panel show: 1 to 16 characters, no two alike (capitals make no difference, A to Z only) |
| Address | `url`, or `urlEnv`: the name of an environment variable that holds the address, read when the hub starts. If that is unset, empty or not `http(s)`, the hub does not start, and says which key |
| Colour | `blue`, `orange`, `green`, `pink`, `yellow`, `purple`, `teal` or `red`. Unset: the first that no other feed has |
| Read | Every 5 minutes, by the hub only, each feed on its own. A feed that fails keeps its last good events, marked stale, and is tried again within a minute; the others are not affected. One bad event does not fail a feed: that event is left out and counted |
| Kept | Events on today or within `horizonDays` days |
| Runs | Only when there is a calendar, here or from the panel |
| Private | An address can be a secret, so it never leaves the hub. `/api/v1/config` leaves it out, and the screens and `/metrics` show only the feed's name |

`homeZone` and `horizonDays` are for every calendar, the panel's too. Without this block, the panel's
calendars use the config's `timezone` and seven days.

The config's feeds come first. When the file and the panel have more than eight together, the last ones
from the panel say they are over the limit and are not read.

An older form, for one feed, still works: `widgets.calendar` with `url`, `homeZone` and `horizonDays`.
That feed is blue and named by its host, and `/api/v1/config` shows its address only as far as the host.
A config cannot have both forms.

## On the screen

**Calendar** is one of the sources of the events list on AHEAD and of the Countdown. It is on by
default, and you can switch it off in the widget's options ([events](/docs/widgets/events/),
[countdown](/docs/widgets/countdown/)). The [Agenda](/docs/widgets/agenda/) lists today and the next
days, day by day, from every calendar or the ones you pick.

![An Agenda page over two calendars: today and tomorrow, each event with its time, its name and its calendar's colour](../../../assets/screen/agenda.webp)

Each event has its calendar's colour as a small square or strip, always on black, so it can be seen at
every hour. The text keeps the page's own colours. With two calendars or more, an event also names its
calendar, where there is room. An event that is on now says **NOW** and when it ends. One over several
days shows on each of them, and one that began yesterday counts as today's. Times are those of the
layout's place: the same event is at 16:00 on a screen in London and at 11:00 on one in New York.

## How events are read

| In the feed | On the screen |
|---|---|
| An all-day event (`DTSTART` a date) | That calendar day, never shifted by a zone. `DTEND` is the day after the last; an event over several days shows on each |
| A time in UTC (`...Z`) | That moment, in the time of the layout's place |
| A time with `TZID=` | That moment in the named zone, shown in the time of the layout's place. The zone is a tz database name (`Europe/London`), or a Windows name as Outlook and Exchange write it (`W. Europe Standard Time`), looked up in Unicode CLDR's table |
| An unknown `TZID` | That event is left out and counted in the feed's status. The rest of the feed is read |
| A value that cannot be read: no `DTSTART`, a date, `DURATION`, `EXDATE` or `RRULE` that breaks the format, a line with no value, an event longer than ten years | That event is left out and counted, the same way. The rest of the feed is read |
| A time with no zone | It is taken as a time in `homeZone` |
| `DTEND` or `DURATION` | The end: "12:00 to 13:30", or NOW and UNTIL while it runs. An event that ends at midnight runs to the end of its day |
| `STATUS:CANCELLED` | Not shown |
| A body that is not an iCalendar (it does not begin with `BEGIN:VCALENDAR`: an error page, a sign-in page), an HTTP error, or a body over 5 MB | The read fails; the feed keeps its last good events, marked stale |

Reminders, attendees, descriptions and locations are not read.

## Repeating events

The hub works out the dates of a repeating event (`RRULE`) for the days shown. It reads these parts:

| Part | |
|---|---|
| How often | `FREQ` DAILY, WEEKLY, MONTHLY or YEARLY, with `INTERVAL` |
| How long | `COUNT`, or `UNTIL` as a date or a date-time (the last one included). The first date always counts |
| Which days | `BYDAY` (`TU,TH`; in a monthly or yearly rule also `2MO`, the second Monday, or `-1FR`, the last Friday), `BYMONTHDAY` (`-1` is the month's last day), `BYMONTH`, `WKST` |
| Exceptions | `EXDATE` in every form, one occurrence moved with `RECURRENCE-ID`, or cancelled with `STATUS:CANCELLED` |

A repeating event keeps its clock time when the clocks change: a 09:00 class stays at 09:00. A time
that the clocks skip in spring is read as if they had not yet changed: when they jump from 02:00 to
03:00, 02:30 shows as 03:30. Of a time that happens twice in autumn, the earlier one counts.

| Rule | What happens |
|---|---|
| Anything else the format allows: `BYSETPOS`, `BYWEEKNO`, `BYYEARDAY`, hourly and finer, `RDATE`, two `RRULE`s | The event shows its first date only, marked **Repeats**, and is counted in the feed's status. The feed does not fail |
| A series that is too long: over 20,000 steps or 10,000 dates | The same |
| A rule that breaks the format: no `FREQ`, a number that is not one, `COUNT` with `UNTIL`, `2MO` in a daily or weekly rule | The hub does not guess. That event is left out and counted |

## Limits

A hub has eight calendars at most, from the panel and the config file together. Every layout that shows
a calendar shares them. A feed comes from someone else's server, so the hub reads it within limits. Past
a limit, the hub does not slow down or stop; the feed's status says what happened:

| Limit | Past it |
|---|---|
| A feed's body, or a CalDAV calendar's answer: 5 MB | The read fails; the feed keeps its last good events, marked stale |
| One event's length: ten years | That event is left out and counted |
| A `BYDAY`, `BYMONTHDAY` or `BYMONTH` list: 366 values | That event is left out and counted |
| A `SUMMARY`: 200 characters | The rest is cut |
| One series: 20,000 steps, 10,000 dates | Its first date only, marked **Repeats** |
| One feed over the days shown: 10,000 events and occurrences, 1,000,000 steps and dates worked out for its repeats | Its other events are left out and counted |
| A long event that repeats and is still on: one that began up to a year before today | One that began earlier is not shown |
| A feed's error in the panel: 120 characters | The rest is cut |

Reading is tested with sample files in the repository, written by hand in the style of Google Calendar,
Apple Calendar and Outlook. It has not been tried with every calendar app's real export. Signing in was
tried with a real Radicale 3.9.3 server. iCloud was tested only against a stand-in that answers as
Apple documents, not yet with a real Apple Account.
