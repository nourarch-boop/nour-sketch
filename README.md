# Nour Sketch V1.0

A sketch-only app with a rotating **Tool Knob** (Concept A, "Satellite Puck",
chosen 2026-11-30). Written in Rust from the ground up: every pixel on screen is
drawn by this app's own code. Saves JPG, PNG and TIFF at print resolution.

## Using it

- **Turn the knob** (drag round it, scroll on it, or ← →) to pick a tool. The dot
  on the knob points at the tool and glows in your ink colour. Tapping a
  satellite jumps straight to it. Order from 7 o'clock: Pencil, Marker, Eraser,
  Fineliner, Brush, Charcoal, Line, Shape, Lasso, Hand, Colour.
- **Bottom row** = the chosen tool's settings, always in the same place.
  Every number (Size, Opacity) can be changed four ways: **press on the value
  and slide left / right**, **left click on it = one step down**, **right click =
  one step up**, or the − / + buttons. The scroll wheel over a value works too.
- **Colour** satellite: type a word (sky, concrete, sunset, brick…) or a code
  (#2470E8) and pick a colour. Drawing while Colour is chosen uses the last pen.
- **Paste a picture** (screenshot): ⌘V, the picture button in the top bar, or
  drop a picture file on the window. It lies **under the ink** (the eraser only
  removes ink). While it is framed: drag to move, corners to resize (keeps its
  proportions), Opacity in the bottom row, Remove, Done (or Enter / Esc). Lasso
  picks it up again later. Pictures go into exports and stay with the sheet.
- **Lasso**: draw round strokes, drag them to move, Delete removes them.
- **Trackpad**: two-finger tap = undo, pinch = zoom, two-finger swipe = move the
  sheet. A one-finger drag that starts on the grey area moves the sheet; on the
  sheet it draws. Hand tool or Space + drag also moves it.
- Line + Shift snaps to 15°, Shape + Shift draws a circle.
- ⌘Z undo, ⇧⌘Z redo, [ ] size, ⌘E export row, ⌘S save, ⌘Q / ⌘W close.
- **Saving** follows Nour's filing style: `YYYY.MM.DD_HH.MM_R<NN>.png` (or .jpg
  / .tiff), NN = the highest R already in the folder + 1, never overwriting.
  The folder is chosen with Folder… (remembered). Export row: JPG (quality 92),
  PNG or TIFF (LZW), 150 or 300 dpi; A3 at 300 dpi = 4961 × 3508 px, the
  resolution is written into the file.
- **Closing** with unsaved changes asks "Save this sketch?" (Save and close /
  Close without saving / Cancel). Quit from the Dock cannot ask.
- **Zoom knob** (bottom left, same size as the Tool Knob): turn right to zoom
  in, left to zoom out (10–800 %, lens-style scale); the small dot on the scale
  marks Fit; pressing the knob fits the whole sheet; scrolling on it zooms.
- Top bar: sheet A4 / A3, landscape / portrait, four papers (sketch white,
  tracing, kraft, blueprint), Light / Photoshop look, paste picture, undo, redo,
  **Clear sheet** (⌘N; ⌘Z brings it back), export.
- **Every start is a fresh, empty sheet.** Only the paper, sheet size and
  orientation carry over. Settings: `~/Library/Application Support/Nour Sketch/`.

## Building (Mac)

```
./build-mac.sh            # builds dist/Nour Sketch.app
./build-mac.sh --install  # also copies it to ~/Applications
```

Needs Rust (`~/.cargo/bin/cargo`, installed with rustup, `--no-modify-path`) and
Xcode command line tools. The app is signed locally (ad hoc).

## Linux (Nobara / Fedora, Asus ROG Flow Z13)

The same Rust code builds for Linux: Wayland or X11 (winit), Vulkan with an
OpenGL fallback (wgpu), fonts from fontconfig (Noto Sans / Noto Serif on Fedora),
KDE's own file and folder windows (xdg portal), the Wayland clipboard, Ctrl
shortcuts. On a touchscreen the pen draws and fingers move / pinch / undo (two-finger
tap) and press the controls.

- `cargo check --target x86_64-unknown-linux-gnu` checks it compiles (on the Mac).
- `linux/make-setup.sh` packs a Linux build into one
  `Nour-Sketch-V1.0-Linux-x86_64-Setup.run` (per-user install, menu entry, icons,
  `--uninstall`). See `linux/INSTALL ON LINUX.txt`.
- `.github/workflows/linux.yml` builds it on Linux, then `linux/ci-test.sh`
  installs it as a normal user in Fedora 42, draws, uses finger gestures, pastes,
  saves JPG / PNG / TIFF, opens a real X11 window and uninstalls. The installer
  and results go to the draft release `v1.0`.

Not covered yet on Linux: pen pressure (needs the Wayland tablet protocol), and
a test on the real Flow Z13 (Wayland, its own touch and pen).

## Code map

| File | What it does |
|---|---|
| `src/main.rs` | window (winit), frame on screen (pixels → wgpu → Metal), events |
| `src/app.rs` | the whole screen: layout, knob, bottom row, drawing, export |
| `src/stroke.rs` | tools and the stroke engine (pencil grain, marker, brush…) |
| `src/knob.rs` | the aluminium and felt knob, indicator dot, colour badge |
| `src/colours.rs` | colour by words (ported from Nour Studio V6.0 Color Studio) |
| `src/doc.rs` | sheet, paper, sizes, undo / redo |
| `src/text.rs`, `icons.rs`, `draw.rs`, `theme.rs` | text, icons, shapes, the two looks |
| `src/script.rs` | test mode (below) |
| `assets/AppIcon-1024.png` | the app icon, option C "Sketchbook" |
| `examples/icon_options.rs` | draws the six icon options (`cargo run --release --example icon_options -- OUT_DIR`) |

## Testing without touching the screen

```
nour-sketch --snapshot --data-dir /tmp/ns --size 1440x900 --scale 2 \
  --script "sample; tool:marker; down:200,871; drag:200,871 260,871; up; print; shot:/tmp/a.png; save:/tmp/a.tiff"
```

Steps: `look:light|ps`, `tool:NAME`, `step:N`, `knob:DEG` (turn and hold),
`down/move/up/rdown:X,Y`, `drag:X1,Y1 X2,Y2`, `hover:X,Y`, `query:WORD`,
`pick:I`, `text:T`, `key:NAME`, `cmdkey:C`, `wheel:DX,DY`, `size:±1`,
`opacity:±1`, `paper:NAME`, `sheet:a3|a4`, `portrait:yes|no`, `export`,
`fmt:jpg|png|tiff`, `dpi:150|300`, `sample`, `stroke:TOOL:x,y x,y…`, `undo`,
`redo`, `fit`, `zoom:F`, `save:PATH`, `shot:PATH`, `print`, `paste:PATH[@X,Y]`,
`done`, `rtap:X,Y` (two-finger tap), `folder:DIR`, `close`.
Never point `folder:` at a real project folder in tests.

`--test-window --quit-after 9` opens a real window on the Mac's built-in screen
only, without taking the keyboard. `cargo test` runs the unit tests.

## Not done yet

- Pen pressure from a drawing tablet (the brush follows speed for now).
- Touchscreen gestures (one finger pans, pen draws) for tablet versions.
- Nobara and Windows builds (the code is written to build there).
- Its own file format and layers (V1 keeps one sheet and saves pictures).
