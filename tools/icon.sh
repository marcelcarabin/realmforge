#!/bin/sh
# Builds crates/app/assets/Realmforge.icns from the painted Emberkin town on a dark rounded tile.
set -e
cd "$(dirname "$0")/.."
T=$(mktemp -d); S="$T/icon.iconset"; mkdir "$S"
magick -size 1024x1024 xc:none -fill '#2a1a12' -draw 'roundrectangle 64,64 960,960 180,180' \
  \( crates/app/assets/art/object/town.emberkin.png -resize 820x820 \) -gravity center -geometry +0+20 -composite "$T/base.png"
for s in 16 32 128 256 512; do
  magick "$T/base.png" -resize ${s}x${s} "$S/icon_${s}x${s}.png"
  magick "$T/base.png" -resize $((s*2))x$((s*2)) "$S/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$S" -o crates/app/assets/Realmforge.icns
rm -rf "$T"
echo "wrote crates/app/assets/Realmforge.icns"
