---
title: Claim, message and offline cards
description: Pictures of what a Vesper screen shows in place of its pages. The claim code, its name, the calibration card, a message, and offline.
---

A screen shows one of these in place of its pages when it has something else to say. Each is drawn by
the same code as the pages, at the screen's own shape. The pictures are real: `tools/docs-shots.sh
screen` makes the claim and offline cards, and `tools/docs-shots.sh cards` has a test hub draw the
others.

## Claim this screen

A screen the hub does not know yet shows a six-character code and a QR until you claim it ([claim a
screen](/docs/screens/claim/)).

![The claim card: CLAIM THIS SCREEN, the code KQ7DXM in huge letters, a QR code, and the panel's address](../../../assets/screen/claim.webp)

## Identify

Press **Identify** on a screen's page in the panel, and the screen shows its name full screen for ten
seconds, so you can tell which one it is ([one screen's page](/docs/panel/screen/)).

![The identify card: THIS SCREEN IS, then Kitchen in huge white letters on blue](../../../assets/screen/identify.webp)

## Fit this screen

Press **Fit edges** on a screen's page, and the screen shows the calibration card for five minutes. It
has a thick bracket in each corner of the area it draws in, the display's mode, and a line at the
screen's text size. In the panel, bring each edge in until you can see all four brackets whole; the
card moves within a second ([displays and TVs](/docs/screens/displays-and-tvs/#fit-edges)).

![The calibration card: Fit this screen, 1280 x 800, This is how big text is, and a bracket in each corner](../../../assets/screen/calibrate.webp)

When the display gives its width in millimetres, the card also has a 10 cm ruler. This one did not.

## A message

A message is a few words sent from the panel, a script, n8n or Home Assistant. It stays up for as long
as its sender chose. The clock stays too, and when the message ends the rotation goes on from where it
was ([messages](/docs/hub/messages/)).

![A message on a screen: KITCHEN, then Dinner is ready in huge letters on amber, the clock still in the top bar](../../../assets/screen/message.webp)

## Offline

When the hub is away, an installed screen keeps showing its last layout and data. After 45 seconds the
top bar says **OFFLINE**, with the time it last heard from the hub, and the day if that was not today
([how it works](/docs/how-it-works/#when-something-is-down)). A browser screen keeps its last picture,
marked **Offline, showing the last picture**.

![The NOW page while the hub is away: the last data stays on screen with the OFFLINE marker in the top bar](../../../assets/screen/offline.webp)
