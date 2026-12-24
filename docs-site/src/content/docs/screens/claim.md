---
title: Claim a screen
description: Add a new screen to your Vesper hub. Scan the QR it shows, or type its six-character code in the panel, then pick a name and a layout.
---

A screen the hub does not know yet shows the **claim card**: a six-character code, and a QR when the
hub knows its own address. It shows nothing else until you claim it. Behind the card, the screen has
made a key and enrolled with the hub.

![The claim card: CLAIM THIS SCREEN, the code KQ7DXM, a QR code, and the line Scan it with your phone, or type the code at vesper.example.com](../../../assets/screen/claim.webp)

## Claim it

| By | How |
|---|---|
| QR | Scan it with your phone's camera. It opens `PANEL/screens?claim=CODE`, the claim sheet with the code filled in. You sign in first if you need to. `PANEL` is the hub's `VESPER_PANEL_URL`, else its `VESPER_HUB_URL` |
| Code | In the panel, open **Screens**. The new screen is at the top, under **Waiting**: press **Claim** there. Or press **Claim a screen** and type the code |

<div class="vd-pair">

![The Screens page on a desktop with the claim sheet open: the code, the name and the layout to show](../../../assets/panel/claim-1440.webp)

![The claim sheet on a phone](../../../assets/panel/claim-390.webp)

</div>

The sheet asks for a **name** (the installer's `--name` is filled in) and a **layout**. Press
**Claim**, and the screen shows its layout within about ten seconds.

### A card without a QR

The QR and the address on the card come from the hub's `VESPER_PANEL_URL`, else from its
`VESPER_HUB_URL` ([environment](/docs/hub/environment/)). Two kinds of hub show the code alone, with
**Open your Vesper panel and type this code**:

- a hub with neither of the two set, as a new one is: set `VESPER_HUB_URL` to get the QR;
- a hub with `VESPER_COOKIE_SECURE=1` and no `VESPER_PANEL_URL`, because nobody can sign in there at
  the plain HTTP address.

## The code

| | |
|---|---|
| Characters | Six, from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`: no I, O, 0 or 1 |
| Waiting list | Each waiting screen with its size in pixels, its colours, and since when it has waited |
| Expires | A screen the hub has not heard from for 24 hours drops off the list. It comes back when it next asks |
| How many | At most 20 waiting at once. When 20 wait, one that has been quiet for five minutes gives its place to a new one |

## After

| Action | Where | What it does |
|---|---|---|
| Identify | The screen's page in the panel | The screen shows its name full screen for ten seconds, so you can tell which one it is |
| Rename, change layout | The screen's page, its menu | The screen follows within ten seconds |
| Duplicate its layout | The same menu, when the layout is shared | Makes a copy for this screen alone |
| Forget screen | The same menu | Its key stops working and it shows a new claim code. If you are removing it for good, [uninstall](/docs/screens/install/#uninstall) it first |
