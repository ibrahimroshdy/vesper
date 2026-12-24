---
title: Try it in five minutes
description: Try a self-hosted screen dashboard on your laptop - Vesper in Docker, a browser tab as the screen, no hardware, and one step to remove it all.
---

A hub in Docker on the laptop you are reading this on, and a browser tab as the screen. Nothing to
install on a page, and one step at the end removes all of it.

| You need | |
|---|---|
| Docker | Docker Desktop or Docker Engine, amd64 or arm64 (an Apple silicon Mac is fine) |
| A browser | Two tabs: one is the screen, one is the panel |
| The network | The hub reads the weather, prayer times, holidays and markets from the internet |

This finds the newest release and keeps it in `V`, which the commands here use. Run them all in the
same terminal (bash or zsh):

```sh
V=$(docker run --rm --pull always \
  ghcr.io/ibrahimroshdy/vesper:latest version | cut -d' ' -f2)
echo "$V"
```

<div class="vd-steps">

1. Make a password hash. It asks for a password twice, twelve characters at least, and prints
   only the hash:

   ```sh
   docker run --rm -it "ghcr.io/ibrahimroshdy/vesper:$V" hash-password
   ```

2. Start the hub with that hash, in single quotes (it is full of `$`):

   ```sh
   docker run -d --name vesper-try -p 7900:8080 -v vesper-try:/data \
     -e VESPER_PASSWORD_HASH='$argon2id$...' \
     "ghcr.io/ibrahimroshdy/vesper:$V"
   ```

   If it does not start, `docker logs vesper-try` says why.

3. The screen: open `http://localhost:7900/display` in one tab. It shows **Claim this screen** and a
   six-character code. Click once for full screen.

4. The panel: open `http://localhost:7900/` in another tab and sign in. **Screens**: the tab waits
   at the top under **Waiting**. **Claim**, type a name such as Kitchen, keep the layout **Living
   room**, **Claim**.

5. Back in the first tab, within a few seconds the screen starts its rotation, a page every 14
   seconds ([pages](/docs/pages/)).

</div>

Now change something: **Layouts**, **Living room**, tap a screen, tap a part, change it, **Apply to
1 screen**. The screen tab has it within a few seconds. Set the layout's **Place** to your city for
your own weather, sun and holidays ([layouts](/docs/panel/layouts/)).

The image's built-in config is an example: the weather for London until a layout picks another place,
and no homelab sources, so HOMELAB stays out of the rotation. Your own hub mounts its own
config ([config](/docs/hub/config/)).

## Clean up

```sh
docker rm -f vesper-try
docker volume rm vesper-try
docker rmi "ghcr.io/ibrahimroshdy/vesper:$V" ghcr.io/ibrahimroshdy/vesper:latest
```

## Next

| | |
|---|---|
| [Get started](/docs/get-started/) | A hub that stays up, and a screen on a real screen |
| [Choose a screen](/docs/screens/choose/) | A browser, a Raspberry Pi, a laptop |
| [How it works](/docs/how-it-works/) | What you just saw, part by part |
