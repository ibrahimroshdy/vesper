---
title: Claim a wall
description: A new wall shows a six-character code and a QR; scan it or type it in the panel to give the wall a name and a layout.
---

A wall that the hub does not know yet makes a key, enrols, and shows the **claim card**: a
six-character code and a QR. It shows nothing else until it is claimed.

![The claim card: CLAIM THIS WALL, the code KQ7DXM, a QR code, and the line Scan it with your phone, or type the code at vesper.example.com](../../../assets/wall/claim.webp)

## Claim it

| By | How |
|---|---|
| QR | Scan it with the phone's camera. It opens `PANEL/walls?claim=CODE` (`PANEL` is the hub's `VESPER_PANEL_URL`, else its `VESPER_WALL_URL`): the claim sheet with the code filled in, after sign-in if needed |
| Code | The panel, **Walls**: the wall waits at the top under **Waiting**. **Claim**, or **Claim a wall** and type the code |

<div class="vd-pair">

![The Walls page on a desktop with the claim sheet open: the code, the name and the layout to show](../../../assets/panel/claim-1440.webp)

![The claim sheet on a phone](../../../assets/panel/claim-390.webp)

</div>

The sheet asks for a **name** (the installer's `--name` is filled in) and a **layout**.
**Claim**: the hub gives the wall its own key's rights and the wall shows its layout within one
poll, about ten seconds.

The QR and the address come from the hub's `VESPER_PANEL_URL`, else from its `VESPER_WALL_URL`
([environment](/docs/hub/environment/)). A hub with neither sends none, and so does one with
`VESPER_COOKIE_SECURE=1` and no `VESPER_PANEL_URL`, since nobody can sign in on the walls' plain HTTP
address there. The card then shows the code and **Open your Vesper panel and type this code**, with
no QR. Type the code.

## The code

| | |
|---|---|
| Characters | Six, from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`: no I, O, 0 or 1 |
| Waiting list | Each waiting wall with its screen size, its colours and since when it waits |
| Expires | A wall that has not asked for 24 hours drops off the list; it enrols again when it next asks |
| How many | At most 20 waiting at once. When 20 wait, one that has been quiet for five minutes gives its place to a new one |

## After

| Action | Where | What it does |
|---|---|---|
| Identify | The wall's page | The wall shows its name full screen for ten seconds: which one is which |
| Rename, change layout | The wall's page, its menu | Within one poll |
| Duplicate its layout | The wall's menu, when the layout is shared | A copy for this wall alone |
| Forget wall | The wall's menu | Revokes its key. The wall enrols again with a new code; uninstall it first if it is gone for good |
