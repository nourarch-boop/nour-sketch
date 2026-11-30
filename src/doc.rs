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

#[derive(Default)]
pub struct Doc {
    pub strokes: Vec<Arc<Stroke>>,
    pub pictures: Vec<Arc<Picture>>,
    pub undo: Vec<Snap>,
    pub redo: Vec<Snap>,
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
