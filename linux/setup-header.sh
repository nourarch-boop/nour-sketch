#!/bin/sh
# Nour Sketch V1.0 for Linux (x86_64): one self-contained installer.
#
#   sh Nour-Sketch-V1.0-Linux-x86_64-Setup.run              install for this user
#   sh Nour-Sketch-V1.0-Linux-x86_64-Setup.run --uninstall  remove it again
#
# Installs into ~/.local/share/NourSketch. No administrator password, nothing
# is downloaded. Needs a Linux desktop (Wayland or X11) with Vulkan or OpenGL,
# which every Nobara / Fedora / KDE / GNOME desktop has.
set -e
APP="$HOME/.local/share/NourSketch"
DESK="$HOME/.local/share/applications/nour-sketch.desktop"
ICONS="$HOME/.local/share/icons/hicolor"
BIN="$HOME/.local/bin/nour-sketch"

refresh() {
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
  gtk-update-icon-cache -q -t "$ICONS" >/dev/null 2>&1 || true
  kbuildsycoca6 >/dev/null 2>&1 || kbuildsycoca5 >/dev/null 2>&1 || true
}

if [ "$1" = "--uninstall" ]; then
  rm -rf "$APP" "$DESK" "$BIN"
  for s in 48 64 128 256 512; do rm -f "$ICONS/${s}x${s}/apps/nour-sketch.png"; done
  refresh
  echo "Nour Sketch removed. Saved sketches and settings were left alone."
  exit 0
fi

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64|Linux-amd64) ;;
  *) echo "This installer is for Linux on x86_64 PCs (found $(uname -s) $(uname -m))."; exit 1 ;;
esac

LINE=$(awk '/^__NOUR_SKETCH_ARCHIVE__$/ { print NR + 1; exit 0 }' "$0")
rm -rf "$APP.new"
mkdir -p "$APP.new"
tail -n +"$LINE" "$0" | tar -xzf - -C "$APP.new"
rm -rf "$APP"
mv "$APP.new" "$APP"
chmod +x "$APP/nour-sketch"

mkdir -p "$(dirname "$DESK")" "$(dirname "$BIN")"
ln -sf "$APP/nour-sketch" "$BIN"
for s in 48 64 128 256 512; do
  mkdir -p "$ICONS/${s}x${s}/apps"
  cp "$APP/icons/$s.png" "$ICONS/${s}x${s}/apps/nour-sketch.png"
done
cat > "$DESK" <<EOF
[Desktop Entry]
Type=Application
Name=Nour Sketch
GenericName=Sketching
Comment=Sketch with the Tool Knob and save JPG, PNG or TIFF
Exec="$APP/nour-sketch"
Icon=nour-sketch
Terminal=false
Categories=Graphics;2DGraphics;RasterGraphics;
Keywords=sketch;draw;pencil;marker;
StartupWMClass=nour-sketch
EOF
chmod +x "$DESK"
refresh
echo "Nour Sketch V1.0 is installed. Open it from the application menu (Graphics)."
exit 0
__NOUR_SKETCH_ARCHIVE__
