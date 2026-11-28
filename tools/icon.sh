#!/bin/sh
# Builds crates/app/assets/Realmforge.icns from the painted shield (assets-src/icon/emblem.png,
# generated locally with mflux Z-Image-Turbo, its background keyed out): the shield alone on
# a transparent canvas, with a soft shadow, as macOS draws free-form icons.
set -e
cd "$(dirname "$0")/.."
T=$(mktemp -d); S="$T/icon.iconset"; mkdir "$S"
magick assets-src/icon/emblem.png -resize 860x860 "$T/shield.png"
magick -size 1024x1024 xc:none \
  \( "$T/shield.png" -background black -shadow 45x16+0+14 \) -gravity center -geometry +0+8 -composite \
  "$T/shield.png" -gravity center -composite "$T/base.png"
for s in 16 32 128 256 512; do
  magick "$T/base.png" -resize ${s}x${s} "$S/icon_${s}x${s}.png"
  magick "$T/base.png" -resize $((s*2))x$((s*2)) "$S/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$S" -o crates/app/assets/Realmforge.icns
rm -rf "$T"
echo "wrote crates/app/assets/Realmforge.icns"
