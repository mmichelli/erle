#!/usr/bin/env bash
# Build "Erle.app" from the Swift package and the Rust service.
# Run on a Mac with Xcode and Rust installed, from the repository root:
#   apps/mac/make-app.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --release -p erle-service -p erle-mcp
swift build -c release --package-path apps/mac
APP="target/Erle.app/Contents"
rm -rf "target/Erle.app"; mkdir -p "$APP/MacOS" "$APP/Resources"
# The headings' font, with the licence it has to travel with.
cp -R packaging/fonts "$APP/Resources/"
# Whose the models, words and drawings are.
cp crates/tidy/NOTICE.md "$APP/Resources/NOTICE.md"; cp crates/writing/NOTICE.md "$APP/Resources/NOTICE-words.md"
cp apps/mac/.build/release/Erle "$APP/MacOS/Erle"
cp target/release/erle "$APP/MacOS/erle-service"
cp target/release/erle-mcp "$APP/MacOS/"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
SET="$(mktemp -d)/Erle.iconset"; mkdir "$SET"
for size in 16 32 128 256 512; do
    sips -z $size $size packaging/icon/erle.png --out "$SET/icon_${size}x${size}.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) packaging/icon/erle.png --out "$SET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns -o "$APP/Resources/Erle.icns" "$SET"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Erle</string>
<key>CFBundleIdentifier</key><string>no.michelli.Erle</string>
<key>CFBundleIconFile</key><string>Erle</string>
<key>CFBundleExecutable</key><string>Erle</string>
<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Erle writes down what you say. The recording is never kept, and it stays on this computer.</string>
</dict></plist>
PLIST
codesign --force --deep -s - "target/Erle.app"
echo "Built target/Erle.app"
