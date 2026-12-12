#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked --bin vaultnote
target="${CARGO_TARGET_DIR:-target}/release"
app="$target/VaultNote.app"
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$target/vaultnote" "$app/Contents/MacOS/VaultNote"
icons="$target/VaultNote.iconset"
mkdir -p "$icons"
for size in 16 32 128 256 512; do
    sips -s format png -z "$size" "$size" native/art/app-icon.svg --out "$icons/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -s format png -z "$double" "$double" native/art/app-icon.svg --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/VaultNote.icns"
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>VaultNote</string>
    <key>CFBundleIdentifier</key><string>com.vaultnote.desktop</string>
    <key>CFBundleName</key><string>VaultNote</string>
    <key>CFBundleIconFile</key><string>VaultNote.icns</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSLocalNetworkUsageDescription</key><string>Pair with Android and sync encrypted notes on your local network.</string>
    <key>NSBonjourServices</key><array><string>_vaultnote-sync._tcp</string></array>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "$target/VaultNote-macOS-$(uname -m).zip"
echo "Created $app"
