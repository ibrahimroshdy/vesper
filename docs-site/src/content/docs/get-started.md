---
title: Get started
description: Set up a self-hosted screen dashboard, step by step - make the password, run the hub in Docker, make any page a screen, claim it, edit a page.
---

From nothing to a screen showing your layout. A browser screen takes minutes; a Raspberry Pi about
twenty, most of it the SD card. Just looking? [Try it in five minutes](/docs/try-it/) on a laptop.

| You need | |
|---|---|
| A place to run the hub | Any always-on machine with Docker, Docker Compose or Kubernetes, amd64 or arm64 ([requirements](/docs/hub/requirements/)) |
| A page | Any browser (a tablet, a TV's own browser, an old laptop), or a Raspberry Pi, a VM or a laptop with Linux ([choose a screen](/docs/screens/choose/)) |
| A phone or laptop | For the panel |

## 1. Make the password

The hub is one container. This finds the newest release and keeps it in `V`, which the next commands
use. Run them in the same terminal (bash or zsh):

```sh
V=$(docker run --rm --pull always \
  ghcr.io/ibrahimroshdy/vesper:latest version | cut -d' ' -f2)
echo "$V"
```

The hub keeps no password, only its argon2id hash. This asks for the password twice, twelve
characters at least, and prints the hash:

```sh
docker run --rm -it "ghcr.io/ibrahimroshdy/vesper:$V" hash-password
```

## 2. Run the hub

Put the hash in, in single quotes (it is full of `$`), and the machine's own LAN address in
`VESPER_HUB_URL`: it is how screens reach the hub, plain HTTP.

```sh
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -e VESPER_PASSWORD_HASH='$argon2id$...' \
  -e VESPER_HUB_URL=http://192.168.1.10:7900 \
  "ghcr.io/ibrahimroshdy/vesper:$V"
```

It runs on that release until you change it ([releases](/docs/project/releases/)). Check it:
`curl http://192.168.1.10:7900/api/v1/health` answers `{"ok":true,...}`. If sign-in answers 503, the
hash did not reach the hub ([sign-in](/docs/hub/sign-in/)). The same with
[Docker Compose](/docs/hub/compose/) or on [Kubernetes](/docs/hub/kubernetes/).

Open the hub's address in a browser and sign in.

<div class="vd-pair">

![The sign-in page on a desktop: the Vesper mark, the password field and Sign in](../../assets/panel/login-1440.webp)

![The sign-in page on a phone](../../assets/panel/login-390.webp)

</div>

## 3. Make a page a screen

The quickest screen is a browser: on the page, open `http://192.168.1.10:7900/display`. Tap once
for full screen. A tablet, a TV's own browser or an old laptop all work ([browser screen](/docs/screens/browser/)).

For a page that draws itself and keeps going when the hub is away, a Raspberry Pi or any Linux
machine with a screen takes one command ([choose a screen](/docs/screens/choose/)):

```sh
curl -fsSL http://192.168.1.10:7900/install | sudo sh -s -- --name "Kitchen"
```

The installer says what it does, seven steps, then hands the page to the screen:

```text
[1/7] Checking this device and the hub.
[2/7] Downloading the screen program from the hub.
[3/7] Creating the screen's user and its folder.
[4/7] Writing the screen service.
[5/7] Setting up automatic updates.
[6/7] Naming this screen.
[7/7] Starting the screen.

Done. This page now shows a claim code. Open the panel, Screens, Claim, and type it.
```

Nothing reboots. A Pi from a blank card: [Raspberry Pi](/docs/screens/raspberry-pi/).

## 4. Claim it

The page shows **Claim this screen**, a six-character code and a QR code. The QR needs the hub's
address, the `VESPER_HUB_URL` of step 2.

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
