---
title: Photos from Immich or a folder
description: Use a screen as a digital photo frame. Show Immich albums or a folder of photos, with the API key's permissions, limits and memory use.
---

The hub can show photos from **Immich albums**, from **a folder** it can read, or from both. It lists
them, prepares each one at the size of the screen that shows it, and keeps the prepared pictures on its
disk. Screens never reach Immich or the folder: they get a finished picture from the hub. You set the
sources in the hub's [config file](/docs/hub/config/):

```yaml
widgets:
  photos:
    immich:
      url: https://immich.example.com
      apiKeyEnv: IMMICH_API_KEY
      albums: [00000000-0000-4000-8000-000000000001]
    folder: /photos
    cacheMb: 200
```

| | |
|---|---|
| Sources | `immich`, `folder` or both. With neither, the hub does not start, and names `widgets.photos` |
| Needs | `DATA_DIR`, which the image sets. The prepared pictures are kept there, in `photos/cache`. Without it the hub does not start, and says so |
| Listed | When the hub starts, then every 15 minutes, each source on its own. A source that fails keeps its last list, marked stale in the panel, and is tried again a minute later; the other source is not affected |
| Unreachable | When Immich does not answer for a photo, Immich is left out for a minute and photos from the folder take its turns. A photo Immich no longer has is skipped |
| Kept | At most `cacheMb` megabytes of prepared pictures (16 to 100000, default 200). Those not shown for the longest time are deleted first |
| Private | The Immich key never leaves the hub: it is not in `/api/v1/config`, the log, an error, `/metrics` or the panel. The widget names a source only by its kind |
| Runs | Only when `widgets.photos` is in the config |

No built-in page shows photos. Add one yourself: **New page** in a layout's rotation, with the
[Photos](/docs/templates/photos/) shape.

## Immich

| Key | What it is |
|---|---|
| `url` | The server's address as you open its web page, `https://immich.example.com`. `http` or `https`, no query |
| `apiKeyEnv` | The name of the environment variable that holds the API key, read once at start. When it is unset or empty, the hub does not start, and names the config key and the variable, never a value |
| `albums` | 1 to 32 album ids. Open the album in Immich's web page: the id is the last part of the address, like `00000000-0000-4000-8000-000000000001` |

**The key.** Make an API key in Immich for an account that can see the albums, with only these
three permissions:

| Permission | For |
|---|---|
| `album.read` | How many photos each album holds |
| `asset.read` | The list of photos in the albums |
| `asset.view` | Each photo's preview, the picture the hub prepares |

Give it to the hub as an environment variable, never in the config file. With Compose, put a line in
`.env` (`IMMICH_API_KEY=...`). On Kubernetes, add a key to the `vesper` Secret. Both are shown below.

**What is read.** The hub makes only these calls, all under `/api` with the key in the `x-api-key`
header. They were written from the OpenAPI document of Immich `v3.4.2` (commit `b6b4b80`, 2026-11-18):

| Call | What the hub takes |
|---|---|
| `GET /server/version` | The version. When it is older than 3.2, the source fails and says the server is too old, because the search below changed in 3.2 |
| `GET /albums/{id}` | The album's photo count, to check the search against |
| `POST /search/metadata` | The album's photos, 1000 at a time: pictures only (not videos), on the timeline (not archived, not hidden), not in the trash |
| `GET /assets/{id}/thumbnail?size=preview` | The preview Immich made (a JPEG, or a WebP when Immich is set to make those), already the right way up. Never the original file |

A photo you edit in Immich is prepared again. A photo you remove from an album is no longer shown after
the next listing. Other Immich versions are not verified.

**Redirects are not followed**, so the key is never sent to another address. If Immich's address answers
with a redirect (to `https`, or to another name), the source fails and says so. Set `url` to the address
Immich itself answers on.

## A folder

| | |
|---|---|
| `folder` | An absolute path inside the hub's container, like `/photos`. When it is missing or not a folder, the hub does not start, and names `widgets.photos.folder` |
| Read | Files with a JPEG, PNG or WebP extension, in the folder and every folder below it. Files and folders whose names start with `.` are skipped, and links to folders are not followed |
| Turned | The right way up, by the EXIF orientation a camera or phone writes |
| Left out | A file that is not really a JPEG, PNG or WebP, is over 64 MB, or has more than 40 megapixels. The panel counts it as left out |
| Gone for a moment | When the folder cannot be read, or is suddenly empty (a network share that dropped out), its photos wait a minute and are tried again. A single file that is gone is skipped until the next listing |

Mount it **read-only**: the hub never writes there. The image runs as user 1000, so the files
must be readable by that user (or by everyone).

**Docker Compose**: under the `vesper` service in [compose.yaml](/docs/hub/compose/):

```yaml
    environment:
      IMMICH_API_KEY: ${IMMICH_API_KEY:-}
    volumes:
      - ./photos:/photos:ro
```

**Kubernetes**: in [vesper.yaml](/docs/hub/kubernetes/), the key comes from the `vesper` Secret, and the
folder, read-only, from a volume you already have. This one is a PersistentVolumeClaim; an `nfs:`
volume works the same way:

```yaml
          env:
            - name: IMMICH_API_KEY
              valueFrom:
                secretKeyRef: { name: vesper, key: IMMICH_API_KEY, optional: true }
          volumeMounts:
            - { name: photos, mountPath: /photos, readOnly: true }
      volumes:
        - name: photos
          persistentVolumeClaim: { claimName: photos, readOnly: true }
```

## On the screen

The [Photo](/docs/widgets/photo/) widget shows a different photo each time the rotation comes round to
its page.

| | |
|---|---|
| Order | Shuffled. No photo comes twice until all have been shown. Then they are shuffled again, and the new round never starts with the photo the last one ended on |
| Several screens | All screens take their photos from that one order. Screens on the same layout show the same photo at the same turn |
| New photos | They join at the next round |
| After a hub restart | A new order starts |
| The panel's previews | They show the photo a screen has, or the next one, and never use one up |

When the photo's shape is close to the space between the top bar and the tab bar (within a quarter
either way), it fills that space and is cropped at the edges. Otherwise it is shown whole, on black.
**Date taken**, off by default, adds the day the photo was taken, when the photo says it. At night the
photo is dimmed with the rest of the screen: half as bright at night, about a third in deep night. It is
never switched off.

With no photo to show, the page leaves the rotation. If a photo has not arrived when its turn starts,
the screen says **Photo on its way**. An installed screen asks for the next photo while it shows this
one, and keeps no more than those two.

For browser screens, picture frames and the panel's pictures, the hub draws the photo into the page.

## How a picture is prepared

The hub fetches one picture at a time from each source and decodes one at a time. It scales the picture
to the space the photo has on the screen, turns it if it is from the folder, and writes a JPEG. To keep
memory low, decoding has a budget of about 10 megapixels, a quarter more than a 4K screen:

| | |
|---|---|
| Over 40 megapixels | Refused before it is decoded, and counted as left out |
| A baseline JPEG | Decoded at full size, a half, a quarter or an eighth: the smallest that still covers the space. If that is over the budget, the next size down is used and stretched, at most twice. Then it is shrunk row by row |
| A progressive JPEG | All its data is in memory while it decodes, so it is refused when that is over 48 MiB: 16 megapixels with the colour halved each way (4:2:0, libjpeg's default), about 12 with it halved across (4:2:2), about 8 in full colour (4:4:4) |
| A PNG | Shrunk row by row as it is read. One saved interlaced has to be in memory whole, and is refused over 16 megapixels |
| A WebP | In memory whole, and refused over 16 megapixels |
| A space over 3840 by 2160 | The picture is made at that size, keeping its shape, and the screen scales it up |

These were measured on 2026-12-15 on an M-series Mac, with the hub built from source, not the container
image. The folder held one generated JPEG, `cacheMb` was 64, one browser was signed in, and one screen
asked for a 3840 by 2160 picture. Peak memory is the whole hub's:

| The photo | Peak memory | First request |
|---|---|---|
| 7000 by 4000 (28 megapixels), baseline, full colour | 112.4 MiB | 0.74 s |
| 4618 by 3464 (16 megapixels), progressive, half colour | 98.7 MiB | 0.65 s |
| 3328 by 2496 (8.3 megapixels), progressive, full colour | 91.0 MiB | 0.61 s |
| 4618 by 3464, progressive, full colour | 38.8 MiB, the hub with no photo prepared, as this one is refused when listed | |

The same request again, from the disk cache, took 0.002 s. Before there was a budget, the 28 megapixel
photo took the hub to 233.3 MiB and the refused one to 246.3 MiB. Every row includes the sign-in, whose
password check alone takes about 19 MiB while it runs. Not measured: the container image on Linux, a
Raspberry Pi as the hub, and a real Immich server (the tests use a stand-in that answers as the OpenAPI
document says).

**The cache's size.** A prepared picture is about 100 KB at 1920 by 900, and about 1 MB at 3840 by 2160
(the generated photos above, full of fine noise, made 0.9 to 1.2 MB). So the default 200 MB holds about
two thousand of the first or two hundred of the second. Screens of different shapes each need their own
picture of a photo.

## In the panel

**Settings**, **Photos** lists each source: how many photos it holds, when it was last listed, how many
were left out, and whether it is stale, and why. Under that it says how much disk space the prepared
pictures take, out of the most they may. You cannot change the sources here, only in the config file.

## Not done

These are not built: Google Photos, iCloud, videos, the motion in live photos, Immich's people, places
and memories, and choosing albums for one screen or one page ([not built yet](/docs/project/not-built/)).
