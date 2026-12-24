---
title: The cards
description: What a screen shows instead of its pages - the claim card, Identify, the calibration card, a message, and offline.
---

A screen shows one of these in place of its pages when it has something else to say. Each is drawn
by the same renderer as the pages, at the screen's own shape. The pictures are real: the claim and
offline cards from the preview example, the others from a throwaway hub's picture for a picture frame (`tools/docs-shots.sh screen` and `cards`).

## Claim this screen

A screen the hub does not know yet: a six-character code and a QR, until it is claimed
([claim a screen](/docs/screens/claim/)).

![The claim card: CLAIM THIS SCREEN, the code KQ7DXM in huge letters, a QR code, and the panel's address](../../../assets/screen/claim.webp)

## Identify

**Identify** on a screen's page in the panel: the screen shows its name full screen for ten seconds,
so you can tell which one is which ([a screen](/docs/panel/screen/)).

![The identify card: THIS SCREEN IS, then Kitchen in huge white letters on blue](../../../assets/screen/identify.webp)

## Fit this screen

**Fit edges** on a screen's page: the calibration card for five minutes, a thick bracket in each
corner of the area the screen draws in, the screen's mode and a line at the screen's text size. Bring
each edge in from the panel until all four brackets show whole; the screen moves within a second
([Displays and TVs](/docs/screens/displays-and-tvs/#fit-edges)).

![The calibration card: Fit this screen, 1280 x 800, This is how big text is, and a bracket in each corner](../../../assets/screen/calibrate.webp)

When the page gave its width in millimetres, the card also draws a 10 cm ruler; this one did not.

## A message

A few words sent from the panel, a script, n8n or Home Assistant, over the screen for as long as
they were sent for. The clock stays; the rotation goes on from where it was when the message ends
([messages](/docs/hub/messages/)).

![A message on a screen: KITCHEN, then Dinner is ready in huge letters on amber, the clock still in the top bar](../../../assets/screen/message.webp)

## Offline

The hub is away: the screen keeps its last layout and data on screen and says **OFFLINE** in the
top bar after 45 seconds, with the time it last heard from the hub, and the day when that was not
today ([how it works](/docs/how-it-works/#when-something-is-down)). A browser screen keeps its last
picture, marked **Offline, showing the last picture**.

![The NOW page while the hub is away: the last data stays on screen with the OFFLINE marker in the top bar](../../../assets/screen/offline.webp)
