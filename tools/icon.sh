#!/bin/sh
# Builds crates/app/assets/Realmforge.icns from the painted shield (assets-src/icon/emblem.png,
# generated locally with mflux Z-Image-Turbo, its background keyed out): the shield alone on
# a dark rounded square that fills the icon grid. macOS puts any icon that does not fill the
# grid on a light plate of its own, so the plate is ours and dark, to make the shield read.
set -e
cd "$(dirname "$0")/.."
T=$(mktemp -d); S="$T/icon.iconset"; mkdir "$S"
magick assets-src/icon/emblem.png -resize 700x700 "$T/shield.png"
# The plate: a deep night-blue square with rounded corners and a soft glow behind the shield.
magick -size 1024x1024 xc:none -fill '#151a2b' -draw 'roundrectangle 0,0 1023,1023 230,230' "$T/plate.png"
magick -size 1024x1024 radial-gradient:'#3a3f66'-'#151a2b' "$T/glow.png"
magick "$T/glow.png" "$T/plate.png" -compose CopyOpacity -composite "$T/plate.png"
magick "$T/plate.png" \
  \( "$T/shield.png" -background black -shadow 60x18+0+16 \) -gravity center -geometry +0+10 -composite \
  "$T/shield.png" -gravity center -composite "$T/base.png"
for s in 16 32 128 256 512; do
  magick "$T/base.png" -resize ${s}x${s} "$S/icon_${s}x${s}.png"
  magick "$T/base.png" -resize $((s*2))x$((s*2)) "$S/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$S" -o crates/app/assets/Realmforge.icns
rm -rf "$T"
echo "wrote crates/app/assets/Realmforge.icns"
