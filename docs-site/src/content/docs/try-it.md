---
title: Try it in five minutes
description: Try a self-hosted dashboard with one Docker command, a browser tab as the screen and no hardware. Or open the live demo, with nothing to install.
---

Nothing to install: the [live demo](https://ibrahimroshdy.com/vesper/demo/) is the control panel with
example data, in your browser.

For the real thing, a hub in Docker on the laptop you are reading this on, and a browser tab as the
screen. One step at the end removes all of it.

| You need | |
|---|---|
| Docker | Docker Desktop or Docker Engine, amd64 or arm64 (an Apple silicon Mac is fine) |
| A browser | Two tabs: one is the screen, one is the panel |
| The network | The hub reads the weather, sun and prayer times, holidays and markets from the internet |

<div class="vd-steps">

1. Start the hub:

   ```sh
   docker run -d --name vesper-try -p 7900:8080 -v vesper-try:/data \
     ghcr.io/ibrahimroshdy/vesper:latest
   ```

   If it does not start, `docker logs vesper-try` says why.

2. The panel: open `http://localhost:7900/` and choose a password, 12 characters or more.

3. The screen: open `http://localhost:7900/display` in another tab. It shows **Claim this screen** and
   a six-character code. Click once for full screen.

4. In the panel, **Screens**: the new screen waits at the top. **Claim**, type a name such as Kitchen,
   keep the layout **Living room**, **Claim**.

5. Back in the other tab, within a few seconds the screen shows its [pages](/docs/pages/), a new one
   every 14 seconds.

</div>

Now change something: **Layouts**, **Living room**, tap a page, tap a part, change it, **Apply to
1 screen**. The screen follows within a few seconds. Set the layout's **Place** to your city for
your own weather, sun and holidays ([layouts](/docs/panel/layouts/)).

Or from the terminal: `docker exec vesper-try vesper message "Hello"` ([agents and the command
line](/docs/agents/)).

The image comes with an example config: the weather for London until a layout picks another place,
and no homelab sources, so HOMELAB stays out of the rotation. Your own hub has its own
[config](/docs/hub/config/).

## Clean up

```sh
docker rm -f vesper-try
docker volume rm vesper-try
docker rmi ghcr.io/ibrahimroshdy/vesper:latest
```

## Next

| | |
|---|---|
| [Get started](/docs/get-started/) | A hub that stays up, and a real screen |
| [Choose a screen](/docs/screens/choose/) | A browser, a Raspberry Pi, a laptop |
| [How it works](/docs/how-it-works/) | What you just saw, part by part |
