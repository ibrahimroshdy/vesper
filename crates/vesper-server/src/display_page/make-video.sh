#!/bin/sh
# The browser screen's keep-awake videos (crates/vesper-server/src/display_page.rs): two seconds of
# black at 64 by 64, 4 frames a second, with a silent mono track, as H.264 baseline in MP4 (every
# browser that plays video, old TVs included) and VP8 with Vorbis in WebM (Firefox and older
# Chromium builds without H.264). A few kilobytes each. Needs ffmpeg with libx264 and libvpx.
# Run from this directory: sh make-video.sh
set -eu
ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i color=c=black:s=64x64:r=4 \
  -f lavfi -i anullsrc=r=8000:cl=mono \
  -t 2 -map 0:v -map 1:a \
  -c:v libx264 -profile:v baseline -level 3.0 -pix_fmt yuv420p -tune stillimage -crf 51 \
  -c:a aac -b:a 8k -ar 8000 -ac 1 \
  -movflags +faststart -map_metadata -1 -fflags +bitexact -flags:v +bitexact -flags:a +bitexact \
  keep-awake.mp4
ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i color=c=black:s=64x64:r=4 \
  -f lavfi -i anullsrc=r=8000:cl=mono \
  -t 2 -map 0:v -map 1:a \
  -c:v libvpx -b:v 8k -crf 63 -qmin 50 -qmax 63 -deadline good \
  -c:a libvorbis -q:a 0 -ac 1 -ar 8000 \
  -map_metadata -1 -fflags +bitexact -flags:v +bitexact -flags:a +bitexact \
  keep-awake.webm
ls -l keep-awake.mp4 keep-awake.webm
