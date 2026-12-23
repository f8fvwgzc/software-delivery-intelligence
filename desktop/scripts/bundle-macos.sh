#!/usr/bin/env bash
# Builds desktop/dist/SDI.app without Xcode or cargo-bundle: a release binary,
# Info.plist, the icon (qlmanage, sips, iconutil) and a signature.
#
#   desktop/scripts/bundle-macos.sh
#
# The signature is ad hoc, so the app runs on this Mac. To give it to others,
# set SDI_SIGN_IDENTITY to a Developer ID (it then signs with the hardened
# runtime) and notarise the result.
#
# It writes only inside desktop/target and desktop/dist, and installs nothing.
set -euo pipefail
cd "$(dirname "$0")/.."

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
dist="$PWD/dist"
app="$dist/SDI.app"

echo "==> cargo build --release (SDI $version)"
cargo build --release --locked -p sdi-desktop --no-default-features
binary="${CARGO_TARGET_DIR:-$PWD/target}/release/sdi-desktop"

# Built in a folder of its own and moved into place at the end, so a run that
# fails leaves the last good app alone. macOS also kills a binary that was
# written over an older signed one, which a fresh copy avoids.
work="$(mktemp -d "${TMPDIR:-/tmp}/sdi-bundle.XXXXXX")"
trap 'rm -r "$work"' EXIT
stage="$work/SDI.app"
mkdir -p "$stage/Contents/MacOS" "$stage/Contents/Resources"
cp "$binary" "$stage/Contents/MacOS/SDI"
cp ../LICENSE ../NOTICE "$stage/Contents/Resources/"

cat > "$stage/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>io.github.f8fvwgzc.sdi</string>
  <key>CFBundleName</key><string>SDI</string>
  <key>CFBundleDisplayName</key><string>SDI</string>
  <key>CFBundleExecutable</key><string>SDI</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$stage/Contents/Info.plist"

echo "==> icon"
qlmanage -t -s 1024 -o "$work" assets/icon.svg >/dev/null 2>&1
swift scripts/mask-icon.swift "$work/icon.svg.png" "$work/icon.png"
iconset="$work/AppIcon.iconset"
mkdir -p "$iconset"
for side in 16 32 128 256 512; do
  sips -z "$side" "$side" "$work/icon.png" --out "$iconset/icon_${side}x${side}.png" >/dev/null
  sips -z $((side * 2)) $((side * 2)) "$work/icon.png" --out "$iconset/icon_${side}x${side}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$stage/Contents/Resources/AppIcon.icns"

echo "==> signature"
if [ -n "${SDI_SIGN_IDENTITY:-}" ]; then
  codesign --force --sign "$SDI_SIGN_IDENTITY" --options runtime --timestamp "$stage"
else
  codesign --force --sign - --timestamp=none "$stage"
fi
codesign --verify --strict "$stage"

mkdir -p "$dist"
if [ -e "$app" ]; then mv "$app" "$work/previous.app"; fi
mv "$stage" "$app"
echo "built $app (SDI $version, $(du -sh "$app" | cut -f1))"
