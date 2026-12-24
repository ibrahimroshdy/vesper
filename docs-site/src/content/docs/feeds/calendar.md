---
title: Calendar feeds
description: Your own calendars on the screen - a link pasted in the panel, iCloud or any CalDAV server, or the config file; what reaches AHEAD, the countdown and the Agenda, and what is not read.
---

The hub reads your calendars and puts their events in **AHEAD**, the **Countdown** and the
**Agenda**, beside the built-in release dates and the holidays. A calendar comes from one of three
places, eight in all:

| From | Set |
|---|---|
| Its link, in the iCalendar (ICS) format: the address a calendar app gives to share or subscribe to a calendar | In the panel, or in the config file |
| An iCloud account | In the panel |
| An account on another CalDAV server | In the panel |

## In the panel

**Settings**, **Calendars** lists every calendar with its colour, where it comes from, when it last
read, how many events it holds and how many are coming up, how many it left out and how many
repeat on their first date only, and whether it is stale, with the hub's reason. The panel needs
the hub (`DATA_DIR`, [environment](/docs/hub/environment/)).

**Add calendar** has two ways. Either way the new calendar is read at once and the screens show it at
their next update, with no restart.

<div class="vd-pair">

![The Add calendar sheet on a desktop: Sign in chosen, iCloud, the Apple ID and the app-specific password](../../../assets/panel/calendar-add-1440.webp)

![The same sheet on a phone](../../../assets/panel/calendar-add-390.webp)

</div>

### Paste a link

Copy the calendar's ICS or `webcal` link from its app's sharing settings and paste it, with a name
(1 to 16 characters, what the screens call it, unlike any other calendar's) and a colour. The hub reads the link before it saves
it and says how many events it found. When it is not a calendar, or does not answer, nothing is
saved and the sheet says why.

In Google Calendar, on a computer, it is the **Secret address in iCal format**: Settings, the
calendar, **Integrate calendar**
([Google's help](https://support.google.com/calendar/answer/37648)). Anyone with that link can
read the calendar, so treat it as a password; the hub does.

### Sign in

1. Choose **iCloud**, or **Other server** and type its CalDAV address.
2. Enter the username and the password.
3. **Find calendars** lists the account's calendars, none ticked. Tick the ones for the screens,
   shorten a name if it is over 16 characters, and add them. Nothing is stored before that.

For iCloud the username is your Apple ID and the password is an **app-specific password**, never
your Apple Account's own: sign in at account.apple.com, go to **Sign-In and Security**, then
**App-Specific Passwords**, and make one named Vesper
([Apple's help](https://support.apple.com/en-us/102654)). Apple gives them only to an account with
two-factor authentication. Revoking it, or changing the account's own password, which revokes them
all, signs Vesper out: make a new one and use **Sign in again**.

| | |
|---|---|
| Address | `https://`, always. Plain `http://` only for a server at a private or loopback IP address (`http://192.168.1.20:5232`), where the password crosses your network unencrypted |
| Sign-in | HTTP Basic. A server that takes only Digest does not work |
| Read | Each calendar by itself, from yesterday to two days past `horizonDays` |
| The password goes | To the host you typed, and for iCloud to hosts under `icloud.com`. A server that points anywhere else is an error that names the other host; a calendar it lists on another host is left out |
| When it is refused | "Did not accept the username or password" is the password. "Refused the request (403)" is not: check the address, or what the account may do on that server |
| Most calendars listed | 64 on one account |

### Changing and removing

| On a calendar from the panel | |
|---|---|
| **Name, colour or link** | A new link is read before it replaces the old one. An [Agenda](/docs/widgets/agenda/) set to some calendars picks them by name: after a rename, pick it again there |
| **Sign in again** | A new password for the account, checked with the server before it is saved. It serves every calendar of that account |
| **Remove** | Its events leave the screens at their next update. An account's password is deleted with its last calendar |

A calendar from the config file is there to look at: it says so, and is changed in the file.

### What is stored

Links and passwords are kept in the hub's database, encrypted (XChaCha20-Poly1305) with a key
that is not in it: `secret.key` in `DATA_DIR`, made the first time one is needed, or
`VESPER_SECRET_KEY` when you set it ([environment](/docs/hub/environment/)). The key is **not in
the nightly backup**: keep a copy of it, or the restored hub cannot read them
([backups](/docs/hub/backups/#panel-calendars)).

The panel, the screens, the API, `/metrics` and the log never show a link or a password: a link
shows as its host, an account as its username. The YAML export carries nothing about panel
calendars.

When the key is lost, a calendar says "Can't read the saved link: add it again" or "Can't read the
saved password: sign in again", and the others go on.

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
| Feeds | One to eight, counted with the panel's. Each has a `name` (1 to 16 characters, no two alike; capitals make no difference, A to Z only), what the screen and the panel call it |
| Address | `url`, or `urlEnv`: the name of an environment variable holding it, read when the hub starts. Unset, empty or not `http(s)`, the hub does not start, and says which key |
| Colour | `blue`, `orange`, `green`, `pink`, `yellow`, `purple`, `teal` or `red`. Unset: the first no other feed has |
| Read | Every 5 minutes, by the hub only, each feed on its own. A feed that fails keeps its last good events, marked stale, and is tried again within a minute; the others are untouched. One bad event never fails a feed: it is left out and counted |
| Kept | Events on today or within `horizonDays` days |
| Private | An address may be a secret, in its path or a token: it never leaves the hub. `/api/v1/config` drops it, and the screen and `/metrics` show the feed's name only |
| Built | Only when there is a calendar, here or from the panel |

`homeZone` and `horizonDays` are for every calendar, the panel's too. Without this block the
panel's use the config's `timezone` and seven days.

The config's feeds come first: when the file grows past what is left of the eight, the panel's last
ones say they are over the limit and are not read.

The one-feed form from before still reads: `widgets.calendar` with `url`, `homeZone` and
`horizonDays` is one feed named by its host, blue; `/api/v1/config` shows its address as far as the
host. A config cannot have both.

## On the screen

The events list (AHEAD) and the Countdown take **Calendar** among their sources, on by default; a
widget's sources can leave it out ([events](/docs/widgets/events/),
[countdown](/docs/widgets/countdown/)). The [Agenda](/docs/widgets/agenda/) lists today and the
next days by day, from every feed or the ones you pick.

![An Agenda page over two calendars: today and tomorrow, each event with its time, its name and its calendar's colour](../../../assets/screen/agenda.webp)

Each event shows its feed's colour as a small square or strip, always on black, so it reads at
every hour of the day and night. The text stays in the page's own colours. With two feeds or more
an event also names its feed, where there is room. An event under way says **NOW** and when it
ends; one over several days shows on each of them, and one begun yesterday counts as today's.
Times are on the clock of the layout's place: the same event is at 16:00 on a screen in London and at
11:00 on one in New York.

## How events are read

| In the feed | On the screen |
|---|---|
| An all-day event (`DTSTART` a date) | That calendar day, never shifted by a zone. `DTEND` is the day after the last; an event over several days shows on each |
| A time in UTC (`...Z`) | That instant, on the clock of the layout's place |
| A time with `TZID=` | The instant it is in that zone, the same way: a tz database name (`Europe/London`), or a Windows name as Outlook and Exchange write them (`W. Europe Standard Time`), mapped by Unicode CLDR's table |
| A `TZID` nothing knows | That event is left out and counted in the feed's status. The rest of the feed is read |
| A value that cannot be read: no `DTSTART`, a date, `DURATION`, `EXDATE` or `RRULE` that breaks the format, a line with no value, an event longer than ten years | That event is left out and counted, the same way. The rest of the feed is read |
| A time with no zone | That time in `homeZone` |
| `DTEND` or `DURATION` | The end: "12:00 to 13:30", or NOW and UNTIL while it runs. An event that ends at midnight runs to the end of its day |
| `STATUS:CANCELLED` | Not shown |
| A body that is not an iCalendar (it does not begin with `BEGIN:VCALENDAR`: an error page, a sign-in page), an HTTP error, or a body over 5 MB | The read fails; the feed keeps its last good events, marked stale |

Not read: reminders, attendees, descriptions, locations.

## Repeating events

A repeating event (`RRULE`) is worked out over the days shown:

| Read | |
|---|---|
| How often | `FREQ` DAILY, WEEKLY, MONTHLY or YEARLY, with `INTERVAL` |
| How long | `COUNT`, or `UNTIL` as a date or a date-time (the last one included). The first date always counts |
| Which days | `BYDAY` (`TU,TH`; in a monthly or yearly rule also `2MO`, the second Monday, or `-1FR`, the last Friday), `BYMONTHDAY` (`-1` is the month's last day), `BYMONTH`, `WKST` |
| Exceptions | `EXDATE` in every form, one occurrence moved with `RECURRENCE-ID`, or cancelled with `STATUS:CANCELLED` |

A repeat keeps its local time when the clocks change: a 09:00 class stays at 09:00. A time the
clocks skip in spring is read as if they had not yet changed (02:30 on a 02:00 to 03:00 jump shows
as 03:30); a time that happens twice in autumn is the earlier one.

Anything else the format allows (`BYSETPOS`, `BYWEEKNO`, `BYYEARDAY`, hourly and finer, `RDATE`,
two `RRULE`s) shows its first date only, marked **Repeats** and counted in the feed's status; it
never fails the feed. So does a series too long to walk (over 20,000 steps or 10,000 dates). A rule
that breaks the format (no `FREQ`, a number that is not one, `COUNT` with `UNTIL`, `2MO` in a daily
or weekly rule) is never guessed at: that event is left out and counted.

## Limits

Eight calendars per hub, from the panel and the config file together, shared by every layout that
shows the calendar. A feed comes from someone else's server, so the hub reads it within limits; past one,
it says so in the feed's status rather than slowing down or stopping:

| Limit | Past it |
|---|---|
| A feed's body, or a CalDAV calendar's answer: 5 MB | The read fails; the feed keeps its last good events, marked stale |
| One event's length: ten years | That event is left out and counted |
| A `BYDAY`, `BYMONTHDAY` or `BYMONTH` list: 366 values | That event is left out and counted |
| A `SUMMARY`: 200 characters | The rest is cut |
| One series: 20,000 steps, 10,000 dates | Its first date only, marked **Repeats** |
| One feed over the days shown: 10,000 events and occurrences, 1,000,000 steps and dates worked out for its repeats | Its other events are left out and counted |
| A long repeating event, still under way: looked for back to a year before today | An occurrence begun earlier is not shown |
| A feed's error in the panel: 120 characters | The rest is cut |

The reader is tested on sample exports written by hand in the style of Google Calendar,
Apple Calendar and Outlook, kept in the repository; it has not been tried against every calendar
app's real export. Signing in was tried against a real Radicale 3.9.3; iCloud is tested against a
stand-in that answers as its documented hosts do, not yet with a real Apple Account.
