---
title: Settings
description: The panel's colours, the calendars and how to add one, the photo sources, signed-in sessions, Export and Import, the password, the version.
---

<div class="vd-pair">

![Settings on a desktop: panel colours, two calendars with Add calendar, the photo sources, the signed-in sessions](../../../assets/panel/settings-1440.webp)

![Settings on a phone](../../../assets/panel/settings-390.webp)

</div>

| Section | What |
|---|---|
| Panel colours | Like this device, Day, Night. The panel only, never a screen |
| Calendars | Each [calendar](/docs/feeds/calendar/) the hub reads: its colour, name, where it comes from, last read, events, what it left out, and whether it is stale. **Add calendar** pastes a link or signs in to iCloud or another CalDAV server; a calendar added here is renamed, recoloured or removed from its menu. Those from the hub's config file are read only ([in the panel](/docs/feeds/calendar/#in-the-panel)) |
| Photos | Each [photo source](/docs/feeds/photos/) the hub reads (Immich, a folder), read only: its photos, when it was last listed, what it left out, and whether it is stale; and the disk the prepared pictures take. Sources are set in the hub's config file |
| Signed in | Every session: the browser, when it signed in, when last seen. **Sign out** on any |
| Export and import | Every layout, snapshot and template as one YAML file, `vesper-export-YYYY-MM-DD.yaml` (the nightly backup's are `vesper-YYYY-MM-DD.yaml`, [backups](/docs/hub/backups/)) |
| Password | Set on the hub, as a hash ([sign-in](/docs/hub/sign-in/)) |
| Version | The hub's; the panel comes with it |
| Sign out | This browser. When the hub cannot be reached you are still signed in, and it says so |
