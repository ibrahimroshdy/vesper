---
title: Claim a screen
description: A new screen shows a six-character code and a QR; scan it or type it in the panel to give the screen a name and a layout.
---

A screen that the hub does not know yet makes a key, enrols, and shows the **claim card**: a
six-character code and a QR. It shows nothing else until it is claimed.

![The claim card: CLAIM THIS SCREEN, the code KQ7DXM, a QR code, and the line Scan it with your phone, or type the code at vesper.example.com](../../../assets/screen/claim.webp)

## Claim it

| By | How |
|---|---|
| QR | Scan it with the phone's camera. It opens `PANEL/screens?claim=CODE` (`PANEL` is the hub's `VESPER_PANEL_URL`, else its `VESPER_HUB_URL`): the claim sheet with the code filled in, after sign-in if needed |
| Code | The panel, **Screens**: the screen waits at the top under **Waiting**. **Claim**, or **Claim a screen** and type the code |

<div class="vd-pair">

![The Screens page on a desktop with the claim sheet open: the code, the name and the layout to show](../../../assets/panel/claim-1440.webp)

![The claim sheet on a phone](../../../assets/panel/claim-390.webp)

</div>

The sheet asks for a **name** (the installer's `--name` is filled in) and a **layout**.
**Claim**: the hub gives the screen its own key's rights and the screen shows its layout within one
poll, about ten seconds.

The QR and the address come from the hub's `VESPER_PANEL_URL`, else from its `VESPER_HUB_URL`
([environment](/docs/hub/environment/)). A hub with neither sends none, and so does one with
`VESPER_COOKIE_SECURE=1` and no `VESPER_PANEL_URL`, since nobody can sign in on the screens' plain HTTP
address there. The card then shows the code and **Open your Vesper panel and type this code**, with
no QR. Type the code.

## The code

| | |
|---|---|
| Characters | Six, from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`: no I, O, 0 or 1 |
| Waiting list | Each waiting screen with its screen size, its colours and since when it waits |
| Expires | A screen that has not asked for 24 hours drops off the list; it enrols again when it next asks |
| How many | At most 20 waiting at once. When 20 wait, one that has been quiet for five minutes gives its place to a new one |

## After

| Action | Where | What it does |
|---|---|---|
| Identify | The screen's page | The screen shows its name full screen for ten seconds: which one is which |
| Rename, change layout | The screen's page, its menu | Within one poll |
| Duplicate its layout | The screen's menu, when the layout is shared | A copy for this screen alone |
| Forget screen | The screen's menu | Revokes its key. The screen enrols again with a new code; uninstall it first if it is gone for good |
