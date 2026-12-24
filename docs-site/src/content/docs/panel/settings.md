---
title: Panel settings
description: The Settings page of the Vesper panel. Colours, calendars, photo sources, agent keys, signed-in browsers, export and import.
---

<div class="vd-pair">

![Settings on a desktop: panel colours, two calendars with Add calendar, the photo sources, and the agents with Add agent](../../../assets/panel/settings-1440.webp)

![Settings on a phone](../../../assets/panel/settings-390.webp)

</div>

| Section | What |
|---|---|
| Panel colours | Like this device, Day or Night. This changes the panel only, never a screen |
| Calendars | Each [calendar](/docs/feeds/calendar/) the hub reads: its colour, its name, where it comes from, when it was last read, its events, what it left out, and whether it is stale. **Add calendar** takes a link, or signs in to iCloud or another CalDAV server. A calendar added here can be renamed, recoloured or removed from its menu. Those from the hub's config file cannot be changed here ([in the panel](/docs/feeds/calendar/#in-the-panel)) |
| Photos | Each [photo source](/docs/feeds/photos/) the hub reads (Immich, a folder): how many photos, when it was last listed, what it left out, and whether it is stale. Also the disk space the prepared pictures take. Sources are set in the hub's config file |
| Agents | The keys that let AI agents and scripts use this hub. **Add agent** makes one, and **Remove** ends it ([agents](/docs/agents/)) |
| Signed in | Every browser that is signed in: when it signed in and when it was last seen. **Sign out** ends any of them |
| Export and import | Every layout, snapshot and template as one YAML file, `vesper-export-YYYY-MM-DD.yaml`. The nightly backup's files are called `vesper-YYYY-MM-DD.yaml` ([backups](/docs/hub/backups/)) |
| Password | Where the password is kept. You set a new one on the hub's machine, not here ([sign-in](/docs/hub/sign-in/#a-new-password)) |
| About | The version of the hub, and of the panel, which comes with it. The licence, the notices and the sources of the data |
| Sign out | Signs out this browser. If the hub cannot be reached you stay signed in, and the panel says so |
