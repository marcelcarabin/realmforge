#!/bin/sh
# Builds crates/app/assets/Realmforge.icns from the painted castle (assets-src/icon/emblem.png,
# generated locally with mflux Z-Image-Turbo), cut to the macOS rounded-square shape.
set -e
cd "$(dirname "$0")/.."
T=$(mktemp -d); S="$T/icon.iconset"; mkdir "$S"
magick assets-src/icon/emblem.png -resize 824x824 \
  \( -size 824x824 xc:black -fill white -draw 'roundrectangle 0,0 823,823 185,185' \) \
  -alpha off -compose CopyOpacity -composite "$T/tile.png"
magick -size 1024x1024 xc:none \
  \( "$T/tile.png" -background black -shadow 50x14+0+10 \) -gravity center -geometry +0+6 -composite \
  "$T/tile.png" -gravity center -composite "$T/base.png"
for s in 16 32 128 256 512; do
  magick "$T/base.png" -resize ${s}x${s} "$S/icon_${s}x${s}.png"
  magick "$T/base.png" -resize $((s*2))x$((s*2)) "$S/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$S" -o crates/app/assets/Realmforge.icns
cp "$T/base.png" "$T/../realmforge-icon-preview.png" 2>/dev/null || true
rm -rf "$T"
echo "wrote crates/app/assets/Realmforge.icns"
