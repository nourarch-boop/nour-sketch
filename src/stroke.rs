//! Tools and the stroke engine. A stroke is stored as points on the sheet
//! (1 unit = 1 px at 96 dpi), so the same stroke draws on screen at any zoom
//! and again at 300 dpi for export.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pattern, Pixmap, PixmapMut,
    Rect, SpreadMode, Transform,
};
use tiny_skia::Stroke as SkStroke;

use crate::draw::{color, solid};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    Pencil,
    Marker,
    Eraser,
    Fineliner,
    Brush,
    Qalam,
    Charcoal,
    Line,
    Shape,
    Lasso,
    Hand,
    Colour,
}

impl Tool {
    /// Dial order: from 7 o'clock, up the left and over the top to Colour at 2 o'clock.
    pub const ALL: [Tool; 12] = [
        Tool::Pencil,
        Tool::Marker,
        Tool::Eraser,
        Tool::Fineliner,
        Tool::Brush,
        Tool::Qalam,
        Tool::Charcoal,
        Tool::Line,
        Tool::Shape,
        Tool::Lasso,
        Tool::Hand,
        Tool::Colour,
    ];

    pub fn index(self) -> usize {
        Tool::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Pencil => "Pencil",
            Tool::Marker => "Marker",
            Tool::Eraser => "Eraser",
            Tool::Fineliner => "Fineliner",
            Tool::Brush => "Brush",
            Tool::Qalam => "Qalam",
            Tool::Charcoal => "Charcoal",
            Tool::Line => "Line",
            Tool::Shape => "Shape",
            Tool::Lasso => "Lasso",
            Tool::Hand => "Hand",
            Tool::Colour => "Colour",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Tool::Pencil => "pencil",
            Tool::Marker => "marker",
            Tool::Eraser => "eraser",
            Tool::Fineliner => "fineliner",
            Tool::Brush => "brush",
            Tool::Qalam => "qalam",
            Tool::Charcoal => "charcoal",
            Tool::Line => "line",
            Tool::Shape => "shape",
            Tool::Lasso => "lasso",
            Tool::Hand => "hand",
            Tool::Colour => "colour",
        }
    }

    /// Tools that put marks on the sheet.
    pub fn draws(self) -> bool {
        !matches!(self, Tool::Lasso | Tool::Hand | Tool::Colour)
    }

    pub fn has_opacity(self) -> bool {
        self.draws() && self != Tool::Eraser
    }

    /// Starting size (px at 100 %) and opacity (%).
    pub fn defaults(self) -> (f32, u32) {
        match self {
            Tool::Pencil => (2.0, 100),
            Tool::Marker => (14.0, 40),
            Tool::Eraser => (20.0, 100),
            Tool::Fineliner => (1.0, 100),
            Tool::Brush => (10.0, 100),
            Tool::Qalam => (18.0, 100),
            Tool::Charcoal => (12.0, 75),
            Tool::Line => (1.5, 100),
            Tool::Shape => (1.5, 100),
            _ => (1.0, 100),
        }
    }

    pub fn from_name(s: &str) -> Option<Tool> {
        let s = s.trim().to_lowercase();
        Tool::ALL.iter().copied().find(|t| t.icon() == s || (s == "color" && *t == Tool::Colour))
    }
}

fn default_angle() -> f32 {
    70.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stroke {
    pub tool: Tool,
    pub color: u32,
    pub size: f32,
    pub opacity: f32,
    /// x, y on the sheet and a pressure-like weight 0..1.
    pub pts: Vec<[f32; 3]>,
    /// Drawn with a real pen: the weight is pen pressure, so every pen follows it.
    #[serde(default)]
    pub pen: bool,
    #[serde(default = "default_angle")]
    pub angle: f32,
}

impl Stroke {
    /// Bounds on the sheet, including half the line width.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &self.pts {
            b.0 = b.0.min(p[0]);
            b.1 = b.1.min(p[1]);
            b.2 = b.2.max(p[0]);
            b.3 = b.3.max(p[1]);
        }
        let pad = self.size * 0.75 + 1.0;
        (b.0 - pad, b.1 - pad, b.2 + pad, b.3 + pad)
    }
}

/// Paper-grain textures for pencil and charcoal, one per ink colour.
#[derive(Default)]
pub struct Grain {
    map: HashMap<(u32, bool), Pixmap>,
}

impl Grain {
    pub fn new() -> Self {
        Self::default()
    }

    fn get(&mut self, rgb: u32, charcoal: bool) -> &Pixmap {
        self.map.entry((rgb, charcoal)).or_insert_with(|| make_grain(rgb, charcoal))
    }
}

fn make_grain(rgb: u32, charcoal: bool) -> Pixmap {
    let n = if charcoal { 48 } else { 32 };
    let mut pm = Pixmap::new(n, n).expect("grain");
    let mut seed: u32 = 0x9E37_79B9 ^ rgb.wrapping_mul(2654435761) ^ if charcoal { 0x5bd1_e995 } else { 0 };
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let (r, g, b) = (((rgb >> 16) & 255) as f32, ((rgb >> 8) & 255) as f32, (rgb & 255) as f32);
    // Pencil: every grain dot is there (a continuous line with a paper texture).
    // Charcoal: rougher, with real gaps.
    let dens = if charcoal { 0.72 } else { 1.0 };
    for px in pm.data_mut().chunks_exact_mut(4) {
        if rnd() < dens {
            let v = rnd();
            let a = if charcoal { 80.0 + v * 175.0 } else { 165.0 + v * 90.0 } / 255.0;
            px[0] = (r * a).round() as u8;
            px[1] = (g * a).round() as u8;
            px[2] = (b * a).round() as u8;
            px[3] = (a * 255.0).round() as u8;
        }
    }
    pm
}

/// A smooth curve that passes through every point (Catmull-Rom, drawn as cubic
/// Béziers), so a fast stroke never shows straight pieces or corners.
fn smooth(pts: &[[f32; 3]], off: (f32, f32)) -> Option<Path> {
    let n = pts.len();
    let p = |i: usize| (pts[i][0] + off.0, pts[i][1] + off.1);
    let mut pb = PathBuilder::new();
    let (x0, y0) = p(0);
    pb.move_to(x0, y0);
    if n == 1 {
        pb.line_to(x0 + 0.01, y0);
        return pb.finish();
    }
    for i in 0..n - 1 {
        let (ax, ay) = p(i.saturating_sub(1));
        let (bx, by) = p(i);
        let (cx, cy) = p(i + 1);
        let (dx, dy) = p((i + 2).min(n - 1));
        pb.cubic_to(bx + (cx - ax) / 6.0, by + (cy - ay) / 6.0, cx - (dx - bx) / 6.0, cy - (dy - by) / 6.0, cx, cy);
    }
    pb.finish()
}

/// Points along the same smooth curve, about every `step` units, with the weight
/// (pressure or speed) blended between the recorded points.
fn resample(pts: &[[f32; 3]], off: (f32, f32), step: f32) -> Vec<[f32; 3]> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n * 4);
    for i in 0..n.saturating_sub(1) {
        let a = pts[i.saturating_sub(1)];
        let b = pts[i];
        let c = pts[i + 1];
        let d = pts[(i + 2).min(n - 1)];
        let len = ((c[0] - b[0]).powi(2) + (c[1] - b[1]).powi(2)).sqrt();
        let k = (len / step).ceil().max(1.0) as usize;
        for j in 0..k {
            let t = j as f32 / k as f32;
            let (t2, t3) = (t * t, t * t * t);
            let cr = |q: usize| {
                0.5 * (2.0 * b[q] + (c[q] - a[q]) * t + (2.0 * a[q] - 5.0 * b[q] + 4.0 * c[q] - d[q]) * t2 + (3.0 * b[q] - a[q] - 3.0 * c[q] + d[q]) * t3)
            };
            out.push([cr(0) + off.0, cr(1) + off.1, b[2] + (c[2] - b[2]) * t]);
        }
    }
    if let Some(l) = pts.last() {
        out.push([l[0] + off.0, l[1] + off.1, l[2]]);
    }
    out
}

/// The brush as one filled shape: its width follows the weight and tapers at
/// both ends, like a real brush. One shape means no beads where pieces overlap.
fn brush_shape(pts: &[[f32; 3]], off: (f32, f32), size: f32) -> Option<Path> {
    weighted_shape(pts, off, size, 0.3, true)
}

/// A stroke as one filled shape whose width follows the weight (pen pressure):
/// `lo` is the share of the full width at the lightest touch; `taper` narrows both ends.
fn weighted_shape(pts: &[[f32; 3]], off: (f32, f32), size: f32, lo: f32, taper_ends: bool) -> Option<Path> {
    let s = resample(pts, off, (size * 0.2).clamp(0.4, 2.5));
    let n = s.len();
    if n < 2 {
        let p = s.first()?;
        return PathBuilder::from_circle(p[0], p[1], (size * 0.3).max(0.3));
    }
    let mut acc = vec![0.0f32; n];
    for i in 1..n {
        acc[i] = acc[i - 1] + ((s[i][0] - s[i - 1][0]).powi(2) + (s[i][1] - s[i - 1][1]).powi(2)).sqrt();
    }
    let total = acc[n - 1].max(0.001);
    let taper = (size * 3.0).min(total * 0.35).max(0.001);
    let half = |i: usize| {
        let base = size * (lo + (1.0 - lo) * s[i][2].clamp(0.0, 1.0));
        if !taper_ends {
            return base / 2.0;
        }
        let ends = (acc[i] / taper).min((total - acc[i]) / taper).clamp(0.0, 1.0);
        base * (0.25 + 0.75 * ends.sqrt()) / 2.0
    };
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let a = s[i.saturating_sub(1)];
        let b = s[(i + 1).min(n - 1)];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        let (nx, ny) = (-dy / l, dx / l);
        let hw = half(i);
        left.push((s[i][0] + nx * hw, s[i][1] + ny * hw));
        right.push((s[i][0] - nx * hw, s[i][1] - ny * hw));
    }
    // round tips drawn as part of one outline (separate circles would cancel out where they overlap)
    let tangent = |a: [f32; 3], b: [f32; 3]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        (dx / l, dy / l)
    };
    let cap = |c: [f32; 3], d: (f32, f32), h: f32, back: bool, pb: &mut PathBuilder| {
        let nl = (-d.1, d.0);
        let sgn = if back { -1.0 } else { 1.0 };
        for k in 1..8 {
            let t = std::f32::consts::PI * k as f32 / 8.0;
            let (cs, sn) = (t.cos(), t.sin());
            pb.line_to(c[0] + sgn * (nl.0 * h * cs + d.0 * h * sn), c[1] + sgn * (nl.1 * h * cs + d.1 * h * sn));
        }
    };
    let mut pb = PathBuilder::new();
    pb.move_to(left[0].0, left[0].1);
    for p in &left[1..] {
        pb.line_to(p.0, p.1);
    }
    cap(s[n - 1], tangent(s[n - 2], s[n - 1]), half(n - 1).max(0.05), false, &mut pb);
    for p in right.iter().rev() {
        pb.line_to(p.0, p.1);
    }
    cap(s[0], tangent(s[0], s[1]), half(0).max(0.05), true, &mut pb);
    pb.close();
    pb.finish()
}

fn rdp_keep(pts: &[[f32; 3]], a: usize, b: usize, eps2: f32, keep: &mut [bool]) {
    if b <= a + 1 {
        return;
    }
    let (ax, ay) = (pts[a][0], pts[a][1]);
    let (bx, by) = (pts[b][0], pts[b][1]);
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let mut best_i = a;
    let mut best_d2 = -1.0f32;
    for (i, p) in pts.iter().enumerate().take(b).skip(a + 1) {
        let d2 = if len2 < 1e-6 {
            (p[0] - ax).powi(2) + (p[1] - ay).powi(2)
        } else {
            let t = (((p[0] - ax) * dx + (p[1] - ay) * dy) / len2).clamp(0.0, 1.0);
            let px = ax + dx * t;
            let py = ay + dy * t;
            (p[0] - px).powi(2) + (p[1] - py).powi(2)
        };
        if d2 > best_d2 {
            best_d2 = d2;
            best_i = i;
        }
    }
    if best_d2 > eps2 && best_i > a && best_i < b {
        keep[best_i] = true;
        rdp_keep(pts, a, best_i, eps2, keep);
        rdp_keep(pts, best_i, b, eps2, keep);
    }
}

/// Simplifies and smooths a stroke's control points while keeping its start and end fixed.
pub fn smooth_points(pts: &mut Vec<[f32; 3]>, eps: f32, passes: usize) {
    if pts.len() < 3 {
        return;
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    rdp_keep(pts, 0, pts.len() - 1, eps * eps, &mut keep);
    let mut out: Vec<[f32; 3]> = pts.iter().zip(keep.iter()).filter(|(_, &k)| k).map(|(&p, _)| p).collect();
    if out.len() < 3 {
        *pts = out;
        return;
    }
    for _ in 0..passes {
        let prev = out.clone();
        for i in 1..out.len() - 1 {
            for k in 0..3 {
                out[i][k] = 0.25 * prev[i - 1][k] + 0.5 * prev[i][k] + 0.25 * prev[i + 1][k];
            }
        }
    }
    *pts = out;
}

/// Unit axes `(nib_dir, nib_perp)` for a Qalam nib at `angle_deg` degrees.
pub fn qalam_nib_axes(angle_deg: f32) -> ((f32, f32), (f32, f32)) {
    let rad = angle_deg.to_radians();
    let (nx, ny) = (rad.cos(), rad.sin());
    ((nx, ny), (ny, -nx))
}

/// Arabic calligraphy chisel-nib (Qalam) stroke: a flat angled nib swept
/// along the smoothed curve for crisp thick/thin transitions and angled ends.
fn qalam_shape(pts: &[[f32; 3]], off: (f32, f32), size: f32, pen: bool, angle_deg: f32) -> Option<Path> {
    let s = resample(pts, off, (size * 0.18).clamp(0.4, 2.0));
    let n = s.len();
    if n == 0 {
        return None;
    }
    let ((nx_u, ny_u), (tx_u, ty_u)) = qalam_nib_axes(angle_deg);
    let push_quad = |pb: &mut PathBuilder, q: [(f32, f32); 4]| {
        let cross = (q[1].0 - q[0].0) * (q[2].1 - q[0].1) - (q[1].1 - q[0].1) * (q[2].0 - q[0].0);
        pb.move_to(q[0].0, q[0].1);
        if cross >= 0.0 {
            pb.line_to(q[1].0, q[1].1);
            pb.line_to(q[2].0, q[2].1);
            pb.line_to(q[3].0, q[3].1);
        } else {
            pb.line_to(q[3].0, q[3].1);
            pb.line_to(q[2].0, q[2].1);
            pb.line_to(q[1].0, q[1].1);
        }
        pb.close();
    };
    let nib_at = |p: [f32; 3]| {
        let w_scale = if pen { 0.75 + 0.25 * p[2].clamp(0.0, 1.0) } else { 1.0 };
        let hw = size * 0.5 * w_scale;
        let ht = (hw * 0.14).max(0.45);
        (hw, ht)
    };
    let mut pb = PathBuilder::new();
    for p in &s {
        let (hw, ht) = nib_at(*p);
        let (nx, ny) = (nx_u * hw, ny_u * hw);
        let (tx, ty) = (tx_u * ht, ty_u * ht);
        push_quad(
            &mut pb,
            [
                (p[0] - nx - tx, p[1] - ny - ty),
                (p[0] + nx - tx, p[1] + ny - ty),
                (p[0] + nx + tx, p[1] + ny + ty),
                (p[0] - nx + tx, p[1] - ny + ty),
            ],
        );
    }
    for i in 0..n.saturating_sub(1) {
        let a = s[i];
        let b = s[i + 1];
        let (hwa, _) = nib_at(a);
        let (hwb, _) = nib_at(b);
        push_quad(
            &mut pb,
            [
                (a[0] - nx_u * hwa, a[1] - ny_u * hwa),
                (a[0] + nx_u * hwa, a[1] + ny_u * hwa),
                (b[0] + nx_u * hwb, b[1] + ny_u * hwb),
                (b[0] - nx_u * hwb, b[1] - ny_u * hwb),
            ],
        );
    }
    pb.finish()
}

fn segment(a: [f32; 3], b: [f32; 3], off: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a[0] + off.0, a[1] + off.1);
    pb.line_to(b[0] + off.0 + 0.001, b[1] + off.1);
    pb.finish()
}

/// Draws one stroke. `tf` maps the sheet to the device; `unit` is device pixels
/// per sheet unit (for the 1-pixel minimum width); `off` moves the stroke (lasso move).
#[allow(clippy::too_many_arguments)]
pub fn render(pm: &mut PixmapMut, s: &Stroke, tf: Transform, unit: f32, mask: Option<&Mask>, grain: &mut Grain, off: (f32, f32)) {
    if s.pts.is_empty() {
        return;
    }
    let min_w = 1.0 / unit.max(1e-3);
    let w = s.size.max(min_w * 0.8);
    let round = SkStroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    // Pen strokes: the width of every pen follows the pressure (one filled shape each).
    if s.pen && matches!(s.tool, Tool::Pencil | Tool::Charcoal | Tool::Marker | Tool::Eraser | Tool::Fineliner) {
        let lo = match s.tool {
            Tool::Pencil => 0.3,
            Tool::Charcoal => 0.35,
            Tool::Fineliner => 0.55,
            Tool::Marker => 0.6,
            _ => 0.5,
        };
        let size = w.max(min_w * 1.2);
        let Some(path) = weighted_shape(&s.pts, off, size, lo, false) else { return };
        match s.tool {
            Tool::Pencil | Tool::Charcoal => {
                let ch = s.tool == Tool::Charcoal;
                let g = grain.get(s.color, ch);
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.shader = Pattern::new(g.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, s.opacity, Transform::from_scale(0.5, 0.5));
                pm.fill_path(&path, &paint, FillRule::Winding, tf, mask);
                if ch {
                    if let Some(wide) = weighted_shape(&s.pts, off, size * 1.4, lo, false) {
                        paint.shader = Pattern::new(g.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, s.opacity * 0.45, Transform::from_scale(0.5, 0.5));
                        pm.fill_path(&wide, &paint, FillRule::Winding, tf, mask);
                    }
                }
            }
            Tool::Marker => {
                let mut paint = solid(color(s.color, s.opacity));
                paint.blend_mode = BlendMode::Multiply;
                pm.fill_path(&path, &paint, FillRule::Winding, tf, mask);
            }
            Tool::Eraser => {
                let mut paint = solid(color(0, 1.0));
                paint.blend_mode = BlendMode::DestinationOut;
                pm.fill_path(&path, &paint, FillRule::Winding, tf, mask);
            }
            _ => {
                pm.fill_path(&path, &solid(color(s.color, s.opacity)), FillRule::Winding, tf, mask);
            }
        }
        return;
    }
    match s.tool {
        Tool::Pencil | Tool::Charcoal => {
            let ch = s.tool == Tool::Charcoal;
            let Some(path) = smooth(&s.pts, off) else { return };
            let g = grain.get(s.color, ch);
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = Pattern::new(g.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, s.opacity, Transform::from_scale(0.5, 0.5));
            let st = SkStroke { width: if ch { w } else { w.max(min_w) }, ..round.clone() };
            pm.stroke_path(&path, &paint, &st, tf, mask);
            if ch {
                paint.shader = Pattern::new(g.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, s.opacity * 0.45, Transform::from_scale(0.5, 0.5));
                let st2 = SkStroke { width: w * 1.4, ..round.clone() };
                pm.stroke_path(&path, &paint, &st2, tf, mask);
            }
        }
        Tool::Marker => {
            let Some(path) = smooth(&s.pts, off) else { return };
            let mut paint = solid(color(s.color, s.opacity));
            paint.blend_mode = BlendMode::Multiply;
            pm.stroke_path(&path, &paint, &round, tf, mask);
        }
        Tool::Eraser => {
            let Some(path) = smooth(&s.pts, off) else { return };
            let mut paint = solid(color(0, 1.0));
            paint.blend_mode = BlendMode::DestinationOut;
            pm.stroke_path(&path, &paint, &round, tf, mask);
        }
        Tool::Brush => {
            if let Some(path) = brush_shape(&s.pts, off, w.max(min_w * 1.2)) {
                pm.fill_path(&path, &solid(color(s.color, s.opacity)), FillRule::Winding, tf, mask);
            }
        }
        Tool::Qalam => {
            if let Some(path) = qalam_shape(&s.pts, off, w.max(min_w * 1.2), s.pen, s.angle) {
                pm.fill_path(&path, &solid(color(s.color, s.opacity)), FillRule::Winding, tf, mask);
            }
        }
        Tool::Shape => {
            let a = s.pts[0];
            let b = s.pts[s.pts.len() - 1];
            let (l, t) = (a[0].min(b[0]) + off.0, a[1].min(b[1]) + off.1);
            let (r, bt) = (a[0].max(b[0]) + off.0, a[1].max(b[1]) + off.1);
            if let Some(rect) = Rect::from_ltrb(l, t, r.max(l + 0.01), bt.max(t + 0.01)) {
                if let Some(p) = PathBuilder::from_oval(rect) {
                    let st = SkStroke { width: w.max(min_w), ..round.clone() };
                    pm.stroke_path(&p, &solid(color(s.color, s.opacity)), &st, tf, mask);
                }
            }
        }
        Tool::Line => {
            let pts = [s.pts[0], s.pts[s.pts.len() - 1]];
            if let Some(p) = segment(pts[0], pts[1], off) {
                let st = SkStroke { width: w.max(min_w), ..round.clone() };
                pm.stroke_path(&p, &solid(color(s.color, s.opacity)), &st, tf, mask);
            }
        }
        Tool::Fineliner => {
            let Some(path) = smooth(&s.pts, off) else { return };
            let st = SkStroke { width: w.max(min_w), ..round.clone() };
            pm.stroke_path(&path, &solid(color(s.color, s.opacity)), &st, tf, mask);
        }
        Tool::Lasso | Tool::Hand | Tool::Colour => {}
    }
}

/// True when (x, y) is inside the polygon.
pub fn point_in_poly(x: f32, y: f32, poly: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = (poly[i][0], poly[i][1]);
        let (xj, yj) = (poly[j][0], poly[j][1]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi + 1e-9) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}
