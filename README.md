# Nour Sketch V1.0

A sketch-only app with a rotating **Tool Knob** (Concept A, "Satellite Puck",
chosen 2026-11-30). Written in Rust from the ground up: every pixel on screen is
drawn by this app's own code. Saves JPG, PNG and TIFF at print resolution.

## Using it

- **Turn the knob** (drag round it, scroll on it, or ← →) to pick a tool. The dot
  on the knob points at the tool and glows in your ink colour. Tapping a
  satellite jumps straight to it. Order from 7 o'clock: Pencil, Marker, Eraser,
  Fineliner, Brush, Arabic pen, Charcoal, Line, Shape, Lasso, Hand, Colour.
- **Bottom row** = the chosen tool's settings as **mini knobs** in the Satellite
  Puck look (a small puck, its scale arc filled to the value, the name and value
  beside it): **SIZE · OPACITY · INK**. Drag on a mini knob to turn it (right or up
  is more), or **press one and turn the big left knob**: its face shows
  the setting ("SIZE 4 px") and its scale changes (0.5–48 px, 5–100 %). For INK,
  16 colours float round the left knob (the ink in use, recent inks and the main
  colours, or what the search finds); turn to walk through them, the ink follows.
  **Drawing on the sheet, pressing the knob, pressing the button again or Esc
  gives the knob back to zoom.** Sliding left / right on a button still changes
  the value; the scroll wheel over the left knob steps it.
- **Arabic pen**: a flat reed nib (Qalam) for Arabic calligraphy. While it is the
  tool, the left side shows **WIDTH · HEIGHT** (the nib's long side and thickness)
  and **ANGLE** (from the writing line, 80° by default), and the bottom row adds
  **PRESET** (ten ready-made pens: Naskh, Dry reed, Gold leaf, Calligraffiti,
  Watercolour, Mosaic, Smoke, Smoke outline, Ebru tile, Ink splash), **EFFECT**
  (thirteen inks), **ROTATE** (the nib rolls with the stroke's turns; off unless
  turned on), **END** (a smooth narrow finish, in nib widths) and the 3D
  **BUMP · LIGHT · SHADOW** (raised letters lit from the top left, dropping a
  shadow on the paper). The pointer is the nib itself. A pull-string stabiliser
  steadies the hand; **Smooth** under a fresh stroke refits it with clean curves:
  press for one step, or press and slide (right = smoother, left = less). The
  engine is `src/inkfx.rs`.
- **LINES** (in the paper bar): light grey rows ruled across the paper, with a row
  height (Off – 200 px); a writing guide on screen, not exported.
- **Resting your hand**: while the pen is near the screen (hovering or writing,
  and 0.8 s after) touches are taken for the hand and ignored, also on the
  buttons; a touch that landed just before the pen has its move taken back, and
  a touch the system cancels as a palm puts the sheet back. **Pin** (paper bar)
  keeps the paper still for good: fingers never slide it, a pinch zooms on the
  spot.
- **Colour** (satellite or INK button): type a word (sky, concrete, sunset,
  brick…) or a code (#2470E8) in the search field; the colours round the left
  knob change. Drawing while Colour is chosen uses the last pen.
- **Papers**: "New paper" (top left, ⌘N) starts a fresh paper and keeps the
  others; the numbered circles switch between them (a dot = has drawing). Each
  paper has its own undo. With two or more papers each one carries its number in
  a circle in its top-left corner (also in the saved picture), and saving files
  them together as `…_R01.1.png`, `…_R01.2.png`, `…_R01.3.png`.
- **Paste a picture** (screenshot): ⌘V, the picture button in the top bar, or
  drop a picture file on the window. It lies **under the ink** (the eraser only
  removes ink). While it is framed: drag to move, corners to resize (keeps its
  proportions), Opacity in the bottom row, Remove, Done (or Enter / Esc). Lasso
  picks it up again later. Pictures go into exports and stay with the sheet.
- **Lasso**: draw round strokes, drag them to move, Delete removes them.
- **Pen**: on Linux (Wayland, e.g. KDE Plasma on an Asus ROG Flow Z13) and with a
  Wacom on the Mac, pen pressure sets the width of every pen (pencil, fineliner,
  marker, brush, charcoal, eraser); the eraser end of the pen erases. Once a pen
  has been used, only the pen draws: one finger (or the mouse) on the sheet moves it. Mouse
  strokes keep their usual look. Linux pen support came from the `Stylus-fix`
  branch (Wayland `zwp_tablet_v2`, `src/tablet.rs`).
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
  tracing, kraft, blueprint), Light / Photoshop look, paste picture, undo | redo,
  **Clear sheet** (clears the paper on screen, ⌘⌫; ⌘Z brings it back), **Export**.
- **Interface size**: on a small screen set to a high resolution (e.g. a 13-inch
  pen display at 2560 × 1440 points) the whole interface is drawn up to 1.5 ×
  larger, measured from the screen's physical size (Mac). `NOUR_SKETCH_UI_SCALE`
  overrides it.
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
  saves JPG / PNG / TIFF, draws with the Arabic pen, opens a real X11 window and
  uninstalls. The installer and results go to the draft release `v1.0` (from
  `main`) or to a draft release `test-<branch>` (from any other branch).

Pen pressure on Wayland comes from `src/tablet.rs` (zwp_tablet_v2). On X11 the pen
works as a mouse (no pressure).

## Code map

| File | What it does |
|---|---|
| `src/main.rs` | window (winit), frame on screen (pixels → wgpu → Metal), events |
| `src/app.rs` | the whole screen: layout, knob, bottom row, drawing, export |
| `src/stroke.rs` | tools and the stroke engine (pencil grain, marker, brush…) |
| `src/inkfx.rs` | the Arabic pen: nib sweep, inks, brush shader, 3D relief, presets |
| `src/knob.rs` | the aluminium and felt knob, indicator dot, colour badge |
| `src/colours.rs` | colour by words (ported from Nour Studio V6.0 Color Studio) |
| `src/doc.rs` | sheet, paper, sizes, undo / redo |
| `src/text.rs`, `icons.rs`, `draw.rs`, `theme.rs` | text, icons, shapes, the two looks |
| `src/script.rs` | test mode (below) |
| `src/tablet.rs` | Linux: the pen on Wayland (pressure, eraser end) |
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
`done`, `rtap:X,Y` (two-finger tap), `folder:DIR`, `close`, `arm:size|opacity|colour`,
`zoomturn:DEG`, `newpaper`, `page:N`, `savenow`, `pen:down|move|erase:X,Y,P`, `pen:up`,
`touch:ID:start|move|end:X,Y`, and for the Arabic pen `preset:N|NAME`, `fx:KEY`,
`nibw:PX`, `nibh:PX`, `angle:DEG`, `bump/light/shadow:0-1`, `twist:0-1`,
`taperin/taperout:NIBS`, `splatter:0-1`, `rows:PX`, `smooth`, `smoothslide:DX`,
`pointer`, `benchlive:N`, `arm:effect|preset|rotate|end|bump|light|shadow|lines`.
Never point `folder:` at a real project folder in tests.

`--test-window --quit-after 9` opens a real window on the Mac's built-in screen
only, without taking the keyboard. `cargo test` runs the unit tests.

## Not done yet

- Touchscreen gestures (one finger pans, pen draws) for tablet versions.
- Nobara and Windows builds (the code is written to build there).
- Its own file format and layers (V1 keeps one sheet and saves pictures).
