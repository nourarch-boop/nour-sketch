//! Nour Sketch: the whole screen, its state and what every click and turn does.
//! Everything is drawn here in Rust; the window code only passes events in and
//! shows the finished frame.

use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tiny_skia::{BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Mask, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Rect, StrokeDash, Transform};
use tiny_skia::Stroke as SkStroke;

use crate::colours;
use crate::doc::{Doc, Paper, Picture, PictureSave, SheetFile, SheetSize};
use crate::draw::*;
use crate::icons;
use crate::inkfx::{InkFx, Relief, Shape, PRESETS};
use crate::knob;
use crate::store::{self, Settings, ToolSave};
use crate::stroke::{self, point_in_poly, Grain, Stroke, Tool};
use crate::text::{Fonts, Weight};
use crate::theme::{Look, Pal};

pub const TB: f32 = 58.0; // top bar
pub const SH: f32 = 72.0; // bottom strip (a row of mini knobs)
/// The height of buttons and switches in the bars.
const CTL_H: f32 = 34.0;
pub const KR: f32 = 74.0; // knob radius
// The twelve tool satellites float round the knob with clear air between them
// (about 8 pt, 5–6 pt beside the enlarged one in use), on an arc from about
// 7 o'clock over the top to Colour at about 2 o'clock, as in Nour's sketch.
pub const RS: f32 = 126.0; // satellites' distance from the knob centre
pub const SR: f32 = 19.0; // satellite radius
pub const KCOL: f32 = 300.0; // room kept on the right for the knob
const ZMIN: f32 = 0.1;
const ZMAX: f32 = 8.0;
const BASE: f32 = 200.0; // first satellite, about 7 o'clock
const STEP: f32 = 21.0; // one click per tool
pub const FMTS: [&str; 3] = ["jpg", "png", "tiff"];
const SEL_BLUE: u32 = 0x378ef0;
/// Length of the Qalam's stabiliser string, in screen points (see add_point).
const QALAM_STRING: f32 = 6.0;
const SIZES: [f32; 16] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 24.0, 32.0, 48.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Look(Look),
    Undo,
    Redo,
    NewSheet,
    Export,
    Paper(usize),
    Size(SheetSize),
    Portrait(bool),
    Sat(usize),
    Value(u8),
    Chip(usize),
    /// One of the Arabic pen's inks in the ring round the left knob.
    FxChip(usize),
    /// One of the Arabic pen's presets in the ring round the left knob.
    PresetChip(usize),
    Field,
    Fmt(usize),
    Dpi(u32),
    Save,
    Paste,
    PicDone,
    PicRemove,
    SmoothQalam,
    Page(usize),
    NewPaper,
    /// Pin the paper: fingers can no longer slide it (pinch still zooms).
    Pin,
    Folder,
    DlgSave,
    DlgDiscard,
    DlgCancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolSet {
    pub size: f32,
    pub opacity: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LeftKnob {
    /// The Arabic pen's nib: width (its long side) and height (its thickness),
    /// two small knobs side by side on top of Angle.
    NibW,
    NibH,
    Angle,
    Opacity,
    Size,
    Colour,
    Zoom,
}

/// Where the left knobs sit, indexed by `LeftKnob::idx`; `k` is how far each knob
/// is scaled down to fit the window height (1 = full size). A knob that is not
/// shown (the Arabic pen's three while another tool is chosen) has `shown` false.
struct LeftStack {
    col: f32,
    x: [f32; 7],
    cy: [f32; 7],
    r: [f32; 7],
    k: [f32; 7],
    shown: [bool; 7],
}

impl LeftKnob {
    const ALL: [LeftKnob; 7] = [LeftKnob::NibW, LeftKnob::NibH, LeftKnob::Angle, LeftKnob::Opacity, LeftKnob::Size, LeftKnob::Colour, LeftKnob::Zoom];

    fn idx(self) -> usize {
        match self {
            LeftKnob::NibW => 0,
            LeftKnob::NibH => 1,
            LeftKnob::Angle => 2,
            LeftKnob::Opacity => 3,
            LeftKnob::Size => 4,
            LeftKnob::Colour => 5,
            LeftKnob::Zoom => 6,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Drag {
    None,
    Knob { c: (f32, f32), last: f32, total: f32 },
    /// Turning one of the knobs on the left; `val` follows the setting smoothly while turning.
    Zoom { which: LeftKnob, c: (f32, f32), last: f32, total: f32, val: f32 },
    Draw,
    /// Sliding on the Smooth button: right smoother, left gentler (from x0).
    SmoothSlide { x0: f32, moved: bool },
    Pan,
    Lasso,
    Move { start: (f32, f32) },
    /// Press on a value and slide left or right to change it.
    Scrub { k: u8, x0: f32, y0: f32, v0: f32, moved: bool },
    /// Moving or resizing a pasted picture; `rect` is where it started (sheet units).
    PicMove { id: u64, start: (f32, f32), rect: (f32, f32, f32, f32) },
    PicResize { id: u64, corner: u8, rect: (f32, f32, f32, f32) },
}

pub enum Request {
    /// Read the clipboard (the window code does this) and call `paste_rgba` / `paste_file`.
    Paste,
    /// Ask for a folder to save into (the window code shows the system folder picker).
    PickFolder,
}

/// What the knob on the left controls: zoom normally, or for a moment the setting
/// pressed in the bottom row (size, opacity, colour, a picture's opacity).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KnobMode {
    Zoom,
    Size,
    Opacity,
    Colour,
    PicOpacity,
    Angle,
    NibWidth,
    NibHeight,
    /// The Arabic pen's ink effect and its 3D: bump, light, shadow.
    Effect,
    Preset,
    /// How far the Arabic pen's nib rolls with the stroke's turns.
    Rotate,
    /// How long the stroke's smooth narrow finish is (in nib widths).
    EndTaper,
    /// The height of the light grey rows ruled on the sheet.
    Rows,
    Bump,
    Light,
    Shadow,
}

const RING_N: usize = 16;
const RING_STEP: f32 = 18.0;
/// Spacing of the ink previews round the left knob (over 270°).
const FX_STEP: f32 = 270.0 / (InkFx::ALL.len() - 1) as f32;
/// Spacing of the preset previews round the left knob (over 270°).
const PRESET_STEP: f32 = 270.0 / (PRESETS.len() - 1) as f32;

/// Finger touches (touchscreens such as the Asus Flow Z13). The pen arrives as a
/// pointer and draws; fingers move, zoom, undo and press the controls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchPhase {
    Start,
    Move,
    End,
    Cancel,
}

#[derive(Clone, Copy, Debug)]
enum TouchMode {
    None,
    /// one finger on a control: behaves like the mouse
    Ui(u64),
    /// one finger on the sheet: moves it
    Pan,
    /// two fingers: zoom around their middle and move with it
    Pinch { d0: f32, z0: f32, m0: (f32, f32), o0: (f32, f32) },
}

struct Touches {
    pts: Vec<(u64, f32, f32)>,
    mode: TouchMode,
    t0: Option<Instant>,
    travel: f32,
    max: usize,
    was_ui: bool,
    /// Touches taken for a resting hand (the pen was near): ignored until they lift.
    ignored: Vec<u64>,
    /// Where the sheet was when the current touch gesture began (ox, oy, zoom), so a
    /// palm's move can be taken back.
    view0: Option<(f32, f32, f32)>,
}

#[derive(Clone, Copy, PartialEq)]
struct PicKey {
    dw: u32,
    dh: u32,
    zoom: f32,
    ox: f32,
    oy: f32,
    scale: f32,
    ver: u64,
    mv: (f32, f32),
    live: Option<(u64, (f32, f32, f32, f32))>,
    wh: (f32, f32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cursor {
    Default,
    Pointer,
    Grab,
    Grabbing,
    Crosshair,
    /// No system pointer: the app draws its own (the Qalam's nib).
    Hidden,
    Text,
    Move,
    Scrub,
    ResizeNwse,
    ResizeNesw,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Backspace,
    Delete,
    Escape,
    Enter,
    Space,
    Char(char),
}

#[derive(Clone, Copy, PartialEq)]
struct CacheKey {
    dw: u32,
    dh: u32,
    zoom: f32,
    ox: f32,
    oy: f32,
    scale: f32,
    ver: u64,
    sel_ver: u64,
    mv: (f32, f32),
    wh: (f32, f32),
}

pub struct App {
    pub fonts: Fonts,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub look: Look,
    pub doc: Doc,
    pub ink: u32,
    pub ink_name: String,
    pub sets: [ToolSet; 12],
    pub tool_idx: usize,
    pub last_draw: usize,
    pub knob_ang: f32,
    anim: Option<(f32, f32, Instant)>,
    pub zoom: f32,
    pub ox: f32,
    pub oy: f32,
    fitted: bool,
    drag: Drag,
    pub ptr: (f32, f32),
    pub space: bool,
    pub shift: bool,
    pub cmd: bool,
    /// Ctrl or Option held: with scrolling they zoom (how some Wacom drivers send a pinch).
    pub zoom_key: bool,
    pub export_mode: bool,
    pub fmt: usize,
    pub dpi: u32,
    pub query: String,
    chips: Vec<(String, u32)>,
    pub status: String,
    sel: Vec<usize>,
    sel_ver: u64,
    lasso: Vec<[f32; 2]>,
    live: Option<Stroke>,
    grain: Grain,
    ink_cache: Option<Pixmap>,
    cache_key: Option<CacheKey>,
    mask: Option<Mask>,
    knob_img: Option<(Pixmap, f32)>,
    zoom_img: [Option<(Pixmap, f32, f32)>; 7],
    pub qalam_angle: f32,
    /// The Arabic pen's nib thickness (sheet px); its width is the pen's size.
    pub qalam_nib_h: f32,
    /// The Arabic pen's ink effect for new strokes.
    pub qalam_fx: InkFx,
    /// The Arabic pen's 3D relief for new strokes.
    pub qalam_relief: Relief,
    /// The Arabic pen's twist, tapered ends and splatter for new strokes.
    pub qalam_shape: Shape,
    /// Small previews of each ink for the ring round the knob: (ink, scale, angle, pixmaps).
    fx_previews: Option<(u32, f32, f32, Vec<Pixmap>)>,
    /// The Arabic pen stroke as it was when a slide on Smooth began, and the strength
    /// being shown while sliding (0 … 1).
    smooth_orig: Option<Vec<[f32; 3]>>,
    smooth_strength: Option<f32>,
    /// The mouse wheel's recent speed (notches a second) and direction, and when it
    /// last turned: spinning faster zooms faster.
    wheel_speed: f32,
    wheel_dir: f32,
    wheel_t: Option<Instant>,
    /// The paper is pinned: touches never slide it; a pinch zooms on the spot.
    pub pinned: bool,
    /// When the pen was last near the screen (hovering or drawing): touches within
    /// PALM_GRACE of it are a resting hand, not a finger.
    pen_last: Option<Instant>,
    /// The height of the light grey rows ruled on the sheet (sheet px; 0 = none).
    pub rows: f32,
    /// The mini knobs' puck, drawn once per size and scale: (pixmap, scale, radius).
    mini_puck: Option<(Pixmap, f32, f32)>,
    /// How crowded the bottom row is: 0 roomy, 1 tighter padding, 2 short labels too.
    strip_tight: u8,
    /// Previews of the presets (they carry their own colours): (scale, paper, pixmaps).
    preset_previews: Option<(f32, u32, Vec<Pixmap>)>,
    /// The preset last applied (shown while nothing has been changed since).
    last_preset: usize,
    /// Zoom knob on the left: 0 = none, 1 = twin (same size as the Tool Knob), 2 = small.
    pub zoom_style: u8,
    pub knob_mode: KnobMode,
    recent: Vec<(String, u32)>,
    hits: Vec<(f32, f32, f32, f32, Hit)>,
    circles: Vec<(f32, f32, f32, Hit)>,
    hover: Option<Hit>,
    pub dirty: bool,
    pulse: Option<Instant>,
    wheel_acc: f32,
    data_dir: PathBuf,
    sheet_dirty: bool,
    last_save: Instant,
    pub request: Option<Request>,
    pub test: bool,
    /// Test renders normally leave out the drawn pointer; the `pointer` step shows it.
    pub test_pointer: bool,
    tch: Touches,
    /// The picture just pasted: shown with a frame and corner handles until Done.
    pub placing: Option<u64>,
    pic_live: Option<(u64, (f32, f32, f32, f32))>,
    sel_pics: Vec<u64>,
    pic_cache: Option<Pixmap>,
    pic_key: Option<PicKey>,
    next_pic: u64,
    /// The "Save this sketch?" window is showing.
    pub closing: bool,
    /// The app may close now (the window code checks this).
    pub quit_now: bool,
    /// Changes since the last save to a picture file.
    pub unsaved: bool,
    pub save_dir: PathBuf,
    pen_pressure: Option<f32>,
    pen_eraser: bool,
    /// A real pen has been used in this session: from then on only the pen draws,
    /// and a finger (or the mouse) on the sheet moves it.
    pub pen_seen: bool,
}

/// Lays a premultiplied layer `src` (same size as `dst`) over `dst` inside `rect`
/// (device pixels), skipping empty pixels: much faster than a general blit for a
/// mostly transparent full-window layer such as the ink.
fn blend_over(dst: &mut PixmapMut, src: &Pixmap, rect: (i32, i32, i32, i32)) {
    let (w, h) = (dst.width() as i32, dst.height() as i32);
    if src.width() as i32 != w || src.height() as i32 != h {
        return;
    }
    let (x0, y0, x1, y1) = (rect.0.clamp(0, w), rect.1.clamp(0, h), rect.2.clamp(0, w), rect.3.clamp(0, h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let sd = src.data();
    let dd = dst.data_mut();
    for y in y0..y1 {
        let row = (y * w) as usize * 4;
        let (a, b) = (row + x0 as usize * 4, row + x1 as usize * 4);
        let s_row = &sd[a..b];
        let d_row = &mut dd[a..b];
        // eight pixels at a time can be skipped when they are all empty
        let mut i = 0;
        while i < s_row.len() {
            if i + 32 <= s_row.len() && s_row[i..i + 32].iter().all(|v| *v == 0) {
                i += 32;
                continue;
            }
            let sa = s_row[i + 3] as u32;
            if sa == 255 {
                d_row[i..i + 4].copy_from_slice(&s_row[i..i + 4]);
            } else if sa != 0 {
                let inv = 255 - sa;
                for c in 0..4 {
                    d_row[i + c] = (s_row[i + c] as u32 + (d_row[i + c] as u32 * inv + 127) / 255).min(255) as u8;
                }
            }
            i += 4;
        }
    }
}

/// Draws a picture into `rect` (sheet units) through the sheet transform `tf`.
fn draw_picture(pm: &mut PixmapMut, p: &Picture, rect: (f32, f32, f32, f32), tf: Transform, mask: Option<&Mask>, quality: FilterQuality) {
    let (x, y, w, h) = rect;
    let (pw, ph) = (p.px.width() as f32, p.px.height() as f32);
    let local = Transform::from_row(w / pw, 0.0, 0.0, h / ph, x, y);
    let paint = PixmapPaint { opacity: p.opacity, blend_mode: BlendMode::SourceOver, quality };
    pm.draw_pixmap(0, 0, Pixmap::as_ref(&p.px), &paint, tf.pre_concat(local), mask);
}

/// Straight-alpha RGBA bytes into a tiny-skia pixmap (premultiplied).
fn rgba_to_pixmap(w: u32, h: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
        let a = s[3] as u32;
        d[0] = ((s[0] as u32 * a + 127) / 255) as u8;
        d[1] = ((s[1] as u32 * a + 127) / 255) as u8;
        d[2] = ((s[2] as u32 * a + 127) / 255) as u8;
        d[3] = s[3];
    }
    Some(pm)
}

/// The next file name in Nour's filing style for `dir`: YYYY.MM.DD_HH.MM_R<NN>.ext,
/// where NN is one more than the highest R already in the folder (any extension).
pub fn next_name_in(dir: &FsPath, ext: &str) -> String {
    next_names_in(dir, ext, 1).remove(0)
}

/// Names for `pages` papers saved together: one revision number for the set and the
/// paper after a dot (…_R01.1.png, …_R01.2.png); a single paper keeps …_R01.png.
pub fn next_names_in(dir: &FsPath, ext: &str, pages: usize) -> Vec<String> {
    let mut top = 0u32;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(r) = revision_of(&name) {
                top = top.max(r);
            }
        }
    }
    let stamp = chrono::Local::now().format("%Y.%m.%d_%H.%M");
    let mut n = top + 1;
    loop {
        let names: Vec<String> = if pages <= 1 {
            vec![format!("{}_R{:02}.{}", stamp, n, ext)]
        } else {
            (1..=pages).map(|i| format!("{}_R{:02}.{}.{}", stamp, n, i, ext)).collect()
        };
        if names.iter().all(|nm| !dir.join(nm).exists()) {
            return names;
        }
        n += 1;
    }
}

/// "2026.11.30_14.25_R12.png" → 12 (also "…_R12_draft.jpg").
fn revision_of(name: &str) -> Option<u32> {
    let b = name.as_bytes();
    // YYYY.MM.DD_HH.MM_R
    if b.len() < 18 || b[4] != b'.' || b[7] != b'.' || b[10] != b'_' || b[13] != b'.' || b[16] != b'_' || b[17] != b'R' {
        return None;
    }
    let digits: String = name[18..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// "~/Pictures/Nour Sketch" → "Pictures › Nour Sketch".
pub fn pretty_dir(dir: &FsPath) -> String {
    let mut t = dir.display().to_string();
    if let Some(home) = dirs::home_dir() {
        let hs = home.display().to_string();
        if let Some(rest) = t.strip_prefix(&hs) {
            t = rest.trim_start_matches('/').to_string();
        }
    }
    let cloud = "Library/CloudStorage/";
    if let Some(rest) = t.strip_prefix(cloud) {
        t = rest.to_string();
    }
    t.split('/').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" › ")
}

/// Writes JPG (quality 92), PNG or TIFF (LZW), each marked with its print resolution.
pub fn write_image(path: &FsPath, ext: &str, w: u32, h: u32, rgb: &[u8], dpi: u32) -> Result<(), String> {
    use image::ImageEncoder;
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut out = std::io::BufWriter::new(file);
    match ext {
        "jpg" | "jpeg" => {
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92);
            enc.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(dpi as u16));
            enc.write_image(rgb, w, h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
        }
        "tif" | "tiff" => {
            let enc = tiff::encoder::TiffEncoder::new(&mut out).map_err(|e| e.to_string())?;
            let mut enc = enc.with_compression(tiff::encoder::Compression::Lzw);
            let mut img = enc.new_image::<tiff::encoder::colortype::RGB8>(w, h).map_err(|e| e.to_string())?;
            img.resolution(tiff::tags::ResolutionUnit::Inch, tiff::encoder::Rational { n: dpi, d: 1 });
            img.write_data(rgb).map_err(|e| e.to_string())?;
        }
        _ => {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let ppm = (dpi as f32 / 0.0254).round() as u32;
            enc.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
            let mut wr = enc.write_header().map_err(|e| e.to_string())?;
            wr.write_image_data(rgb).map_err(|e| e.to_string())?;
        }
    }
    use std::io::Write;
    out.flush().map_err(|e| e.to_string())
}

/// The Mac or the Linux / Windows wording of a shortcut.
pub fn key(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

fn dist(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    ((x1 - x2).powi(2) + (y1 - y2).powi(2)).sqrt()
}

/// Angle of (x, y) around (cx, cy): 0° up, growing clockwise.
fn ang(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
    (x - cx).atan2(-(y - cy)).to_degrees()
}

/// What a mini knob's puck shows: its dot (a number), an ink jewel, or a preview of
/// an Arabic pen ink or preset.
#[derive(Clone, Copy)]
enum Face {
    Dot,
    Ink(u32),
    Fx(usize),
    Preset(usize),
}

/// Shorter names for the bottom row's settings when the row is crowded.
fn short_label(l: &str) -> &str {
    match l {
        "OPACITY" => "OPAC",
        "PRESET" => "SET",
        "EFFECT" => "FX",
        "ROTATE" => "ROT",
        "SHADOW" => "SHAD",
        other => other,
    }
}

/// Where a slide on Smooth starts: the strength one press gives (see smooth_tol).
const SMOOTH_START: f32 = 0.51;

/// How far (sheet units) a smoothing of strength `st` (0 … 1) lets an Arabic pen path
/// move: grows with the square, so the gentle end is fine-grained. At SMOOTH_START it
/// equals the single press (a tenth of the nib).
fn smooth_tol(size: f32, st: f32) -> f32 {
    (size * 0.38 * st * st).max(0.05)
}

/// How much one mouse-wheel notch zooms when turned slowly (18 %).
const WHEEL_STEP: f32 = 1.18;

/// How long after the pen was last near the screen a touch still counts as the hand
/// resting while writing (palm rejection).
const PALM_GRACE: f32 = 0.8;

/// The tallest row the LINES setting goes to (sheet px).
const ROWS_MAX: f32 = 200.0;

/// The LINES setting as words: Off, or the row height.
fn rows_text(v: f32) -> String {
    if v <= 0.0 { "Off".to_string() } else { format!("{} px", v.round() as i32) }
}

/// The END setting as words: Off, or the finish's length in nib widths.
fn end_text(v: f32) -> String {
    if v <= 0.0 {
        "Off".to_string()
    } else if (v - v.round()).abs() < 0.05 {
        format!("{} nibs", v.round() as i32)
    } else {
        format!("{:.1} nibs", v)
    }
}

pub fn fmt_size(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{} px", v.round() as i32)
    } else {
        format!("{:.1} px", v)
    }
}

impl App {
    pub fn new(data_dir: PathBuf, w: f32, h: f32, scale: f32) -> App {
        let _ = std::fs::create_dir_all(&data_dir);
        let st: Settings = store::load(&data_dir.join("settings.json"));
        let sheet: SheetFile = store::load(&data_dir.join("sheet.json"));
        let mut sets = Tool::ALL.map(|t| {
            let (size, opacity) = t.defaults();
            ToolSet { size, opacity }
        });
        for ts in &st.tools {
            sets[ts.tool.index()] = ToolSet { size: ts.size.clamp(0.5, 48.0), opacity: ts.opacity.clamp(5, 100) };
        }
        let doc = Doc { paper: sheet.paper, size: sheet.size, portrait: sheet.portrait, ..Default::default() };
        // Nour Sketch always starts with a fresh, empty sheet (Nour asked for this);
        // only the paper, sheet size and orientation carry over.
        let sheet_pics: Vec<PictureSave> = vec![];
        let sheet_unsaved = false;
        let tool_idx = st.tool.index();
        let last_draw = if st.last_draw.draws() { st.last_draw.index() } else { 0 };
        let mut app = App {
            fonts: Fonts::load(),
            w,
            h,
            scale,
            look: st.look,
            doc,
            ink: st.ink,
            ink_name: st.ink_name.clone(),
            sets,
            tool_idx,
            last_draw,
            knob_ang: BASE + STEP * tool_idx as f32,
            anim: None,
            zoom: 1.0,
            ox: 0.0,
            oy: 0.0,
            fitted: true,
            drag: Drag::None,
            ptr: (0.0, 0.0),
            space: false,
            shift: false,
            cmd: false,
            zoom_key: false,
            export_mode: false,
            fmt: FMTS.iter().position(|f| *f == st.fmt).unwrap_or(1),
            dpi: if st.dpi == 150 { 150 } else { 300 },
            query: String::new(),
            chips: vec![],
            status: String::new(),
            sel: vec![],
            sel_ver: 0,
            lasso: vec![],
            live: None,
            grain: Grain::new(),
            ink_cache: None,
            cache_key: None,
            mask: None,
            knob_img: None,
            zoom_img: [None, None, None, None, None, None, None],
            qalam_angle: st.qalam_angle.unwrap_or(80.0).clamp(0.0, 180.0),
            qalam_nib_h: st.qalam_nib_h.unwrap_or(2.5).clamp(0.2, 12.0),
            qalam_fx: st.qalam_fx.as_deref().and_then(InkFx::from_key).unwrap_or(InkFx::Plain),
            qalam_relief: st.qalam_relief.unwrap_or_default(),
            qalam_shape: st.qalam_shape.unwrap_or_default(),
            fx_previews: None,
            strip_tight: 0,
            mini_puck: None,
            smooth_orig: None,
            smooth_strength: None,
            rows: st.rows.unwrap_or(0.0).clamp(0.0, ROWS_MAX),
            pinned: st.pinned.unwrap_or(false),
            wheel_speed: 0.0,
            wheel_dir: 0.0,
            wheel_t: None,
            pen_last: None,
            preset_previews: None,
            last_preset: 0,
            zoom_style: 1,
            knob_mode: KnobMode::Zoom,
            recent: vec![],
            hits: vec![],
            circles: vec![],
            hover: None,
            dirty: true,
            pulse: None,
            wheel_acc: 0.0,
            data_dir,
            sheet_dirty: false,
            last_save: Instant::now(),
            request: None,
            test: false,
            test_pointer: false,
            tch: Touches { pts: vec![], mode: TouchMode::None, t0: None, travel: 0.0, max: 0, was_ui: false, ignored: vec![], view0: None },
            placing: None,
            pic_live: None,
            sel_pics: vec![],
            pic_cache: None,
            pic_key: None,
            next_pic: 1,
            closing: false,
            quit_now: false,
            unsaved: sheet_unsaved,
            save_dir: st.save_dir.as_ref().map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(App::default_dir),
            pen_pressure: None,
            pen_eraser: false,
            pen_seen: false,
        };
        app.load_pictures(&sheet_pics);
        app.refresh_chips();
        app.fit();
        app
    }

    // ------------------------------------------------------------------ layout

    pub fn knob_c(&self) -> (f32, f32) {
        ((self.w - 150.0).round(), (self.h - SH - 152.0).round())
    }

    /// The five stacked left knobs (Angle at top, Opacity, Size, Colour, Zoom at the
    /// bottom), laid out so they never overlap: each knob keeps room for its scale
    /// numbers (or, for Colour, its ring of colours). When the window is too short
    /// the four upper knobs shrink together (down to 55 %); only after that does the
    /// Zoom knob shrink too, so on most screens it stays the Tool Knob's twin.
    fn left_stack(&self) -> Option<LeftStack> {
        let (cx, col, bottom_pad, r0) = match self.zoom_style {
            1 => (150.0, 290.0, 152.0, [32.0, 32.0, 40.0, 40.0, 40.0, 54.0, KR]),
            2 => (112.0, 214.0, 118.0, [24.0, 24.0, 30.0, 30.0, 30.0, 38.0, 50.0]),
            _ => return None,
        };
        let arabic = self.tool() == Tool::Qalam;
        // room above and below each knob's centre at full size (see draw_one_left_knob)
        let ext = |i: usize| -> (f32, f32) {
            let r = r0[i];
            if i == LeftKnob::Colour.idx() {
                let (off, chip) = if r < 50.0 { (20.0, 13.0) } else { (28.0, 15.5) };
                (r + off + chip, (r + off) * 0.707 + chip)
            } else if i == LeftKnob::Zoom.idx() && r >= KR {
                (r + 34.0, r)
            } else {
                (r + 24.0, r.max((r + 19.0) * 0.707 + 5.0))
            }
        };
        let gap = 8.0;
        let cy_zoom = (self.h - SH - bottom_pad).round();
        let avail = cy_zoom - (TB + 10.0);
        // (with the Arabic pen, room for its ring of inks round the Zoom knob)
        let zoom_above = ext(LeftKnob::Zoom.idx()).0 + if arabic { 18.0 } else { 0.0 };
        // the knobs above Zoom, bottom to top; Width and Height share one row
        let mut rows: Vec<Vec<LeftKnob>> = vec![vec![LeftKnob::Colour], vec![LeftKnob::Size], vec![LeftKnob::Opacity]];
        if arabic {
            rows.push(vec![LeftKnob::Angle]);
            rows.push(vec![LeftKnob::NibW, LeftKnob::NibH]);
        }
        let upper: f32 = rows.iter().map(|row| ext(row[0].idx()).0 + ext(row[0].idx()).1 + gap).sum();
        let k = ((avail - zoom_above) / upper).clamp(0.55, 1.0);
        let kz = ((avail - upper * k) / zoom_above).clamp(0.55, 1.0);
        let mut st = LeftStack { col, x: [cx; 7], cy: [0.0; 7], r: [0.0; 7], k: [k, k, k, k, k, k, kz], shown: [false; 7] };
        let z = LeftKnob::Zoom.idx();
        st.cy[z] = cy_zoom;
        st.r[z] = r0[z] * kz;
        st.shown[z] = true;
        let mut y = cy_zoom - zoom_above * kz;
        for row in &rows {
            let (above, below) = ext(row[0].idx());
            let c = (y - (gap + below) * k).round();
            // side by side: far enough apart for each one's scale numbers
            let dx = if row.len() == 2 { (r0[row[0].idx()] + 30.0) * k } else { 0.0 };
            for (j, which) in row.iter().enumerate() {
                let i = which.idx();
                st.cy[i] = c;
                st.r[i] = r0[i] * k;
                st.x[i] = (cx + if row.len() == 2 { if j == 0 { -dx } else { dx } } else { 0.0 }).round();
                st.shown[i] = true;
            }
            y = c - above * k;
        }
        Some(st)
    }

    /// Centre, radius and left column width of a left knob (None while it is not shown).
    fn left_knob_geom(&self, which: LeftKnob) -> Option<((f32, f32), f32, f32)> {
        let st = self.left_stack()?;
        let i = which.idx();
        st.shown[i].then_some(((st.x[i], st.cy[i]), st.r[i], st.col))
    }

    /// The left knob under (x, y), allowing `margin` around each; the nearest wins
    /// where the margins of two knobs meet.
    fn left_knob_near(&self, x: f32, y: f32, margin: f32) -> Option<LeftKnob> {
        let st = self.left_stack()?;
        LeftKnob::ALL
            .into_iter()
            .filter(|w| st.shown[w.idx()])
            .map(|w| (w, dist(x, y, st.x[w.idx()], st.cy[w.idx()]) - st.r[w.idx()]))
            .filter(|(_, d)| *d <= margin)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(w, _)| w)
    }

    /// The zoom knob's centre, radius and the width kept free for it on the left.
    pub fn zoom_geom(&self) -> Option<((f32, f32), f32, f32)> {
        self.left_knob_geom(LeftKnob::Zoom)
    }

    fn fit_area(&self) -> (f32, f32, f32, f32) {
        let right = if self.w - KCOL >= 520.0 { KCOL } else { 0.0 };
        // the left column holds five knobs top to bottom, so it is kept free of the
        // sheet down to a narrower work area than the single knob on the right
        let left = match self.zoom_geom() {
            Some((_, _, col)) if self.w - right - col >= 420.0 => col,
            _ => 0.0,
        };
        (left, TB, self.w - right - left, self.h - TB - SH)
    }

    /// Where the zoom knob's dot points for zoom `z` (10 % … 800 %, 270° of turn).
    fn zoom_angle(z: f32) -> f32 {
        let t = ((z / ZMIN).ln() / (ZMAX / ZMIN).ln()).clamp(0.0, 1.0);
        225.0 + 270.0 * t
    }

    /// Fits the whole sheet in the work area, beside the knob.
    pub fn fit(&mut self) {
        let (ax, ay, aw, ah) = self.fit_area();
        let (sw, sh) = self.doc.wh();
        let m = 32.0;
        let z = ((aw - 2.0 * m) / sw).min((ah - 2.0 * m) / sh).max(0.05);
        self.zoom = z;
        self.ox = (ax + (aw - sw * z) / 2.0).round();
        self.oy = (ay + (ah - sh * z) / 2.0).round();
        self.fitted = true;
        self.dirty = true;
    }

    pub fn resize(&mut self, w: f32, h: f32, scale: f32) {
        self.w = w;
        self.h = h;
        if (scale - self.scale).abs() > 1e-3 {
            self.scale = scale;
            self.knob_img = None;
        }
        if self.fitted {
            self.fit();
        }
        self.dirty = true;
    }

    fn to_sheet(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.ox) / self.zoom, (y - self.oy) / self.zoom)
    }

    fn tf(&self) -> Transform {
        let k = self.zoom * self.scale;
        Transform::from_row(k, 0.0, 0.0, k, self.ox * self.scale, self.oy * self.scale)
    }

    pub fn tool(&self) -> Tool {
        Tool::ALL[self.tool_idx]
    }

    fn near(&self) -> usize {
        (((self.knob_ang - BASE) / STEP).round() as i32).clamp(0, 11) as usize
    }

    /// Typing goes to the colour search while the Colour setting is armed.
    fn colour_mode(&self) -> bool {
        (self.tool() == Tool::Colour || self.knob_mode == KnobMode::Colour) && !self.export_mode
    }

    /// Which bottom-row setting the left knob is holding (0 size, 1 opacity, 2 picture opacity, 3 colour).
    fn armed_k(&self) -> Option<u8> {
        match self.knob_mode {
            KnobMode::Zoom | KnobMode::Angle | KnobMode::NibWidth | KnobMode::NibHeight => None,
            KnobMode::Effect => Some(4),
            KnobMode::Preset => Some(8),
            KnobMode::Rotate => Some(9),
            KnobMode::EndTaper => Some(10),
            KnobMode::Rows => Some(11),
            KnobMode::Bump => Some(5),
            KnobMode::Light => Some(6),
            KnobMode::Shadow => Some(7),
            KnobMode::Size => Some(0),
            KnobMode::Opacity => Some(1),
            KnobMode::PicOpacity => Some(2),
            KnobMode::Colour => Some(3),
        }
    }

    /// Pressing a setting in the bottom row hands it to the left knob; pressing it again gives zoom back.
    pub fn arm(&mut self, k: u8) {
        let m = match k {
            0 => KnobMode::Size,
            1 => KnobMode::Opacity,
            2 => KnobMode::PicOpacity,
            4 => KnobMode::Effect,
            8 => KnobMode::Preset,
            9 => KnobMode::Rotate,
            10 => KnobMode::EndTaper,
            11 => KnobMode::Rows,
            5 => KnobMode::Bump,
            6 => KnobMode::Light,
            7 => KnobMode::Shadow,
            _ => KnobMode::Colour,
        };
        self.knob_mode = if self.knob_mode == m { KnobMode::Zoom } else { m };
        if self.knob_mode == KnobMode::Colour {
            self.refresh_chips();
        }
        self.dirty = true;
    }

    /// Draws (once, then on ink, zoom-scale or angle changes) a small round preview of
    /// every Arabic pen ink: a short swash on the paper colour, in the current ink.
    fn ensure_fx_previews(&mut self, radius: f32) {
        let s = self.scale;
        // (the paper colour is folded into the ink part of the key)
        let key = (self.ink ^ self.doc.paper.rgb().rotate_left(7), s * radius, self.qalam_angle);
        if self.fx_previews.as_ref().is_some_and(|(i, sr, a, _)| (*i, *sr, *a) == key) {
            return;
        }
        let d = (radius * 2.0 * s).ceil().max(8.0) as u32;
        let df = d as f32;
        let mut imgs = Vec::with_capacity(InkFx::ALL.len());
        for f in InkFx::ALL {
            let Some(mut pm) = Pixmap::new(d, d) else { continue };
            let Some(mut mask) = Mask::new(d, d) else { continue };
            if let Some(c) = PathBuilder::from_circle(df / 2.0, df / 2.0, df / 2.0 - 0.5) {
                mask.fill_path(&c, FillRule::Winding, true, Transform::identity());
                let mut paint = solid(color(self.doc.paper.rgb(), 1.0));
                paint.anti_alias = true;
                pm.fill_path(&c, &paint, FillRule::Winding, Transform::identity(), None);
            }
            // one broad stroke across the disc (the nib moving broadside, so each ink's
            // texture shows), in preview pixels
            let pts: Vec<[f32; 3]> = (0..=40)
                .map(|i| {
                    let t = i as f32 / 40.0;
                    [df * (0.9 - 0.8 * t), df * (0.6 - 0.18 * t - 0.12 * (t * std::f32::consts::PI).sin()), 0.6]
                })
                .collect();
            let st = Stroke {
                tool: Tool::Qalam,
                color: self.ink,
                size: df * 0.5,
                opacity: 1.0,
                pts,
                pen: false,
                angle: self.qalam_angle,
                nib_h: df * 0.08,
                fx: f,
                relief: Relief::default(),
                shape: Shape::default(),
            };
            stroke::render(&mut pm.as_mut(), &st, Transform::identity(), 1.0, Some(&mask), &mut self.grain, (0.0, 0.0));
            imgs.push(pm);
        }
        self.fx_previews = Some((key.0, key.1, key.2, imgs));
    }

    /// Sets the Arabic pen up as preset i: nib, ink effect, 3D, shape, colour, opacity.
    pub fn apply_preset(&mut self, i: usize) {
        let Some(pr) = PRESETS.get(i) else { return };
        let q = Tool::Qalam.index();
        self.sets[q].size = pr.nib_w;
        self.sets[q].opacity = pr.opacity;
        self.qalam_nib_h = pr.nib_h;
        self.qalam_angle = pr.angle;
        self.qalam_fx = pr.fx;
        self.qalam_relief = pr.relief;
        // rotation stays as the writer set it (presets never turn it on)
        self.qalam_shape = Shape { twist: self.qalam_shape.twist, ..pr.shape };
        self.set_ink(pr.ink, pr.ink_name);
        self.last_preset = i;
        self.status = format!("Preset: {}.", pr.name);
        self.dirty = true;
        self.save_settings();
    }

    /// The preset the Arabic pen is set up as now, if it still matches one.
    fn current_preset(&self) -> Option<usize> {
        let q = Tool::Qalam.index();
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        PRESETS.iter().position(|pr| {
            near(self.sets[q].size, pr.nib_w)
                && self.sets[q].opacity == pr.opacity
                && near(self.qalam_nib_h, pr.nib_h)
                && near(self.qalam_angle, pr.angle)
                && self.qalam_fx == pr.fx
                && self.qalam_relief == pr.relief
                && Shape { twist: 0.0, ..self.qalam_shape } == Shape { twist: 0.0, ..pr.shape }
                && self.ink == pr.ink
        })
    }

    /// Previews of every preset for the ring round the knob: each draws a short
    /// stroke in its own nib, ink, colour and 3D.
    fn ensure_preset_previews(&mut self, radius: f32) {
        let s = self.scale;
        let paper = self.doc.paper.rgb();
        if self.preset_previews.as_ref().is_some_and(|(sr, pp, _)| *sr == s * radius && *pp == paper) {
            return;
        }
        let d = (radius * 2.0 * s).ceil().max(8.0) as u32;
        let df = d as f32;
        let mut imgs = Vec::with_capacity(PRESETS.len());
        for pr in PRESETS.iter() {
            let Some(mut pm) = Pixmap::new(d, d) else { continue };
            let Some(mut mask) = Mask::new(d, d) else { continue };
            if let Some(c) = PathBuilder::from_circle(df / 2.0, df / 2.0, df / 2.0 - 0.5) {
                mask.fill_path(&c, FillRule::Winding, true, Transform::identity());
                pm.fill_path(&c, &solid(color(paper, 1.0)), FillRule::Winding, Transform::identity(), None);
            }
            // a curving stroke across the disc, scaled so the nib's proportions read
            let pts: Vec<[f32; 3]> = (0..=48)
                .map(|i| {
                    let t = i as f32 / 48.0;
                    [df * (0.86 - 0.7 * t), df * (0.3 + 0.42 * t + 0.12 * (t * std::f32::consts::PI * 1.5).sin()), 0.6]
                })
                .collect();
            let k = df * 0.42 / pr.nib_w.max(18.0);
            let st = Stroke {
                tool: Tool::Qalam,
                color: pr.ink,
                size: pr.nib_w * k,
                opacity: pr.opacity as f32 / 100.0,
                pts,
                pen: false,
                angle: pr.angle,
                nib_h: pr.nib_h * k,
                fx: pr.fx,
                relief: pr.relief,
                shape: Shape { splatter: pr.shape.splatter * 0.6, ..pr.shape },
            };
            stroke::render(&mut pm.as_mut(), &st, Transform::identity(), 1.0, Some(&mask), &mut self.grain, (0.0, 0.0));
            imgs.push(pm);
        }
        self.preset_previews = Some((s * radius, paper, imgs));
    }

    /// Sets one of the 3D settings (5 bump, 6 light, 7 shadow) from a percentage.
    fn set_relief_pct(&mut self, k: u8, v: f32) {
        let f = v / 100.0;
        match k {
            5 => self.qalam_relief.bump = f,
            6 => self.qalam_relief.light = f,
            _ => self.qalam_relief.shadow = f,
        }
        self.dirty = true;
    }

    pub fn knob_to_zoom(&mut self) {
        if self.knob_mode != KnobMode::Zoom {
            self.knob_mode = KnobMode::Zoom;
            self.save_settings();
            self.dirty = true;
        }
    }

    fn left_knob_mode(&self, which: LeftKnob) -> KnobMode {
        match which {
            LeftKnob::NibW => KnobMode::NibWidth,
            LeftKnob::NibH => KnobMode::NibHeight,
            LeftKnob::Angle => KnobMode::Angle,
            LeftKnob::Opacity => KnobMode::Opacity,
            LeftKnob::Size => KnobMode::Size,
            LeftKnob::Colour => KnobMode::Colour,
            LeftKnob::Zoom => self.knob_mode,
        }
    }

    /// The setting's value as a left knob sees it (a smooth number while turning).
    fn left_knob_value(&self, which: LeftKnob) -> f32 {
        match self.left_knob_mode(which) {
            KnobMode::Zoom => self.zoom,
            KnobMode::Angle => self.qalam_angle,
            KnobMode::NibWidth => self.sets[Tool::Qalam.index()].size,
            KnobMode::NibHeight => self.qalam_nib_h,
            KnobMode::Effect => self.value_of(4),
            KnobMode::Preset => self.value_of(8),
            KnobMode::Rotate => self.value_of(9),
            KnobMode::EndTaper => self.value_of(10),
            KnobMode::Rows => self.rows,
            KnobMode::Bump => self.value_of(5),
            KnobMode::Light => self.value_of(6),
            KnobMode::Shadow => self.value_of(7),
            KnobMode::Size => self.sets[self.tool_idx].size,
            KnobMode::Opacity => self.sets[self.tool_idx].opacity as f32,
            KnobMode::PicOpacity => self.value_of(2),
            KnobMode::Colour => self.chips.iter().position(|c| c.1 == self.ink).unwrap_or(0) as f32,
        }
    }

    fn knob_value(&self) -> f32 {
        self.left_knob_value(LeftKnob::Zoom)
    }

    /// Where a left knob's dot points for its current setting (225° … 495°, like a volume knob).
    fn left_knob_angle(&self, which: LeftKnob) -> f32 {
        match self.left_knob_mode(which) {
            KnobMode::Zoom => Self::zoom_angle(self.zoom),
            KnobMode::Angle => Self::angle_angle(self.qalam_angle),
            KnobMode::NibWidth => Self::size_angle(self.sets[Tool::Qalam.index()].size),
            KnobMode::NibHeight => Self::nib_h_angle(self.qalam_nib_h),
            KnobMode::Effect => 225.0 + FX_STEP * self.value_of(4),
            KnobMode::Preset => 225.0 + PRESET_STEP * self.value_of(8),
            KnobMode::Rotate => 225.0 + 270.0 * (self.value_of(9) / 100.0).clamp(0.0, 1.0),
            KnobMode::EndTaper => 225.0 + 270.0 * (self.value_of(10) / 10.0).clamp(0.0, 1.0),
            KnobMode::Rows => 225.0 + 270.0 * (self.rows / ROWS_MAX).clamp(0.0, 1.0),
            KnobMode::Bump => 225.0 + 270.0 * (self.value_of(5) / 150.0).clamp(0.0, 1.0),
            KnobMode::Light => 225.0 + 270.0 * (self.value_of(6) / 100.0).clamp(0.0, 1.0),
            KnobMode::Shadow => 225.0 + 270.0 * (self.value_of(7) / 100.0).clamp(0.0, 1.0),
            KnobMode::Size => Self::size_angle(self.sets[self.tool_idx].size),
            KnobMode::Opacity => Self::pct_angle(self.sets[self.tool_idx].opacity as f32),
            KnobMode::PicOpacity => Self::pct_angle(self.value_of(2)),
            KnobMode::Colour => 225.0 + RING_STEP * self.left_knob_value(which),
        }
    }

    fn angle_angle(v: f32) -> f32 {
        225.0 + 270.0 * (v / 180.0).clamp(0.0, 1.0)
    }

    /// Nib height scale: 0.2 … 12 px over 270°, evenly per doubling.
    fn nib_h_angle(v: f32) -> f32 {
        225.0 + 270.0 * ((v / 0.2).ln() / 60f32.ln()).clamp(0.0, 1.0)
    }

    fn size_angle(v: f32) -> f32 {
        225.0 + 270.0 * ((v / 0.5).ln() / 96f32.ln()).clamp(0.0, 1.0)
    }

    fn pct_angle(v: f32) -> f32 {
        225.0 + 270.0 * ((v - 5.0) / 95.0).clamp(0.0, 1.0)
    }

    /// Turning one of the left knobs by `d` degrees; `val` is the smooth value carried by the drag.
    fn left_knob_turn(&mut self, which: LeftKnob, d: f32, val: f32) -> f32 {
        match self.left_knob_mode(which) {
            KnobMode::Zoom => {
                self.zoom_centre((ZMAX / ZMIN).powf(d / 270.0));
                val
            }
            KnobMode::Angle => {
                let v = (val + d * 180.0 / 270.0).clamp(0.0, 180.0);
                self.qalam_angle = v.round();
                self.dirty = true;
                v
            }
            KnobMode::Effect => {
                let n = InkFx::ALL.len() as f32;
                let v = (val + d / FX_STEP).clamp(-0.4, n - 0.6);
                self.qalam_fx = InkFx::ALL[(v.round().max(0.0) as usize).min(InkFx::ALL.len() - 1)];
                self.dirty = true;
                v
            }
            KnobMode::Preset => {
                let n = PRESETS.len() as f32;
                let v = (val + d / PRESET_STEP).clamp(-0.4, n - 0.6);
                let i = (v.round().max(0.0) as usize).min(PRESETS.len() - 1);
                if Some(i) != self.current_preset() {
                    self.apply_preset(i);
                }
                v
            }
            KnobMode::Rows => {
                let v = (val + d * ROWS_MAX / 270.0).clamp(0.0, ROWS_MAX);
                self.rows = v.round();
                self.dirty = true;
                v
            }
            KnobMode::EndTaper => {
                let v = (val + d * 10.0 / 270.0).clamp(0.0, 10.0);
                self.qalam_shape.taper_out = (v * 2.0).round() / 2.0;
                self.dirty = true;
                v
            }
            KnobMode::Rotate => {
                let v = (val + d * 100.0 / 270.0).clamp(0.0, 100.0);
                self.qalam_shape.twist = v.round() / 100.0;
                self.dirty = true;
                v
            }
            KnobMode::Bump | KnobMode::Light | KnobMode::Shadow => {
                let (k, max) = match self.left_knob_mode(which) {
                    KnobMode::Bump => (5u8, 150.0),
                    KnobMode::Light => (6, 100.0),
                    _ => (7, 100.0),
                };
                let v = (val + d * max / 270.0).clamp(0.0, max);
                self.set_relief_pct(k, v.round());
                v
            }
            KnobMode::NibWidth => {
                let v = (val * 96f32.powf(d / 270.0)).clamp(0.5, 48.0);
                let i = Tool::Qalam.index();
                self.sets[i].size = if v < 10.0 { (v * 2.0).round() / 2.0 } else { v.round() };
                self.dirty = true;
                v
            }
            KnobMode::NibHeight => {
                let v = (val * 60f32.powf(d / 270.0)).clamp(0.2, 12.0);
                self.qalam_nib_h = (v * 10.0).round() / 10.0;
                self.dirty = true;
                v
            }
            KnobMode::Size => {
                let v = (val * 96f32.powf(d / 270.0)).clamp(0.5, 48.0);
                let i = self.tool_idx;
                self.sets[i].size = if v < 10.0 { (v * 2.0).round() / 2.0 } else { v.round() };
                self.dirty = true;
                v
            }
            KnobMode::Opacity => {
                let v = (val + d * 95.0 / 270.0).clamp(5.0, 100.0);
                let i = self.tool_idx;
                self.sets[i].opacity = v.round() as u32;
                self.dirty = true;
                v
            }
            KnobMode::PicOpacity => {
                let v = (val + d * 90.0 / 270.0).clamp(10.0, 100.0);
                self.set_pic_opacity(v.round());
                v
            }
            KnobMode::Colour => {
                let n = self.chips.len().min(RING_N);
                if n == 0 {
                    return val;
                }
                let v = (val + d / RING_STEP).clamp(-0.4, n as f32 - 0.6);
                let i = (v.round() as usize).min(n - 1);
                if self.chips[i].1 != self.ink {
                    let (name, c) = self.chips[i].clone();
                    self.set_ink(c, &name);
                }
                v
            }
        }
    }

    // ------------------------------------------------------------------ tools and ink

    /// Picks tool `i`; the knob turns there with a small detent overshoot.
    pub fn select(&mut self, i: usize) {
        let i = i.min(11);
        self.tool_idx = i;
        let t = Tool::ALL[i];
        if t.draws() {
            self.last_draw = i;
        }
        self.anim = Some((self.knob_ang, BASE + STEP * i as f32, Instant::now()));
        if self.test {
            self.finish_anims();
        }
        self.export_mode = false;
        self.placing = None;
        self.knob_mode = if t == Tool::Colour { KnobMode::Colour } else { KnobMode::Zoom };
        if t == Tool::Colour {
            self.refresh_chips();
        }
        if t != Tool::Lasso {
            self.clear_sel();
        }
        self.dirty = true;
        self.save_settings();
    }

    pub fn step(&mut self, d: i32) {
        let i = (self.tool_idx as i32 + d).clamp(0, 11) as usize;
        self.select(i);
    }

    pub fn finish_anims(&mut self) {
        if let Some((_, to, _)) = self.anim.take() {
            self.knob_ang = to;
        }
        self.pulse = None;
    }

    /// Moves animations on; returns true while something is still moving.
    pub fn tick(&mut self) -> bool {
        let mut busy = false;
        if let Some((from, to, t0)) = self.anim {
            let k = (t0.elapsed().as_secs_f32() / 0.26).min(1.0);
            let c1 = 1.25;
            let c3 = c1 + 1.0;
            let e = 1.0 + c3 * (k - 1.0).powi(3) + c1 * (k - 1.0).powi(2);
            self.knob_ang = from + (to - from) * e;
            if k >= 1.0 {
                self.anim = None;
                self.knob_ang = to;
            } else {
                busy = true;
            }
            self.dirty = true;
        }
        if let Some(t0) = self.pulse {
            if t0.elapsed().as_secs_f32() > 0.6 {
                self.pulse = None;
            } else {
                busy = true;
            }
            self.dirty = true;
        }
        busy
    }

    pub fn set_ink(&mut self, rgb: u32, name: &str) {
        self.ink = rgb & 0xffffff;
        self.ink_name = name.to_string();
        // remembered for the colour ring (not reordered while the ring is in use)
        self.recent.retain(|r| r.1 != self.ink);
        self.recent.insert(0, (self.ink_name.clone(), self.ink));
        self.recent.truncate(4);
        self.dirty = true;
        self.save_settings();
    }

    pub fn set_query(&mut self, q: &str) {
        self.query = q.to_string();
        self.refresh_chips();
        self.dirty = true;
    }

    /// The colours floating round the left knob: what the search finds, or with no
    /// search the ink in use, recent inks and the main colours.
    fn refresh_chips(&mut self) {
        let mut v: Vec<(String, u32)> = if self.query.trim().is_empty() {
            let mut v = vec![(self.ink_name.clone(), self.ink)];
            v.extend(self.recent.iter().cloned());
            v.extend(colours::MAIN.iter().map(|(n, h)| (n.to_string(), *h)));
            v
        } else {
            colours::suggestions(&self.query)
        };
        let mut seen = std::collections::HashSet::new();
        v.retain(|c| seen.insert(c.1));
        v.truncate(RING_N);
        self.chips = v;
    }

    fn value_of(&self, k: u8) -> f32 {
        match k {
            3 => return 0.0,
            4 => return InkFx::ALL.iter().position(|f| *f == self.qalam_fx).unwrap_or(0) as f32,
            8 => return self.current_preset().unwrap_or(self.last_preset) as f32,
            9 => return (self.qalam_shape.twist * 100.0).round(),
            10 => return self.qalam_shape.taper_out,
            11 => return self.rows,
            5 => return (self.qalam_relief.bump * 100.0).round(),
            6 => return (self.qalam_relief.light * 100.0).round(),
            7 => return (self.qalam_relief.shadow * 100.0).round(),
            _ => {}
        }
        if k == 2 {
            return self.placing.and_then(|id| self.doc.picture(id)).map_or(100.0, |p| (p.opacity * 100.0).round());
        }
        let s = self.sets[self.tool_idx];
        if k == 0 {
            s.size
        } else {
            s.opacity as f32
        }
    }

    /// One step with the − / + buttons, a click on the value or the scroll wheel.
    pub fn adjust(&mut self, k: u8, d: i32) {
        if k == 11 {
            // off → a comfortable 40 px; then in steps of 5 px
            self.rows = if self.rows <= 0.0 && d > 0 { 40.0 } else { ((self.rows / 5.0).round() * 5.0 + 5.0 * d as f32).clamp(0.0, ROWS_MAX) };
            self.dirty = true;
            self.save_settings();
            return;
        }
        if k == 10 {
            self.qalam_shape.taper_out = (self.qalam_shape.taper_out + 0.5 * d as f32).clamp(0.0, 10.0);
            self.dirty = true;
            self.save_settings();
            return;
        }
        if k == 9 {
            let v = self.value_of(9) as i32;
            let next = if d > 0 { (v / 10 + 1) * 10 } else { (v - 1).max(0) / 10 * 10 };
            self.qalam_shape.twist = next.clamp(0, 100) as f32 / 100.0;
            self.dirty = true;
            self.save_settings();
            return;
        }
        if k == 8 {
            let n = PRESETS.len() as i32;
            self.apply_preset((self.value_of(8) as i32 + d).clamp(0, n - 1) as usize);
            return;
        }
        if k == 4 {
            let n = InkFx::ALL.len() as i32;
            let i = (self.value_of(4) as i32 + d).clamp(0, n - 1) as usize;
            self.qalam_fx = InkFx::ALL[i];
            self.dirty = true;
            self.save_settings();
            return;
        }
        if (5..=7).contains(&k) {
            let max = if k == 5 { 150 } else { 100 };
            let v = self.value_of(k) as i32;
            let next = if d > 0 { (v / 10 + 1) * 10 } else { (v - 1).max(0) / 10 * 10 };
            self.set_relief_pct(k, next.clamp(0, max) as f32);
            self.save_settings();
            return;
        }
        if k == 3 {
            let n = self.chips.len();
            if n > 0 {
                let i = self.chips.iter().position(|c| c.1 == self.ink).map_or(0, |i| (i as i32 + d).clamp(0, n as i32 - 1) as usize);
                let (name, c) = self.chips[i].clone();
                self.set_ink(c, &name);
            }
            return;
        }
        if k == 2 {
            let v = self.value_of(2) as u32;
            let next = if d > 0 { (v / 10 + 1) * 10 } else { v.saturating_sub(1) / 10 * 10 };
            self.set_pic_opacity(next.clamp(10, 100) as f32);
            return;
        }
        let i = self.tool_idx;
        {
            let s = &mut self.sets[i];
            if k == 0 {
                s.size = if d > 0 {
                    SIZES.iter().copied().find(|v| *v > s.size + 1e-3).unwrap_or(48.0)
                } else {
                    SIZES.iter().rev().copied().find(|v| *v < s.size - 1e-3).unwrap_or(0.5)
                };
            } else {
                let next = if d > 0 { (s.opacity / 10 + 1) * 10 } else { (s.opacity.saturating_sub(1)) / 10 * 10 };
                s.opacity = next.clamp(5, 100);
            }
        }
        self.dirty = true;
        self.save_settings();
    }

    /// Sliding on a value: about 1 px of size per 8 points, 1 % of opacity per 3 points.
    fn scrub(&mut self, k: u8, v0: f32, dx: f32) {
        if k == 3 {
            return;
        }
        if k == 11 {
            self.rows = (v0 + dx / 2.0).round().clamp(0.0, ROWS_MAX);
            self.dirty = true;
            return;
        }
        if k == 10 {
            self.qalam_shape.taper_out = ((v0 + dx / 18.0) * 2.0).round().clamp(0.0, 20.0) / 2.0;
            self.dirty = true;
            return;
        }
        if k == 9 {
            self.qalam_shape.twist = (v0 + dx / 3.0).round().clamp(0.0, 100.0) / 100.0;
            self.dirty = true;
            return;
        }
        if k == 8 {
            let i = (v0 + dx / 28.0).round().clamp(0.0, PRESETS.len() as f32 - 1.0) as usize;
            if Some(i) != self.current_preset() {
                self.apply_preset(i);
            }
            return;
        }
        if k == 4 {
            let n = InkFx::ALL.len() as f32;
            self.qalam_fx = InkFx::ALL[(v0 + dx / 28.0).round().clamp(0.0, n - 1.0) as usize];
            self.dirty = true;
            return;
        }
        if (5..=7).contains(&k) {
            let max = if k == 5 { 150.0 } else { 100.0 };
            self.set_relief_pct(k, (v0 + dx / 3.0).round().clamp(0.0, max));
            return;
        }
        if k == 2 {
            self.set_pic_opacity((v0 + dx / 3.0).round().clamp(10.0, 100.0));
            return;
        }
        let i = self.tool_idx;
        let s = &mut self.sets[i];
        if k == 0 {
            let v = (v0 * 1.012f32.powf(dx) + dx * 0.02).clamp(0.5, 48.0);
            s.size = if v < 10.0 { (v * 2.0).round() / 2.0 } else { v.round() };
        } else {
            s.opacity = (v0 + dx / 3.0).round().clamp(5.0, 100.0) as u32;
        }
        self.dirty = true;
    }

    // ------------------------------------------------------------------ hits and clicks

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        for &(cx, cy, r, h) in &self.circles {
            if (x - cx).powi(2) + (y - cy).powi(2) <= r * r {
                return Some(h);
            }
        }
        for &(hx, hy, hw, hh, h) in self.hits.iter().rev() {
            if x >= hx && x <= hx + hw && y >= hy && y <= hy + hh {
                return Some(h);
            }
        }
        None
    }

    pub fn click(&mut self, h: Hit) {
        match h {
            Hit::Look(l) => {
                self.look = l;
                self.save_settings();
            }
            Hit::Undo => self.undo(),
            Hit::Redo => self.redo(),
            Hit::NewSheet => {
                if !self.doc.strokes.is_empty() || !self.doc.pictures.is_empty() {
                    self.doc.set_all(vec![], vec![]);
                    self.placing = None;
                    self.clear_sel();
                    self.after_change();
                    self.status = format!("Sheet cleared. {} brings it back.", key("⌘Z", "Ctrl+Z"));
                }
            }
            Hit::Export => self.export_mode = !self.export_mode,
            Hit::Paper(i) => {
                self.doc.paper = Paper::ALL[i.min(3)];
                self.after_change();
            }
            Hit::Size(sz) => {
                if self.doc.size != sz {
                    self.doc.size = sz;
                    self.fit();
                    self.after_change();
                }
            }
            Hit::Portrait(p) => {
                if self.doc.portrait != p {
                    self.doc.portrait = p;
                    self.fit();
                    self.after_change();
                }
            }
            Hit::Sat(i) => self.select(i),
            Hit::Value(_) => {}
            Hit::Chip(i) => {
                if let Some((n, c)) = self.chips.get(i).cloned() {
                    self.set_ink(c, &n);
                }
            }
            Hit::PresetChip(i) => self.apply_preset(i),
            Hit::FxChip(i) => {
                if let Some(f) = InkFx::ALL.get(i) {
                    self.qalam_fx = *f;
                    self.status = format!("Ink: {}.", f.name());
                    self.save_settings();
                }
            }
            Hit::Field => {}
            Hit::Fmt(i) => {
                self.fmt = i.min(2);
                self.save_settings();
            }
            Hit::Dpi(d) => {
                self.dpi = d;
                self.save_settings();
            }
            Hit::Save => {
                self.save_now();
            }
            Hit::Folder => self.request = Some(Request::PickFolder),
            Hit::DlgSave => {
                if self.save_now() {
                    self.flush_save();
                    self.quit_now = true;
                }
            }
            Hit::DlgDiscard => {
                self.flush_save();
                self.quit_now = true;
            }
            Hit::DlgCancel => self.closing = false,
            Hit::Paste => self.request = Some(Request::Paste),
            Hit::PicDone => {
                self.placing = None;
                self.status = "Picture placed. Draw on it; the eraser only removes ink.".into();
            }
            Hit::Page(i) => self.go_page(i),
            Hit::NewPaper => self.new_paper(),
            Hit::Pin => {
                self.pinned = !self.pinned;
                self.status = if self.pinned {
                    "Paper pinned: the hand and fingers no longer slide it; pinch still zooms.".into()
                } else {
                    "Paper unpinned: one finger moves it again.".into()
                };
                self.save_settings();
            }
            Hit::PicRemove => {
                if let Some(id) = self.placing.take() {
                    let pics = self.doc.pictures.iter().filter(|p| p.id != id).cloned().collect();
                    let strokes = self.doc.strokes.clone();
                    self.doc.set_all(strokes, pics);
                    self.status = "Picture removed. Undo brings it back.".into();
                    self.after_change();
                }
            }
            Hit::SmoothQalam => {
                if self.doc.smooth_last_stroke(|st| st.pts = stroke::fit_curves(&st.pts, stroke::qalam_fit_tol(st.size), stroke::qalam_steady_reach(st.size))) {
                    self.status = "Smoothed the Arabic pen stroke.".into();
                    self.after_change();
                }
            }
        }
        self.dirty = true;
    }

    // ------------------------------------------------------------------ sheet changes

    pub fn undo(&mut self) {
        if self.doc.undo() {
            self.clear_sel();
            self.forget_missing_picture();
            self.after_change();
        }
    }

    pub fn redo(&mut self) {
        if self.doc.redo() {
            self.clear_sel();
            self.forget_missing_picture();
            self.after_change();
        }
    }

    fn forget_missing_picture(&mut self) {
        if let Some(id) = self.placing {
            if self.doc.picture(id).is_none() {
                self.placing = None;
            }
        }
    }

    fn after_change(&mut self) {
        self.dirty = true;
        self.sheet_dirty = true;
        self.unsaved = true;
        if self.test {
            self.flush_save();
        }
    }

    fn clear_sel(&mut self) {
        if !self.sel.is_empty() || !self.sel_pics.is_empty() {
            self.sel.clear();
            self.sel_pics.clear();
            self.sel_ver += 1;
        }
    }

    fn delete_sel(&mut self) {
        if self.sel.is_empty() && self.sel_pics.is_empty() {
            return;
        }
        let n = self.sel.len() + self.sel_pics.len();
        let strokes = self.doc.strokes.iter().enumerate().filter(|(i, _)| !self.sel.contains(i)).map(|(_, s)| s.clone()).collect();
        let pics = self.doc.pictures.iter().filter(|p| !self.sel_pics.contains(&p.id)).cloned().collect();
        self.doc.set_all(strokes, pics);
        self.clear_sel();
        self.status = format!("Removed {} item{}. Undo brings {} back.", n, if n == 1 { "" } else { "s" }, if n == 1 { "it" } else { "them" });
        self.after_change();
    }

    fn cache_valid(&self) -> bool {
        match (&self.cache_key, &self.ink_cache) {
            (Some(k), Some(_)) => *k == self.cache_key_for(k.dw, k.dh),
            _ => false,
        }
    }

    fn commit(&mut self, st: Stroke) {
        // (the Qalam's light smoothing is part of how it is drawn, live and after,
        // so the stroke is kept exactly as recorded and nothing moves on lifting)
        let fast = self.cache_valid();
        if fast && st.tool != Tool::Eraser {
            let tf = self.tf();
            let unit = self.zoom * self.scale;
            if let Some(c) = self.ink_cache.as_mut() {
                stroke::render(&mut c.as_mut(), &st, tf, unit, self.mask.as_ref(), &mut self.grain, (0.0, 0.0));
            }
        }
        self.doc.push(st);
        if fast {
            let v = self.doc.version;
            if let Some(k) = self.cache_key.as_mut() {
                k.ver = v;
            }
        }
        self.after_change();
    }

    /// Paints the newest bit of an eraser stroke straight into the cached ink.
    fn erase_tail(&mut self) {
        let tail = match &self.live {
            Some(st) => {
                let n = st.pts.len();
                Stroke { pts: st.pts[n.saturating_sub(3)..].to_vec(), ..st.clone() }
            }
            None => return,
        };
        if !self.cache_valid() {
            return;
        }
        let tf = self.tf();
        let unit = self.zoom * self.scale;
        if let Some(c) = self.ink_cache.as_mut() {
            stroke::render(&mut c.as_mut(), &tail, tf, unit, self.mask.as_ref(), &mut self.grain, (0.0, 0.0));
        }
    }

    fn finish_lasso(&mut self) {
        let poly = std::mem::take(&mut self.lasso);
        if poly.len() < 3 {
            return;
        }
        self.sel = self
            .doc
            .strokes
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if s.tool == Tool::Eraser || s.pts.is_empty() {
                    return false;
                }
                let inside = s.pts.iter().filter(|p| point_in_poly(p[0], p[1], &poly)).count();
                inside > 0 && inside * 10 >= s.pts.len() * 6
            })
            .map(|(i, _)| i)
            .collect();
        self.sel_pics = self
            .doc
            .pictures
            .iter()
            .filter(|p| point_in_poly(p.x + p.w / 2.0, p.y + p.h / 2.0, &poly))
            .map(|p| p.id)
            .collect();
        self.sel_ver += 1;
        let n = self.sel.len();
        let np = self.sel_pics.len();
        self.status = match (n, np) {
            (0, 0) => "Nothing inside the lasso.".into(),
            (_, 0) => format!("{} stroke{} selected. Drag to move, Delete removes.", n, if n == 1 { "" } else { "s" }),
            (0, _) => format!("{} picture{} selected. Drag to move, Delete removes.", np, if np == 1 { "" } else { "s" }),
            _ => format!("{} stroke{} and {} picture{} selected. Drag to move, Delete removes.", n, if n == 1 { "" } else { "s" }, np, if np == 1 { "" } else { "s" }),
        };
    }

    fn move_offset(&self) -> (f32, f32) {
        if let Drag::Move { start } = self.drag {
            ((self.ptr.0 - start.0) / self.zoom, (self.ptr.1 - start.1) / self.zoom)
        } else {
            (0.0, 0.0)
        }
    }

    /// The selection's box on screen (logical points), following a move in progress.
    fn sel_box(&self) -> Option<(f32, f32, f32, f32)> {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &i in &self.sel {
            if let Some(st) = self.doc.strokes.get(i) {
                let (l, t, r, bt) = st.bounds();
                b = (b.0.min(l), b.1.min(t), b.2.max(r), b.3.max(bt));
            }
        }
        for id in &self.sel_pics {
            if let Some(p) = self.doc.picture(*id) {
                b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x + p.w), b.3.max(p.y + p.h));
            }
        }
        if b.0 > b.2 {
            return None;
        }
        let mv = self.move_offset();
        let z = self.zoom;
        Some((
            self.ox + (b.0 + mv.0) * z - 6.0,
            self.oy + (b.1 + mv.1) * z - 6.0,
            self.ox + (b.2 + mv.0) * z + 6.0,
            self.oy + (b.3 + mv.1) * z + 6.0,
        ))
    }

    fn in_sel_box(&self, x: f32, y: f32) -> bool {
        self.sel_box().is_some_and(|(l, t, r, b)| x >= l && x <= r && y >= t && y <= b)
    }

    // ------------------------------------------------------------------ pointer

    pub fn pen_down(&mut self, x: f32, y: f32, pressure: Option<f32>, eraser: bool) {
        self.note_pen();
        self.pen_pressure = pressure;
        self.pen_eraser = eraser;
        self.pointer_down_at(x, y);
    }

    pub fn pen_move(&mut self, x: f32, y: f32, pressure: Option<f32>) {
        self.note_pen();
        self.pen_pressure = pressure;
        self.pointer_move_at(x, y);
    }

    fn note_pen(&mut self) {
        self.pen_last = Some(Instant::now());
        // a hand that touched down just before the pen: take its move back and ignore it
        if !self.tch.pts.is_empty() && !matches!(self.tch.mode, TouchMode::Ui(_)) {
            if let Some((ox, oy, z)) = self.tch.view0.take() {
                self.ox = ox;
                self.oy = oy;
                self.zoom = z;
            }
            let ids: Vec<u64> = self.tch.pts.iter().map(|p| p.0).collect();
            self.tch.ignored.extend(ids);
            self.tch.pts.clear();
            self.tch.mode = TouchMode::None;
            self.tch.max = 0;
            self.dirty = true;
        }
        if !self.pen_seen {
            self.pen_seen = true;
            self.status = "Pen found: the pen draws, one finger or the mouse moves the sheet.".into();
            self.dirty = true;
        }
    }

    /// A finger or the mouse (not the pen) once a pen is in use: it moves the sheet.
    fn finger_pans(&self) -> bool {
        self.pen_seen && self.pen_pressure.is_none()
    }

    /// The pen is hovering near the screen (the tablet says so): counts as the pen in use.
    pub fn note_pen_near(&mut self) {
        self.pen_last = Some(Instant::now());
    }

    /// The pen is near the screen now or was a moment ago: a touch is the hand resting.
    pub fn pen_near(&self) -> bool {
        self.pen_last.is_some_and(|t| t.elapsed().as_secs_f32() < PALM_GRACE)
    }

    pub fn pen_up(&mut self) {
        self.pen_last = Some(Instant::now());
        self.pointer_up();
        self.pen_pressure = None;
        self.pen_eraser = false;
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.pen_pressure = None;
        self.pen_eraser = false;
        self.pointer_down_at(x, y);
    }

    fn pointer_down_at(&mut self, x: f32, y: f32) {
        self.ptr = (x, y);
        self.dirty = true;
        if self.closing {
            // only the Save window's buttons answer while it is open
            if let Some(h) = self.hit_at(x, y) {
                self.click(h);
            }
            return;
        }
        if let Some(h) = self.hit_at(x, y) {
            if let Hit::Value(k) = h {
                self.drag = Drag::Scrub { k, x0: x, y0: y, v0: self.value_of(k), moved: false };
            } else if h == Hit::SmoothQalam {
                self.smooth_orig = self.doc.strokes.last().map(|st| st.pts.clone());
                self.drag = Drag::SmoothSlide { x0: x, moved: false };
            } else {
                self.click(h);
            }
            return;
        }
        let (cx, cy) = self.knob_c();
        if dist(x, y, cx, cy) <= KR {
            self.anim = None;
            self.drag = Drag::Knob { c: (cx, cy), last: ang(x, y, cx, cy), total: 0.0 };
            return;
        }
        for which in LeftKnob::ALL {
            if let Some(((zx, zy), zr, _)) = self.left_knob_geom(which) {
                if dist(x, y, zx, zy) <= zr {
                    let val = self.left_knob_value(which);
                    self.drag = Drag::Zoom { which, c: (zx, zy), last: ang(x, y, zx, zy), total: 0.0, val };
                    return;
                }
            }
        }
        if y > TB && y < self.h - SH {
            if let Some(id) = self.placing {
                if let Some(p) = self.doc.picture(id).cloned() {
                    let rect = (p.x, p.y, p.w, p.h);
                    if let Some(corner) = self.handle_at(x, y, rect) {
                        self.drag = Drag::PicResize { id, corner, rect };
                        return;
                    }
                    if self.in_pic(x, y, rect) {
                        self.drag = Drag::PicMove { id, start: (x, y), rect };
                        return;
                    }
                }
                // a press anywhere else on the sheet finishes placing and goes on as usual
                self.placing = None;
            }
            // one finger on the grey area around the sheet moves the sheet
            if !self.on_sheet(x, y) && self.tool() != Tool::Lasso && !self.space {
                self.drag = Drag::Pan;
                return;
            }
            self.canvas_down(x, y);
        }
    }

    /// Right click (a two-finger tap on the trackpad): on a value it goes one step
    /// up; on the sheet it undoes the last change.
    pub fn pointer_down_right(&mut self, x: f32, y: f32) {
        self.ptr = (x, y);
        self.dirty = true;
        if self.closing {
            return;
        }
        match self.hit_at(x, y) {
            Some(Hit::Value(k)) => self.adjust(k, 1),
            Some(_) => {}
            None => {
                let (cx, cy) = self.knob_c();
                let on_knob = dist(x, y, cx, cy) <= KR;
                if y > TB && y < self.h - SH && !on_knob && matches!(self.drag, Drag::None) {
                    if self.doc.undo.is_empty() {
                        self.status = "Nothing to undo.".into();
                    } else {
                        self.undo();
                        self.status = format!("Undone (two-finger tap). {} brings it back.", key("⇧⌘Z", "Ctrl+Shift+Z"));
                    }
                }
            }
        }
    }

    fn on_sheet(&self, x: f32, y: f32) -> bool {
        let (sw, sh) = self.doc.wh();
        x >= self.ox && x <= self.ox + sw * self.zoom && y >= self.oy && y <= self.oy + sh * self.zoom
    }

    /// A picture's rectangle on screen (logical points).
    fn pic_screen(&self, r: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
        (self.ox + r.0 * self.zoom, self.oy + r.1 * self.zoom, r.2 * self.zoom, r.3 * self.zoom)
    }

    fn in_pic(&self, x: f32, y: f32, r: (f32, f32, f32, f32)) -> bool {
        let (l, t, w, h) = self.pic_screen(r);
        x >= l && x <= l + w && y >= t && y <= t + h
    }

    /// Which corner handle (0 top-left, 1 top-right, 2 bottom-right, 3 bottom-left) is under the pointer.
    fn handle_at(&self, x: f32, y: f32, r: (f32, f32, f32, f32)) -> Option<u8> {
        let (l, t, w, h) = self.pic_screen(r);
        let corners = [(l, t), (l + w, t), (l + w, t + h), (l, t + h)];
        corners.iter().position(|(cx, cy)| (x - cx).abs() <= 11.0 && (y - cy).abs() <= 11.0).map(|i| i as u8)
    }

    /// The placing picture's rectangle, following a move or resize in progress.
    fn placing_rect(&self) -> Option<(u64, (f32, f32, f32, f32))> {
        let id = self.placing?;
        if let Some((lid, r)) = self.pic_live {
            if lid == id {
                return Some((id, r));
            }
        }
        self.doc.picture(id).map(|p| (id, (p.x, p.y, p.w, p.h)))
    }

    fn set_pic_opacity(&mut self, pct: f32) {
        if let Some(p) = self.placing.and_then(|id| self.doc.picture(id)).map(|p| (**p).clone()) {
            self.doc.replace_picture(Picture { opacity: pct / 100.0, ..p }, false);
            self.sheet_dirty = true;
            self.dirty = true;
        }
    }

    fn canvas_down(&mut self, x: f32, y: f32) {
        let t = if self.space || self.finger_pans() {
            Tool::Hand
        } else if self.pen_eraser {
            // the eraser end of the pen
            Tool::Eraser
        } else {
            self.tool()
        };
        if t != Tool::Hand {
            // back to sketching: the left knob goes back to zoom
            self.knob_to_zoom();
        }
        match t {
            Tool::Hand => self.drag = Drag::Pan,
            Tool::Lasso => {
                if !self.sel.is_empty() && self.in_sel_box(x, y) {
                    self.drag = Drag::Move { start: (x, y) };
                } else {
                    self.clear_sel();
                    let p = self.to_sheet(x, y);
                    self.lasso = vec![[p.0, p.1]];
                    self.drag = Drag::Lasso;
                }
            }
            _ => {
                // Colour is not a drawing tool: drawing keeps using the last pen.
                let dt = if t.draws() { t } else { Tool::ALL[self.last_draw] };
                let s = self.sets[dt.index()];
                let p = self.to_sheet(x, y);
                let p0 = self.pen_pressure.map(|pr| pr.clamp(0.05, 1.0)).unwrap_or(0.6);
                let pen = self.pen_pressure.is_some();
                self.live = Some(Stroke { tool: dt, color: self.ink, size: s.size, opacity: s.opacity as f32 / 100.0, pts: vec![[p.0, p.1, p0]], pen, angle: self.qalam_angle, nib_h: self.qalam_nib_h, fx: self.qalam_fx, relief: self.qalam_relief, shape: self.qalam_shape });
                self.drag = Drag::Draw;
                if dt == Tool::Eraser {
                    self.erase_tail();
                }
            }
        }
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.pen_pressure = None;
        self.pointer_move_at(x, y);
    }

    fn pointer_move_at(&mut self, x: f32, y: f32) {
        let (px, py) = self.ptr;
        self.ptr = (x, y);
        match self.drag {
            Drag::Zoom { which, c, last, total, val } => {
                // Dragging up rotates clockwise (+), dragging down rotates counter-clockwise (-)
                let dy = py - y;
                let d = dy * 0.5;
                let v = self.left_knob_turn(which, d, val);
                self.drag = Drag::Zoom { which, c, last, total: total + dy.abs(), val: v };
            }
            Drag::Knob { c, last, total } => {
                // Dragging up rotates clockwise (+), dragging down rotates counter-clockwise (-)
                let dy = py - y;
                let d = dy * 0.8;
                self.drag = Drag::Knob { c, last, total: total + dy.abs() };
                self.knob_ang = (self.knob_ang + d).clamp(BASE - 14.0, BASE + STEP * 11.0 + 14.0);
                self.dirty = true;
            }
            Drag::Pan => {
                self.ox += x - px;
                self.oy += y - py;
                self.fitted = false;
                self.dirty = true;
            }
            Drag::Draw => self.add_point(x, y),
            Drag::Lasso => {
                let p = self.to_sheet(x, y);
                self.lasso.push([p.0, p.1]);
                self.dirty = true;
            }
            Drag::Move { .. } => self.dirty = true,
            Drag::PicMove { id, start, rect } => {
                let (dx, dy) = ((x - start.0) / self.zoom, (y - start.1) / self.zoom);
                self.pic_live = Some((id, (rect.0 + dx, rect.1 + dy, rect.2, rect.3)));
                self.dirty = true;
            }
            Drag::PicResize { id, corner, rect } => {
                // keep the picture's proportions; the opposite corner stays put
                let (l, t, w, h) = rect;
                let (sx, sy) = self.to_sheet(x, y);
                let aspect = w / h.max(0.01);
                let (ax, ay) = match corner {
                    0 => (l + w, t + h),
                    1 => (l, t + h),
                    2 => (l, t),
                    _ => (l + w, t),
                };
                let nw = ((sx - ax).abs()).max(((sy - ay).abs()) * aspect).max(20.0);
                let nh = nw / aspect;
                let nx = if sx < ax { ax - nw } else { ax };
                let ny = if sy < ay { ay - nh } else { ay };
                self.pic_live = Some((id, (nx, ny, nw, nh)));
                self.dirty = true;
            }
            Drag::SmoothSlide { x0, moved } => {
                let dx = x - x0;
                if moved || dx.abs() >= 3.0 {
                    if !moved {
                        // one undo step for the whole slide
                        self.doc.smooth_last_stroke(|_| {});
                    }
                    self.drag = Drag::SmoothSlide { x0, moved: true };
                    // the press starts at the usual strength; right is smoother, left gentler
                    let st = (SMOOTH_START + dx / 260.0).clamp(0.0, 1.0);
                    if let Some(orig) = self.smooth_orig.clone() {
                        self.doc.edit_last_stroke(|stroke| {
                            stroke.pts = if st < 0.01 {
                                orig.clone()
                            } else {
                                stroke::fit_curves(&orig, smooth_tol(stroke.size, st), stroke::qalam_steady_reach(stroke.size))
                            };
                        });
                        self.after_change();
                    }
                    self.smooth_strength = Some(st);
                    self.status = format!("Smoothness {} % · slide right for smoother, left for less", (st * 100.0).round() as i32);
                    self.dirty = true;
                }
            }
            Drag::Scrub { k, x0, y0, v0, moved } => {
                // like a knob: right or up is more, left or down is less
                let dx = (x - x0) - (y - y0);
                if moved || dx.abs() >= 3.0 {
                    self.drag = Drag::Scrub { k, x0, y0, v0, moved: true };
                    self.scrub(k, v0, dx);
                }
            }
            Drag::None => {
                let h = self.hit_at(x, y);
                if h != self.hover {
                    self.hover = h;
                    self.dirty = true;
                }
                if self.tool() == Tool::Qalam {
                    self.dirty = true;
                }
            }
        }
    }

    fn add_point(&mut self, x: f32, y: f32) {
        let shift = self.shift;
        let (sx, sy) = self.to_sheet(x, y);
        let zoom = self.zoom;
        let Some(st) = self.live.as_mut() else { return };
        match st.tool {
            Tool::Line | Tool::Shape => {
                let a = st.pts[0];
                let (mut ex, mut ey) = (sx, sy);
                if shift && st.tool == Tool::Line {
                    let (dx, dy) = (sx - a[0], sy - a[1]);
                    let l = (dx * dx + dy * dy).sqrt();
                    let q = std::f32::consts::PI / 12.0;
                    let an = (dy.atan2(dx) / q).round() * q;
                    ex = a[0] + l * an.cos();
                    ey = a[1] + l * an.sin();
                } else if shift {
                    let d = (sx - a[0]).abs().max((sy - a[1]).abs());
                    ex = a[0] + d * (sx - a[0]).signum();
                    ey = a[1] + d * (sy - a[1]).signum();
                }
                let p = [ex, ey, 0.6];
                if st.pts.len() > 1 {
                    st.pts[1] = p;
                } else {
                    st.pts.push(p);
                }
            }
            Tool::Qalam => {
                // a pull-string stabiliser, as calligraphy apps do: the nib follows the
                // pointer on the end of a short string (QALAM_STRING screen points), so
                // the hand's tremble never reaches the ink and turns stay crisp
                let last = *st.pts.last().unwrap_or(&[sx, sy, 0.6]);
                let (dx, dy) = (sx - last[0], sy - last[1]);
                let d = (dx * dx + dy * dy).sqrt();
                let l = QALAM_STRING / zoom.max(1e-3);
                if (d - l) * zoom < 0.5 {
                    self.dirty = true; // the + still moves on the end of the string
                    return;
                }
                let k = (d - l) / d;
                let p = match self.pen_pressure {
                    Some(pr) => last[2] * 0.45 + pr.clamp(0.05, 1.0) * 0.55,
                    None => 0.6,
                };
                st.pts.push([last[0] + dx * k, last[1] + dy * k, p]);
            }
            _ => {
                let last = *st.pts.last().unwrap_or(&[sx, sy, 0.6]);
                let dpx = ((sx - last[0]).powi(2) + (sy - last[1]).powi(2)).sqrt() * zoom;
                if dpx < 0.8 {
                    return;
                }
                let p = match self.pen_pressure {
                    Some(pr) => last[2] * 0.45 + pr.clamp(0.05, 1.0) * 0.55,
                    None => {
                        let target = (1.1 - dpx / 22.0).clamp(0.3, 1.0);
                        last[2] * 0.6 + target * 0.4
                    }
                };
                st.pts.push([sx, sy, p]);
            }
        }
        let eraser = st.tool == Tool::Eraser;
        if eraser {
            self.erase_tail();
        }
        self.dirty = true;
    }

    pub fn pointer_up(&mut self) {
        let drag = self.drag;
        self.drag = Drag::None;
        self.dirty = true;
        match drag {
            Drag::Zoom { which, total, .. } => {
                if total.abs() < 3.0 {
                    // a press without turning: on Zoom back to zoom or fit; on Size/Colour save
                    if which == LeftKnob::Zoom {
                        if self.knob_mode != KnobMode::Zoom {
                            self.knob_to_zoom();
                        } else {
                            self.fit();
                        }
                    }
                } else if self.left_knob_mode(which) != KnobMode::Zoom {
                    self.save_settings();
                }
            }
            Drag::Knob { total, .. } => {
                if total.abs() < 3.0 {
                    self.press_knob();
                }
                let n = self.near();
                self.select(n);
            }
            Drag::Draw => {
                if let Some(st) = self.live.take() {
                    let keep = match st.tool {
                        Tool::Line | Tool::Shape => st.pts.len() > 1 && dist(st.pts[0][0], st.pts[0][1], st.pts[1][0], st.pts[1][1]) * self.zoom > 2.0,
                        _ => true,
                    };
                    if keep {
                        self.commit(st);
                    }
                }
            }
            Drag::Lasso => self.finish_lasso(),
            Drag::Move { start } => {
                let (dx, dy) = ((self.ptr.0 - start.0) / self.zoom, (self.ptr.1 - start.1) / self.zoom);
                if dx.abs() + dy.abs() > 0.01 {
                    let new = self
                        .doc
                        .strokes
                        .iter()
                        .enumerate()
                        .map(|(i, s)| {
                            if self.sel.contains(&i) {
                                let mut c = (**s).clone();
                                for p in &mut c.pts {
                                    p[0] += dx;
                                    p[1] += dy;
                                }
                                Arc::new(c)
                            } else {
                                s.clone()
                            }
                        })
                        .collect();
                    let pics = self
                        .doc
                        .pictures
                        .iter()
                        .map(|p| if self.sel_pics.contains(&p.id) { Arc::new(p.with_rect(p.x + dx, p.y + dy, p.w, p.h)) } else { p.clone() })
                        .collect();
                    self.doc.set_all(new, pics);
                    self.sel_ver += 1;
                    self.after_change();
                }
            }
            Drag::PicMove { id, .. } | Drag::PicResize { id, .. } => {
                if let Some((lid, r)) = self.pic_live.take() {
                    if lid == id {
                        if let Some(p) = self.doc.picture(id).map(|p| (**p).clone()) {
                            self.doc.replace_picture(p.with_rect(r.0, r.1, r.2, r.3), true);
                            self.after_change();
                        }
                    }
                }
            }
            Drag::SmoothSlide { moved, .. } => {
                if !moved {
                    // a plain press: one smoothing step, as before
                    self.click(Hit::SmoothQalam);
                } else {
                    self.status = format!("Smoothed the Arabic pen stroke ({} %).", (self.smooth_strength.unwrap_or(SMOOTH_START) * 100.0).round() as i32);
                }
                self.smooth_orig = None;
                self.smooth_strength = None;
            }
            Drag::Scrub { k, moved, .. } => {
                if !moved {
                    // a press on a setting hands it to the left knob (press again: zoom)
                    self.arm(k);
                } else {
                    self.save_settings();
                }
            }
            Drag::Pan | Drag::None => {}
        }
    }

    fn press_knob(&mut self) {
        self.pulse = Some(Instant::now());
        if self.test {
            self.pulse = None;
        }
    }

    pub fn wheel(&mut self, dx: f32, dy: f32, pixels: bool) {
        let (x, y) = self.ptr;
        if let Some(which) = self.left_knob_near(x, y, 26.0) {
            self.wheel_acc += if pixels { dy } else { dy * 36.0 };
            if self.wheel_acc.abs() >= 24.0 {
                // the same way round as zooming in on the sheet: that roll turns knobs up
                let up = self.wheel_acc > 0.0;
                self.wheel_acc = 0.0;
                let d = if up { 1 } else { -1 };
                match which {
                    LeftKnob::Angle => {
                        self.qalam_angle = (self.qalam_angle + (d as f32) * 5.0).clamp(0.0, 180.0);
                        self.dirty = true;
                        self.save_settings();
                    }
                    LeftKnob::NibW | LeftKnob::NibH => {
                        let v = self.left_knob_value(which);
                        self.left_knob_turn(which, d as f32 * 7.5, v);
                        self.save_settings();
                    }
                    LeftKnob::Opacity => self.adjust(1, d),
                    LeftKnob::Size => self.adjust(0, d),
                    LeftKnob::Colour => self.adjust(3, d),
                    LeftKnob::Zoom => match self.armed_k() {
                        None => {
                            let f = self.wheel_zoom_factor(if up { 1.0 } else { -1.0 });
                            self.zoom_centre(f);
                        }
                        Some(k) => self.adjust(k, d),
                    },
                }
            }
            return;
        }
        let (cx, cy) = self.knob_c();
        if dist(x, y, cx, cy) <= RS + SR + 6.0 {
            self.wheel_acc += if pixels { dy } else { dy * 36.0 };
            if self.wheel_acc.abs() >= 36.0 {
                let d = if self.wheel_acc > 0.0 { 1 } else { -1 };
                self.wheel_acc = 0.0;
                self.step(d);
            }
            return;
        }
        if let Some(Hit::Value(k)) = self.hit_at(x, y) {
            self.wheel_acc += if pixels { dy } else { dy * 36.0 };
            if self.wheel_acc.abs() >= 24.0 {
                // the same way round as zooming in on the sheet and the big knobs
                let d = if self.wheel_acc > 0.0 { 1 } else { -1 };
                self.wheel_acc = 0.0;
                self.adjust(k, d);
            }
            return;
        }
        if y <= TB || y >= self.h - SH {
            return;
        }
        if pixels && !self.cmd && !self.zoom_key {
            self.ox += dx;
            self.oy += dy;
            self.fitted = false;
        } else {
            let f = if pixels { (dy * 0.01).exp() } else { self.wheel_zoom_factor(dy) };
            self.zoom_at(x, y, f);
            self.status = format!("Zoom {} %", (self.zoom * 100.0).round() as i32);
        }
        self.dirty = true;
    }

    /// How much to zoom for `notches` turns of the mouse wheel, accelerated: a slow
    /// notch zooms WHEEL_STEP, and the faster the wheel spins the more each notch
    /// zooms (up to about 4 ×), so a quick spin crosses the whole range in a moment
    /// and a slow one stays precise. Turning back the other way starts slow again.
    fn wheel_zoom_factor(&mut self, notches: f32) -> f32 {
        let now = Instant::now();
        let dir = notches.signum();
        let dt = self.wheel_t.map_or(1.0, |t| now.duration_since(t).as_secs_f32()).clamp(0.004, 1.0);
        self.wheel_t = Some(now);
        if dt > 0.35 || dir != self.wheel_dir {
            self.wheel_speed = 0.0;
        } else {
            let inst = notches.abs() / dt;
            self.wheel_speed = self.wheel_speed * 0.55 + inst * 0.45;
        }
        self.wheel_dir = dir;
        let boost = 1.0 + ((self.wheel_speed - 6.0) / 9.0).clamp(0.0, 3.0);
        WHEEL_STEP.powf(notches * boost).clamp(0.4, 2.5)
    }

    pub fn zoom_at(&mut self, x: f32, y: f32, f: f32) {
        let nz = (self.zoom * f).clamp(ZMIN, ZMAX);
        let k = nz / self.zoom;
        self.ox = x - (x - self.ox) * k;
        self.oy = y - (y - self.oy) * k;
        self.zoom = nz;
        self.fitted = false;
        self.dirty = true;
    }

    /// Two fingers pinching (trackpad, or a Wacom whose driver sends a pinch).
    pub fn pinch(&mut self, delta: f32) {
        let (x, y) = self.ptr;
        self.zoom_at(x, y, (1.0 + delta).clamp(0.5, 2.0));
        self.status = format!("Pinch zoom {} %", (self.zoom * 100.0).round() as i32);
    }

    fn zoom_centre(&mut self, f: f32) {
        let (ax, ay, aw, ah) = self.fit_area();
        self.zoom_at(ax + aw / 2.0, ay + ah / 2.0, f);
    }

    // ------------------------------------------------------------------ touch

    fn touch_on_ui(&self, x: f32, y: f32) -> bool {
        if self.closing || self.hit_at(x, y).is_some() || y <= TB || y >= self.h - SH {
            return true;
        }
        let (cx, cy) = self.knob_c();
        if dist(x, y, cx, cy) <= KR {
            return true;
        }
        for which in LeftKnob::ALL {
            if let Some(((zx, zy), zr, _)) = self.left_knob_geom(which) {
                if dist(x, y, zx, zy) <= zr {
                    return true;
                }
            }
        }
        if let Some((_, r)) = self.placing_rect() {
            if self.handle_at(x, y, r).is_some() || self.in_pic(x, y, r) {
                return true;
            }
        }
        false
    }

    pub fn touch(&mut self, id: u64, phase: TouchPhase, x: f32, y: f32) {
        self.dirty = true;
        // a touch taken for the resting hand stays ignored until it lifts
        if self.tch.ignored.contains(&id) {
            if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                self.tch.ignored.retain(|i| *i != id);
            }
            return;
        }
        // palm rejection: while the pen is near, a new touch is the hand, not a finger
        if phase == TouchPhase::Start && self.pen_near() {
            self.tch.ignored.push(id);
            return;
        }
        match phase {
            TouchPhase::Start => {
                if self.tch.pts.is_empty() {
                    self.tch.view0 = Some((self.ox, self.oy, self.zoom));
                }
                self.tch.pts.retain(|p| p.0 != id);
                self.tch.pts.push((id, x, y));
                if self.tch.pts.len() == 1 {
                    self.tch.t0 = Some(Instant::now());
                    self.tch.travel = 0.0;
                    self.tch.max = 1;
                    self.tch.was_ui = false;
                    if self.touch_on_ui(x, y) {
                        self.tch.mode = TouchMode::Ui(id);
                        self.tch.was_ui = true;
                        self.hover = None;
                        self.pointer_move(x, y);
                        self.pointer_down(x, y);
                    } else {
                        self.tch.mode = TouchMode::Pan;
                    }
                } else {
                    self.tch.max = self.tch.max.max(self.tch.pts.len());
                    if matches!(self.tch.mode, TouchMode::Pan | TouchMode::None) && self.tch.pts.len() == 2 {
                        let (a, b) = (self.tch.pts[0], self.tch.pts[1]);
                        let d0 = dist(a.1, a.2, b.1, b.2).max(1.0);
                        self.tch.mode = TouchMode::Pinch { d0, z0: self.zoom, m0: ((a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0), o0: (self.ox, self.oy) };
                    }
                }
            }
            TouchPhase::Move => {
                let Some(i) = self.tch.pts.iter().position(|p| p.0 == id) else { return };
                let (px, py) = (self.tch.pts[i].1, self.tch.pts[i].2);
                self.tch.pts[i] = (id, x, y);
                self.tch.travel += (x - px).abs() + (y - py).abs();
                match self.tch.mode {
                    TouchMode::Ui(uid) if uid == id => self.pointer_move(x, y),
                    TouchMode::Pan => {
                        if !self.pinned {
                            self.ox += x - px;
                            self.oy += y - py;
                            self.fitted = false;
                        }
                    }
                    TouchMode::Pinch { d0, z0, m0, o0 } if self.tch.pts.len() >= 2 => {
                        let (a, b) = (self.tch.pts[0], self.tch.pts[1]);
                        let d = dist(a.1, a.2, b.1, b.2).max(1.0);
                        let m = ((a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0);
                        let nz = (z0 * d / d0).clamp(ZMIN, ZMAX);
                        // the point of the sheet that was between the fingers stays between
                        // them; pinned, it stays where the pinch began (zoom only, no slide)
                        let (sx, sy) = ((m0.0 - o0.0) / z0, (m0.1 - o0.1) / z0);
                        let m = if self.pinned { m0 } else { m };
                        self.zoom = nz;
                        self.ox = m.0 - sx * nz;
                        self.oy = m.1 - sy * nz;
                        self.fitted = false;
                    }
                    _ => {}
                }
            }
            TouchPhase::End | TouchPhase::Cancel => {
                // the system took this touch for a palm: put the sheet back where it was
                if phase == TouchPhase::Cancel && !matches!(self.tch.mode, TouchMode::Ui(_)) {
                    if let Some((ox, oy, z)) = self.tch.view0 {
                        self.ox = ox;
                        self.oy = oy;
                        self.zoom = z;
                    }
                }
                self.tch.pts.retain(|p| p.0 != id);
                if let TouchMode::Ui(uid) = self.tch.mode {
                    if uid == id {
                        if phase == TouchPhase::End {
                            self.pointer_up();
                        } else {
                            self.drag = Drag::None;
                        }
                        self.tch.mode = TouchMode::None;
                    }
                }
                if self.tch.pts.is_empty() {
                    let quick = self.tch.t0.is_some_and(|t| t.elapsed().as_secs_f32() < 0.35);
                    let still = self.tch.travel < 14.0;
                    if phase == TouchPhase::End && quick && still && !self.tch.was_ui {
                        if self.tch.max == 2 {
                            if self.doc.undo.is_empty() {
                                self.status = "Nothing to undo.".into();
                            } else {
                                self.undo();
                                self.status = "Undone (two-finger tap).".into();
                            }
                        } else if self.tch.max == 1 && self.placing.is_some() {
                            self.click(Hit::PicDone);
                        }
                    }
                    self.tch.mode = TouchMode::None;
                    self.tch.max = 0;
                } else if matches!(self.tch.mode, TouchMode::Pinch { .. }) && self.tch.pts.len() == 1 {
                    // lifting one finger of a pinch carries on as a one-finger move
                    self.tch.mode = TouchMode::Pan;
                }
            }
        }
    }

    // ------------------------------------------------------------------ keys

    pub fn key(&mut self, k: Key, down: bool) {
        if k == Key::Space {
            if !self.colour_mode() {
                self.space = down;
                self.dirty = true;
            }
            return;
        }
        if !down {
            return;
        }
        if self.closing {
            match k {
                Key::Enter => self.click(Hit::DlgSave),
                Key::Escape => self.click(Hit::DlgCancel),
                _ => {}
            }
            self.dirty = true;
            return;
        }
        let colour = self.colour_mode();
        if self.placing.is_some() && !self.cmd {
            match k {
                Key::Delete | Key::Backspace => {
                    self.click(Hit::PicRemove);
                    return;
                }
                Key::Enter | Key::Escape => {
                    self.click(Hit::PicDone);
                    return;
                }
                _ => {}
            }
        }
        match k {
            Key::Char(c) if self.cmd => match c.to_ascii_lowercase() {
                'v' => self.request = Some(Request::Paste),
                'n' => self.new_paper(),
                'q' | 'w' => {
                    if self.begin_close() {
                        self.quit_now = true;
                    }
                }
                's' => {
                    self.save_now();
                }
                'z' if self.shift => self.redo(),
                'z' => self.undo(),
                'y' => self.redo(),
                '0' => self.fit(),
                '=' | '+' => self.zoom_centre(1.25),
                '-' => self.zoom_centre(0.8),
                'e' => self.export_mode = !self.export_mode,
                _ => {}
            },
            Key::Left | Key::Down => self.step(-1),
            Key::Right | Key::Up => self.step(1),
            Key::Backspace if self.cmd => self.click(Hit::NewSheet),
            Key::Backspace => {
                if colour {
                    self.query.pop();
                    self.refresh_chips();
                } else {
                    self.delete_sel();
                }
            }
            Key::Delete => self.delete_sel(),
            Key::Escape => {
                if self.export_mode {
                    self.export_mode = false;
                } else if self.knob_mode != KnobMode::Zoom && self.query.is_empty() {
                    self.knob_to_zoom();
                } else if colour {
                    self.query.clear();
                    self.refresh_chips();
                } else {
                    self.clear_sel();
                }
            }
            Key::Enter => {
                if colour {
                    if let Some((n, c)) = self.chips.first().cloned() {
                        self.set_ink(c, &n);
                    }
                } else if self.export_mode {
                    self.click(Hit::Save);
                }
            }
            Key::Char('[') if !colour => self.adjust(0, -1),
            Key::Char(']') if !colour => self.adjust(0, 1),
            // for trying the Arabic pen's inks and 3D until their controls are in
            // (E: next ink, Shift+E: previous; D: 3D on/off)
            Key::Char(c) if !colour && self.tool() == Tool::Qalam && c.eq_ignore_ascii_case(&'e') => {
                let n = InkFx::ALL.len();
                let i = InkFx::ALL.iter().position(|f| *f == self.qalam_fx).unwrap_or(0);
                let next = if self.shift || c == 'E' { (i + n - 1) % n } else { (i + 1) % n };
                self.qalam_fx = InkFx::ALL[next];
                self.status = format!("Ink: {} ({} of {}). E for the next, D for 3D.", self.qalam_fx.name(), next + 1, n);
            }
            Key::Char(c) if !colour && self.tool() == Tool::Qalam && c.eq_ignore_ascii_case(&'d') => {
                if self.qalam_relief.is_on() {
                    self.qalam_relief = Relief { light_from: self.qalam_relief.light_from, ..Relief::default() };
                    self.status = "3D off. D to turn it on.".into();
                } else {
                    self.qalam_relief = Relief { bump: 0.8, light: 0.9, shadow: 0.55, light_from: 135.0 };
                    self.status = "3D on: bump, light from the top left, shadow. D to turn it off.".into();
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// Typed text goes to the colour search while the Colour satellite is chosen.
    pub fn text(&mut self, t: &str) {
        if self.cmd || !self.colour_mode() {
            return;
        }
        for c in t.chars() {
            if !c.is_control() && self.query.chars().count() < 40 {
                self.query.push(c);
            }
        }
        self.refresh_chips();
        self.dirty = true;
    }

    /// The centre of the button for `h`, as last drawn (for test scripts).
    pub fn hit_centre(&self, h: Hit) -> Option<(f32, f32)> {
        self.hits.iter().find(|r| r.4 == h).map(|r| (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0))
    }

    /// Where the pointer is (window points).
    pub fn ptr_pos(&self) -> (f32, f32) {
        self.ptr
    }

    pub fn cursor(&self) -> Cursor {
        match self.drag {
            Drag::Knob { .. } | Drag::Zoom { .. } | Drag::Pan => return Cursor::Grabbing,
            Drag::Move { .. } | Drag::PicMove { .. } => return Cursor::Move,
            Drag::Draw if self.live.as_ref().is_some_and(|l| l.tool == Tool::Qalam) => return Cursor::Hidden,
            Drag::Draw | Drag::Lasso => return Cursor::Crosshair,
            Drag::Scrub { .. } | Drag::SmoothSlide { .. } => return Cursor::Scrub,
            Drag::PicResize { corner, .. } => return if corner % 2 == 0 { Cursor::ResizeNwse } else { Cursor::ResizeNesw },
            Drag::None => {}
        }
        let (x, y) = self.ptr;
        if let Some(h) = self.hover {
            return match h {
                Hit::Field => Cursor::Text,
                Hit::Value(_) | Hit::SmoothQalam => Cursor::Scrub,
                _ => Cursor::Pointer,
            };
        }
        let (cx, cy) = self.knob_c();
        if dist(x, y, cx, cy) <= KR {
            return Cursor::Grab;
        }
        for which in LeftKnob::ALL {
            if let Some(((zx, zy), zr, _)) = self.left_knob_geom(which) {
                if dist(x, y, zx, zy) <= zr {
                    return Cursor::Grab;
                }
            }
        }
        if y > TB && y < self.h - SH {
            if let Some((_, r)) = self.placing_rect() {
                if let Some(c) = self.handle_at(x, y, r) {
                    return if c % 2 == 0 { Cursor::ResizeNwse } else { Cursor::ResizeNesw };
                }
                if self.in_pic(x, y, r) {
                    return Cursor::Move;
                }
            }
            let t = if self.space || self.finger_pans() { Tool::Hand } else { self.tool() };
            if !self.on_sheet(x, y) && t != Tool::Lasso {
                return Cursor::Grab;
            }
            return match t {
                Tool::Hand => Cursor::Grab,
                Tool::Lasso if !self.sel.is_empty() && self.in_sel_box(x, y) => Cursor::Move,
                Tool::Qalam => Cursor::Hidden,
                _ => Cursor::Crosshair,
            };
        }
        Cursor::Default
    }

    // ------------------------------------------------------------------ drawing the screen

    fn cache_key_for(&self, dw: u32, dh: u32) -> CacheKey {
        CacheKey {
            dw,
            dh,
            zoom: self.zoom,
            ox: self.ox,
            oy: self.oy,
            scale: self.scale,
            ver: self.doc.version,
            sel_ver: self.sel_ver,
            mv: self.move_offset(),
            wh: self.doc.wh(),
        }
    }

    /// The ink of all strokes, drawn once and reused until something changes.
    fn ensure_cache(&mut self, dw: u32, dh: u32) {
        let k = self.cache_key_for(dw, dh);
        if self.cache_key == Some(k) && self.ink_cache.is_some() {
            return;
        }
        let mut pm = match self.ink_cache.take() {
            Some(mut c) if c.width() == dw && c.height() == dh => {
                c.fill(Color::TRANSPARENT);
                c
            }
            _ => Pixmap::new(dw, dh).expect("ink cache"),
        };
        let (sw, sh) = self.doc.wh();
        let tf = self.tf();
        let mut mask = Mask::new(dw, dh).expect("mask");
        if let Some(r) = Rect::from_xywh(0.0, 0.0, sw, sh) {
            mask.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, true, tf);
        }
        let unit = self.zoom * self.scale;
        {
            let mut m = pm.as_mut();
            for (i, st) in self.doc.strokes.iter().enumerate() {
                let off = if self.sel.contains(&i) { k.mv } else { (0.0, 0.0) };
                stroke::render(&mut m, st, tf, unit, Some(&mask), &mut self.grain, off);
            }
        }
        self.ink_cache = Some(pm);
        self.mask = Some(mask);
        self.cache_key = Some(k);
    }

    fn pic_key_for(&self, dw: u32, dh: u32) -> PicKey {
        let mv = if self.sel_pics.is_empty() { (0.0, 0.0) } else { self.move_offset() };
        PicKey { dw, dh, zoom: self.zoom, ox: self.ox, oy: self.oy, scale: self.scale, ver: self.doc.pic_version, mv, live: self.pic_live, wh: self.doc.wh() }
    }

    /// Pictures, drawn under the ink and kept until something changes.
    fn ensure_pics(&mut self, dw: u32, dh: u32) {
        if self.doc.pictures.is_empty() {
            self.pic_cache = None;
            self.pic_key = None;
            return;
        }
        let k = self.pic_key_for(dw, dh);
        if self.pic_key == Some(k) && self.pic_cache.is_some() {
            return;
        }
        let mut pm = match self.pic_cache.take() {
            Some(mut c) if c.width() == dw && c.height() == dh => {
                c.fill(Color::TRANSPARENT);
                c
            }
            _ => Pixmap::new(dw, dh).expect("picture cache"),
        };
        let tf = self.tf();
        {
            let mut m = pm.as_mut();
            for p in &self.doc.pictures {
                let (mut x, mut y, mut w, mut h) = (p.x, p.y, p.w, p.h);
                if let Some((id, r)) = self.pic_live {
                    if id == p.id {
                        (x, y, w, h) = r;
                    }
                }
                if self.sel_pics.contains(&p.id) {
                    x += k.mv.0;
                    y += k.mv.1;
                }
                draw_picture(&mut m, p, (x, y, w, h), tf, self.mask.as_ref(), FilterQuality::Bilinear);
            }
        }
        self.pic_cache = Some(pm);
        self.pic_key = Some(k);
    }

    pub fn render(&mut self, pm: &mut PixmapMut) {
        let s = self.scale;
        let p = Pal::of(self.look);
        pm.fill(color(p.work, 1.0));
        let (dw, dh) = (pm.width(), pm.height());
        self.ensure_cache(dw, dh);

        // the sheet with a soft shadow
        let (sw, sh) = self.doc.wh();
        let (x0, y0, w0, h0) = (self.ox, self.oy, sw * self.zoom, sh * self.zoom);
        // only the rim of the shadow shows, so only the rim is drawn (the paper covers the rest)
        for (grow, a) in [(14.0, 0.25), (7.0, 0.35), (2.5, 0.6)] {
            fill_ring(pm, s, (x0 - grow / 2.0, y0 - grow / 2.0 + grow * 0.35, w0 + grow, h0 + grow, grow), (x0, y0, w0, h0), color(0, p.shadow * a));
        }
        fill_rect(pm, s, x0, y0, w0, h0, color(self.doc.paper.rgb(), 1.0));
        // light grey rows ruled across the paper, a writing guide (not exported)
        if self.rows > 0.0 {
            let paper = self.doc.paper.rgb();
            let lum = (((paper >> 16) & 255) as f32 * 0.3 + ((paper >> 8) & 255) as f32 * 0.59 + (paper & 255) as f32 * 0.11) / 255.0;
            let line_c = if lum > 0.5 { color(0x000000, 0.13) } else { color(0xffffff, 0.2) };
            let lw = (0.6 * self.zoom).max(1.0 / s);
            let step = self.rows * self.zoom;
            let mut yy = y0 + step;
            while yy < y0 + h0 - 0.5 {
                // on whole device pixels, so the lines stay crisp
                let py = ((yy - lw / 2.0) * s).round() / s;
                fill_rect(pm, s, x0, py, w0, lw, line_c);
                yy += step;
            }
        }
        // the sheet's area on the device: pictures and ink only exist inside it
        let sheet_px = ((x0 * s).floor() as i32, (y0 * s).floor() as i32, ((x0 + w0) * s).ceil() as i32, ((y0 + h0) * s).ceil() as i32);
        self.ensure_pics(dw, dh);
        if let Some(c) = &self.pic_cache {
            blend_over(pm, c, sheet_px);
        }
        if self.doc.page_count() > 1 {
            self.draw_badge(pm, self.doc.cur + 1, self.ox * s, self.oy * s, self.zoom * s);
        }
        if let Some(c) = &self.ink_cache {
            blend_over(pm, c, sheet_px);
        }
        if let Some(st) = &self.live {
            if st.tool != Tool::Eraser {
                let tf = self.tf();
                stroke::render(pm, st, tf, self.zoom * s, self.mask.as_ref(), &mut self.grain, (0.0, 0.0));
            }
        }

        // lasso and selection
        if self.lasso.len() > 1 {
            let mut pb = PathBuilder::new();
            for (i, q) in self.lasso.iter().enumerate() {
                let (x, y) = (self.ox + q[0] * self.zoom, self.oy + q[1] * self.zoom);
                if i == 0 {
                    pb.move_to(x, y);
                } else {
                    pb.line_to(x, y);
                }
            }
            if let Some(path) = pb.finish() {
                let st = SkStroke { width: 1.3, dash: StrokeDash::new(vec![5.0, 4.0], 0.0), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                pm.stroke_path(&path, &solid(color(SEL_BLUE, 1.0)), &st, Transform::from_scale(s, s), None);
            }
        }
        if let Some((l, t, r, b)) = self.sel_box() {
            dashed_rrect(pm, s, l, t, r - l, b - t, 6.0, color(SEL_BLUE, 1.0), 1.3);
        }
        // the picture being placed: a frame and four corner handles
        if let Some((_, r)) = self.placing_rect() {
            let (l, t, w, h) = self.pic_screen(r);
            dashed_rrect(pm, s, l, t, w, h, 1.0, color(SEL_BLUE, 1.0), 1.4);
            for (hx, hy) in [(l, t), (l + w, t), (l + w, t + h), (l, t + h)] {
                fill_rrect(pm, s, hx - 6.0, hy - 6.0, 12.0, 12.0, 3.0, color(0xffffff, 1.0));
                stroke_rrect(pm, s, hx - 5.4, hy - 5.4, 10.8, 10.8, 2.6, color(SEL_BLUE, 1.0), 1.4);
            }
        }

        // interface
        self.hits.clear();
        self.circles.clear();
        self.draw_qalam_smooth_btn(pm, &p);
        self.draw_top(pm, &p);
        self.draw_papers(pm, &p);
        self.draw_strip(pm, &p);
        self.draw_knob(pm, &p);
        self.draw_zoom_knob(pm, &p);
        self.draw_qalam_cursor(pm, &p);
        if self.closing {
            self.hits.clear();
            self.circles.clear();
            self.draw_close_dialog(pm, &p);
        }
        self.dirty = false;
    }

    fn label(&self, pm: &mut PixmapMut, p: &Pal, x: f32, base: f32, t: &str) -> f32 {
        self.fonts.draw(pm, t, x, base, 10.0, Weight::Bold, p.muted, 1.0, 0.14, self.scale)
    }

    fn seg_width(&self, items: &[(&str, Hit, bool)]) -> f32 {
        6.0 + items.iter().map(|(t, _, _)| self.fonts.measure(t, 12.0, Weight::Regular, 0.0) + 20.0).sum::<f32>() + (items.len() as f32 - 1.0) * 2.0
    }

    /// Segmented control on an inset track; the chosen part is filled.
    fn seg(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, y: f32, items: &[(&str, Hit, bool)]) -> f32 {
        let s = self.scale;
        let h = CTL_H;
        let w = self.seg_width(items);
        fill_rrect(pm, s, x, y, w, h, 10.0, color(p.inset, 1.0));
        let mut bx = x + 3.0;
        for (t, hit, on) in items {
            let tw = self.fonts.measure(t, 12.0, Weight::Regular, 0.0) + 20.0;
            if *on {
                fill_rrect(pm, s, bx, y + 3.0, tw, h - 6.0, 8.0, color(p.sel, 1.0));
            }
            self.fonts.draw(pm, t, bx + 10.0, y + h / 2.0 + 4.3, 12.0, Weight::Regular, if *on { p.sel_fg } else { p.text }, 1.0, 0.0, s);
            self.hits.push((bx, y, tw, h, *hit));
            bx += tw + 2.0;
        }
        w
    }

    /// "Clear sheet": icon and words, so it is easy to find.
    fn clear_btn(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, y: f32, w: f32, enabled: bool) {
        let s = self.scale;
        let h = CTL_H;
        let hov = self.hover == Some(Hit::NewSheet) && enabled;
        fill_rrect(pm, s, x, y, w, h, 11.0, color(p.panel, 1.0));
        stroke_rrect(pm, s, x + 0.6, y + 0.6, w - 1.2, h - 1.2, 10.5, color(if hov { p.sel } else { p.border }, 1.0), 1.2);
        let a = if enabled { 1.0 } else { 0.35 };
        icons::draw(pm, "newsheet", x + 18.0, y + h / 2.0, 18.0, p.text, a, s);
        self.fonts.draw(pm, "Clear sheet", x + 33.0, y + h / 2.0 + 4.4, 12.5, Weight::Regular, p.text, a, 0.0, s);
        if enabled {
            self.hits.push((x, y, w, h, Hit::NewSheet));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ibtn(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, y: f32, icon: &str, hit: Hit, pressed: bool, enabled: bool) {
        let s = self.scale;
        let h = CTL_H;
        let hov = self.hover == Some(hit) && enabled;
        fill_rrect(pm, s, x, y, h, h, 11.0, color(if pressed { p.sel } else { p.panel }, 1.0));
        let edge = if pressed || hov { p.sel } else { p.border };
        stroke_rrect(pm, s, x + 0.6, y + 0.6, h - 1.2, h - 1.2, 10.5, color(edge, 1.0), 1.2);
        icons::draw(pm, icon, x + h / 2.0, y + h / 2.0, 18.0, if pressed { p.sel_fg } else { p.text }, if enabled { 1.0 } else { 0.35 }, s);
        if enabled {
            self.hits.push((x, y, h, h, hit));
        }
    }

    /// Undo and redo as one pill with a hairline between them.
    fn undo_pair(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, y: f32) -> f32 {
        let s = self.scale;
        let h = CTL_H;
        let w = h * 2.0 + 2.0;
        fill_rrect(pm, s, x, y, w, h, 11.0, color(p.panel, 1.0));
        let hov = matches!(self.hover, Some(Hit::Undo) | Some(Hit::Redo));
        stroke_rrect(pm, s, x + 0.6, y + 0.6, w - 1.2, h - 1.2, 10.5, color(if hov { p.sel } else { p.border }, 1.0), 1.2);
        fill_rect(pm, s, x + h + 0.5, y + 8.0, 1.0, h - 16.0, color(p.border, 1.0));
        for (i, (icon, hit, on)) in [("undo", Hit::Undo, !self.doc.undo.is_empty()), ("redo", Hit::Redo, !self.doc.redo.is_empty())].into_iter().enumerate() {
            let bx = x + i as f32 * (h + 2.0);
            let hv = self.hover == Some(hit) && on;
            if hv {
                fill_rrect(pm, s, bx + 3.0, y + 3.0, h - 6.0, h - 6.0, 8.0, color(p.inset, 1.0));
            }
            icons::draw(pm, icon, bx + h / 2.0, y + h / 2.0, 18.0, p.text, if on { 1.0 } else { 0.35 }, s);
            if on {
                self.hits.push((bx, y, h, h, hit));
            }
        }
        w
    }

    /// The window's one grey card button, with an icon (here: Export).
    fn card_icon_btn(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, y: f32, icon: &str, t: &str, hit: Hit, pressed: bool) -> f32 {
        let s = self.scale;
        let h = CTL_H;
        let w = 38.0 + self.fonts.measure(t, 12.5, Weight::Bold, 0.0) + 16.0;
        if pressed {
            fill_rrect(pm, s, x, y, w, h, 12.0, color(p.card_b, 1.0));
        } else {
            grad_rrect(pm, s, x, y, w, h, 12.0, color(p.card_a, 1.0), color(p.card_b, 1.0));
        }
        if self.hover == Some(hit) {
            stroke_rrect(pm, s, x + 0.6, y + 0.6, w - 1.2, h - 1.2, 11.5, color(0xffffff, 0.5), 1.2);
        }
        icons::draw(pm, icon, x + 20.0, y + h / 2.0, 18.0, 0xffffff, 1.0, s);
        self.fonts.draw(pm, t, x + 36.0, y + h / 2.0 + 4.4, 12.5, Weight::Bold, 0xffffff, 1.0, 0.0, s);
        self.hits.push((x, y, w, h, hit));
        w
    }

    fn draw_top(&mut self, pm: &mut PixmapMut, p: &Pal) {
        let s = self.scale;
        let w = self.w;
        fill_rect(pm, s, 0.0, 0.0, w, TB, color(p.bar, 1.0));
        fill_rect(pm, s, 0.0, TB - 1.0, w, 1.0, color(p.border, 1.0));
        let cy = TB / 2.0;
        let y = cy - CTL_H / 2.0;
        let base = cy + 3.6;
        let mut x = 20.0;
        // the name in the headline face, its version in a small pill
        x += self.fonts.draw(pm, "Nour Sketch", x, cy + 6.0, 18.0, Weight::Head, p.text, 1.0, 0.0, s) + 10.0;
        let pw = self.fonts.measure("V1.0", 9.5, Weight::Bold, 0.14) + 14.0;
        fill_rrect(pm, s, x, cy - 9.0, pw, 18.0, 9.0, color(p.inset, 1.0));
        self.fonts.draw(pm, "V1.0", x + 7.0, cy + 3.4, 9.5, Weight::Bold, p.muted, 1.0, 0.14, s);
        x += pw + 28.0;

        x += self.label(pm, p, x, base, "SHEET") + 10.0;
        let a4 = self.doc.size == SheetSize::A4;
        x += self.seg(pm, p, x, y, &[("A4", Hit::Size(SheetSize::A4), a4), ("A3", Hit::Size(SheetSize::A3), !a4)]) + 8.0;
        let port = self.doc.portrait;
        x += self.seg(pm, p, x, y, &[("Landscape", Hit::Portrait(false), !port), ("Portrait", Hit::Portrait(true), port)]) + 24.0;
        x += self.label(pm, p, x, base, "PAPER") + 10.0;
        for (i, pa) in Paper::ALL.iter().enumerate() {
            let cx = x + 10.0;
            if self.doc.paper == *pa {
                stroke_circle(pm, s, cx, cy, 12.5, color(p.sel, 1.0), 2.0);
            }
            fill_circle(pm, s, cx, cy, 9.0, color(pa.rgb(), 1.0));
            stroke_circle(pm, s, cx, cy, 9.0, color(p.border, 1.0), 1.0);
            self.circles.push((cx, cy, 12.0, Hit::Paper(i)));
            x += 28.0;
        }
        if let Some(Hit::Paper(i)) = self.hover {
            self.fonts.draw(pm, Paper::ALL[i].name(), x + 4.0, base, 12.0, Weight::Regular, p.muted, 1.0, 0.0, s);
        }

        // right to left: Export (the window's one card button), Clear sheet,
        // undo | redo, paste a picture, the look
        let ew = 38.0 + self.fonts.measure("Export", 12.5, Weight::Bold, 0.0) + 16.0;
        let mut rx = w - 18.0 - ew;
        self.card_icon_btn(pm, p, rx, y, "share", "Export", Hit::Export, self.export_mode);
        let can_new = !self.doc.strokes.is_empty() || !self.doc.pictures.is_empty();
        let cw = 38.0 + self.fonts.measure("Clear sheet", 12.5, Weight::Regular, 0.0) + 14.0;
        rx -= cw + 10.0;
        self.clear_btn(pm, p, rx, y, cw, can_new);
        rx -= CTL_H * 2.0 + 2.0 + 10.0;
        self.undo_pair(pm, p, rx, y);
        rx -= CTL_H + 10.0;
        self.ibtn(pm, p, rx, y, "image", Hit::Paste, false, true);
        let items = [("Light", Hit::Look(Look::Light), self.look == Look::Light), ("Photoshop", Hit::Look(Look::Ps), self.look == Look::Ps)];
        let sw = self.seg_width(&items);
        rx -= sw + 18.0;
        self.seg(pm, p, rx, y, &items);

        // a small name tag under the icon button the pointer is on
        let tip = match self.hover {
            Some(Hit::Paste) => Some(key("Paste picture  ⌘V", "Paste picture  Ctrl+V")),
            Some(Hit::Undo) => Some(key("Undo  ⌘Z · two-finger tap", "Undo  Ctrl+Z · two-finger tap")),
            Some(Hit::Redo) => Some(key("Redo  ⇧⌘Z", "Redo  Ctrl+Shift+Z")),
            Some(Hit::NewSheet) => Some(key("Clears this paper  ⌘⌫ · ⌘Z brings it back", "Clears this paper  Ctrl+Backspace · Ctrl+Z brings it back")),
            Some(Hit::NewPaper) => Some(key("A fresh paper; the others are kept  ⌘N", "A fresh paper; the others are kept  Ctrl+N")),
            Some(Hit::Pin) => Some("Keeps the paper still under your hand; pinch still zooms"),
            Some(Hit::Export) => Some(key("Export and save  ⌘S", "Export and save  Ctrl+S")),
            _ => None,
        };
        if let Some(t) = tip {
            let hx = self.hits.iter().find(|h| Some(h.4) == self.hover).map(|h| h.0 + 16.0).unwrap_or(w - 40.0);
            let tw = self.fonts.measure(t, 11.5, Weight::Regular, 0.0) + 18.0;
            let x = (hx - tw / 2.0).min(w - 8.0 - tw);
            fill_rrect(pm, s, x, TB + 6.0, tw, 24.0, 8.0, color(p.text, 0.92));
            self.fonts.draw(pm, t, x + 9.0, TB + 22.0, 11.5, Weight::Regular, p.bar, 1.0, 0.0, s);
        }
    }

    /// Where a setting's dot points on its mini knob (225° … 495°), for the settings
    /// that are a number.
    fn setting_angle(&self, k: u8) -> Option<f32> {
        let sweep = |v: f32, max: f32| 225.0 + 270.0 * (v / max).clamp(0.0, 1.0);
        Some(match k {
            0 => Self::size_angle(self.sets[self.tool_idx].size),
            1 => Self::pct_angle(self.sets[self.tool_idx].opacity as f32),
            2 => Self::pct_angle(self.value_of(2)),
            5 => sweep(self.value_of(5), 150.0),
            6 | 7 | 9 => sweep(self.value_of(k), 100.0),
            10 => sweep(self.value_of(10), 10.0),
            11 => sweep(self.rows, ROWS_MAX),
            _ => return None,
        })
    }

    /// A setting in the bottom row as a mini knob in the Satellite Puck's look: a small
    /// black puck with its metal rim and glowing dot, a faint scale arc filled up to the
    /// value, and the setting's name and value beside it. Pressing it hands the setting
    /// to the big left knob (ringed while it does); dragging on it turns it directly
    /// (right or up is more), right-click steps up, scrolling turns it.
    /// `face`: what the puck shows instead of the dot (an ink jewel, a preview).
    #[allow(clippy::too_many_arguments)]
    fn kctl(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, cy: f32, label: &str, value: &str, k: u8, face: Face) -> f32 {
        let s = self.scale;
        let armed = self.armed_k() == Some(k);
        let hov = self.hover == Some(Hit::Value(k)) || matches!(self.drag, Drag::Scrub { k: kk, .. } if kk == k);
        let tight = self.strip_tight;
        let label = if tight >= 2 { short_label(label) } else { label };
        let r = match tight {
            0 => 16.0,
            1 => 15.0,
            _ => 14.0,
        };
        let (cx, kcy) = (x + r + 5.0, cy);
        let pt = |deg: f32, rr: f32| {
            let a = deg.to_radians();
            (cx + rr * a.sin(), kcy - rr * a.cos())
        };
        let arc = |pm: &mut PixmapMut, from: f32, to: f32, rr: f32, w: f32, c: tiny_skia::Color| {
            let n = (((to - from) / 4.0).ceil() as usize).max(1);
            let mut pb = PathBuilder::new();
            for i in 0..=n {
                let (ax, ay) = pt(from + (to - from) * i as f32 / n as f32, rr);
                if i == 0 {
                    pb.move_to(ax, ay);
                } else {
                    pb.line_to(ax, ay);
                }
            }
            if let Some(path) = pb.finish() {
                let st = SkStroke { width: w, line_cap: LineCap::Round, ..Default::default() };
                pm.stroke_path(&path, &solid(c), &st, Transform::from_scale(s, s), None);
            }
        };
        // the scale: a faint 270° arc, filled in the accent up to the value
        let ring = r + 4.0;
        arc(pm, 225.0, 495.0, ring, 1.6, color(p.muted, if hov { 0.5 } else { 0.3 }));
        let ang = self.setting_angle(k);
        if let Some(a) = ang {
            if a > 225.5 {
                arc(pm, 225.0, a, ring, 2.2, color(if armed { p.sel } else { p.text }, if armed { 1.0 } else { 0.55 }));
            }
        }
        // the puck
        let stale = self.mini_puck.as_ref().is_none_or(|(_, sc, rr)| (*sc - s).abs() > 1e-3 || (*rr - r).abs() > 1e-3);
        if stale {
            self.mini_puck = Some((knob::image(r, s), s, r));
        }
        if let Some((img, _, _)) = &self.mini_puck {
            let pad = knob::pad(r, s);
            pm.draw_pixmap(((cx - r - pad) * s).round() as i32, ((kcy - r - pad) * s).round() as i32, img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        match face {
            Face::Dot => {
                if let Some(a) = ang {
                    knob::dot(pm, s, cx, kcy, r, a, 0xdedede);
                }
            }
            Face::Ink(c) => {
                // a jewel of the ink in the puck
                fill_circle(pm, s, cx, kcy, r * 0.56, color(c, 1.0));
                stroke_circle(pm, s, cx, kcy, r * 0.56, color(0xffffff, 0.35), 1.0);
                fill_circle(pm, s, cx - r * 0.18, kcy - r * 0.2, r * 0.14, color(0xffffff, 0.45));
            }
            Face::Fx(i) | Face::Preset(i) => {
                // the puck's face is a live preview of the ink or the preset
                let fr = r * 0.74;
                let img = match face {
                    Face::Fx(_) => {
                        self.ensure_fx_previews(fr);
                        self.fx_previews.as_ref().and_then(|(_, _, _, v)| v.get(i))
                    }
                    _ => {
                        self.ensure_preset_previews(fr);
                        self.preset_previews.as_ref().and_then(|(_, _, v)| v.get(i))
                    }
                };
                if let Some(img) = img {
                    let sc = fr / (img.width() as f32 / s / 2.0);
                    let tf = Transform::from_row(sc, 0.0, 0.0, sc, (cx - fr) * s, (kcy - fr) * s);
                    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
                    pm.draw_pixmap(0, 0, img.as_ref(), &paint, tf, None);
                }
                stroke_circle(pm, s, cx, kcy, fr, color(0x000000, 0.5), 1.0);
            }
        }
        if armed {
            stroke_circle(pm, s, cx, kcy, r + 1.2, color(p.sel, 1.0), 2.0);
        }
        // name and value beside it
        let tx = x + 2.0 * r + 14.0;
        let mut value = value.to_string();
        let max_w = if tight >= 2 { 70.0 } else { 92.0 };
        while value.chars().count() > 3 && self.fonts.measure(&value, 12.5, Weight::Regular, 0.0) > max_w {
            value.pop();
            if !value.ends_with('…') {
                value.pop();
                value.push('…');
            }
        }
        let lw = self.fonts.draw(pm, label, tx, cy - 3.0, 9.5, Weight::Bold, if armed { p.text } else { p.muted }, 1.0, 0.14, s);
        let vw = self.fonts.draw(pm, &value, tx, cy + 12.5, 12.5, Weight::Regular, p.text, 1.0, 0.0, s);
        let w = 2.0 * r + 14.0 + lw.max(vw) + if tight >= 1 { 8.0 } else { 14.0 };
        self.hits.push((x, cy - r - 8.0, w, 2.0 * r + 16.0, Hit::Value(k)));
        w
    }

    /// A thin upright line between groups of settings in the bottom row.
    fn divider(&self, pm: &mut PixmapMut, p: &Pal, x: f32, cy: f32) -> f32 {
        fill_rect(pm, self.scale, x, cy - 16.0, 1.0, 32.0, color(p.border, 1.0));
        if self.strip_tight >= 1 { 11.0 } else { 17.0 }
    }

    fn search_field(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, cy: f32, fw: f32) -> f32 {
        let s = self.scale;
        let base = cy + 4.2;
        fill_rrect(pm, s, x, cy - 16.0, fw, 32.0, 11.0, color(p.inset, 1.0));
        stroke_rrect(pm, s, x + 0.6, cy - 15.4, fw - 1.2, 30.8, 10.5, color(p.sel, 1.0), 1.2);
        if self.query.is_empty() {
            self.fonts.draw(pm, "Search a colour: sky, concrete… or #code", x + 11.0, base, 12.5, Weight::Regular, p.muted, 1.0, 0.0, s);
            fill_rect(pm, s, x + 10.0, cy - 8.0, 1.3, 16.0, color(p.text, 1.0));
        } else {
            let tw = self.fonts.draw(pm, &self.query, x + 11.0, base, 12.5, Weight::Regular, p.text, 1.0, 0.0, s);
            fill_rect(pm, s, x + 12.0 + tw, cy - 8.0, 1.3, 16.0, color(p.text, 1.0));
        }
        self.hits.push((x, cy - 16.0, fw, 32.0, Hit::Field));
        fw
    }

    /// The papers of this session as numbered circles, and "New paper", at the top left of the work area.
    fn draw_papers(&mut self, pm: &mut PixmapMut, p: &Pal) {
        let s = self.scale;
        let n = self.doc.page_count();
        // beside the left knobs even when the sheet runs under them (very narrow window)
        let col = self.zoom_geom().map(|g| g.2).unwrap_or(0.0);
        let x0 = self.fit_area().0.max(if self.w - col >= 420.0 { col } else { 0.0 }) + 16.0;
        let y = TB + 12.0;
        let h = 48.0;
        let lw = self.fonts.measure("PAPER", 10.0, Weight::Bold, 0.14);
        let bw = 32.0 + self.fonts.measure("New paper", 12.5, Weight::Regular, 0.0) + 14.0;
        // the rows ruled on the paper (LINES) sit at the bar's end
        let rt = rows_text(self.rows);
        let lines_w = 2.0 * 15.0 + 14.0 + self.fonts.measure("LINES", 9.5, Weight::Bold, 0.14).max(self.fonts.measure(&rt, 12.5, Weight::Regular, 0.0)) + 8.0;
        let pin_w = 32.0 + self.fonts.measure("Pin", 12.5, Weight::Regular, 0.0) + 14.0;
        let w = 14.0 + lw + 12.0 + n as f32 * 34.0 + 6.0 + bw + 8.0 + lines_w + 4.0 + pin_w + 8.0;
        fill_rrect(pm, s, x0 - 1.0, y + 2.0, w + 2.0, h + 1.0, 14.0, color(0, p.shadow * 0.6));
        fill_rrect(pm, s, x0, y, w, h, 14.0, color(p.panel, 1.0));
        stroke_rrect(pm, s, x0 + 0.5, y + 0.5, w - 1.0, h - 1.0, 14.0, color(p.border, 1.0), 1.0);
        let cy = y + h / 2.0;
        let mut x = x0 + 14.0;
        x += self.fonts.draw(pm, "PAPER", x, cy + 3.6, 10.0, Weight::Bold, p.muted, 1.0, 0.14, s) + 12.0;
        for i in 0..n {
            let cx = x + 15.0;
            let on = i == self.doc.cur;
            let hov = self.hover == Some(Hit::Page(i));
            fill_circle(pm, s, cx, cy, 14.0, color(if on { p.sel } else { p.panel }, 1.0));
            stroke_circle(pm, s, cx, cy, 13.4, color(if on || hov { p.sel } else { p.border }, 1.0), 1.2);
            // a small dot under the number when that paper has drawing on it
            if !self.doc.page_is_empty(i) {
                fill_circle(pm, s, cx, cy + 9.5, 1.6, color(if on { p.sel_fg } else { p.muted }, 1.0));
            }
            self.fonts.draw_c(pm, &(i + 1).to_string(), cx, cy + 4.2, 12.5, Weight::Bold, if on { p.sel_fg } else { p.text }, 1.0, 0.0, s);
            self.circles.push((cx, cy, 15.0, Hit::Page(i)));
            x += 34.0;
        }
        x += 6.0;
        let hov = self.hover == Some(Hit::NewPaper);
        fill_rrect(pm, s, x, cy - 15.0, bw, 30.0, 11.0, color(p.panel, 1.0));
        stroke_rrect(pm, s, x + 0.6, cy - 14.4, bw - 1.2, 28.8, 10.5, color(if hov { p.sel } else { p.border }, 1.0), 1.2);
        icons::draw(pm, "newsheet", x + 16.0, cy, 17.0, p.text, 1.0, s);
        self.fonts.draw(pm, "New paper", x + 30.0, cy + 4.3, 12.5, Weight::Regular, p.text, 1.0, 0.0, s);
        self.hits.push((x, cy - 15.0, bw, 30.0, Hit::NewPaper));
        let tight = self.strip_tight;
        self.strip_tight = 1;
        let lx = x + bw + 6.0;
        let lw2 = self.kctl(pm, p, lx, cy, "LINES", &rt, 11, Face::Dot);
        self.strip_tight = tight;
        // PIN: the paper stays put under the hand (filled while on)
        let px = lx + lw2 + 4.0;
        let on = self.pinned;
        let hov = self.hover == Some(Hit::Pin);
        fill_rrect(pm, s, px, cy - 15.0, pin_w, 30.0, 11.0, color(if on { p.sel } else { p.panel }, 1.0));
        stroke_rrect(pm, s, px + 0.6, cy - 14.4, pin_w - 1.2, 28.8, 10.5, color(if on || hov { p.sel } else { p.border }, 1.0), 1.2);
        icons::draw(pm, "pin", px + 16.0, cy, 17.0, if on { p.sel_fg } else { p.text }, 1.0, s);
        self.fonts.draw(pm, "Pin", px + 30.0, cy + 4.3, 12.5, Weight::Regular, if on { p.sel_fg } else { p.text }, 1.0, 0.0, s);
        self.hits.push((px, cy - 15.0, pin_w, 30.0, Hit::Pin));
    }

    fn quiet_btn(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, cy: f32, t: &str, hit: Hit) -> f32 {
        let s = self.scale;
        let w = self.fonts.measure(t, 12.5, Weight::Regular, 0.0) + 28.0;
        let (h, y) = (CTL_H, cy - CTL_H / 2.0);
        let hov = self.hover == Some(hit);
        fill_rrect(pm, s, x, y, w, h, 11.0, color(p.panel, 1.0));
        stroke_rrect(pm, s, x + 0.6, y + 0.6, w - 1.2, h - 1.2, 10.5, color(if hov { p.sel } else { p.border }, 1.0), 1.2);
        self.fonts.draw(pm, t, x + 14.0, cy + 4.4, 12.5, Weight::Regular, p.text, 1.0, 0.0, s);
        self.hits.push((x, y, w, h, hit));
        w
    }

    /// "Save this sketch?" — a solid Nour dialog in the middle of the window.
    fn draw_close_dialog(&mut self, pm: &mut PixmapMut, p: &Pal) {
        let s = self.scale;
        fill_rect(pm, s, 0.0, 0.0, self.w, self.h, color(0, 0.32));
        let (dw, dh) = (520.0, 268.0);
        let (x, y) = (((self.w - dw) / 2.0).round(), ((self.h - dh) / 2.0).round());
        for (g, a) in [(18.0, 0.10), (8.0, 0.12)] {
            fill_rrect(pm, s, x - g / 2.0, y - g / 2.0 + g * 0.5, dw + g, dh + g, 20.0 + g / 2.0, color(0, a));
        }
        fill_rrect(pm, s, x, y, dw, dh, 20.0, color(p.panel, 1.0));
        stroke_rrect(pm, s, x + 0.5, y + 0.5, dw - 1.0, dh - 1.0, 20.0, color(p.border, 1.0), 1.0);
        self.fonts.draw(pm, "NOUR SKETCH  ·  CLOSING", x + 28.0, y + 40.0, 10.5, Weight::Bold, p.muted, 1.0, 0.16, s);
        let n = self.doc.page_count();
        let head = if n > 1 { format!("Save these {} papers?", n) } else { "Save this sketch?".to_string() };
        self.fonts.draw(pm, &head, x + 28.0, y + 80.0, 30.0, Weight::Head, p.text, 1.0, 0.0, s);
        let name = self.next_names_text();
        let lead = if n > 1 { "They will be saved as" } else { "It will be saved as" };
        self.fonts.draw(pm, &format!("{} {}", lead, name), x + 28.0, y + 116.0, 13.5, Weight::Regular, p.text, 1.0, 0.0, s);
        let place = self.fit_dir(&self.save_dir, dw - 56.0 - 140.0, 13.5);
        let tw = self.fonts.draw(pm, &format!("in {}", place), x + 28.0, y + 138.0, 13.5, Weight::Regular, p.text, 1.0, 0.0, s);
        // change the folder from here too
        let fx = x + 28.0 + tw + 12.0;
        let fw = self.fonts.draw(pm, "Change folder…", fx, y + 138.0, 13.0, Weight::Regular, p.sel, 1.0, 0.0, s);
        self.hits.push((fx - 4.0, y + 122.0, fw + 8.0, 24.0, Hit::Folder));
        self.fonts.draw(pm, "Nour Sketch starts with a fresh sheet next time.", x + 28.0, y + 166.0, 12.0, Weight::Regular, p.muted, 1.0, 0.0, s);
        let by = y + dh - 44.0;
        let mut bx = x + 28.0;
        bx += self.quiet_btn(pm, p, bx, by, "Close without saving", Hit::DlgDiscard) + 8.0;
        self.quiet_btn(pm, p, bx, by, "Cancel", Hit::DlgCancel);
        let cw = 30.0 + self.fonts.measure("Save and close", 12.5, Weight::Bold, 0.0) + 14.0;
        self.card_btn(pm, p, x + dw - 28.0 - cw, by, "Save and close", Hit::DlgSave);
    }

    fn card_btn(&mut self, pm: &mut PixmapMut, p: &Pal, x: f32, cy: f32, t: &str, hit: Hit) -> f32 {
        let s = self.scale;
        let w = 32.0 + self.fonts.measure(t, 12.5, Weight::Bold, 0.0) + 16.0;
        let (h, y) = (CTL_H, cy - CTL_H / 2.0);
        grad_rrect(pm, s, x, y, w, h, 12.0, color(p.card_a, 1.0), color(p.card_b, 1.0));
        fill_circle(pm, s, x + 17.0, cy, 8.0, color(0xffffff, 1.0));
        self.fonts.draw(pm, t, x + 32.0, cy + 4.4, 12.5, Weight::Bold, 0xffffff, 1.0, 0.0, s);
        self.hits.push((x, y, w, h, hit));
        w
    }

    fn draw_strip(&mut self, pm: &mut PixmapMut, p: &Pal) {
        let s = self.scale;
        let y0 = self.h - SH;
        let w = self.w;
        fill_rect(pm, s, 0.0, y0, w, SH, color(p.panel, 1.0));
        fill_rect(pm, s, 0.0, y0, w, 1.0, color(p.border, 1.0));
        if let Some(t0) = self.pulse {
            let a = 1.0 - (t0.elapsed().as_secs_f32() / 0.6).min(1.0);
            stroke_rrect(pm, s, 1.0, y0 + 1.0, w - 2.0, SH - 2.0, 3.0, color(p.sel, a), 2.0);
        }
        let cy = y0 + SH / 2.0;
        let base = cy + 4.4;
        let mut x = 18.0;

        if let Some(id) = self.placing {
            // the picture just pasted: its settings, fixed in the bottom row
            icons::draw(pm, "image", x + 9.0, cy, 18.0, p.text, 1.0, s);
            x += 26.0;
            x += self.fonts.draw(pm, "Picture", x, base, 13.0, Weight::Bold, p.text, 1.0, 0.0, s) + 22.0;
            let op = self.doc.picture(id).map_or(100.0, |q| (q.opacity * 100.0).round());
            x += self.kctl(pm, p, x, cy, "OPACITY", &format!("{} %", op), 2, Face::Dot) + 18.0;
            x += self.fonts.draw(pm, "Drag to move, corners to resize. Then draw on it.", x, base, 12.5, Weight::Regular, p.muted, 1.0, 0.0, s) + 18.0;
            x += self.quiet_btn(pm, p, x, cy, "Remove", Hit::PicRemove) + 8.0;
            self.card_btn(pm, p, x, cy, "Done", Hit::PicDone);
            return;
        }

        if self.export_mode {
            icons::draw(pm, "share", x + 9.0, cy, 18.0, p.text, 1.0, s);
            x += 26.0;
            x += self.fonts.draw(pm, "Export", x, base, 13.0, Weight::Bold, p.text, 1.0, 0.0, s) + 20.0;
            let f = self.fmt;
            x += self.seg(pm, p, x, cy - CTL_H / 2.0, &[("JPG", Hit::Fmt(0), f == 0), ("PNG", Hit::Fmt(1), f == 1), ("TIFF", Hit::Fmt(2), f == 2)]) + 8.0;
            let d = self.dpi;
            x += self.seg(pm, p, x, cy - CTL_H / 2.0, &[("150 dpi", Hit::Dpi(150), d == 150), ("300 dpi", Hit::Dpi(300), d == 300)]) + 16.0;
            let (ew, eh) = self.export_px();
            let info = format!("{} {} · {} × {} px", self.doc.size.name(), if self.doc.portrait { "portrait" } else { "landscape" }, ew, eh);
            x += self.fonts.draw(pm, &info, x, base, 12.0, Weight::Regular, p.muted, 1.0, 0.0, s) + 16.0;
            let name = format!("{}  in  {}", self.next_name(), self.fit_dir(&self.save_dir, 300.0, 12.0));
            x += self.fonts.draw(pm, &name, x, base, 12.0, Weight::Regular, p.text, 1.0, 0.0, s) + 12.0;
            x += self.quiet_btn(pm, p, x, cy, "Folder…", Hit::Folder) + 8.0;
            x += self.card_btn(pm, p, x, cy, "Save", Hit::Save) + 16.0;
            self.draw_status(pm, p, x, base);
            return;
        }

        let t = self.tool();
        // the Arabic pen has many settings: on a narrow window the row tightens
        self.strip_tight = if t == Tool::Qalam {
            if w >= 1500.0 { 0 } else if w >= 1000.0 { 1 } else { 2 }
        } else {
            0
        };
        if t == Tool::Colour {
            knob::colour_badge(pm, s, x + 9.0, cy, 9.0, self.ink, p.panel);
        } else {
            icons::draw(pm, t.icon(), x + 9.0, cy, 18.0, p.text, 1.0, s);
        }
        x += 26.0;
        if self.strip_tight == 0 {
            x += self.fonts.draw(pm, t.name(), x, base, 13.0, Weight::Bold, p.text, 1.0, 0.0, s) + 22.0;
        } else {
            x += 6.0;
        }

        // settings as mini knobs, in groups: press one to turn it on the big left knob,
        // or turn it right here
        let st = self.sets[self.tool_idx];
        if t.draws() {
            x += self.kctl(pm, p, x, cy, "SIZE", &fmt_size(st.size), 0, Face::Dot);
            if t.has_opacity() {
                x += self.kctl(pm, p, x, cy, "OPACITY", &format!("{} %", st.opacity), 1, Face::Dot);
            }
        }
        if t != Tool::Eraser {
            let name = self.ink_name.clone();
            x += self.kctl(pm, p, x, cy, "INK", &name, 3, Face::Ink(self.ink));
        }
        if t == Tool::Qalam {
            // the pen's style
            x += self.divider(pm, p, x, cy);
            let cur = self.current_preset();
            let pr = cur.map_or("Custom".to_string(), |i| PRESETS[i].name.to_string());
            x += self.kctl(pm, p, x, cy, "PRESET", &pr, 8, Face::Preset(cur.unwrap_or(self.last_preset)));
            let fxi = InkFx::ALL.iter().position(|f| *f == self.qalam_fx).unwrap_or(0);
            let fx = self.qalam_fx.name().to_string();
            x += self.kctl(pm, p, x, cy, "EFFECT", &fx, 4, Face::Fx(fxi));
            // its shape
            x += self.divider(pm, p, x, cy);
            let rot = self.value_of(9);
            let rot = if rot <= 0.0 { "Off".to_string() } else { format!("{} %", rot as i32) };
            x += self.kctl(pm, p, x, cy, "ROTATE", &rot, 9, Face::Dot);
            let end = end_text(self.qalam_shape.taper_out);
            x += self.kctl(pm, p, x, cy, "END", &end, 10, Face::Dot);
            // its 3D
            x += self.divider(pm, p, x, cy);
            let pct = |v: f32| if v <= 0.0 { "Off".to_string() } else { format!("{} %", (v * 100.0).round() as i32) };
            let (b, l, sh) = (pct(self.qalam_relief.bump), pct(self.qalam_relief.light), pct(self.qalam_relief.shadow));
            x += self.kctl(pm, p, x, cy, "BUMP", &b, 5, Face::Dot);
            x += self.kctl(pm, p, x, cy, "LIGHT", &l, 6, Face::Dot);
            x += self.kctl(pm, p, x, cy, "SHADOW", &sh, 7, Face::Dot);
        }
        x += 6.0;
        if self.colour_mode() {
            x += self.search_field(pm, p, x, cy, 270.0) + 14.0;
            if self.chips.is_empty() {
                let msg = format!("Nothing for “{}”.", self.query.trim());
                x += self.fonts.draw(pm, &msg, x, base, 12.0, Weight::Regular, p.muted, 1.0, 0.0, s) + 14.0;
            }
        }
        let hint = match (self.armed_k(), t) {
            (Some(3), _) => "Turn the left knob to pick a colour · draw or press the knob for zoom".to_string(),
            (Some(4), _) => "Turn the left knob or tap an ink · draw or press the knob for zoom".to_string(),
            (Some(8), _) => "Turn the left knob or tap a preset · draw or press the knob for zoom".to_string(),
            (Some(9), _) => "Turn the left knob: 0 keeps the nib's angle, 100 turns it fully with the stroke".to_string(),
            (Some(11), _) => "Turn the left knob: the height of the rows ruled on the paper (a guide, not exported)".to_string(),
            (Some(10), _) => "Turn the left knob: how long the stroke narrows to a point as it ends (in nib widths)".to_string(),
            (Some(_), _) => "Turn the left knob · draw or press the knob to go back to zoom".to_string(),
            (None, Tool::Lasso) => "Draw round strokes to select them, then drag to move.".to_string(),
            (None, Tool::Hand) => key("Drag to move the sheet. ⌘0 fits the sheet.", "Drag to move the sheet. Ctrl+0 fits the sheet.").to_string(),
            (None, _) => "Press a setting, then turn the left knob".to_string(),
        };
        let hw = self.fonts.measure(&hint, 12.0, Weight::Regular, 0.0);
        if self.status.is_empty() && w - 18.0 - hw > x + 10.0 {
            self.fonts.draw(pm, &hint, w - 18.0 - hw, base, 12.0, Weight::Regular, p.muted, 1.0, 0.0, s);
        }
        self.draw_status(pm, p, x, base);
    }

    fn draw_status(&mut self, pm: &mut PixmapMut, p: &Pal, x_end: f32, base: f32) {
        if self.status.is_empty() {
            return;
        }
        let sw = self.fonts.measure(&self.status, 12.0, Weight::Regular, 0.0);
        let x = self.w - 18.0 - sw;
        if x > x_end + 10.0 {
            self.fonts.draw(pm, &self.status, x, base, 12.0, Weight::Regular, p.muted, 1.0, 0.0, self.scale);
        }
    }

    /// The folder as "A › B › C", shortened from the start to fit `max` points.
    fn fit_dir(&self, dir: &FsPath, max: f32, size: f32) -> String {
        let full = pretty_dir(dir);
        let mut parts: Vec<&str> = full.split(" › ").collect();
        let mut text = full.clone();
        while parts.len() > 1 && self.fonts.measure(&text, size, Weight::Regular, 0.0) > max {
            parts.remove(0);
            text = format!("… › {}", parts.join(" › "));
        }
        text
    }

    fn tool_sub(&self, t: Tool) -> String {
        match t {
            Tool::Colour => self.ink_name.clone(),
            Tool::Lasso => "Select · move".into(),
            Tool::Hand => "Move the sheet".into(),
            _ => {
                let st = self.sets[t.index()];
                if !t.has_opacity() || st.opacity == 100 {
                    fmt_size(st.size)
                } else {
                    format!("{} · {} %", fmt_size(st.size), st.opacity)
                }
            }
        }
    }

    /// The five stacked knobs on the left: Angle, Opacity, Size (small), Colour
    /// (medium, ringed with colours) and Zoom (the Tool Knob's twin) at the bottom.
    fn draw_zoom_knob(&mut self, pm: &mut PixmapMut, p: &Pal) {
        for which in LeftKnob::ALL {
            self.draw_one_left_knob(pm, p, which);
        }
    }

    fn draw_one_left_knob(&mut self, pm: &mut PixmapMut, p: &Pal, which: LeftKnob) {
        let Some(stack) = self.left_stack() else { return };
        if !stack.shown[which.idx()] {
            return;
        }
        let (cx, cy, r, k) = (stack.x[which.idx()], stack.cy[which.idx()], stack.r[which.idx()], stack.k[which.idx()]);
        // the knob's full-size radius decides its style; every distance and type size
        // round it follows `k` when the stack is shrunk to fit (type never below ~7 pt)
        let r0 = r / k;
        let s = self.scale;
        let small = r0 < KR;
        let mode = self.left_knob_mode(which);
        let pt = |deg: f32, rr: f32| {
            let a = deg.to_radians();
            (cx + rr * a.sin(), cy - rr * a.cos())
        };
        let ring = r + k * if small { 5.0 } else { 8.0 };
        let line = |pm: &mut PixmapMut, a: (f32, f32), b: (f32, f32), w: f32, c: tiny_skia::Color| {
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            if let Some(path) = pb.finish() {
                let st = SkStroke { width: w, line_cap: LineCap::Round, ..Default::default() };
                pm.stroke_path(&path, &solid(c), &st, Transform::from_scale(s, s), None);
            }
        };
        if mode == KnobMode::Preset {
            let chip_ring = r + k * 32.0;
            let base_r = (k * 18.0).max(11.0);
            self.ensure_preset_previews(base_r + 2.5 * k);
            let cur = self.current_preset();
            for i in 0..PRESETS.len() {
                let (x, y) = pt(225.0 + PRESET_STEP * i as f32, chip_ring);
                let on = cur == Some(i);
                let hov = self.hover == Some(Hit::PresetChip(i));
                let rr = if on { base_r + 2.5 * k } else if hov { base_r + 1.5 * k } else { base_r };
                fill_circle(pm, s, x, y + 1.5, rr + 0.5, color(0, p.shadow * 0.9));
                if on {
                    stroke_circle(pm, s, x, y, rr + 3.0 * k, color(p.text, 1.0), 1.5);
                }
                if let Some((_, _, imgs)) = &self.preset_previews {
                    let img = &imgs[i];
                    let sc = rr / (img.width() as f32 / s / 2.0);
                    let tf = Transform::from_row(sc, 0.0, 0.0, sc, (x - rr) * s, (y - rr) * s);
                    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
                    pm.draw_pixmap(0, 0, img.as_ref(), &paint, tf, None);
                }
                stroke_circle(pm, s, x, y, rr, color(0, 0.18), 1.0);
                self.circles.push((x, y, base_r + 3.0, Hit::PresetChip(i)));
            }
        } else if mode == KnobMode::Effect {
            // the Arabic pen's inks floating round the knob, each a small live preview;
            // the one in use is larger and ringed
            let chip_ring = r + k * 32.0;
            let base_r = (k * 18.0).max(11.0);
            self.ensure_fx_previews(base_r + 2.5 * k);
            let cur = self.qalam_fx;
            for (i, f) in InkFx::ALL.iter().enumerate() {
                let (x, y) = pt(225.0 + FX_STEP * i as f32, chip_ring);
                let on = *f == cur;
                let hov = self.hover == Some(Hit::FxChip(i));
                let rr = if on { base_r + 2.5 * k } else if hov { base_r + 1.5 * k } else { base_r };
                fill_circle(pm, s, x, y + 1.5, rr + 0.5, color(0, p.shadow * 0.9));
                if on {
                    stroke_circle(pm, s, x, y, rr + 3.0 * k, color(p.text, 1.0), 1.5);
                }
                if let Some((_, _, _, imgs)) = &self.fx_previews {
                    let img = &imgs[i];
                    let sc = rr / (img.width() as f32 / s / 2.0);
                    let tf = Transform::from_row(sc, 0.0, 0.0, sc, (x - rr) * s, (y - rr) * s);
                    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
                    pm.draw_pixmap(0, 0, img.as_ref(), &paint, tf, None);
                }
                stroke_circle(pm, s, x, y, rr, color(0, 0.18), 1.0);
                self.circles.push((x, y, base_r + 3.0, Hit::FxChip(i)));
            }
        } else if mode == KnobMode::Colour {
            // colours floating round the Colour knob; the one in use is larger and ringed
            let n = self.chips.len().min(RING_N);
            let chips: Vec<(String, u32)> = self.chips.iter().take(n).cloned().collect();
            let chip_ring = r + k * if r0 < 50.0 { 20.0 } else { 28.0 };
            let base_r = (k * if r0 < 50.0 { 7.5 } else { 10.0 }).max(5.5);
            for (i, (_, c)) in chips.iter().enumerate() {
                let (x, y) = pt(225.0 + RING_STEP * i as f32, chip_ring);
                let on = *c == self.ink;
                let hov = self.hover == Some(Hit::Chip(i));
                let rr = if on { base_r + 2.5 * k } else if hov { base_r + 1.5 * k } else { base_r };
                fill_circle(pm, s, x, y + 1.5, rr + 0.5, color(0, p.shadow * 0.9));
                if on {
                    stroke_circle(pm, s, x, y, rr + 3.0 * k, color(p.text, 1.0), 1.5);
                }
                fill_circle(pm, s, x, y, rr, color(*c, 1.0));
                stroke_circle(pm, s, x, y, rr, color(0, 0.18), 1.0);
                self.circles.push((x, y, base_r + 3.0, Hit::Chip(i)));
            }
        } else {
            // scale: a faint arc, minor ticks, numbered major ticks
            let armed = which == LeftKnob::Zoom && mode != KnobMode::Zoom;
            let arc_c = if armed { color(p.sel, 0.9) } else { color(p.muted, 0.45) };
            let mut pb = PathBuilder::new();
            for i in 0..=90 {
                let (x, y) = pt(225.0 + 270.0 * i as f32 / 90.0, ring);
                if i == 0 {
                    pb.move_to(x, y);
                } else {
                    pb.line_to(x, y);
                }
            }
            if let Some(path) = pb.finish() {
                let st = SkStroke { width: if armed { 1.6 } else { 1.0 }, line_cap: LineCap::Round, ..Default::default() };
                pm.stroke_path(&path, &solid(arc_c), &st, Transform::from_scale(s, s), None);
            }
            for i in 0..=36 {
                let deg = 225.0 + 270.0 * i as f32 / 36.0;
                line(pm, pt(deg, ring), pt(deg, ring + 3.5 * k), 1.0, color(p.muted, 0.45));
            }
            let marks: Vec<(f32, &str)> = match mode {
                KnobMode::Bump => vec![(225.0, "0"), (315.0, "50"), (405.0, "100"), (495.0, "150")],
                KnobMode::Rotate => vec![(225.0, "0"), (292.5, "25"), (360.0, "50"), (427.5, "75"), (495.0, "100")],
                KnobMode::Rows => vec![(225.0, "Off"), (292.5, "50"), (360.0, "100"), (427.5, "150"), (495.0, "200")],
                KnobMode::EndTaper => vec![(225.0, "0"), (279.0, "2"), (333.0, "4"), (387.0, "6"), (441.0, "8"), (495.0, "10")],
                KnobMode::Light | KnobMode::Shadow => vec![(225.0, "0"), (292.5, "25"), (360.0, "50"), (427.5, "75"), (495.0, "100")],
                KnobMode::NibWidth => vec![(Self::size_angle(0.5), "0.5"), (Self::size_angle(2.0), "2"), (Self::size_angle(8.0), "8"), (Self::size_angle(48.0), "48")],
                KnobMode::NibHeight => vec![(Self::nib_h_angle(0.2), "0.2"), (Self::nib_h_angle(1.0), "1"), (Self::nib_h_angle(4.0), "4"), (Self::nib_h_angle(12.0), "12")],
                KnobMode::Angle => vec![(Self::angle_angle(0.0), "0"), (Self::angle_angle(45.0), "45"), (Self::angle_angle(90.0), "90"), (Self::angle_angle(135.0), "135"), (Self::angle_angle(180.0), "180")],
                KnobMode::Size => vec![(Self::size_angle(0.5), "0.5"), (Self::size_angle(1.0), "1"), (Self::size_angle(2.0), "2"), (Self::size_angle(4.0), "4"), (Self::size_angle(8.0), "8"), (Self::size_angle(16.0), "16"), (Self::size_angle(48.0), "48")],
                KnobMode::Opacity | KnobMode::PicOpacity => vec![(Self::pct_angle(5.0), "5"), (Self::pct_angle(25.0), "25"), (Self::pct_angle(50.0), "50"), (Self::pct_angle(75.0), "75"), (Self::pct_angle(100.0), "100")],
                _ if small => vec![(Self::zoom_angle(0.1), "10"), (Self::zoom_angle(0.5), "50"), (Self::zoom_angle(1.0), "100"), (Self::zoom_angle(2.0), "200"), (Self::zoom_angle(8.0), "800")],
                _ => vec![(Self::zoom_angle(0.1), "10"), (Self::zoom_angle(0.25), "25"), (Self::zoom_angle(0.5), "50"), (Self::zoom_angle(1.0), "100"), (Self::zoom_angle(2.0), "200"), (Self::zoom_angle(4.0), "400"), (Self::zoom_angle(8.0), "800")],
            };
            let fs = (k * if small { 8.5 } else { 10.0 }).max(7.0);
            for (deg, label) in &marks {
                line(pm, pt(*deg, ring), pt(*deg, ring + k * if small { 6.0 } else { 8.0 }), 1.4, color(p.muted, 0.9));
                let (lx, ly) = pt(*deg, ring + k * if small { 14.0 } else { 20.0 });
                self.fonts.draw_c(pm, label, lx, ly + fs * 0.36, fs, Weight::Regular, if armed { p.text } else { p.muted }, 1.0, 0.0, s);
            }
            if mode == KnobMode::Zoom {
                // where "whole sheet" sits on the scale
                let fz = {
                    let (_, _, aw, ah) = self.fit_area();
                    let (sw, sh) = self.doc.wh();
                    ((aw - 64.0) / sw).min((ah - 64.0) / sh).clamp(ZMIN, ZMAX)
                };
                let (fx, fy) = pt(Self::zoom_angle(fz), ring - 4.5 * k);
                fill_circle(pm, s, fx, fy, (2.6 * k).max(1.8), color(p.sel, 1.0));
            }
        }
        // the puck itself
        let idx = which.idx();
        let stale = self.zoom_img[idx].as_ref().is_none_or(|(_, sc, rr)| (*sc - s).abs() > 1e-3 || (*rr - r).abs() > 1e-3);
        if stale {
            self.zoom_img[idx] = Some((knob::image(r, s), s, r));
        }
        if let Some((img, _, _)) = &self.zoom_img[idx] {
            let pad = knob::pad(r, s);
            let px = ((cx - r - pad) * s).round() as i32;
            let py = ((cy - r - pad) * s).round() as i32;
            pm.draw_pixmap(px, py, img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        // ringed in the accent while the Zoom knob temporarily holds another setting
        if which == LeftKnob::Zoom && mode != KnobMode::Zoom {
            stroke_circle(pm, s, cx, cy, r + 2.0, color(p.sel, 1.0), 2.5);
        }
        let dot_c = if mode == KnobMode::Colour { self.ink } else { 0xdedede };
        knob::dot(pm, s, cx, cy, r, self.left_knob_angle(which), dot_c);
        let st = self.sets[self.tool_idx];
        let (title, value) = match mode {
            KnobMode::Zoom => ("ZOOM".to_string(), format!("{} %", (self.zoom * 100.0).round() as i32)),
            KnobMode::Angle => ("ANGLE".to_string(), format!("{}°", self.qalam_angle.round() as i32)),
            KnobMode::NibWidth => ("WIDTH".to_string(), fmt_size(self.sets[Tool::Qalam.index()].size)),
            KnobMode::Preset => {
                let name = match self.hover {
                    Some(Hit::PresetChip(i)) => PRESETS.get(i).map_or("", |pr| pr.name).to_string(),
                    _ => self.current_preset().map_or("Custom".to_string(), |i| PRESETS[i].name.to_string()),
                };
                ("PRESET".to_string(), name)
            }
            KnobMode::Effect => {
                // the ink under the pointer, or the one in use
                let f = match self.hover {
                    Some(Hit::FxChip(i)) => InkFx::ALL.get(i).copied().unwrap_or(self.qalam_fx),
                    _ => self.qalam_fx,
                };
                ("EFFECT".to_string(), f.name().to_string())
            }
            KnobMode::Bump => ("BUMP".to_string(), format!("{} %", self.value_of(5) as i32)),
            KnobMode::EndTaper => ("END".to_string(), end_text(self.qalam_shape.taper_out)),
            KnobMode::Rows => ("LINES".to_string(), rows_text(self.rows)),
            KnobMode::Rotate => ("ROTATE".to_string(), if self.value_of(9) <= 0.0 { "Off".to_string() } else { format!("{} %", self.value_of(9) as i32) }),
            KnobMode::Light => ("LIGHT".to_string(), format!("{} %", self.value_of(6) as i32)),
            KnobMode::Shadow => ("SHADOW".to_string(), format!("{} %", self.value_of(7) as i32)),
            KnobMode::NibHeight => ("HEIGHT".to_string(), fmt_size(self.qalam_nib_h)),
            KnobMode::Size => ("SIZE".to_string(), fmt_size(st.size)),
            KnobMode::Opacity => ("OPACITY".to_string(), format!("{} %", st.opacity)),
            KnobMode::PicOpacity => ("PICTURE".to_string(), format!("{} %", self.value_of(2))),
            KnobMode::Colour => ("COLOUR".to_string(), self.ink_name.clone()),
        };
        let vfs = (k * if r0 < 50.0 { 9.0 } else if small { 9.5 } else { 10.5 }).max(7.0);
        let mut tfs = (k * if r0 < 50.0 { 9.5 } else if small { 10.5 } else { 11.5 }).max(7.5);
        // a shrunk knob: the title narrows until it sits inside the puck
        while tfs > 6.5 && self.fonts.measure(&title, tfs, Weight::Bold, 0.2) > r * 1.6 {
            tfs -= 0.25;
        }
        let mut value = value;
        while value.chars().count() > 3 && self.fonts.measure(&value, vfs, Weight::Regular, 0.0) > r * 1.3 {
            value.pop();
            if !value.ends_with('…') {
                value.pop();
                value.push('…');
            }
        }
        if r0 < 38.0 && !matches!(which, LeftKnob::NibW | LeftKnob::NibH) {
            self.fonts.draw_c(pm, &value, cx, cy + 4.5 * k, (11.0 * k).max(8.0), Weight::Bold, 0xf1f1f1, 1.0, 0.0, s);
        } else {
            self.fonts.draw_c(pm, &title, cx, cy + k * if small { 0.0 } else { 2.0 }, tfs, Weight::Bold, 0xf1f1f1, 1.0, 0.2, s);
            self.fonts.draw_c(pm, &value, cx, cy + k * if small { 14.5 } else { 19.0 }, vfs, Weight::Regular, 0xffffff, 0.6, 0.0, s);
        }
    }

    fn draw_qalam_smooth_btn(&mut self, pm: &mut PixmapMut, p: &Pal) {
        if self.closing || self.export_mode || self.placing.is_some() || self.live.is_some() || !self.sel.is_empty() {
            return;
        }
        let Some(last) = self.doc.strokes.last() else { return };
        if last.tool != Tool::Qalam || last.pts.len() < 3 {
            return;
        }
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for pt in &last.pts {
            let sx = self.ox + pt[0] * self.zoom;
            let sy = self.oy + pt[1] * self.zoom;
            min_x = min_x.min(sx);
            max_x = max_x.max(sx);
            max_y = max_y.max(sy);
        }
        if !min_x.is_finite() {
            return;
        }
        let pad = last.size * self.zoom * 0.5;
        let (ax, _, aw, _) = self.fit_area();
        let label = match self.smooth_strength {
            Some(st) => format!("Smooth {} %", (st * 100.0).round() as i32),
            None => "Smooth".to_string(),
        };
        let label = label.as_str();
        let bw = self.fonts.measure(label, 12.0, Weight::Bold, 0.0) + 26.0;
        let bx = ((min_x + max_x) * 0.5 - bw * 0.5).clamp(ax + 8.0, (ax + aw - bw - 8.0).max(ax + 8.0));
        let by = (max_y + pad + 24.0).clamp(TB + 24.0, self.h - SH - 24.0);
        fill_rrect(pm, self.scale, bx, by - 14.0, bw, 32.0, 9.0, color(0, p.shadow));
        self.card_btn(pm, p, bx, by, label, Hit::SmoothQalam);
    }

    /// The Qalam's pointer, as in calligraphy apps: the nib itself, a flat grey bar at
    /// the nib's size and angle with a small white + at its centre. While drawing only
    /// the + is left, so the bar never hides the ink coming out of the nib.
    fn draw_qalam_cursor(&self, pm: &mut PixmapMut, _p: &Pal) {
        if (self.test && !self.test_pointer) || self.closing || self.export_mode || self.placing.is_some() || self.cursor() != Cursor::Hidden {
            return;
        }
        let (x, y) = self.ptr;
        let s = self.scale;
        let tf = Transform::from_scale(s, s);
        let drawing = matches!(self.drag, Drag::Draw);
        if !drawing {
            let hw = (self.sets[self.tool_idx].size * self.zoom * 0.5).max(4.0);
            let ht = (self.qalam_nib_h * self.zoom * 0.5).max(1.0);
            let ((nx_u, ny_u), (tx_u, ty_u)) = stroke::qalam_nib_axes(self.qalam_angle);
            let (nx, ny) = (nx_u * hw, ny_u * hw);
            let (tx, ty) = (tx_u * ht, ty_u * ht);
            let mut pb = PathBuilder::new();
            pb.move_to(x - nx - tx, y - ny - ty);
            pb.line_to(x + nx - tx, y + ny - ty);
            pb.line_to(x + nx + tx, y + ny + ty);
            pb.line_to(x - nx + tx, y - ny + ty);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &solid(color(0x6b6e75, 0.92)), FillRule::Winding, tf, None);
            }
        }
        // the + : white, with a faint dark edge so it also shows on white paper
        let arm = 4.0;
        let mut ch = PathBuilder::new();
        ch.move_to(x - arm, y);
        ch.line_to(x + arm, y);
        ch.move_to(x, y - arm);
        ch.line_to(x, y + arm);
        if let Some(path) = ch.finish() {
            let edge = SkStroke { width: 2.6, line_cap: LineCap::Round, ..Default::default() };
            pm.stroke_path(&path, &solid(color(0x000000, 0.18)), &edge, tf, None);
            let st = SkStroke { width: 1.2, line_cap: LineCap::Round, ..Default::default() };
            pm.stroke_path(&path, &solid(color(0xffffff, 0.95)), &st, tf, None);
        }
    }

    fn draw_knob(&mut self, pm: &mut PixmapMut, p: &Pal) {
        let s = self.scale;
        let (cx, cy) = self.knob_c();
        let dragging = matches!(self.drag, Drag::Knob { .. });
        let near = self.near();
        for (i, t) in Tool::ALL.iter().enumerate() {
            let a = (BASE + STEP * i as f32).to_radians();
            let (x, y) = (cx + RS * a.sin(), cy - RS * a.cos());
            let on = i == self.tool_idx;
            let near_hl = dragging && i == near && !on;
            let hover = self.hover == Some(Hit::Sat(i));
            let k = if on { 1.12 } else if near_hl { 1.07 } else { 1.0 };
            let r = SR * k;
            fill_circle(pm, s, x, y + 1.5, r + 0.5, color(0, p.shadow * 0.9));
            fill_circle(pm, s, x, y, r, color(if on { p.sel } else { p.sat }, 1.0));
            let edge = if on || near_hl || hover { p.sel } else { p.border };
            stroke_circle(pm, s, x, y, r - 0.6, color(edge, 1.0), 1.2);
            if *t == Tool::Colour {
                knob::colour_badge(pm, s, x, y, r * 0.52, self.ink, if on { p.sel } else { p.sat });
            } else {
                icons::draw(pm, t.icon(), x, y, r * 0.98, if on { p.sel_fg } else { p.icon }, 1.0, s);
            }
            self.circles.push((x, y, r + 1.0, Hit::Sat(i)));
        }
        let stale = self.knob_img.as_ref().is_none_or(|(_, sc)| (*sc - s).abs() > 1e-3);
        if stale {
            self.knob_img = Some((knob::image(KR, s), s));
        }
        if let Some((img, _)) = &self.knob_img {
            let pad = knob::pad(KR, s);
            let px = ((cx - KR - pad) * s).round() as i32;
            let py = ((cy - KR - pad) * s).round() as i32;
            pm.draw_pixmap(px, py, img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        knob::dot(pm, s, cx, cy, KR, self.knob_ang, self.ink);
        let t = Tool::ALL[near];
        let name = t.name().to_uppercase();
        self.fonts.draw_c(pm, &name, cx, cy + 2.0, 11.5, Weight::Bold, 0xf1f1f1, 1.0, 0.2, s);
        let sub = self.tool_sub(t);
        self.fonts.draw_c(pm, &sub, cx, cy + 19.0, 10.5, Weight::Regular, 0xffffff, 0.55, 0.0, s);
    }

    // ------------------------------------------------------------------ export and saving

    pub fn default_dir() -> PathBuf {
        dirs::picture_dir().or_else(dirs::home_dir).unwrap_or_default().join("Nour Sketch")
    }

    /// Nour's filing style: YYYY.MM.DD_HH.MM_R<NN>.ext, NN = the highest R already in the folder + 1.
    pub fn next_name(&self) -> String {
        next_name_in(&self.save_dir, FMTS[self.fmt])
    }

    /// The names the next save will use, one per paper.
    pub fn next_names(&self) -> Vec<String> {
        next_names_in(&self.save_dir, FMTS[self.fmt], self.doc.page_count())
    }

    /// How a set of names reads in one line: "…_R03.png" or "…_R03.1 – R03.3.png".
    fn names_text(&self, names: &[String]) -> String {
        if names.len() == 1 {
            return names[0].clone();
        }
        let ext = FMTS[self.fmt];
        let first = names[0].trim_end_matches(&format!(".{ext}")).to_string();
        let last = names[names.len() - 1].trim_end_matches(&format!(".{ext}")).to_string();
        format!("{} – {}.{}", first, last.rsplit('_').next().unwrap_or(""), ext)
    }

    pub fn next_names_text(&self) -> String {
        self.names_text(&self.next_names())
    }

    /// Saves every paper into the save folder under the next filing names. Never overwrites.
    pub fn save_now(&mut self) -> bool {
        let names = self.next_names();
        let ext = FMTS[self.fmt].to_string();
        let _ = std::fs::create_dir_all(&self.save_dir);
        for (i, name) in names.iter().enumerate() {
            let (w, h, rgb) = self.render_page(i);
            if let Err(e) = write_image(&self.save_dir.join(name), &ext, w, h, &rgb, self.dpi) {
                self.status = format!("Could not save: {e}");
                return false;
            }
        }
        let folder = self.fit_dir(&self.save_dir.clone(), 330.0, 12.0);
        self.status = if names.len() == 1 {
            format!("Saved {} in {}", names[0], folder)
        } else {
            format!("Saved {} papers as {} in {}", names.len(), self.names_text(&names), folder)
        };
        self.unsaved = false;
        self.sheet_dirty = true;
        self.dirty = true;
        true
    }

    // ------------------------------------------------------------------ papers

    /// Shows paper `i`; the one on screen keeps its drawing and its own undo.
    pub fn go_page(&mut self, i: usize) {
        if i == self.doc.cur || i >= self.doc.page_count() {
            return;
        }
        self.live = None;
        self.drag = Drag::None;
        self.placing = None;
        self.clear_sel();
        self.knob_to_zoom();
        self.doc.switch_to(i);
        self.status = format!("Paper {} of {}", i + 1, self.doc.page_count());
        self.dirty = true;
    }

    /// A fresh paper; the others stay as they are.
    pub fn new_paper(&mut self) {
        self.live = None;
        self.drag = Drag::None;
        self.placing = None;
        self.clear_sel();
        self.knob_to_zoom();
        self.doc.new_page();
        self.status = format!("Paper {} added. The other papers are kept.", self.doc.page_count());
        self.dirty = true;
    }

    /// The paper's number, printed in a circle in its top-left corner (only with 2+ papers).
    /// `ox`, `oy`: the sheet's corner in device pixels, `u`: device pixels per sheet unit.
    fn draw_badge(&self, pm: &mut PixmapMut, n: usize, ox: f32, oy: f32, u: f32) {
        let ink = if self.doc.paper == Paper::Blueprint { 0xffffff } else { 0x3c4046 };
        let (cx, cy, r) = (ox + 34.0 * u, oy + 34.0 * u, 15.0 * u);
        stroke_circle(pm, 1.0, cx, cy, r, color(ink, 0.85), 1.5 * u);
        let t = n.to_string();
        self.fonts.draw_c(pm, &t, cx, cy + 5.6 * u, 15.5 * u, Weight::Bold, ink, 0.9, 0.0, 1.0);
    }

    pub fn set_save_dir(&mut self, dir: PathBuf) {
        self.save_dir = dir;
        self.save_settings();
        self.dirty = true;
    }

    /// Closing: asks first when the sheet has changes that were never saved.
    /// Returns true when the app may close straight away.
    pub fn begin_close(&mut self) -> bool {
        let empty = self.doc.all_empty();
        if !self.unsaved || empty {
            self.flush_save();
            return true;
        }
        self.closing = true;
        self.export_mode = false;
        self.drag = Drag::None;
        self.dirty = true;
        false
    }

    pub fn export_px(&self) -> (u32, u32) {
        let (sw, sh) = self.doc.wh();
        let k = self.dpi as f32 / 96.0;
        ((sw * k).round() as u32, (sh * k).round() as u32)
    }

    /// Paper `i` at export size: paper, pictures, its number (with 2+ papers), then the ink.
    pub fn render_page(&mut self, i: usize) -> (u32, u32, Vec<u8>) {
        let (w, h) = self.export_px();
        let k = self.dpi as f32 / 96.0;
        let mut ink = Pixmap::new(w, h).expect("export ink");
        {
            let mut m = ink.as_mut();
            let tf = Transform::from_scale(k, k);
            let (strokes, _) = self.doc.page(i);
            for st in strokes {
                stroke::render(&mut m, st, tf, k, None, &mut self.grain, (0.0, 0.0));
            }
        }
        let mut out = Pixmap::new(w, h).expect("export sheet");
        out.fill(color(self.doc.paper.rgb(), 1.0));
        {
            let mut m = out.as_mut();
            let tf = Transform::from_scale(k, k);
            let (_, pictures) = self.doc.page(i);
            for pic in pictures {
                draw_picture(&mut m, pic, (pic.x, pic.y, pic.w, pic.h), tf, None, FilterQuality::Bicubic);
            }
            if self.doc.page_count() > 1 {
                self.draw_badge(&mut m, i + 1, 0.0, 0.0, k);
            }
        }
        out.draw_pixmap(0, 0, ink.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        let rgb: Vec<u8> = out.data().chunks_exact(4).flat_map(|q| [q[0], q[1], q[2]]).collect();
        (w, h, rgb)
    }

    pub fn export_to(&mut self, path: &FsPath) -> Result<(), String> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let (w, h, rgb) = self.render_page(self.doc.cur);
        write_image(path, &ext, w, h, &rgb, self.dpi)?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let folder = path.parent().map(|d| self.fit_dir(d, 330.0, 12.0)).unwrap_or_default();
        self.status = format!("Saved {} in {}", name, folder);
        self.dirty = true;
        Ok(())
    }

    fn save_settings(&self) {
        let st = Settings {
            look: self.look,
            ink: self.ink,
            ink_name: self.ink_name.clone(),
            tools: Tool::ALL
                .iter()
                .filter(|t| t.draws())
                .map(|t| ToolSave { tool: *t, size: self.sets[t.index()].size, opacity: self.sets[t.index()].opacity })
                .collect(),
            tool: self.tool(),
            last_draw: Tool::ALL[self.last_draw],
            fmt: FMTS[self.fmt].into(),
            dpi: self.dpi,
            save_dir: Some(self.save_dir.display().to_string()),
            qalam_angle: Some(self.qalam_angle),
            qalam_nib_h: Some(self.qalam_nib_h),
            qalam_fx: Some(self.qalam_fx.key().to_string()),
            qalam_relief: Some(self.qalam_relief),
            qalam_shape: Some(self.qalam_shape),
            rows: Some(self.rows),
            pinned: Some(self.pinned),
        };
        let _ = store::save(&self.data_dir.join("settings.json"), &st);
    }

    /// Writes the sheet now if it changed.
    pub fn flush_save(&mut self) {
        if !self.sheet_dirty {
            return;
        }
        let f = SheetFile {
            paper: self.doc.paper,
            size: self.doc.size,
            portrait: self.doc.portrait,
            strokes: self.doc.strokes.iter().map(|s| (**s).clone()).collect(),
            pictures: self.doc.pictures.iter().map(|p| PictureSave { id: p.id, x: p.x, y: p.y, w: p.w, h: p.h, opacity: p.opacity }).collect(),
            unsaved: self.unsaved,
        };
        let _ = store::save(&self.data_dir.join("sheet.json"), &f);
        self.sheet_dirty = false;
        self.last_save = Instant::now();
    }

    /// Called when the app is idle: saves at most every 1.5 s.
    pub fn maybe_save(&mut self) {
        if self.sheet_dirty && self.last_save.elapsed().as_secs_f32() > 1.5 && matches!(self.drag, Drag::None) {
            self.flush_save();
        }
    }

    // ------------------------------------------------------------------ pictures

    /// Puts a picture on the sheet from RGBA pixels and starts placing it.
    /// `at` is a point in the window (a drop); otherwise it goes in the middle of the view.
    pub fn paste_rgba(&mut self, w: u32, h: u32, rgba: &[u8], at: Option<(f32, f32)>) -> bool {
        let need = (w as usize) * (h as usize) * 4;
        if w == 0 || h == 0 || rgba.len() < need {
            return false;
        }
        let Some(mut img) = image::RgbaImage::from_raw(w, h, rgba[..need].to_vec()) else { return false };
        let max = 4096;
        if w.max(h) > max {
            let k = max as f32 / w.max(h) as f32;
            let (nw, nh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
            img = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
        }
        let (iw, ih) = img.dimensions();
        let id = self.next_pic;
        self.next_pic += 1;
        let dir = self.data_dir.join("pictures");
        let _ = std::fs::create_dir_all(&dir);
        let _ = img.save_with_format(dir.join(format!("{id}.png")), image::ImageFormat::Png);
        let Some(px) = rgba_to_pixmap(iw, ih, img.as_raw()) else { return false };
        // Retina screenshots have two pixels per point: show them at screen size, at most 80 % of the sheet.
        let (sw, sh) = self.doc.wh();
        let (mut pw, mut ph) = (iw as f32 / 2.0, ih as f32 / 2.0);
        let k = (sw * 0.8 / pw).min(sh * 0.8 / ph).min(1.0);
        pw *= k;
        ph *= k;
        let (cx, cy) = match at {
            Some((x, y)) if self.on_sheet(x, y) => self.to_sheet(x, y),
            _ => self.visible_centre(),
        };
        let x = (cx - pw / 2.0).clamp(-pw * 0.5, sw - pw * 0.5);
        let y = (cy - ph / 2.0).clamp(-ph * 0.5, sh - ph * 0.5);
        self.doc.add_picture(Picture { id, x, y, w: pw, h: ph, opacity: 1.0, px: Arc::new(px) });
        self.clear_sel();
        self.export_mode = false;
        self.placing = Some(id);
        self.status = String::new();
        self.after_change();
        true
    }

    /// A picture file (dropped on the window or copied in Finder).
    pub fn paste_file(&mut self, path: &FsPath, at: Option<(f32, f32)>) -> Result<(), String> {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let img = image::open(path).map_err(|_| format!("{name} is not a picture Nour Sketch can open (PNG, JPG, TIFF, GIF, BMP, WebP)."))?.to_rgba8();
        let (w, h) = img.dimensions();
        if self.paste_rgba(w, h, img.as_raw(), at) {
            Ok(())
        } else {
            Err(format!("Could not read {name}."))
        }
    }

    fn visible_centre(&self) -> (f32, f32) {
        let (ax, ay, aw, ah) = self.fit_area();
        let (sw, sh) = self.doc.wh();
        let (cx, cy) = self.to_sheet(ax + aw / 2.0, ay + ah / 2.0);
        (cx.clamp(0.0, sw), cy.clamp(0.0, sh))
    }

    fn load_pictures(&mut self, saves: &[PictureSave]) {
        let dir = self.data_dir.join("pictures");
        for sv in saves {
            if let Ok(img) = image::open(dir.join(format!("{}.png", sv.id))) {
                let img = img.to_rgba8();
                let (w, h) = img.dimensions();
                if let Some(px) = rgba_to_pixmap(w, h, img.as_raw()) {
                    self.doc.pictures.push(Arc::new(Picture { id: sv.id, x: sv.x, y: sv.y, w: sv.w, h: sv.h, opacity: sv.opacity, px: Arc::new(px) }));
                }
            }
            self.next_pic = self.next_pic.max(sv.id + 1);
        }
        // picture files nothing points to any more (pasted, then undone before closing)
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let id = e.path().file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u64>().ok());
                if !id.is_some_and(|id| saves.iter().any(|p| p.id == id)) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }

    // ------------------------------------------------------------------ test helpers

    /// Turns the knob by `deg` through real pointer events and keeps holding it.
    pub fn test_knob_drag(&mut self, deg: f32) {
        let (cx, cy) = self.knob_c();
        let r = KR * 0.7;
        let a0 = self.knob_ang;
        let pt = |a: f32| (cx + r * a.to_radians().sin(), cy - r * a.to_radians().cos());
        let (x, y) = pt(a0);
        self.pointer_down(x, y);
        let n = (deg.abs() / 4.0).ceil().max(1.0) as i32;
        for i in 1..=n {
            let (x, y) = pt(a0 + deg * i as f32 / n as f32);
            self.pointer_move(x, y);
        }
    }

    /// Draws one frame off screen so buttons and values can be hit before the first real frame.
    pub fn layout_pass(&mut self) {
        let (dw, dh) = ((self.w * self.scale).round() as u32, (self.h * self.scale).round() as u32);
        if let Some(mut pm) = Pixmap::new(dw, dh) {
            self.render(&mut pm.as_mut());
        }
    }

    /// Puts the hover state on a control, for pictures.
    pub fn test_hover(&mut self, x: f32, y: f32) {
        self.pointer_move(x, y);
    }

    /// A quick two-point perspective sketch, used for pictures and tests.
    pub fn add_sample(&mut self) {
        let (sw, sh) = self.doc.wh();
        let mut seed: u32 = 11;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut out: Vec<Arc<Stroke>> = self.doc.strokes.clone();
        let line = |x1: f32, y1: f32, x2: f32, y2: f32, over: f32, size: f32, op: f32, rnd: &mut dyn FnMut() -> f32| {
            let (x1, y1, x2, y2) = (x1 * sw, y1 * sh, x2 * sw, y2 * sh);
            let l = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt().max(0.01);
            let (ux, uy) = ((x2 - x1) / l, (y2 - y1) / l);
            let o1 = over * sw * (0.3 + rnd());
            let o2 = over * sw * (0.3 + rnd());
            let (ax, ay, bx, by) = (x1 - ux * o1, y1 - uy * o1, x2 + ux * o2, y2 + uy * o2);
            let n = ((l / 30.0).round() as usize).max(4);
            let ph = rnd() * 6.0;
            let pts = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let wv = (t * std::f32::consts::PI * 1.4 + ph).sin() * 2.0;
                    [ax + (bx - ax) * t - uy * wv, ay + (by - ay) * t + ux * wv, 0.6]
                })
                .collect();
            Arc::new(Stroke { tool: Tool::Pencil, color: 0x3c4046, size, opacity: op, pts, pen: false, angle: 70.0, nib_h: 0.0, fx: InkFx::Plain, relief: Relief::default(), shape: Shape::default() })
        };
        let (nx, nt, nb) = (0.34, 0.22, 0.80);
        out.push(line(0.03, 0.56, 0.66, 0.56, 0.0, 1.0, 0.4, &mut rnd));
        for (a, b, c, d) in [(nx, nt, nx, nb), (nx, nt, 0.10, 0.358), (nx, nb, 0.10, 0.702), (0.10, 0.358, 0.10, 0.702), (nx, nt, 0.56, 0.312), (nx, nb, 0.56, 0.735), (0.56, 0.312, 0.56, 0.735)] {
            out.push(line(a, b, c, d, 0.014, 1.6, 0.92, &mut rnd));
        }
        for f in [0.28, 0.52, 0.76] {
            out.push(line(nx, nt + f * (nb - nt), 0.56, 0.312 + f * 0.423, 0.006, 1.2, 0.7, &mut rnd));
        }
        for x in [0.40, 0.46, 0.52] {
            let t = (x - nx) / 0.22;
            out.push(line(x, nt + 0.092 * t + 0.01, x, nb - 0.065 * t - 0.01, 0.004, 1.0, 0.55, &mut rnd));
        }
        for j in 0..13 {
            let x0 = 0.115 + j as f32 * 0.017;
            let yt = 0.358 - (x0 - 0.10) * 0.575;
            let yb = 0.702 + (x0 - 0.10) * 0.408;
            out.push(line(x0, yt + 0.03, x0 + 0.02, yb - 0.04, 0.003, 1.0, 0.38, &mut rnd));
        }
        for (a, b, c, d) in [(0.372, 0.80, 0.372, 0.70), (0.372, 0.70, 0.405, 0.712), (0.405, 0.712, 0.405, 0.79)] {
            out.push(line(a, b, c, d, 0.004, 1.4, 0.85, &mut rnd));
        }
        let lp = (0..=44)
            .map(|i| {
                let a = i as f32 / 40.0 * std::f32::consts::TAU + 0.4;
                let r = 1.0 + 0.05 * (i as f32 * 0.9).sin();
                [(0.39 + 0.075 * r * a.cos()) * sw, (0.745 + 0.095 * r * a.sin()) * sh, 0.6]
            })
            .collect();
        out.push(Arc::new(Stroke { tool: Tool::Marker, color: 0xe5252a, size: 7.0, opacity: 0.45, pts: lp, pen: false, angle: 70.0, nib_h: 0.0, fx: InkFx::Plain, relief: Relief::default(), shape: Shape::default() }));
        self.doc.set(out);
        self.after_change();
    }
}
