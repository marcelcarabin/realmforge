#!/bin/sh
# Builds the browser version of Realmforge into dist-web/ (and dist-web.zip for itch.io).
set -e
cd "$(dirname "$0")"
OUT=dist-web
cargo build --release -p realmforge --target wasm32-unknown-unknown
rm -rf "$OUT" "$OUT.zip"
mkdir -p "$OUT"
cp target/wasm32-unknown-unknown/release/realmforge.wasm "$OUT/"
# The JS loader must match the macroquad crate in Cargo.lock.
MQ=$(grep -A1 '^name = "macroquad"$' Cargo.lock | sed -n 's/version = "\(.*\)"/\1/p')
BUNDLE=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/macroquad-"$MQ"/js/mq_js_bundle.js | head -1)
cp "$BUNDLE" web/index.html web/realm_storage.js "$OUT/"
cp -R crates/app/assets/art "$OUT/art"
rm -f "$OUT/art/.state.json"
cp -R crates/app/assets/audio "$OUT/audio"
cp crates/app/assets/font-alegreya/OFL.txt "$OUT/Fonts-OFL.txt"
(cd "$OUT" && zip -qr "../$OUT.zip" .)
du -sh "$OUT" "$OUT.zip"
