#!/bin/bash
# Builds "Artefact.app" and a DMG from the dist build.   Usage: packaging/package-mac.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/dist"
NAME="Artefact"
VERSION="$(grep -m1 '^version' "$ROOT/engine/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')"
ARCH="$(uname -m)"

cd "$ROOT/engine"
cargo build --profile dist -p artefact-mac
rm -rf "$OUT/$NAME.app"; mkdir -p "$OUT/$NAME.app/Contents/MacOS" "$OUT/$NAME.app/Contents/Resources"
cp target/dist/artefact-mac "$OUT/$NAME.app/Contents/MacOS/Artefact"

ICONSET="$(mktemp -d)/AppIcon.iconset"; mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s "$ROOT/packaging/icon.png" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) "$ROOT/packaging/icon.png" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$OUT/$NAME.app/Contents/Resources/AppIcon.icns"

cat > "$OUT/$NAME.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>CFBundleIdentifier</key><string>com.abhishekroy.artefact.mac</string>
  <key>CFBundleExecutable</key><string>Artefact</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Artefact records voice notes only while you press the microphone button. Recordings stay on this Mac.</string>
  <key>NSDocumentsFolderUsageDescription</key><string>Artefact lists the documents in this folder when you allow it. Files are only read on this Mac.</string>
  <key>NSDownloadsFolderUsageDescription</key><string>Artefact lists the documents in this folder when you allow it. Files are only read on this Mac.</string>
  <key>NSDesktopFolderUsageDescription</key><string>Artefact lists the documents in this folder when you allow it. Files are only read on this Mac.</string>
  <key>NSHumanReadableCopyright</key><string>Mac port by Abhishek Roy. Artefact engine MIT OR Apache-2.0.</string>
  <key>CFBundleDocumentTypes</key><array><dict>
    <key>CFBundleTypeName</key><string>Documents</string>
    <key>CFBundleTypeRole</key><string>Editor</string>
    <key>LSHandlerRank</key><string>Alternate</string>
    <key>LSItemContentTypes</key><array>
      <string>com.adobe.pdf</string><string>org.openxmlformats.wordprocessingml.document</string>
      <string>org.openxmlformats.presentationml.presentation</string><string>org.openxmlformats.spreadsheetml.sheet</string>
      <string>public.comma-separated-values-text</string><string>public.plain-text</string><string>public.rtf</string>
    </array>
  </dict></array>
</dict></plist>
PLIST

codesign --force --deep --sign - "$OUT/$NAME.app" 2>&1 | tail -1

DMG="$OUT/$NAME-$VERSION-mac-$ARCH.dmg"; STAGE="$(mktemp -d)"
cp -R "$OUT/$NAME.app" "$STAGE/"; ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -quiet -srcfolder "$STAGE" -volname "$NAME" -fs HFS+ -format UDZO "$DMG"
echo "Built $DMG"
