#!/bin/bash
# Builds Cottonrag.app and a zip in mac/dist. Usage: mac/build.sh [--universal]
set -euo pipefail
cd "$(dirname "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -1)
arch=()
[[ ${1:-} == --universal ]] && arch=(--arch arm64 --arch x86_64)
swift build -c release ${arch[@]+"${arch[@]}"}
bin=$(swift build -c release ${arch[@]+"${arch[@]}"} --show-bin-path)

app=dist/Cottonrag.app
rm -rf dist
mkdir -p $app/Contents/{MacOS,Resources} dist/icon.iconset
cp "$bin/Cottonrag" $app/Contents/MacOS/
cp ../core/modes.json ../assets/glyph-{on,off}.svg ../LICENSE $app/Contents/Resources/
for s in 16 32 128 256 512; do
  sips -z $s $s ../assets/icon.png --out dist/icon.iconset/icon_${s}x$s.png >/dev/null
  sips -z $((s * 2)) $((s * 2)) ../assets/icon.png --out dist/icon.iconset/icon_${s}x$s@2x.png >/dev/null
done
iconutil -c icns dist/icon.iconset -o $app/Contents/Resources/Cottonrag.icns
rm -r dist/icon.iconset
cat > $app/Contents/Info.plist <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.fyresmith.cottonrag</string>
<key>CFBundleName</key><string>Cottonrag</string>
<key>CFBundleExecutable</key><string>Cottonrag</string>
<key>CFBundleIconFile</key><string>Cottonrag</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
<key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
# Signed ad hoc: Apple silicon needs a signature, and there is no paid developer account behind this.
codesign --force --sign - $app
codesign --verify --strict $app
ditto -c -k --keepParent $app dist/Cottonrag-$version-macos.zip
echo "mac/dist/Cottonrag-$version-macos.zip"
