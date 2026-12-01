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
            Tool::Qalam => "Arabic pen", // Nour's name for the Qalam (calligraphy chisel nib)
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
    80.0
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
    /// Arabic pen nib thickness in sheet px (0 = the old fixed 14 % of the width).
    #[serde(default)]
    pub nib_h: f32,
    /// The Arabic pen's ink effect.
    #[serde(default)]
    pub fx: crate::inkfx::InkFx,
    /// The Arabic pen's 3D relief (bump, light, shadow).
    #[serde(default)]
    pub relief: crate::inkfx::Relief,
    /// The Arabic pen's twist, tapered ends and splatter.
    #[serde(default)]
    pub shape: crate::inkfx::Shape,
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
pub(crate) fn resample(pts: &[[f32; 3]], off: (f32, f32), step: f32) -> Vec<[f32; 3]> {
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

/// Arc length along the stroke at every point.
fn arc_lengths(pts: &[[f32; 3]]) -> Vec<f32> {
    let mut s = vec![0.0f32; pts.len()];
    for i in 1..pts.len() {
        s[i] = s[i - 1] + ((pts[i][0] - pts[i - 1][0]).powi(2) + (pts[i][1] - pts[i - 1][1]).powi(2)).sqrt();
    }
    s
}

/// The stroke's two ends and its sharp turns (the teeth of س, the corner of د):
/// points where the direction over 2.5r before and after changes by more than 70°.
/// Measured over that distance so a trembling hand does not read as a corner.
fn corner_flags(pts: &[[f32; 3]], s: &[f32], r: f32) -> Vec<bool> {
    let n = pts.len();
    let mut fixed = vec![false; n];
    if n == 0 {
        return fixed;
    }
    fixed[0] = true;
    fixed[n - 1] = true;
    if n < 3 {
        return fixed;
    }
    let d = 2.5 * r;
    let mut turn = vec![0.0f32; n];
    let (mut j, mut k) = (0usize, 0usize);
    for i in 1..n - 1 {
        while j + 1 < i && s[i] - s[j + 1] >= d {
            j += 1;
        }
        k = k.max(i + 1);
        while k + 1 < n && s[k] - s[i] < d {
            k += 1;
        }
        let a = (pts[i][0] - pts[j][0], pts[i][1] - pts[j][1]);
        let b = (pts[k][0] - pts[i][0], pts[k][1] - pts[i][1]);
        let (la, lb) = ((a.0 * a.0 + a.1 * a.1).sqrt(), (b.0 * b.0 + b.1 * b.1).sqrt());
        if la > 1e-4 && lb > 1e-4 {
            turn[i] = ((a.0 * b.0 + a.1 * b.1) / (la * lb)).clamp(-1.0, 1.0).acos().to_degrees();
        }
    }
    for i in 1..n - 1 {
        if turn[i] > 70.0 && turn[i] >= turn[i - 1] && turn[i] > turn[i + 1] {
            fixed[i] = true;
        }
    }
    fixed
}

type V2 = (f32, f32);
fn v_sub(a: V2, b: V2) -> V2 {
    (a.0 - b.0, a.1 - b.1)
}
fn v_add(a: V2, b: V2) -> V2 {
    (a.0 + b.0, a.1 + b.1)
}
fn v_mul(a: V2, k: f32) -> V2 {
    (a.0 * k, a.1 * k)
}
fn v_dot(a: V2, b: V2) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn v_unit(a: V2) -> V2 {
    let l = v_dot(a, a).sqrt();
    if l > 1e-6 { (a.0 / l, a.1 / l) } else { (0.0, 0.0) }
}
fn bez_at(c: &[V2; 4], t: f32) -> V2 {
    let m = 1.0 - t;
    let (a, b, cc, d) = (m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t);
    (c[0].0 * a + c[1].0 * b + c[2].0 * cc + c[3].0 * d, c[0].1 * a + c[1].1 * b + c[2].1 * cc + c[3].1 * d)
}

/// One cubic through `d` (Schneider's least-squares fit, Graphics Gems 1990) with
/// the end tangents fixed: `t1` leaves the first point, `t2` points back into the
/// curve from the last.
fn bez_generate(d: &[V2], u: &[f32], t1: V2, t2: V2) -> [V2; 4] {
    let (first, last) = (d[0], d[d.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (p, &t) in d.iter().zip(u) {
        let m = 1.0 - t;
        let (b0, b1, b2, b3) = (m * m * m, 3.0 * t * m * m, 3.0 * t * t * m, t * t * t);
        let (a1, a2) = (v_mul(t1, b1), v_mul(t2, b2));
        c00 += v_dot(a1, a1);
        c01 += v_dot(a1, a2);
        c11 += v_dot(a2, a2);
        let tmp = v_sub(*p, v_add(v_mul(first, b0 + b1), v_mul(last, b2 + b3)));
        x0 += v_dot(a1, tmp);
        x1 += v_dot(a2, tmp);
    }
    let det = c00 * c11 - c01 * c01;
    let (mut al, mut ar) = if det.abs() > 1e-12 { ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det) } else { (0.0, 0.0) };
    let seg = v_dot(v_sub(last, first), v_sub(last, first)).sqrt();
    if al < 1e-6 * seg || ar < 1e-6 * seg {
        al = seg / 3.0;
        ar = seg / 3.0;
    }
    // a handle longer than the piece would make the curve loop; such a fit is wrong
    // anyway and gets split by the caller
    al = al.min(seg);
    ar = ar.min(seg);
    [first, v_add(first, v_mul(t1, al)), v_add(last, v_mul(t2, ar)), last]
}

/// Newton step that moves each parameter to the curve's nearest point.
fn bez_reparam(c: &[V2; 4], d: &[V2], u: &mut [f32]) {
    let q1 = [v_mul(v_sub(c[1], c[0]), 3.0), v_mul(v_sub(c[2], c[1]), 3.0), v_mul(v_sub(c[3], c[2]), 3.0)];
    let q2 = [v_mul(v_sub(q1[1], q1[0]), 2.0), v_mul(v_sub(q1[2], q1[1]), 2.0)];
    for (p, t) in d.iter().zip(u.iter_mut()) {
        let m = 1.0 - *t;
        let q = bez_at(c, *t);
        let d1 = v_add(v_add(v_mul(q1[0], m * m), v_mul(q1[1], 2.0 * m * *t)), v_mul(q1[2], *t * *t));
        let d2 = v_add(v_mul(q2[0], m), v_mul(q2[1], *t));
        let diff = v_sub(q, *p);
        let den = v_dot(d1, d1) + v_dot(diff, d2);
        if den.abs() > 1e-9 {
            *t = (*t - v_dot(diff, d1) / den).clamp(0.0, 1.0);
        }
    }
}

/// Fits `d` with as few cubics as stay within `tol` of it; each piece is returned
/// with the parameters of the points it covers (for carrying the pressure over).
fn fit_cubics(d: &[V2], t1: V2, t2: V2, tol: f32, depth: u32, out: &mut Vec<([V2; 4], usize, Vec<f32>)>, base: usize) {
    let n = d.len();
    if n == 2 {
        let l = v_dot(v_sub(d[1], d[0]), v_sub(d[1], d[0])).sqrt() / 3.0;
        out.push(([d[0], v_add(d[0], v_mul(t1, l)), v_add(d[1], v_mul(t2, l)), d[1]], base, vec![0.0, 1.0]));
        return;
    }
    let mut u: Vec<f32> = {
        let mut acc = vec![0.0f32; n];
        for i in 1..n {
            acc[i] = acc[i - 1] + v_dot(v_sub(d[i], d[i - 1]), v_sub(d[i], d[i - 1])).sqrt();
        }
        let total = acc[n - 1].max(1e-6);
        acc.iter().map(|a| a / total).collect()
    };
    let tol2 = tol * tol;
    let worst = |c: &[V2; 4], u: &[f32]| {
        let mut best = (0.0f32, n / 2);
        for i in 1..n - 1 {
            let e = v_sub(bez_at(c, u[i]), d[i]);
            let e2 = v_dot(e, e);
            if e2 >= best.0 {
                best = (e2, i);
            }
        }
        best
    };
    let mut c = bez_generate(d, &u, t1, t2);
    let (mut err, mut split) = worst(&c, &u);
    if err > tol2 && err < tol2 * 4.0 {
        for _ in 0..4 {
            bez_reparam(&c, d, &mut u);
            c = bez_generate(d, &u, t1, t2);
            (err, split) = worst(&c, &u);
            if err <= tol2 {
                break;
            }
        }
    }
    if err <= tol2 || depth > 24 {
        out.push((c, base, u));
        return;
    }
    let split = split.clamp(1, n - 2);
    let tc = v_unit(v_sub(d[split - 1], d[split + 1]));
    fit_cubics(&d[..=split], t1, tc, tol, depth + 1, out, base);
    fit_cubics(&d[split..], v_mul(tc, -1.0), t2, tol, depth + 1, out, base + split);
}

/// Smooths a stroke the way vector calligraphy apps settle a drawn letter: its path
/// is refitted with a few smooth curves that stay within `tol` of what was drawn,
/// broken at the sharp turns so tooth tips and corners stay sharp. Only the small
/// waves go; the letter keeps its shape. Returns the path sampled about every unit,
/// with the pen pressure carried over.
pub fn fit_curves(pts: &[[f32; 3]], tol: f32, reach: f32) -> Vec<[f32; 3]> {
    // the stroke as it is drawn (the same curve through its points, densely), so a
    // stroke with few, far-apart points (a fast flick) is fitted as it looks
    let dense = resample(pts, (0.0, 0.0), (tol * 0.5).clamp(0.5, 2.0));
    let mut p: Vec<[f32; 3]> = Vec::with_capacity(dense.len());
    for q in &dense {
        if p.last().is_none_or(|l: &[f32; 3]| (q[0] - l[0]).abs() + (q[1] - l[1]).abs() > 1e-3) {
            p.push(*q);
        }
    }
    let n = p.len();
    if n < 3 {
        return p;
    }
    let s = arc_lengths(&p);
    let fixed = corner_flags(&p, &s, reach);
    let d: Vec<V2> = p.iter().map(|q| (q[0], q[1])).collect();
    // an end tangent read over a short stretch, not from the one nearest point
    let tangent = |from: usize, towards_end: bool, stop: usize| -> V2 {
        let want = (reach * 2.0).min(((s[stop] - s[from]).abs()) / 3.0).max(1e-3);
        let mut j = from;
        loop {
            let next = if towards_end { j + 1 } else { j.wrapping_sub(1) };
            if (towards_end && next > stop) || (!towards_end && (j == 0 || next < stop)) {
                break;
            }
            j = next;
            if (s[j] - s[from]).abs() >= want {
                break;
            }
        }
        v_unit(v_sub(d[j], d[from]))
    };
    let mut pieces: Vec<([V2; 4], usize, Vec<f32>)> = vec![];
    let mut a = 0usize;
    for b in 1..n {
        if !fixed[b] {
            continue;
        }
        let t1 = tangent(a, true, b);
        let t2 = tangent(b, false, a);
        fit_cubics(&d[a..=b], t1, t2, tol, 0, &mut pieces, a);
        a = b;
    }
    let mut out: Vec<[f32; 3]> = vec![];
    for (c, base, u) in &pieces {
        let len = (v_dot(v_sub(c[1], c[0]), v_sub(c[1], c[0])).sqrt()
            + v_dot(v_sub(c[2], c[1]), v_sub(c[2], c[1])).sqrt()
            + v_dot(v_sub(c[3], c[2]), v_sub(c[3], c[2])).sqrt())
        .max(1e-3);
        let k = len.ceil().max(1.0) as usize;
        for j in 0..k {
            let t = j as f32 / k as f32;
            let (x, y) = bez_at(c, t);
            // pressure: between the drawn points whose parameters bracket t
            let i = u.partition_point(|&v| v <= t).clamp(1, u.len() - 1);
            let (u0, u1) = (u[i - 1], u[i]);
            let f = if u1 > u0 { ((t - u0) / (u1 - u0)).clamp(0.0, 1.0) } else { 0.0 };
            let pr = p[base + i - 1][2] + (p[base + i][2] - p[base + i - 1][2]) * f;
            out.push([x, y, pr]);
        }
    }
    out.push(p[n - 1]);
    out
}

/// Unit axes `(nib_dir, nib_perp)` for a Qalam nib at `angle_deg` degrees, measured
/// the way calligraphers give a pen angle: from the writing line, counter-clockwise,
/// so 80° is a nib rising to the right ("/"). The sheet's y runs downwards.
pub fn qalam_nib_axes(angle_deg: f32) -> ((f32, f32), (f32, f32)) {
    let rad = angle_deg.to_radians();
    let (nx, ny) = (rad.cos(), -rad.sin());
    ((nx, ny), (-ny, nx))
}

/// How far (sheet units) the Smooth button lets a Qalam path move: about a tenth of
/// the nib, so the letter keeps its shape (see fit_curves).
pub fn qalam_fit_tol(size: f32) -> f32 {
    (size * 0.1).clamp(0.8, 3.0)
}

/// How far (sheet units) the Qalam's own smoothing reaches for a nib of `size`.
pub fn qalam_steady_reach(size: f32) -> f32 {
    (size * 0.2).clamp(1.0, 4.0)
}

/// Takes the hand's tremble out of a stroke without rounding it off: each point
/// moves to the weighted average of its neighbours within `r` along the stroke.
/// The window is symmetric and narrows to nothing at the two ends and at sharp
/// turns (the teeth of س, the corner of د), so those stay exactly where they were
/// drawn. Light enough to run on every frame, so the letter looks the same while
/// drawing and after the pen lifts.
pub fn steady(pts: &[[f32; 3]], r: f32) -> Vec<[f32; 3]> {
    let n = pts.len();
    if n < 3 || r <= 0.0 {
        return pts.to_vec();
    }
    let s = arc_lengths(pts);
    let fixed = corner_flags(pts, &s, r);
    let mut out = pts.to_vec();
    let mut a = 0usize;
    for b in 1..n {
        if !fixed[b] {
            continue;
        }
        for i in a + 1..b {
            let h = (3.0 * r).min(s[i] - s[a]).min(s[b] - s[i]);
            if h < 1e-3 {
                continue;
            }
            let sig = r.min(h / 2.0).max(1e-3);
            let (mut wx, mut wy, mut wt) = (0.0f32, 0.0f32, 0.0f32);
            let mut q = i;
            while q > a && s[i] - s[q - 1] <= h {
                q -= 1;
            }
            while q <= b && s[q] - s[i] <= h {
                let ds = s[q] - s[i];
                let w = (-(ds * ds) / (2.0 * sig * sig)).exp();
                wx += pts[q][0] * w;
                wy += pts[q][1] * w;
                wt += w;
                q += 1;
            }
            if wt > 0.0 {
                out[i][0] = wx / wt;
                out[i][1] = wy / wt;
            }
        }
        a = b;
    }
    out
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
            let nib_h = if s.nib_h > 0.0 { s.nib_h.max(min_w * 0.6) } else { 0.0 };
            crate::inkfx::render_qalam(pm, s, tf, mask, off, w.max(min_w * 1.2), nib_h);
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

#[cfg(test)]
mod fit_tests {
    fn length(p: &[[f32; 3]]) -> f32 {
        p.windows(2).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).sum()
    }

    /// Smooth must keep a stroke where it was drawn: no loops, no running back,
    /// close to the drawn curve, about as long (a four-point flick once looped).
    #[test]
    fn smoothing_keeps_the_stroke() {
        let cases: Vec<Vec<[f32; 3]>> = vec![
            vec![[168.0, 561.0, 0.6], [336.0, 617.0, 0.6], [505.0, 561.0, 0.6], [673.0, 673.0, 0.6]],
            (0..200).map(|i| { let t = i as f32 / 199.0; [100.0 + 600.0 * t, 400.0 + 60.0 * (t * 9.0).sin() + ((i * 7919) % 13) as f32 * 0.15, 0.6] }).collect(),
            vec![[0.0, 0.0, 0.6], [200.0, 0.0, 0.6], [200.0, 200.0, 0.6]],
        ];
        for (n, pts) in cases.iter().enumerate() {
            for tol in [0.8f32, 3.0, 11.0] {
                let drawn = super::resample(pts, (0.0, 0.0), 0.5);
                let out = super::fit_curves(pts, tol, 4.0);
                let (ld, lo) = (length(&drawn), length(&out));
                assert!(lo <= ld * 1.02 + 1.0 && lo >= ld * 0.85, "case {n} tol {tol}: length {lo} vs drawn {ld}");
                for q in &out {
                    let d = drawn.iter().map(|p| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()).fold(f32::MAX, f32::min);
                    assert!(d <= tol * 1.5 + 1.0, "case {n} tol {tol}: a point {d} away from the drawn stroke");
                }
            }
        }
    }
}
