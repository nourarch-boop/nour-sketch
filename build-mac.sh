#!/bin/zsh
# Builds "Nour Sketch.app" (Apple silicon) into ./dist and, with --install,
# copies it to ~/Applications. Needs Rust (~/.cargo/bin/cargo) and Xcode tools.
set -e
cd "$(dirname "$0")"
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
APP="dist/Nour Sketch.app"
VERSION="1.0"

"$CARGO" build --release

rm -rf "$APP" dist/icon.iconset
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" dist/icon.iconset
cp target/release/nour-sketch "$APP/Contents/MacOS/nour-sketch"

# app icon: option C "Sketchbook" (chosen 2026-11-30), drawn by examples/icon_options.rs
# and kept as assets/AppIcon-1024.png; cut into the sizes macOS wants
for s in 16 32 128 256 512; do
  sips -z $s $s assets/AppIcon-1024.png --out "dist/icon.iconset/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d assets/AppIcon-1024.png --out "dist/icon.iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns dist/icon.iconset -o "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Nour Sketch</string>
  <key>CFBundleDisplayName</key><string>Nour Sketch</string>
  <key>CFBundleIdentifier</key><string>com.richmind.nour-sketch</string>
  <key>CFBundleExecutable</key><string>nour-sketch</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.graphics-design</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Nour Sketch V${VERSION} · Richmind</string>
</dict>
</plist>
PLIST

# Local (ad hoc) signature.
codesign --force --deep --sign - "$APP"
echo "Built $APP"

if [[ "$1" == "--install" ]]; then
  mkdir -p "$HOME/Applications"
  rm -rf "$HOME/Applications/Nour Sketch.app"
  cp -R "$APP" "$HOME/Applications/Nour Sketch.app"
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$HOME/Applications/Nour Sketch.app" || true
  echo "Installed to ~/Applications/Nour Sketch.app"
fi
