#!/usr/bin/env bash
# Renders the set pieces (`--set-pieces`, data/set_pieces.toml) and turns each into an animated
# WebP for the README (a tenth the size of a GIF of the same clip, in full colour), and a sharper
# looping MP4 with a poster still for the website (an animated WebP as wide as the website shows
# it would be several times the size of the video), for the Set pieces workflow and for making
# them by hand:
#
#     scripts/set_pieces.sh <program> <out dir> [piece...]
#
# With no pieces named it renders them all. Frames go in <out dir>/frames/<name>/ and animations
# in <out dir>/<name>.webp, <name>.mp4 and <name>.jpg (and the first piece, the website's hero,
# also <name>_small.mp4 at the gallery's width, for phones). Needs a display (xvfb-run on CI) and
# ffmpeg with libx264.
#
#   SET_PIECES_SIZE   the frames' size in pixels (2560x1600: the website's full-width hero
#                     stays sharp on high-DPI screens; everything else is scaled down from it)
#   SET_PIECES_FPS    frames a second of animation (15)
#   SET_PIECES_WIDTH  the first animation's width in pixels, the README's big one (720)
#   SET_PIECES_GALLERY_WIDTH  the others', side by side in the README (480)
#   SET_PIECES_QUALITY its lossy quality, 0 to 100 (60)
#   SET_PIECES_VIDEO_WIDTH  the first video's width, the website's full-width hero (2560)
#   SET_PIECES_GALLERY_VIDEO_WIDTH  the others', in the website's gallery (1280)
#   SET_PIECES_KEEP_FRAMES  if set, keeps each piece's frames after encoding (they take gigabytes)
#   SET_PIECES_VIDEO_CRF  the hero video's x264 constant rate factor, lower is sharper and bigger
#                     (32: at 2560 px its wave-filled sea makes the bytes; it stays sharp)
#   SET_PIECES_GALLERY_VIDEO_CRF  the gallery's and the phone hero's (28)
#
# The software renderer on CI runners sometimes crashes (see landscape_maps.sh), so a piece whose
# run fails is tried twice more; the script fails if any piece still has no animation.
set -u
program="$1"
out="$2"
shift 2
if [ "$#" -eq 0 ]; then
  set -- $(sed -n 's/^name = "\(.*\)"$/\1/p' "$(dirname "$0")/../data/set_pieces.toml")
fi
fps="${SET_PIECES_FPS:-15}"
width="${SET_PIECES_WIDTH:-720}"
quality="${SET_PIECES_QUALITY:-60}"
gallery_width="${SET_PIECES_GALLERY_WIDTH:-480}"
frame_size="${SET_PIECES_SIZE:-2560x1600}"
video_width="${SET_PIECES_VIDEO_WIDTH:-2560}"
gallery_video_width="${SET_PIECES_GALLERY_VIDEO_WIDTH:-1280}"
hero_crf="${SET_PIECES_VIDEO_CRF:-32}"
gallery_crf="${SET_PIECES_GALLERY_VIDEO_CRF:-28}"
first=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$(dirname "$0")/../data/set_pieces.toml" | head -n 1)
mkdir -p "$out/frames"
failed=()
for piece in "$@"; do
  made=0
  for attempt in 1 2 3; do
    rm -rf "$out/frames/$piece"
    if xvfb-run -a -s "-screen 0 ${frame_size}x24" "$program" --set-pieces "$out/frames" --set-pieces-only "$piece" --set-pieces-fps "$fps" --set-pieces-size "$frame_size" ${SET_PIECES_ARGS:-}; then
      made=1
      break
    fi
    echo "::warning::set pieces: $piece failed on attempt $attempt"
  done
  if [ "$made" -eq 0 ] || ! ls "$out/frames/$piece"/frame_*.bmp > /dev/null 2>&1; then
    failed+=("$piece")
    continue
  fi
  size="$gallery_width"
  video_size="$gallery_video_width"
  crf="$gallery_crf"
  [ "$piece" = "$first" ] && size="$width" && video_size="$video_width" && crf="$hero_crf"
  frames="$out/frames/$piece/frame_%05d.bmp"
  ffmpeg -loglevel error -y -framerate "$fps" -i "$frames" \
    -vf "scale=${size}:-1:flags=lanczos" -c:v libwebp_anim -lossless 0 -q:v "$quality" -compression_level 4 \
    -loop 0 "$out/$piece.webp" || failed+=("$piece")
  # H.264 in yuv420p plays everywhere; even sizes for the chroma, the index up front so that it
  # starts while it downloads, no sound. A key frame every 4 seconds.
  ffmpeg -loglevel error -y -framerate "$fps" -i "$frames" \
    -vf "scale=${video_size}:-2:flags=lanczos,format=yuv420p" -c:v libx264 -preset slow -crf "$crf" \
    -profile:v high -tune film -g "$(( ${fps%.*} * 4 ))" -movflags +faststart -an "$out/$piece.mp4" || failed+=("$piece")
  if [ "$piece" = "$first" ]; then
    ffmpeg -loglevel error -y -framerate "$fps" -i "$frames" \
      -vf "scale=${gallery_video_width}:-2:flags=lanczos,format=yuv420p" -c:v libx264 -preset slow -crf "$gallery_crf" \
      -profile:v high -tune film -g "$(( ${fps%.*} * 4 ))" -movflags +faststart -an "$out/${piece}_small.mp4" || failed+=("$piece")
  fi
  ffmpeg -loglevel error -y -i "$out/frames/$piece/frame_00000.bmp" \
    -vf "scale=${video_size}:-2:flags=lanczos" -q:v 8 "$out/$piece.jpg" || failed+=("$piece")
  # Full-size frames take gigabytes a piece; keep them only if asked.
  [ -n "${SET_PIECES_KEEP_FRAMES:-}" ] || rm -rf "$out/frames/$piece"
  for made_file in "$out/$piece".{webp,mp4,jpg} "$out/${piece}_small.mp4"; do
    [ -f "$made_file" ] && echo "set pieces: $made_file $(du -h "$made_file" | cut -f1)"
  done
done
if [ "${#failed[@]}" -gt 0 ]; then
  echo "::error::set pieces: no animation of ${failed[*]}"
  exit 1
fi
