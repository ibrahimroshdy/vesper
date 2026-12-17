---
title: Get started
description: From nothing to a claimed wall, step by step - run the hub, set the password, make any screen a wall, claim it, edit a screen.
---

From nothing to a wall showing your layout. A browser wall takes minutes; a Raspberry Pi about
twenty, most of it the SD card. Just looking? [Try it in five minutes](/docs/try-it/) on a laptop.

| You need | |
|---|---|
| A place to run the hub | Any always-on machine with Docker, Docker Compose or Kubernetes, amd64 or arm64 ([requirements](/docs/hub/requirements/)) |
| A screen | Any browser (a tablet, a TV's own browser, an old laptop), or a Raspberry Pi, a VM or a laptop with Linux ([choose a wall](/docs/walls/choose/)) |
| A phone or laptop | For the panel |

## 1. Run the hub

The hub is one container. It serves the panel, these docs, the walls' API, the installer and the
wall program. This says which release is the newest; put it in place of `vX.Y.Z` on this page
([releases](/docs/project/releases/)):

```sh
docker run --rm --pull always ghcr.io/ibrahimroshdy/vesper:latest version
```

Then start the hub:

```sh
docker run -d --name vesper --restart unless-stopped -p 7900:8080 \
  -v vesper-data:/data -v vesper-backups:/backups \
  -e VESPER_WALL_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:vX.Y.Z
```

Use the machine's own LAN address in `VESPER_WALL_URL`: it is how walls reach the hub, plain
HTTP. Check it: `curl http://192.168.1.10:7900/api/v1/health` answers `{"ok":true,...}`.
The same with [Docker Compose](/docs/hub/compose/) or on [Kubernetes](/docs/hub/kubernetes/).

## 2. Set the password

The hub keeps no password, only its argon2id hash. Make one with the binary itself, twelve
characters at least:

```sh
docker run --rm -it ghcr.io/ibrahimroshdy/vesper:vX.Y.Z hash-password
```

Give the hash to the hub as `VESPER_PASSWORD_HASH`: with Docker,
`-e VESPER_PASSWORD_HASH='$argon2id$...'` (single quotes: the hash is full of `$`), so remove the
container and run it again with that line added. Until it is set, sign-in answers 503 and walls
still work ([sign-in](/docs/hub/sign-in/)).

Open the hub's address in a browser and sign in.

<div class="vd-pair">

![The sign-in page on a desktop: the Vesper mark, the password field and Sign in](../../assets/panel/login-1440.webp)

![The sign-in page on a phone](../../assets/panel/login-390.webp)

</div>

## 3. Make a screen a wall

The quickest wall is a browser: on the screen, open `http://192.168.1.10:7900/display`. Tap once
for full screen. A tablet, a TV's own browser or an old laptop all work ([browser wall](/docs/walls/browser/)).

For a screen that draws itself and keeps going when the hub is away, a Raspberry Pi or any Linux
machine with a screen takes one command ([choose a wall](/docs/walls/choose/)):

```sh
curl -fsSL http://192.168.1.10:7900/install | sudo sh -s -- --name "Kitchen"
```

The installer says what it does, seven steps, then hands the screen to the wall:

```text
[1/7] Checking this device and the hub.
[2/7] Downloading the wall program from the hub.
[3/7] Creating the wall's user and its folder.
[4/7] Writing the wall service.
[5/7] Setting up automatic updates.
[6/7] Naming this wall.
[7/7] Starting the wall.

Done. This screen now shows a claim code. Open the panel, Walls, Claim, and type it.
```

Nothing reboots. A Pi from a blank card: [Raspberry Pi](/docs/walls/raspberry-pi/).

## 4. Claim it

The screen shows **Claim this wall**, a six-character code and a QR code. The QR needs the hub's
address, the `VESPER_WALL_URL` of step 1.

![The claim card on a wall: CLAIM THIS WALL, the code KQ7DXM in huge letters, a QR code, and the panel's address](../../assets/wall/claim.webp)

In the panel, open **Walls**: the wall waits at the top. Tap **Claim**, or **Claim a wall** and
type the code. The QR opens the same claim sheet with the code filled in
([claim a wall](/docs/walls/claim/)).

<div class="vd-pair">

![The panel on a desktop: the claim sheet over the Walls page, with the code, the name Kitchen and the layout Living room](../../assets/panel/claim-1440.webp)

![The claim sheet on a phone](../../assets/panel/claim-390.webp)

</div>

Check the name, pick a layout (the first one is **Living room**, the wall as Vesper ships it),
**Claim**. The wall shows the layout within one poll, about ten seconds.

The layout's place decides the weather, the prayer or sun times, the holidays and the clock your
calendars' events are on. A fresh hub's starts in London, or at your config's place
([config](/docs/hub/config/)); change it on the layout page, then check
[Your calendar](/docs/panel/your-calendar/) for the daily rhythm and the holidays' countries.

## 5. Edit a screen

**Layouts**, **Living room**: the rotation, every screen as the hub draws it. Tap one.

<div class="vd-pair">

![The layout page on a desktop: the screens as thumbnails in their order, each with how long it stays, MARKETS and MONEY in Off](../../assets/panel/rotation-1440.webp)

![The rotation on a phone](../../assets/panel/rotation-390.webp)

</div>

The screen's picture is the editor: every part is numbered and tappable. Tap one to open its
widget, change it, **Apply to 1 wall**.

<div class="vd-pair">

![The screen editor on a desktop in three panes: the rotation, the WEATHER picture with its parts, and the Tiles widget's options](../../assets/panel/widget-1440.webp)

![The Tiles widget sheet on a phone: what to show, wind and rain units](../../assets/panel/widget-390.webp)

</div>

The toast says what changed, in the History's own words, with **Undo** for ten seconds. The
wall has it within ten seconds.

![The toast on a phone after the change: WEATHER: Rain off, applied to 1 wall, with Undo](../../assets/panel/applied-390.webp)

## Next

| | |
|---|---|
| [How it works](/docs/how-it-works/) | What happens behind each step |
| [Make a new screen](/docs/panel/new-screen/) | A screen of your own, from a template |
| [Calendars](/docs/feeds/calendar/) | Yours on the wall, added in the panel's Settings |
| [Photos](/docs/feeds/photos/) | From Immich or a folder |
| [Messages](/docs/hub/messages/) | A few words over every wall, from the panel or a script |
| [Several walls](/docs/several/walls-and-layouts/) | One layout for all, or one each |
| [Feeds](/docs/feeds/sources/) | Every source the hub reads, and your own |
| [Backups](/docs/hub/backups/) | Before the first real edit |
