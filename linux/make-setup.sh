#!/bin/sh
# Packs target/release/nour-sketch (a Linux build) into one installer:
#   dist/Nour-Sketch-V1.0-Linux-x86_64-Setup.run  (+ .sha256)
# Usage: sh linux/make-setup.sh [path/to/linux/binary]
set -e
cd "$(dirname "$0")/.."
VERSION=1.0
BIN="${1:-target/release/nour-sketch}"
OUT="dist/Nour-Sketch-V$VERSION-Linux-x86_64-Setup.run"
STAGE=$(mktemp -d)
cp "$BIN" "$STAGE/nour-sketch"
strip "$STAGE/nour-sketch" 2>/dev/null || true
mkdir -p "$STAGE/icons"
cp linux/icons/*.png "$STAGE/icons/"
cp README.md "$STAGE/README.md"
mkdir -p dist
cat linux/setup-header.sh > "$OUT"
tar -czf - -C "$STAGE" . >> "$OUT"
chmod +x "$OUT"
( cd dist && (sha256sum "$(basename "$OUT")" 2>/dev/null || shasum -a 256 "$(basename "$OUT")") > "$(basename "$OUT").sha256" )
rm -rf "$STAGE"
echo "Built $OUT ($(du -h "$OUT" | cut -f1))"
