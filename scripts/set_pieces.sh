#!/usr/bin/env bash
# Renders the set pieces (`--set-pieces`, data/set_pieces.toml) and turns each into an animated
# WebP for the README (a tenth the size of a GIF of the same clip, in full colour), for the Set pieces workflow and for making them by hand:
#
#     scripts/set_pieces.sh <program> <out dir> [piece...]
#
# With no pieces named it renders them all. Frames go in <out dir>/frames/<name>/ and animations
# in <out dir>/<name>.webp. Needs a display (xvfb-run on CI) and ffmpeg.
#
#   SET_PIECES_FPS    frames a second of animation (15)
#   SET_PIECES_WIDTH  the first animation's width in pixels, the README's big one (720)
#   SET_PIECES_GALLERY_WIDTH  the others', side by side in the README (480)
#   SET_PIECES_QUALITY its lossy quality, 0 to 100 (60)
#
# The software renderer on CI runners sometimes crashes (see landscape_maps.sh), so a piece whose
# run fails is tried once more; the script fails if any piece still has no animation.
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
first=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$(dirname "$0")/../data/set_pieces.toml" | head -n 1)
mkdir -p "$out/frames"
failed=()
for piece in "$@"; do
  made=0
  for attempt in 1 2; do
    rm -rf "$out/frames/$piece"
    if xvfb-run -a -s "-screen 0 1440x900x24" "$program" --set-pieces "$out/frames" --set-pieces-only "$piece" --set-pieces-fps "$fps" ${SET_PIECES_ARGS:-}; then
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
  [ "$piece" = "$first" ] && size="$width"
  ffmpeg -loglevel error -y -framerate "$fps" -i "$out/frames/$piece/frame_%05d.bmp" \
    -vf "scale=${size}:-1:flags=lanczos" -c:v libwebp_anim -lossless 0 -q:v "$quality" -compression_level 4 \
    -loop 0 "$out/$piece.webp" || failed+=("$piece")
  [ -f "$out/$piece.webp" ] && echo "set pieces: $out/$piece.webp $(du -h "$out/$piece.webp" | cut -f1)"
done
if [ "${#failed[@]}" -gt 0 ]; then
  echo "::error::set pieces: no animation of ${failed[*]}"
  exit 1
fi
