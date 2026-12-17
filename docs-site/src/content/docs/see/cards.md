---
title: The cards
description: What a wall shows instead of its screens - the claim card, Identify, the calibration card, a message, and offline.
---

A wall shows one of these in place of its screens when it has something else to say. Each is drawn
by the same renderer as the screens, at the wall's own shape. The pictures are real: the claim and
offline cards from the preview example, the others from a throwaway hub's picture for a frame wall (`tools/docs-shots.sh wall` and `cards`).

## Claim this wall

A wall the hub does not know yet: a six-character code and a QR, until it is claimed
([claim a wall](/docs/walls/claim/)).

![The claim card: CLAIM THIS WALL, the code KQ7DXM in huge letters, a QR code, and the panel's address](../../../assets/wall/claim.webp)

## Identify

**Identify** on a wall's page in the panel: the wall shows its name full screen for ten seconds,
so you can tell which one is which ([a wall](/docs/panel/wall/)).

![The identify card: THIS WALL IS, then Kitchen in huge white letters on blue](../../../assets/wall/identify.webp)

## Fit this screen

**Fit edges** on a wall's page: the calibration card for five minutes, a thick bracket in each
corner of the area the wall draws in, the screen's mode and a line at the wall's text size. Bring
each edge in from the panel until all four brackets show whole; the wall moves within a second
([screens and TVs](/docs/walls/screens-and-tvs/#fit-edges)).

![The calibration card: Fit this screen, 1280 x 800, This is how big text is, and a bracket in each corner](../../../assets/wall/calibrate.webp)

When the screen gave its width in millimetres, the card also draws a 10 cm ruler; this one did not.

## A message

A few words sent from the panel, a script, n8n or Home Assistant, over the screen for as long as
they were sent for. The clock stays; the rotation goes on from where it was when the message ends
([messages](/docs/hub/messages/)).

![A message on a wall: KITCHEN, then Dinner is ready in huge letters on amber, the clock still in the top bar](../../../assets/wall/message.webp)

## Offline

The hub is away: the wall keeps its last layout and data on screen and says **OFFLINE** in the
top bar after 45 seconds, with the time it last heard from the hub, and the day when that was not
today ([how it works](/docs/how-it-works/#when-something-is-down)). A browser wall keeps its last
picture, marked **Offline, showing the last picture**.

![The NOW screen while the hub is away: the last data stays on screen with the OFFLINE marker in the top bar](../../../assets/wall/offline.webp)
