#!/bin/sh
# Builds Realmforge and installs it as ~/Applications/Realmforge.app
set -e
cd "$(dirname "$0")"
cargo build --release -p realmforge
APP="$HOME/Applications/Realmforge.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/realmforge "$APP/Contents/MacOS/Realmforge"
# Painted art, loaded at run time (made by assets-src/gen/post.py).
cp -R crates/app/assets/art "$APP/Contents/Resources/art"
rm -f "$APP/Contents/Resources/art/.state.json"
# Sound and music, loaded at run time (made by tools/audio/synth.py).
cp -R crates/app/assets/audio "$APP/Contents/Resources/audio"
# The embedded fonts' licence travels with the app (SIL OFL 1.1).
cp crates/app/assets/font-alegreya/OFL.txt "$APP/Contents/Resources/Fonts-OFL.txt"
# App icon (made from the painted Ashmere town by tools/icon.sh).
# The icon's file name carries a hash of the picture: macOS caches icons by name, so a new
# picture under the old name would keep showing the old icon in the Dock and Finder.
ICON="Realmforge-$(shasum crates/app/assets/Realmforge.icns | cut -c1-8)"
rm -f "$APP"/Contents/Resources/Realmforge*.icns
cp crates/app/assets/Realmforge.icns "$APP/Contents/Resources/$ICON.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Realmforge</string>
    <key>CFBundleDisplayName</key><string>Realmforge</string>
    <key>CFBundleIdentifier</key><string>com.marcel.realmforge</string>
    <key>CFBundleExecutable</key><string>Realmforge</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleIconFile</key><string>$ICON</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.strategy-games</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
codesign --force --sign - "$APP"
echo "Installed $APP"
