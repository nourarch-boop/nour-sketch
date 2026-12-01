#!/bin/bash
# Runs inside a fresh Fedora container (Nobara is built on Fedora):
# installs Nour Sketch as a normal user, draws, pastes, saves all three file
# types, opens a real window under X11, then uninstalls. Results: /w/results.
set -euxo pipefail
dnf install -y --setopt=install_weak_deps=False \
  xorg-x11-server-Xvfb mesa-vulkan-drivers mesa-dri-drivers mesa-libEGL vulkan-loader \
  libxkbcommon libxkbcommon-x11 libX11 libXcursor libXrandr libXi libxcb \
  google-noto-sans-vf-fonts google-noto-serif-vf-fonts fontconfig \
  ImageMagick desktop-file-utils procps-ng file >/dev/null

R=/w/results
mkdir -p "$R"
SETUP=$(ls /w/dist/*Setup.run)
cp "/w/linux/INSTALL ON LINUX.txt" /w/dist/ 2>/dev/null || true
useradd -m tester
cp "$SETUP" /home/tester/
chown tester /home/tester/*.run
as() { su tester -c "cd ~ && $1"; }

# 1. install as a normal user (no root)
as "sh ./$(basename "$SETUP")" | tee "$R/install.txt"
desktop-file-validate /home/tester/.local/share/applications/nour-sketch.desktop
file /home/tester/.local/share/NourSketch/nour-sketch | tee -a "$R/install.txt"
ls -la /home/tester/.local/share/icons/hicolor/256x256/apps/ >> "$R/install.txt"

# 2. draw, finger gestures, paste, save JPG / PNG / TIFF (no window needed)
as "mkdir -p /tmp/out && ~/.local/bin/nour-sketch --snapshot --data-dir /tmp/ns --script '\
sample; print; touch:1:start:600,400; touch:1:move:650,430; touch:1:end:650,430; print; \
touch:1:start:500,400; touch:2:start:700,400; touch:2:move:800,400; touch:1:end:500,400; touch:2:end:800,400; print; \
tool:marker; down:300,300; drag:300,300 700,380; up; print; \
touch:1:start:520,380; touch:2:start:620,380; touch:1:end:520,380; touch:2:end:620,380; print; \
save:/tmp/out/sketch.png; save:/tmp/out/sketch.jpg; save:/tmp/out/sketch.tiff; \
paste:/tmp/out/sketch.png; shot:/tmp/out/screen-paste.png; done; \
look:ps; shot:/tmp/out/screen-photoshop.png; look:light; tool:colour; text:concrete; shot:/tmp/out/screen-colour.png; close; print'" \
  | tee "$R/snapshot.txt"
# 2b. the Arabic pen: presets, inks, 3D, rows, smoothing, and a saved file
as "~/.local/bin/nour-sketch --snapshot --data-dir /tmp/na --script '\
tool:qalam; rows:50; preset:3; stroke:qalam:0.15,0.2 0.3,0.25 0.45,0.2 0.6,0.3; \
preset:2; stroke:qalam:0.15,0.45 0.3,0.5 0.45,0.45 0.6,0.55; \
preset:5; stroke:qalam:0.15,0.7 0.3,0.75 0.45,0.7 0.6,0.8; smoothslide:120; \
preset:6; taperout:3; twist:0.5; stroke:qalam:0.75,0.8 0.78,0.5 0.74,0.2; \
arm:preset; shot:/tmp/out/screen-arabic-pen.png; save:/tmp/out/arabic-pen.png; print'" \
  | tee "$R/arabic-pen.txt"
cp /tmp/out/* "$R/"
identify "$R"/sketch.* "$R"/arabic-pen.png | tee "$R/files.txt"

# 3. a real window on X11 with software graphics (Mesa lavapipe / llvmpipe)
Xvfb :99 -ac -screen 0 1600x1000x24 >/dev/null 2>&1 &
sleep 2
su tester -c "DISPLAY=:99 timeout 40 ~/.local/bin/nour-sketch --data-dir /tmp/nw --quit-after 10" > "$R/window.log" 2>&1 &
APP=$!
sleep 7
DISPLAY=:99 import -window root "$R/window-x11.png"
wait $APP && echo "window exited normally" >> "$R/window.log" || echo "window exit code $?" >> "$R/window.log"

# 4. uninstall
as "sh ./$(basename "$SETUP") --uninstall" | tee "$R/uninstall.txt"
test ! -e /home/tester/.local/share/NourSketch
test ! -e /home/tester/.local/share/applications/nour-sketch.desktop
echo "ALL LINUX CHECKS PASSED" | tee "$R/result.txt"
