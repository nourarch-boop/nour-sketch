//! The sheet: paper, size, pictures and strokes, with undo and redo.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tiny_skia::Pixmap;

use crate::stroke::Stroke;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Paper {
    #[default]
    White,
    Tracing,
    Kraft,
    Blueprint,
}

impl Paper {
    pub const ALL: [Paper; 4] = [Paper::White, Paper::Tracing, Paper::Kraft, Paper::Blueprint];

    pub fn rgb(self) -> u32 {
        match self {
            Paper::White => 0xfbfaf5,
            Paper::Tracing => 0xeef1ee,
            Paper::Kraft => 0xc9a777,
            Paper::Blueprint => 0x274b8f,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Paper::White => "Sketch white",
            Paper::Tracing => "Tracing",
            Paper::Kraft => "Kraft",
            Paper::Blueprint => "Blueprint",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SheetSize {
    A4,
    #[default]
    A3,
}

impl SheetSize {
    pub fn name(self) -> &'static str {
        match self {
            SheetSize::A4 => "A4",
            SheetSize::A3 => "A3",
        }
    }
}

/// A pasted or dropped picture. It lies under the ink, so the eraser never touches it.
#[derive(Clone)]
pub struct Picture {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
    pub px: Arc<Pixmap>,
}

impl Picture {
    pub fn with_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Picture {
        Picture { x, y, w, h, ..self.clone() }
    }
}

#[derive(Clone, Default)]
pub struct Snap {
    pub strokes: Vec<Arc<Stroke>>,
    pub pictures: Vec<Arc<Picture>>,
}

/// A paper that is not on screen: its drawing, pictures and its own undo history.
#[derive(Clone, Default)]
pub struct PageData {
    pub strokes: Vec<Arc<Stroke>>,
    pub pictures: Vec<Arc<Picture>>,
    pub undo: Vec<Snap>,
    pub redo: Vec<Snap>,
}

/// The papers of this session. The paper on screen lives in the fields below
/// (strokes, pictures, undo, redo); the others wait in `pages`.
#[derive(Default)]
pub struct Doc {
    pub strokes: Vec<Arc<Stroke>>,
    pub pictures: Vec<Arc<Picture>>,
    pub undo: Vec<Snap>,
    pub redo: Vec<Snap>,
    /// One slot per paper; the slot of the paper on screen is empty while it is shown.
    pub pages: Vec<PageData>,
    /// Which paper is on screen (0 = paper 1).
    pub cur: usize,
    pub paper: Paper,
    pub size: SheetSize,
    pub portrait: bool,
    /// Goes up with every change to the strokes, so the cached ink knows when to redraw.
    pub version: u64,
    /// The same for pictures.
    pub pic_version: u64,
}

impl Doc {
    /// Sheet size in units (px at 96 dpi): A3 = 420 × 297 mm, A4 = 297 × 210 mm.
    pub fn wh(&self) -> (f32, f32) {
        let (a, b) = match self.size {
            SheetSize::A3 => (1587.4, 1122.5),
            SheetSize::A4 => (1122.5, 793.7),
        };
        if self.portrait {
            (b, a)
        } else {
            (a, b)
        }
    }

    pub fn page_count(&self) -> usize {
        self.pages.len().max(1)
    }

    fn park(&mut self) -> PageData {
        PageData {
            strokes: std::mem::take(&mut self.strokes),
            pictures: std::mem::take(&mut self.pictures),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
        }
    }

    fn show(&mut self, p: PageData) {
        self.strokes = p.strokes;
        self.pictures = p.pictures;
        self.undo = p.undo;
        self.redo = p.redo;
        self.version += 1;
        self.pic_version += 1;
    }

    /// Puts paper `i` on screen; the current one keeps its drawing and history.
    pub fn switch_to(&mut self, i: usize) {
        if self.pages.is_empty() {
            self.pages.push(PageData::default());
        }
        if i == self.cur || i >= self.pages.len() {
            return;
        }
        let live = self.park();
        self.pages[self.cur] = live;
        let next = std::mem::take(&mut self.pages[i]);
        self.show(next);
        self.cur = i;
    }

    /// A fresh paper after the others; it becomes the one on screen.
    pub fn new_page(&mut self) {
        if self.pages.is_empty() {
            self.pages.push(PageData::default());
        }
        let live = self.park();
        self.pages[self.cur] = live;
        self.pages.push(PageData::default());
        self.cur = self.pages.len() - 1;
        self.show(PageData::default());
    }

    /// The drawing and pictures of paper `i` (on screen or waiting).
    pub fn page(&self, i: usize) -> (&[Arc<Stroke>], &[Arc<Picture>]) {
        if i == self.cur || self.pages.is_empty() {
            (&self.strokes, &self.pictures)
        } else {
            (&self.pages[i].strokes, &self.pages[i].pictures)
        }
    }

    pub fn page_is_empty(&self, i: usize) -> bool {
        let (s, p) = self.page(i);
        s.is_empty() && p.is_empty()
    }

    pub fn all_empty(&self) -> bool {
        (0..self.page_count()).all(|i| self.page_is_empty(i))
    }

    fn snap(&self) -> Snap {
        Snap { strokes: self.strokes.clone(), pictures: self.pictures.clone() }
    }

    fn remember(&mut self) {
        self.undo.push(self.snap());
        if self.undo.len() > 300 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn restore(&mut self, s: Snap) {
        self.strokes = s.strokes;
        self.pictures = s.pictures;
        self.version += 1;
        self.pic_version += 1;
    }

    pub fn push(&mut self, s: Stroke) {
        self.remember();
        self.strokes.push(Arc::new(s));
        self.version += 1;
    }

    /// Modifies the most recent stroke (as one undoable step) and bumps the version.
    pub fn smooth_last_stroke(&mut self, mut f: impl FnMut(&mut Stroke)) -> bool {
        if self.strokes.is_empty() {
            return false;
        }
        self.remember();
        if let Some(last) = self.strokes.last_mut() {
            f(Arc::make_mut(last));
            self.version += 1;
            true
        } else {
            false
        }
    }

    /// Changes the most recent stroke without an undo step (for live previews that
    /// already took one undo step when they started).
    pub fn edit_last_stroke(&mut self, mut f: impl FnMut(&mut Stroke)) -> bool {
        if let Some(last) = self.strokes.last_mut() {
            f(Arc::make_mut(last));
            self.version += 1;
            true
        } else {
            false
        }
    }

    pub fn set(&mut self, strokes: Vec<Arc<Stroke>>) {
        self.remember();
        self.strokes = strokes;
        self.version += 1;
    }

    pub fn set_all(&mut self, strokes: Vec<Arc<Stroke>>, pictures: Vec<Arc<Picture>>) {
        self.remember();
        self.strokes = strokes;
        self.pictures = pictures;
        self.version += 1;
        self.pic_version += 1;
    }

    pub fn add_picture(&mut self, p: Picture) {
        self.remember();
        self.pictures.push(Arc::new(p));
        self.pic_version += 1;
    }

    /// Replaces one picture (moved, resized or faded) as one undo step.
    pub fn replace_picture(&mut self, p: Picture, undoable: bool) {
        if undoable {
            self.remember();
        }
        if let Some(slot) = self.pictures.iter_mut().find(|q| q.id == p.id) {
            *slot = Arc::new(p);
        }
        self.pic_version += 1;
    }

    pub fn picture(&self, id: u64) -> Option<&Arc<Picture>> {
        self.pictures.iter().find(|p| p.id == id)
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                let now = self.snap();
                self.redo.push(now);
                self.restore(prev);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                let now = self.snap();
                self.undo.push(now);
                self.restore(next);
                true
            }
            None => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PictureSave {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
}

/// What is kept between sessions so closing the app never loses the sheet.
/// Picture pixels live beside it as pictures/<id>.png.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SheetFile {
    pub paper: Paper,
    pub size: SheetSize,
    pub portrait: bool,
    pub strokes: Vec<Stroke>,
    pub pictures: Vec<PictureSave>,
    /// True when the sheet changed after the last save to a picture file.
    pub unsaved: bool,
}
