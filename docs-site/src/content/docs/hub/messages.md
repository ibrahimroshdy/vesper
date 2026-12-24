---
title: Messages
description: Show a message on every screen for a while, sent from the panel, curl, n8n or Home Assistant with a token that can do nothing else.
---

A message is a few words shown in place of a screen's pages for as long as you choose: "Dinner's
ready", "The car is charged". The black top bar stays, with the clock. The rest turns amber, with the
words as big as they fit. When the message ends, the rotation goes on from exactly where it was.

Send one from the panel (**Screens**, **Messages**), or from anything that can make an HTTP request
with the message token: a script, n8n, Home Assistant. An [agent or the command line](/docs/agents/) can
send one too, with a key of its own.

![A message on a screen: KITCHEN, then Dinner is ready in huge letters on amber, the clock still in the top bar](../../../assets/screen/message.webp)

## What a screen shows

| | |
|---|---|
| One message | The title in capitals, if there is one, then the text, left-aligned and as big as it fits. Long words wrap; nothing is cut short |
| Several | The newest, with **+N MORE** under it. When it ends, the next newest |
| A screen's own card | Identify and calibration cards come first; the message shows again after them |
| The rotation | Stops while a message is up, and goes on from there when the last one ends |
| Picture frames and browser screens | The same card, in their next picture ([picture frames](/docs/screens/picture-frames/)) |
| The panel | The screen's mirror and its card on **Screens** show the message too |

A screen shows a new message at most 10 seconds after it is sent. It ends the message by its own
clock, even when it cannot reach the hub.

## Limits

| Field | Rule |
|---|---|
| `text` | Required. Plain text, at most 140 characters once trimmed; every run of spaces and line breaks becomes one space |
| `title` | Optional, at most 32 characters, drawn in capitals |
| `screens` | Optional: screens by name, slug or id (`["kitchen", "Office", 3]`). A name two screens share means both. Left out or empty: every screen, and any screen claimed while the message is up |
| `seconds` | How long: 5 to 43200 (12 hours). 60 when left out |
| Characters | Only what the screens' font has: Western European letters with their accents, digits and punctuation. Any other letter (Polish ł, Greek, Arabic, Chinese) and emoji are refused, and the error names them |
| Up at once | 20. The 21st ends the oldest one, and the answer lists it in `ended` |
| Sent with the token | 30 a minute; the 31st is a 429 with `Retry-After` |

Any message within these limits fits on every screen, at every shape and text size, without a word
cut short.

## From the panel

**Screens**, **Messages**: type the words, add a title if you want one, pick every screen or some, and
choose how long. The messages up now are listed below, each with its time left and **End**.

<div class="vd-pair">

![The Messages page on a desktop: Dinner is ready written with the title Kitchen, every screen, for one minute, and nothing up now](../../../assets/panel/messages-1440.webp)

![The same page on a phone](../../../assets/panel/messages-390.webp)

</div>

## The API

| Method | Path | Body | Answers |
|---|---|---|---|
| POST | `/api/v1/messages` | `{ text, title?, screens?, seconds? }` | 201 and the message: `{ id, text, title?, everyScreen, screens, sender, since, until, ended? }` |
| GET | `/api/v1/messages` | | The messages up now, newest first |
| DELETE | `/api/v1/messages/{id}` | | 204: ended now. 404 when it is not up |
| DELETE | `/api/v1/messages` | | `{ "ended": n }`: every message ended now |

A refused message is a 422 with `{ "error": "...", "key": "text" }`; the key is `text`, `title`,
`seconds` or `screens[0]` (the first screen it does not know). A body that is not JSON is a 415.

## Who may send

| Who | How |
|---|---|
| The owner, in the panel | The session cookie and a JSON body, like every other panel write |
| Anything else | `Authorization: Bearer <token>`, the token in `VESPER_MESSAGE_TOKEN` |

The token creates, lists and ends messages, and nothing else: the panel's routes and the screens'
routes answer 401 to it. The hub never writes it to its log, and compares it in constant time.

| `VESPER_MESSAGE_TOKEN` | Hub |
|---|---|
| Unset or empty | Starts; only the panel sends messages. A bearer token on `/api/v1/messages` is a 401 |
| 32 or more visible characters | Starts, token sending on |
| Shorter than 32 characters, or anything but visible ASCII | Refuses to start, naming `VESPER_MESSAGE_TOKEN`, never the value |

### Make the token

```sh
openssl rand -hex 32
```

That makes 64 characters. Give it to the hub as an environment variable and restart it:

| Where | How |
|---|---|
| Docker | `-e VESPER_MESSAGE_TOKEN=...` ([Docker](/docs/hub/docker/)) |
| Docker Compose | `VESPER_MESSAGE_TOKEN=...` in a `.env` file beside `compose.yaml` ([Compose](/docs/hub/compose/)) |
| Kubernetes | The key `VESPER_MESSAGE_TOKEN` in the Secret `vesper` ([Kubernetes](/docs/hub/kubernetes/#the-password)) |

To change it, set a new one and restart the hub; the old one then stops working. Treat it like a
password: whoever has it can put words on your screens for twelve hours at a time.

## curl

First put the token in your shell's `VESPER_MESSAGE_TOKEN`, from where you keep it.

```sh
# Every screen, for a minute.
curl -sS https://vesper.example.com/api/v1/messages \
  -H "Authorization: Bearer $VESPER_MESSAGE_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"text": "Dinner is ready"}'

# Two screens, with a title, for five minutes.
curl -sS https://vesper.example.com/api/v1/messages \
  -H "Authorization: Bearer $VESPER_MESSAGE_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"title": "Garage", "text": "The car is charged", "screens": ["kitchen", "office"], "seconds": 300}'

# What is up, then end one, then end them all.
curl -sS https://vesper.example.com/api/v1/messages -H "Authorization: Bearer $VESPER_MESSAGE_TOKEN"
curl -sS -X DELETE https://vesper.example.com/api/v1/messages/7 -H "Authorization: Bearer $VESPER_MESSAGE_TOKEN"
curl -sS -X DELETE https://vesper.example.com/api/v1/messages -H "Authorization: Bearer $VESPER_MESSAGE_TOKEN"
```

On the hub's own network, the address screens use works too: `http://192.168.1.10:7900/api/v1/messages`.

## n8n

Use an **HTTP Request** node, set as n8n's own documentation describes (node version 4.5,
[HTTP Request](https://docs.n8n.io/integrations/builtin/core-nodes/n8n-nodes-base.httprequest) and
[its credentials](https://docs.n8n.io/integrations/builtin/credentials/httprequest)):

| Field | Value |
|---|---|
| **Method** | `POST` |
| **URL** | `https://vesper.example.com/api/v1/messages` |
| **Authentication** | **Generic Credential Type**, then **Header Auth**: **Name** `Authorization`, **Value** `Bearer ` and the token. (**Bearer Auth**, with the token in **Bearer Token**, sends the same header) |
| **Send Body** | On |
| **Body Content Type** | **JSON** |
| **Specify Body** | **Using JSON** |

The JSON:

```json
{
  "title": "Office",
  "text": "Stand-up in five minutes",
  "screens": ["office"],
  "seconds": 300
}
```

The token is in the credential, so it is not in the workflow, nor in an export of it.

## Home Assistant

Use a [RESTful Command](https://www.home-assistant.io/integrations/rest_command/), with the keys
its documentation lists (`url`, `method`, `headers`, `payload`, `content_type`) and the header kept
in `secrets.yaml`, as its own example does. In `configuration.yaml`:

```yaml
rest_command:
  vesper_message:
    url: "https://vesper.example.com/api/v1/messages"
    method: post
    headers:
      authorization: !secret vesper_message_authorization
    payload: '{"text": "{{ text }}", "screens": ["kitchen", "hall"], "seconds": 300}'
    content_type: "application/json; charset=utf-8"
```

In `secrets.yaml`, `Bearer ` and the token:

```yaml
vesper_message_authorization: "Bearer <the token>"
```

Then, in an automation or a script:

```yaml
- action: rest_command.vesper_message
  data:
    text: "The washing machine has finished"
```

The text goes into the JSON as it is, so keep double quotes and backslashes out of it. To see why the
hub refused a message, call the action with a `response_variable`, as the Home Assistant page shows:
`status` is 422 and `content` has the reason.

## Metrics

`vesper_messages_sent_total{sender="panel"}` and `{sender="token"}` count the messages sent since
the hub started ([monitoring](/docs/hub/monitoring/)).
