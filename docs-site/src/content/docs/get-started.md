---
title: Get started
description: Set up a self-hosted dashboard on a TV, tablet or Raspberry Pi, step by step. Start it with Docker, add a screen, then change it from your phone.
---

From nothing to a screen showing your layout. A browser screen takes minutes; a Raspberry Pi about
twenty, most of it the SD card. Looking first? The [live
demo](https://ibrahimroshdy.com/vesper/demo/), or [try it in five minutes](/docs/try-it/) on a laptop.

| You need | |
|---|---|
| A place to run the hub | Any always-on machine with Docker, Docker Compose or Kubernetes, amd64 or arm64 ([requirements](/docs/hub/requirements/)) |
| A screen | Anything with a browser (a tablet, a TV, an old laptop), or a Raspberry Pi, a VM or a laptop with Linux ([choose a screen](/docs/screens/choose/)) |
| A phone or laptop | For the panel |

## 1. Start the hub

The hub is one container:

```sh
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -e VESPER_HUB_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:latest
```

`VESPER_HUB_URL` is this machine's own address on your network. With it, a new screen shows a QR code
that opens the panel. The rest works without it.

The hub stays on the release you started until you pull a newer one. To name the release yourself:
[Docker](/docs/hub/docker/). The same with [Docker Compose](/docs/hub/compose/) or on
[Kubernetes](/docs/hub/kubernetes/).

## 2. Choose a password

Open `http://192.168.1.10:7900/`. A new hub asks for a password, 12 characters or more. Do it right
away: until there is one, whoever opens the page first chooses it. The hub keeps only its hash.
Forgotten, or kept in a file instead: [sign-in](/docs/hub/sign-in/).

From then on the same page signs you in.

<div class="vd-pair">

![The sign-in page on a desktop: the Vesper mark, the password field and Sign in](../../assets/panel/login-1440.webp)

![The sign-in page on a phone](../../assets/panel/login-390.webp)

</div>

## 3. Add a screen

The quickest screen is a browser: on the TV, tablet or laptop, open
`http://192.168.1.10:7900/display`. Tap once for full screen ([browser
screen](/docs/screens/browser/)).

For a screen that draws itself and keeps going when the hub is away, a Raspberry Pi or any Linux
machine with a display takes one command ([choose a screen](/docs/screens/choose/)):

```sh
curl -fsSL http://192.168.1.10:7900/install | sudo sh -s -- --name "Kitchen"
```

The installer says what it does, seven steps, then hands the display to Vesper:

```text
[1/7] Checking this device and the hub.
[2/7] Downloading the screen program from the hub.
[3/7] Creating the screen's user and its folder.
[4/7] Writing the screen service.
[5/7] Setting up automatic updates.
[6/7] Naming this screen.
[7/7] Starting the screen.

Done. This screen now shows a claim code. Open the panel, Screens, Claim, and type it.
```

Nothing reboots. A Pi from a blank card: [Raspberry Pi](/docs/screens/raspberry-pi/).

## 4. Claim it

The screen shows **Claim this screen**, a six-character code and a QR code. The QR needs the hub's
address, the `VESPER_HUB_URL` of step 1.

![The claim card on a screen: CLAIM THIS SCREEN, the code KQ7DXM in huge letters, a QR code, and the panel's address](../../assets/screen/claim.webp)

In the panel, open **Screens**: the screen waits at the top. Tap **Claim**, or **Claim a screen** and
type the code. The QR opens the same claim sheet with the code filled in
([claim a screen](/docs/screens/claim/)).

<div class="vd-pair">

![The panel on a desktop: the claim sheet over the Screens page, with the code, the name Kitchen and the layout Living room](../../assets/panel/claim-1440.webp)

![The claim sheet on a phone](../../assets/panel/claim-390.webp)

</div>

Check the name, pick a layout (the first one is **Living room**, the screen as Vesper ships it),
**Claim**. The screen shows the layout within one poll, about ten seconds.

The layout's place decides the weather, the prayer or sun times, the holidays and the clock your
calendars' events are on. A fresh hub's starts in London, or at your config's place
([config](/docs/hub/config/)); change it on the layout page, then check
[Your calendar](/docs/panel/your-calendar/) for the daily rhythm and the holidays' countries.

## 5. Edit a page

**Layouts**, **Living room**: the rotation, every page as the hub draws it. Tap one.

<div class="vd-pair">

![The layout page on a desktop: the pages as thumbnails in their order, each with how long it stays, MARKETS and MONEY in Off](../../assets/panel/rotation-1440.webp)

![The rotation on a phone](../../assets/panel/rotation-390.webp)

</div>

The page's picture is the editor: every part is numbered and tappable. Tap one to open its
widget, change it, **Apply to 1 screen**.

<div class="vd-pair">

![The page editor on a desktop in three panes: the rotation, the WEATHER picture with its parts, and the Tiles widget's options](../../assets/panel/widget-1440.webp)

![The Tiles widget sheet on a phone: what to show, wind and rain units](../../assets/panel/widget-390.webp)

</div>

The toast says what changed, in the History's own words, with **Undo** for ten seconds. The
screen has it within ten seconds.

![The toast on a phone after the change: WEATHER: Rain off, applied to 1 screen, with Undo](../../assets/panel/applied-390.webp)

## Next

| | |
|---|---|
| [How it works](/docs/how-it-works/) | What happens behind each step |
| [Make a new page](/docs/panel/new-page/) | A page of your own, from a template |
| [Calendars](/docs/feeds/calendar/) | Yours on the screen, added in the panel's Settings |
| [Photos](/docs/feeds/photos/) | From Immich or a folder |
| [Messages](/docs/hub/messages/) | A few words over every screen, from the panel or a script |
| [Several screens](/docs/several/screens-and-layouts/) | One layout for all, or one each |
| [Feeds](/docs/feeds/sources/) | Every source the hub reads, and your own |
| [Backups](/docs/hub/backups/) | Before the first real edit |
