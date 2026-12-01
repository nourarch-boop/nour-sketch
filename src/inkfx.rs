//! The Arabic pen's ink: a flat reed nib swept along the stroke, and the effects
//! that can live inside it (dry reed, last ink, wet ink, gold, outline, split nib,
//! rough paper, ink bleed, ebru).
//!
//! Every effect is built from the same idea: the nib, or a slice of it, dragged
//! along the steadied path. Streaks, dry ends, ribbons and contours are slices of
//! the nib, so they follow the reed exactly as a real one would. All of it is
//! decided by the stroke itself (a seed from its first point, distances along it),
//! so the ink looks the same while drawing, after lifting, on screen and in exports.

use serde::{Deserialize, Serialize};
use tiny_skia::{BlendMode, Color, FillRule, LineCap, Mask, Paint, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Transform};
use tiny_skia::Stroke as SkStroke;

use crate::draw::{color, lerp_stops, solid};
use crate::stroke::{qalam_nib_axes, qalam_steady_reach, resample, steady, Stroke};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InkFx {
    #[default]
    Plain,
    DryReed,
    LastInk,
    WetInk,
    Gold,
    Outline,
    SplitNib,
    RoughPaper,
    Bleed,
    Ebru,
    /// A wide flat brush: fresh dark ink thinning into bristle streaks, pigment at its edges.
    Bristle,
    /// Translucent colour with a darker drying rim and a dry-brush start.
    Watercolour,
    /// Stained-glass facets cut across the stroke, in five colours.
    Mosaic,
}

impl InkFx {
    pub const ALL: [InkFx; 13] = [
        InkFx::Plain,
        InkFx::DryReed,
        InkFx::LastInk,
        InkFx::WetInk,
        InkFx::Gold,
        InkFx::Outline,
        InkFx::SplitNib,
        InkFx::RoughPaper,
        InkFx::Bleed,
        InkFx::Ebru,
        InkFx::Bristle,
        InkFx::Watercolour,
        InkFx::Mosaic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            InkFx::Plain => "Plain",
            InkFx::DryReed => "Dry reed",
            InkFx::LastInk => "Last ink",
            InkFx::WetInk => "Wet ink",
            InkFx::Gold => "Gold",
            InkFx::Outline => "Outline",
            InkFx::SplitNib => "Split nib",
            InkFx::RoughPaper => "Rough paper",
            InkFx::Bleed => "Ink bleed",
            InkFx::Ebru => "Ebru",
            InkFx::Bristle => "Bristle",
            InkFx::Watercolour => "Watercolour",
            InkFx::Mosaic => "Mosaic",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            InkFx::Plain => "plain",
            InkFx::DryReed => "dry",
            InkFx::LastInk => "last",
            InkFx::WetInk => "wet",
            InkFx::Gold => "gold",
            InkFx::Outline => "outline",
            InkFx::SplitNib => "split",
            InkFx::RoughPaper => "grain",
            InkFx::Bleed => "bleed",
            InkFx::Ebru => "ebru",
            InkFx::Bristle => "bristle",
            InkFx::Watercolour => "water",
            InkFx::Mosaic => "mosaic",
        }
    }

    pub fn from_key(k: &str) -> Option<InkFx> {
        InkFx::ALL.iter().copied().find(|f| f.key() == k.trim().to_lowercase())
    }
}

/// Gives an Arabic pen letter life: it rises off the paper (bump), a light from the
/// top left shows its relief (light), and it drops a shadow on the paper (shadow).
/// Each runs 0 … 1 (bump up to 1.5); 0 turns that part off. Works with every ink.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Relief {
    /// How high the letter rises off the paper.
    pub bump: f32,
    /// How strongly the light shows the relief: bright faces toward it, shade away.
    pub light: f32,
    /// How dark the shadow the letter drops on the paper.
    pub shadow: f32,
    /// Where the light comes from, in degrees (135 = top left).
    pub light_from: f32,
}

impl Default for Relief {
    fn default() -> Self {
        Relief { bump: 0.0, light: 0.0, shadow: 0.0, light_from: 135.0 }
    }
}

impl Relief {
    pub fn is_on(&self) -> bool {
        self.bump > 0.0 || self.shadow > 0.0
    }
}

/// How the Arabic pen's stroke is shaped beyond its nib: the nib rolling with the
/// turns (twist, 0 = fixed angle, 1 = turns fully with the stroke), tapered ends
/// (in nib widths; 0 = none) and ink flicked off the reed (splatter, 0 … 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub twist: f32,
    pub taper_in: f32,
    pub taper_out: f32,
    pub splatter: f32,
}

/// A ready-made Arabic pen: nib, ink effect, 3D, shape, colour and opacity together,
/// each one a technique studied from calligraphy references.
/// Rotation (the nib rolling with the stroke) is never part of a preset: it stays
/// the writer's own choice (the ROTATE setting), off unless turned on.
pub struct Preset {
    pub name: &'static str,
    pub nib_w: f32,
    pub nib_h: f32,
    pub angle: f32,
    pub fx: InkFx,
    pub relief: Relief,
    pub shape: Shape,
    pub ink: u32,
    pub ink_name: &'static str,
    pub opacity: u32,
}

const FLAT: Relief = Relief { bump: 0.0, light: 0.0, shadow: 0.0, light_from: 135.0 };
const NO_SHAPE: Shape = Shape { twist: 0.0, taper_in: 0.0, taper_out: 0.0, splatter: 0.0 };
const SMOKE: Shape = Shape { twist: 0.0, taper_in: 2.5, taper_out: 6.0, splatter: 0.0 };

pub const PRESETS: [Preset; 10] = [
    // the reed pen as it is: a crisp Naskh nib
    Preset { name: "Naskh", nib_w: 18.0, nib_h: 2.5, angle: 80.0, fx: InkFx::Plain, relief: FLAT, shape: NO_SHAPE, ink: 0x1d1d22, ink_name: "Ink black", opacity: 100 },
    // the video's reed running dry: streaks with the nib, a stepped end
    Preset { name: "Dry reed", nib_w: 26.0, nib_h: 3.0, angle: 80.0, fx: InkFx::DryReed, relief: FLAT, shape: NO_SHAPE, ink: 0x1d1d22, ink_name: "Ink black", opacity: 100 },
    // illumination: raised gold with a dark contour
    Preset { name: "Gold leaf", nib_w: 24.0, nib_h: 3.5, angle: 80.0, fx: InkFx::Gold, relief: Relief { bump: 0.8, light: 0.9, shadow: 0.55, light_from: 135.0 }, shape: NO_SHAPE, ink: 0x2a1d0e, ink_name: "Sepia", opacity: 100 },
    // calligraffiti: a wide flat brush rolling into ribbons, bristles, flicked drops
    Preset { name: "Calligraffiti", nib_w: 44.0, nib_h: 3.0, angle: 65.0, fx: InkFx::Bristle, relief: FLAT, shape: Shape { twist: 0.0, taper_in: 0.0, taper_out: 0.0, splatter: 0.6 }, ink: 0x1e4d5c, ink_name: "Petrol", opacity: 95 },
    // watercolour: translucent colour, a drying rim, a dry-brush start
    Preset { name: "Watercolour", nib_w: 40.0, nib_h: 3.5, angle: 70.0, fx: InkFx::Watercolour, relief: FLAT, shape: Shape { twist: 0.0, taper_in: 0.0, taper_out: 0.0, splatter: 0.25 }, ink: 0xe5761c, ink_name: "Saffron", opacity: 92 },
    // mosaic: stained-glass facets in five colours
    Preset { name: "Mosaic", nib_w: 30.0, nib_h: 4.0, angle: 80.0, fx: InkFx::Mosaic, relief: FLAT, shape: NO_SHAPE, ink: 0x34288a, ink_name: "Indigo", opacity: 100 },
    // smoke: swashes that swell and taper to points
    Preset { name: "Smoke", nib_w: 30.0, nib_h: 1.5, angle: 35.0, fx: InkFx::Plain, relief: FLAT, shape: SMOKE, ink: 0x2c3540, ink_name: "Slate", opacity: 100 },
    Preset { name: "Smoke outline", nib_w: 30.0, nib_h: 1.5, angle: 35.0, fx: InkFx::Outline, relief: FLAT, shape: SMOKE, ink: 0x2c3540, ink_name: "Slate", opacity: 100 },
    // a glazed tile: marbling with relief
    Preset { name: "Ebru tile", nib_w: 28.0, nib_h: 3.5, angle: 80.0, fx: InkFx::Ebru, relief: Relief { bump: 0.6, light: 0.8, shadow: 0.45, light_from: 135.0 }, shape: NO_SHAPE, ink: 0x1f3f8f, ink_name: "Lapis", opacity: 100 },
    // one dip of ink and a flick at the end
    Preset { name: "Ink splash", nib_w: 30.0, nib_h: 3.0, angle: 80.0, fx: InkFx::LastInk, relief: FLAT, shape: Shape { twist: 0.0, taper_in: 0.0, taper_out: 0.0, splatter: 0.8 }, ink: 0x15171c, ink_name: "Ink black", opacity: 100 },
];

type P = (f32, f32);

/// The nib along the stroke: samples every small step, the distance along the
/// stroke at each, the nib's two axes and its half width / half thickness there.
pub struct Nib {
    s: Vec<[f32; 3]>,
    arc: Vec<f32>,
    /// The nib's axes at each sample (they turn when the stroke has twist).
    n: Vec<P>,
    t: Vec<P>,
    hw: Vec<f32>,
    ht: Vec<f32>,
    /// How broadside the nib moves at each sample: 1 when it travels across its
    /// width (the thick strokes), 0 when it slides along its own length (hairlines).
    /// Where it slides lengthwise every part of the reed passes over the same line,
    /// so a dry lane is refilled by the others and leaves no streak.
    broad: Vec<f32>,
}

fn push_quad(pb: &mut PathBuilder, q: [P; 4]) {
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
}

impl Nib {
    pub fn new(pts: &[[f32; 3]], off: P, size: f32, pen: bool, angle: f32, nib_h: f32, shape: &Shape) -> Option<Nib> {
        let pts = steady(pts, qalam_steady_reach(size));
        let s = resample(&pts, off, (size * 0.18).clamp(0.4, 2.0));
        if s.is_empty() {
            return None;
        }
        let last = s.len() - 1;
        let mut arc = vec![0.0f32; s.len()];
        for i in 1..s.len() {
            arc[i] = arc[i - 1] + ((s[i][0] - s[i - 1][0]).powi(2) + (s[i][1] - s[i - 1][1]).powi(2)).sqrt();
        }
        let len = arc[last];
        // the stroke's direction at each sample (degrees, y up), unwrapped
        let dir_at = |i: usize| {
            let (a, b) = (s[i.saturating_sub(3)], s[(i + 3).min(last)]);
            (-(b[1] - a[1])).atan2(b[0] - a[0]).to_degrees()
        };
        let mut angles = vec![angle; s.len()];
        if shape.twist > 0.0 && s.len() > 4 {
            // the nib rolls with the stroke's turns, measured from where it set off
            let i0 = arc.partition_point(|&v| v < size * 0.5).min(last);
            let mut prev = dir_at(i0);
            let mut turned = 0.0f32;
            let mut raw = vec![0.0f32; s.len()];
            for (i, r) in raw.iter_mut().enumerate().skip(i0 + 1) {
                let d = dir_at(i);
                let mut dd = d - prev;
                while dd > 180.0 {
                    dd -= 360.0;
                }
                while dd < -180.0 {
                    dd += 360.0;
                }
                // a sharp reversal (a tooth's tip) does not spin the brush round
                if dd.abs() > 110.0 {
                    dd = 0.0;
                }
                turned += dd;
                prev = d;
                *r = turned;
            }
            // eased over about a nib width so the roll is smooth
            let reach = size.max(1.0);
            let mut j0 = 0usize;
            let mut acc = 0.0f32;
            let mut sum = vec![0.0f32; s.len() + 1];
            for i in 0..s.len() {
                acc += raw[i];
                sum[i + 1] = acc;
            }
            let mut j1 = 0usize;
            for i in 0..s.len() {
                while j0 < i && arc[i] - arc[j0] > reach {
                    j0 += 1;
                }
                j1 = j1.max(i);
                while j1 + 1 < s.len() && arc[j1 + 1] - arc[i] <= reach {
                    j1 += 1;
                }
                let avg = (sum[j1 + 1] - sum[j0]) / (j1 + 1 - j0) as f32;
                angles[i] = angle + shape.twist * avg;
            }
        }
        let axes: Vec<(P, P)> = angles.iter().map(|a| qalam_nib_axes(*a)).collect();
        // tapered ends: the nib narrows to a point over taper_in / taper_out nib widths
        let ease = |x: f32| x.clamp(0.0, 1.0).powf(0.6).max(0.03);
        let (mut hw, mut ht) = (Vec::with_capacity(s.len()), Vec::with_capacity(s.len()));
        for (i, p) in s.iter().enumerate() {
            let w_scale = if pen { 0.75 + 0.25 * p[2].clamp(0.0, 1.0) } else { 1.0 };
            // (a short stroke, like a dot, keeps its body: the narrowing takes at most
            // 40 % of the stroke at the start and 60 % at the end)
            let mut k = 1.0;
            if shape.taper_in > 0.0 {
                k *= ease(arc[i] / (shape.taper_in * size).min(len * 0.4).max(1e-3));
            }
            if shape.taper_out > 0.0 {
                k *= ease((len - arc[i]) / (shape.taper_out * size).min(len * 0.6).max(1e-3));
            }
            let h = size * 0.5 * w_scale * k;
            hw.push(h);
            let base_t = if nib_h > 0.0 { nib_h * 0.5 * w_scale } else { size * 0.5 * w_scale * 0.14 };
            ht.push((base_t * k.max(0.25)).max(0.1));
        }
        let broad = (0..s.len())
            .map(|i| {
                let (a, b) = (s[i.saturating_sub(2)], s[(i + 2).min(last)]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l = (dx * dx + dy * dy).sqrt();
                let n = axes[i].0;
                if l < 1e-4 { 1.0 } else { ((dx * n.1 - dy * n.0) / l).abs() }
            })
            .collect();
        let (n, t) = axes.into_iter().unzip();
        Some(Nib { s, arc, n, t, hw, ht, broad })
    }

    fn last(&self) -> usize {
        self.s.len() - 1
    }

    fn len(&self) -> f32 {
        self.arc[self.last()]
    }

    fn width(&self) -> f32 {
        self.hw.iter().fold(0.0f32, |a, b| a.max(*b)) * 2.0
    }

    /// The sample at distance `a` along the stroke.
    fn index_at(&self, a: f32) -> usize {
        self.arc.partition_point(|&v| v <= a).saturating_sub(1).min(self.last())
    }

    /// The corners of a slice of the nib at sample i: along the nib from u0 to u1
    /// (−1 … 1 of its half width), its thickness scaled by tk, pulled in by m all round.
    fn corners(&self, i: usize, u0: f32, u1: f32, tk: f32, m: f32) -> [P; 4] {
        let p = self.s[i];
        let ht = (self.ht[i] * tk - m).max(0.02);
        let a = u0 * self.hw[i] + m;
        let b = (u1 * self.hw[i] - m).max(a + 0.02);
        let (n, t) = (self.n[i], self.t[i]);
        [
            (p[0] + n.0 * a - t.0 * ht, p[1] + n.1 * a - t.1 * ht),
            (p[0] + n.0 * b - t.0 * ht, p[1] + n.1 * b - t.1 * ht),
            (p[0] + n.0 * b + t.0 * ht, p[1] + n.1 * b + t.1 * ht),
            (p[0] + n.0 * a + t.0 * ht, p[1] + n.1 * a + t.1 * ht),
        ]
    }

    /// The area a slice of the nib passes over from sample i0 to i1: the slice at
    /// every sample plus the band each of its edges sweeps to the next one.
    /// `slice(i)` gives (u0, u1, tk) there; `m` pulls the slice in (negative: out).
    fn sweep(&self, pb: &mut PathBuilder, i0: usize, i1: usize, m: f32, slice: impl Fn(usize) -> (f32, f32, f32)) {
        let mut prev: Option<[P; 4]> = None;
        for i in i0..=i1.min(self.last()) {
            let (u0, u1, tk) = slice(i);
            let c = self.corners(i, u0, u1, tk, m);
            push_quad(pb, c);
            if let Some(q) = prev {
                for e in 0..4 {
                    let f = (e + 1) % 4;
                    push_quad(pb, [q[e], q[f], c[f], c[e]]);
                }
            }
            prev = Some(c);
        }
    }

    fn whole(&self, m: f32) -> Option<tiny_skia::Path> {
        let mut pb = PathBuilder::new();
        self.sweep(&mut pb, 0, self.last(), m, |_| (-1.0, 1.0, 1.0));
        pb.finish()
    }

    /// Bounds of the ink in sheet units (with room for fibres and halos).
    fn bounds(&self, pad: f32) -> (f32, f32, f32, f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (i, p) in self.s.iter().enumerate() {
            let r = self.hw[i] + self.ht[i] + pad;
            x0 = x0.min(p[0] - r);
            y0 = y0.min(p[1] - r);
            x1 = x1.max(p[0] + r);
            y1 = y1.max(p[1] + r);
        }
        (x0, y0, x1, y1)
    }
}

// ------------------------------------------------------------------ randomness

/// A repeatable random number in 0 … 1 from three integers.
fn hash(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77).rotate_left(13) ^ c.wrapping_mul(0xC2B2_AE3D).rotate_left(7);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

fn seed_of(s: &Stroke) -> u32 {
    let p = s.pts.first().copied().unwrap_or([0.0, 0.0, 0.0]);
    ((p[0] * 8.0) as i32 as u32).wrapping_mul(73_856_093) ^ ((p[1] * 8.0) as i32 as u32).wrapping_mul(19_349_663)
}

/// Smooth value noise in 0 … 1 (sheet units in, so the paper's grain stays put).
fn vnoise(x: f32, y: f32, salt: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |dx: i32, dy: i32| hash((xi as i32 + dx) as u32, (yi as i32 + dy) as u32, salt);
    let a = h(0, 0) + (h(1, 0) - h(0, 0)) * sx;
    let b = h(0, 1) + (h(1, 1) - h(0, 1)) * sx;
    a + (b - a) * sy
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb(hex: u32) -> (f32, f32, f32) {
    (((hex >> 16) & 255) as f32, ((hex >> 8) & 255) as f32, (hex & 255) as f32)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let (a, b) = (rgb(a), rgb(b));
    let c = |x: f32, y: f32| (x + (y - x) * t).round().clamp(0.0, 255.0) as u32;
    (c(a.0, b.0) << 16) | (c(a.1, b.1) << 8) | c(a.2, b.2)
}

fn paint(c: Color, mode: BlendMode) -> Paint<'static> {
    let mut p = solid(c);
    p.blend_mode = mode;
    p
}

// ------------------------------------------------------------------ the effects

/// Thin dry streaks running with the nib, and lanes that give out at the end.
/// `dry(a)` is how dry the reed is at distance a (0 = full of ink, 1 = dry).
/// A streak is the trail of a hairline gap along the nib's edge (a slot with no
/// thickness of its own): wide where the nib moves broadside, closing up where it
/// moves along itself, since the rest of the reed refills that line. Pointed ends.
fn dry_streaks(nib: &Nib, seed: u32, dry: &dyn Fn(f32) -> f32, ragged_end: f32) -> Option<tiny_skia::Path> {
    let w = nib.width();
    let len = nib.len();
    if len < 1.0 {
        return None;
    }
    let lanes = ((w / 2.2).round() as usize).clamp(8, 28);
    let cell = (w * 1.0).max(4.0);
    let cells = (len / cell).ceil() as u32 + 1;
    let show = |i: usize| smoothstep(0.3, 0.7, nib.broad[i]);
    let mut pb = PathBuilder::new();
    for j in 0..lanes as u32 {
        let u = -0.95 + 1.9 * (j as f32 + 0.2 + 0.6 * hash(seed, j, 7_777)) / lanes as f32;
        // the slot's width, as a share of the nib's half width
        let gw = (0.03 * w).clamp(0.25, 2.0) * (0.5 + 1.1 * hash(seed, j, 991)) / (w * 0.5);
        for c in 0..cells {
            let a0 = (c as f32 + hash(seed, j, c + 50_000)) * cell;
            if a0 >= len {
                continue;
            }
            let d = dry(a0);
            if hash(seed, j, c + 1) > 0.06 + 0.34 * d {
                continue;
            }
            let a1 = (a0 + cell * (0.4 + 3.2 * hash(seed, j, c + 90_000)) * (0.5 + d)).min(len);
            let (i0, i1) = (nib.index_at(a0), nib.index_at(a1));
            if i1 <= i0 || a1 - a0 < 0.6 {
                continue;
            }
            let span = (a1 - a0).max(1e-3);
            nib.sweep(&mut pb, i0, i1, 0.0, |i| {
                let t = ((nib.arc[i] - a0) / span).clamp(0.0, 1.0);
                let h = gw * 0.5 * (t * (1.0 - t) * 4.0).clamp(0.0, 1.0).powf(0.7) * (0.4 + 0.6 * show(i));
                (u - h, u + h.max(0.0005), 0.0)
            });
        }
    }
    // the dry end: bands of the reed give out one after another, in steps
    let end_broad = show(nib.last());
    // (a dot or a short touch keeps its end: the reed has not run dry yet)
    if ragged_end > 0.0 && end_broad > 0.05 && len > w * 2.5 {
        let bands = (lanes / 3).clamp(4, 9) as u32;
        for b in 0..bands {
            if hash(seed, b, 4_242) > 0.6 {
                continue;
            }
            let cut = (cell * (0.1 + 1.3 * hash(seed, b, 4_343)) * ragged_end * end_broad).min(len * 0.3);
            if cut < 0.5 {
                continue;
            }
            let i0 = nib.index_at(len - cut);
            let (u0, u1) = (-1.02 + 2.04 * b as f32 / bands as f32, -1.02 + 2.04 * (b + 1) as f32 / bands as f32);
            nib.sweep(&mut pb, i0, nib.last(), 0.0, |_| (u0, u1, 1.4));
        }
    }
    pb.finish()
}

/// Draws one Arabic pen stroke with its ink effect.
pub fn render_qalam(pm: &mut PixmapMut, s: &Stroke, tf: Transform, mask: Option<&Mask>, off: P, size: f32, nib_h: f32) {
    let Some(nib) = Nib::new(&s.pts, off, size, s.pen, s.angle, nib_h, &s.shape) else { return };
    let rel = s.relief;
    if s.fx == InkFx::Plain && !rel.is_on() && s.shape.splatter <= 0.0 {
        if let Some(path) = nib.whole(0.0) {
            pm.fill_path(&path, &solid(color(s.color, s.opacity)), FillRule::Winding, tf, mask);
        }
        return;
    }
    // every effect is drawn into a small layer the size of the stroke, then laid on
    let w = nib.width();
    let (_, _, rel_pad) = relief_sizes(&rel, w);
    let splat_pad = if s.shape.splatter > 0.0 { w * 3.6 } else { 0.0 };
    let (bx0, by0, bx1, by1) = nib.bounds(w * 0.35 + 2.0 + rel_pad + splat_pad);
    let (px0, py0) = (bx0 * tf.sx + tf.tx, by0 * tf.sy + tf.ty);
    let (px1, py1) = (bx1 * tf.sx + tf.tx, by1 * tf.sy + tf.ty);
    let x0 = px0.min(px1).floor().max(0.0) as i32;
    let y0 = py0.min(py1).floor().max(0.0) as i32;
    let x1 = (px0.max(px1).ceil() as i32).min(pm.width() as i32);
    let y1 = (py0.max(py1).ceil() as i32).min(pm.height() as i32);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let Some(mut layer) = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32) else { return };
    let lt = tf.post_translate(-x0 as f32, -y0 as f32);
    let seed = seed_of(s);
    let ink = s.color;
    {
        let mut lp = layer.as_mut();
        draw_fx(&mut lp, &nib, s.fx, ink, seed, lt);
    }
    // the per-pixel inks work on the finished layer
    match s.fx {
        InkFx::RoughPaper => grain(&mut layer, lt, (x0, y0), seed),
        InkFx::WetInk => mottle(&mut layer, lt),
        InkFx::Ebru => ebru(&mut layer, lt, ink),
        InkFx::Gold => {
            gold_shade(&mut layer, lt, w, if rel.is_on() { rel.light_from } else { 135.0 });
            gold_finish(&mut layer.as_mut(), &nib, ink, seed, lt);
        }
        InkFx::Bristle | InkFx::Watercolour | InkFx::Mosaic => brush_shade(&mut layer, &nib, lt, s.fx, ink, seed),
        _ => {}
    }
    if s.shape.splatter > 0.0 {
        splatter(&mut layer.as_mut(), &nib, if s.fx == InkFx::Mosaic { MOSAIC[0] } else { ink }, seed, s.shape.splatter, lt);
    }
    if rel.is_on() {
        relief(&mut layer, lt, &rel, w);
    }
    let pp = PixmapPaint { opacity: s.opacity.clamp(0.0, 1.0), ..Default::default() };
    pm.draw_pixmap(x0, y0, layer.as_ref(), &pp, Transform::identity(), mask);
}

fn draw_fx(lp: &mut PixmapMut, nib: &Nib, fx: InkFx, ink: u32, seed: u32, lt: Transform) {
    let w = nib.width();
    let len = nib.len();
    let fill = |lp: &mut PixmapMut, path: &Option<tiny_skia::Path>, c: Color, mode: BlendMode| {
        if let Some(p) = path {
            lp.fill_path(p, &paint(c, mode), FillRule::Winding, lt, None);
        }
    };
    match fx {
        InkFx::Plain => fill(lp, &nib.whole(0.0), color(ink, 1.0), BlendMode::SourceOver),

        // the reed from the reference: streaks with the nib, a dry stepped end
        InkFx::DryReed => {
            fill(lp, &nib.whole(0.0), color(ink, 1.0), BlendMode::SourceOver);
            let wd = w;
            let dry = move |a: f32| 0.35 + 0.55 * (1.0 - (-a / (24.0 * wd)).exp());
            fill(lp, &dry_streaks(nib, seed, &dry, 1.0), color(0, 1.0), BlendMode::DestinationOut);
        }

        // one dip of ink: full at the start, thinning and drying along the stroke
        InkFx::LastInk => {
            let load = |a: f32| 0.42 + 0.58 * (-a / (30.0 * w)).exp();
            let chunk = (w * 0.6).max(3.0);
            let mut a = 0.0f32;
            while a < len + 1e-3 {
                let (i0, i1) = (nib.index_at(a).saturating_sub(1), nib.index_at(a + chunk));
                let mut pb = PathBuilder::new();
                nib.sweep(&mut pb, i0, i1.max(i0), 0.0, |_| (-1.0, 1.0, 1.0));
                fill(lp, &pb.finish(), color(ink, load(a + chunk * 0.5)), BlendMode::Source);
                a += chunk;
            }
            let dry = |a: f32| (1.0 - load(a)) * 1.6;
            let end = 0.5 + (1.0 - load(len)) * 1.8;
            fill(lp, &dry_streaks(nib, seed ^ 0x51ED, &dry, end), color(0, 1.0), BlendMode::DestinationOut);
        }

        // wet ink: a dark, glossy body that is darker still where it pools at the edges
        // and where the reed rested at the start and end
        InkFx::WetInk => {
            let m = (0.05 * w).clamp(0.3, 2.0);
            fill(lp, &nib.whole(0.0), color(mix(ink, 0x000000, 0.25), 1.0), BlendMode::SourceOver);
            fill(lp, &nib.whole(m), color(ink, 0.93), BlendMode::Source);
            let pool = (w * 0.55).min(len * 0.3);
            let mut pb = PathBuilder::new();
            nib.sweep(&mut pb, 0, nib.index_at(pool), m * 0.5, |i| {
                let k = 1.0 - (nib.arc[i] / pool.max(1e-3)).clamp(0.0, 1.0);
                (-1.0, 1.0, 0.6 + 0.4 * k)
            });
            nib.sweep(&mut pb, nib.index_at(len - pool), nib.last(), m * 0.5, |_| (-1.0, 1.0, 1.0));
            fill(lp, &pb.finish(), color(mix(ink, 0x000000, 0.3), 0.35), BlendMode::SourceOver);
            // the sheen: a soft light band on the wet surface, where the nib moves broadside
            for (u, h, a) in [(0.38f32, 0.16f32, 0.10f32), (0.4, 0.07, 0.16)] {
                let mut pb = PathBuilder::new();
                nib.sweep(&mut pb, 0, nib.last(), m, |i| {
                    let k = smoothstep(0.35, 0.8, nib.broad[i]);
                    (u - h * k, u + (h * k).max(0.0005), 0.9)
                });
                fill(lp, &pb.finish(), color(mix(ink, 0xffffff, 0.75), a), BlendMode::SourceOver);
            }
        }

        // gold leaf: the metal is shaded per pixel afterwards (see gold_shade), then
        // its glints and the illuminator's contour go on top (see gold_finish)
        InkFx::Gold => fill(lp, &nib.whole(0.0), color(0xffffff, 1.0), BlendMode::SourceOver),

        // a hollow letter with a double contour, as in Thuluth panels
        InkFx::Outline => {
            let m = (0.06 * w).clamp(0.4, 2.2);
            fill(lp, &nib.whole(0.0), color(ink, 1.0), BlendMode::SourceOver);
            fill(lp, &nib.whole(m), color(0, 1.0), BlendMode::DestinationOut);
            fill(lp, &nib.whole(m * 2.1), color(ink, 1.0), BlendMode::SourceOver);
            fill(lp, &nib.whole(m * 2.75), color(0, 1.0), BlendMode::DestinationOut);
        }

        // a reed split into three ribbons
        InkFx::SplitNib => {
            let mut pb = PathBuilder::new();
            for (u0, u1) in [(-1.0, -0.42), (-0.27, 0.27), (0.42, 1.0)] {
                nib.sweep(&mut pb, 0, nib.last(), 0.0, |_| (u0, u1, 1.0));
            }
            fill(lp, &pb.finish(), color(ink, 1.0), BlendMode::SourceOver);
        }

        // ink skipping over the paper's tooth (the speckles are added per pixel after)
        InkFx::RoughPaper => fill(lp, &nib.whole(0.0), color(ink, 1.0), BlendMode::SourceOver),

        // ink feathering into fibrous paper: a faint halo and fine fibres off the edges
        InkFx::Bleed => {
            fill(lp, &nib.whole(-(0.09 * w).clamp(0.5, 3.0)), color(ink, 0.05), BlendMode::SourceOver);
            fill(lp, &nib.whole(-(0.04 * w).clamp(0.25, 1.4)), color(ink, 0.08), BlendMode::SourceOver);
            fill(lp, &nib.whole(0.0), color(ink, 1.0), BlendMode::SourceOver);
            let step = (w * 0.12).max(1.0);
            let n = (len / step).ceil() as u32 + 1;
            // fibres go into four batches by darkness, each drawn at once
            let mut batches: [PathBuilder; 4] = [PathBuilder::new(), PathBuilder::new(), PathBuilder::new(), PathBuilder::new()];
            for k in 0..n {
                for side in [0u32, 1, 2, 3] {
                    let h = |salt: u32| hash(seed, k * 4 + side, salt);
                    if h(1) > if side < 2 { 0.85 } else { 0.45 } {
                        continue;
                    }
                    let i = nib.index_at((k as f32 + h(2)) * step);
                    let p = nib.s[i];
                    // the nib's ends draw the outer edges of thick strokes, its sides the thin ones
                    let (dir, base) = match side {
                        0 => (nib.n[i], (nib.n[i].0 * nib.hw[i], nib.n[i].1 * nib.hw[i])),
                        1 => ((-nib.n[i].0, -nib.n[i].1), (-nib.n[i].0 * nib.hw[i], -nib.n[i].1 * nib.hw[i])),
                        2 => (nib.t[i], (nib.t[i].0 * nib.ht[i], nib.t[i].1 * nib.ht[i])),
                        _ => ((-nib.t[i].0, -nib.t[i].1), (-nib.t[i].0 * nib.ht[i], -nib.t[i].1 * nib.ht[i])),
                    };
                    let along = (h(3) - 0.5) * 2.0 * if side < 2 { nib.ht[i] } else { nib.hw[i] * 0.9 };
                    let side_axis = if side < 2 { nib.t[i] } else { nib.n[i] };
                    let start = (p[0] + base.0 * 0.96 + side_axis.0 * along, p[1] + base.1 * 0.96 + side_axis.1 * along);
                    let turn = (h(4) - 0.5) * 1.8;
                    let (c, sn) = (turn.cos(), turn.sin());
                    let d = (dir.0 * c - dir.1 * sn, dir.0 * sn + dir.1 * c);
                    let l = w * (0.05 + 0.26 * h(5) * h(5));
                    let bend = (h(6) - 0.5) * l * 0.5;
                    let pb = &mut batches[((h(8) * 4.0) as usize).min(3)];
                    pb.move_to(start.0, start.1);
                    pb.quad_to(start.0 + d.0 * l * 0.5 - d.1 * bend, start.1 + d.1 * l * 0.5 + d.0 * bend, start.0 + d.0 * l, start.1 + d.1 * l);
                }
            }
            let st = SkStroke { width: (w * 0.009).clamp(0.14, 0.5), line_cap: LineCap::Round, ..Default::default() };
            for (b, pb) in batches.into_iter().enumerate() {
                if let Some(path) = pb.finish() {
                    lp.stroke_path(&path, &paint(color(ink, 0.5 + 0.13 * b as f32), BlendMode::SourceOver), &st, lt, None);
                }
            }
        }

        // marbling: the ink is filled with flowing veins (coloured per pixel after)
        InkFx::Ebru => fill(lp, &nib.whole(0.0), color(0xffffff, 1.0), BlendMode::SourceOver),

        // the brush-shaded inks: the shape first, its colour per pixel after (brush_shade)
        InkFx::Bristle | InkFx::Watercolour | InkFx::Mosaic => fill(lp, &nib.whole(0.0), color(0xffffff, 1.0), BlendMode::SourceOver),
    }
}

/// Sheet position of a layer pixel.
fn sheet_xy(lt: Transform, x: usize, y: usize) -> (f32, f32) {
    ((x as f32 + 0.5 - lt.tx) / lt.sx, (y as f32 + 0.5 - lt.ty) / lt.sy)
}

/// Rough paper: where the paper's tooth stands up, the ink skips.
fn grain(layer: &mut Pixmap, lt: Transform, _origin: (i32, i32), seed: u32) {
    let w = layer.width() as usize;
    let data = layer.data_mut();
    let _ = seed;
    for (k, px) in data.chunks_exact_mut(4).enumerate() {
        if px[3] == 0 {
            continue;
        }
        let (x, y) = sheet_xy(lt, k % w, k / w);
        // patches where the paper is rougher, and the tooth inside them
        let patch = vnoise(x / 14.0, y / 14.0, 3);
        let n = 0.6 * vnoise(x / 1.4, y / 1.4, 17) + 0.4 * vnoise(x / 0.6, y / 0.6, 29);
        let edge = 0.10 + 0.22 * smoothstep(0.35, 0.85, patch);
        let keep = smoothstep(edge - 0.06, edge + 0.04, n);
        if keep < 1.0 {
            for c in px.iter_mut() {
                *c = (*c as f32 * keep) as u8;
            }
        }
    }
}

/// Wet ink: a slow mottle in the body, as ink settles unevenly.
fn mottle(layer: &mut Pixmap, lt: Transform) {
    let w = layer.width() as usize;
    let data = layer.data_mut();
    for (k, px) in data.chunks_exact_mut(4).enumerate() {
        if px[3] == 0 {
            continue;
        }
        let (x, y) = sheet_xy(lt, k % w, k / w);
        let n = vnoise(x / 9.0, y / 9.0, 5) * 0.6 + vnoise(x / 3.5, y / 3.5, 6) * 0.4;
        let f = 0.9 + 0.16 * n;
        for c in px.iter_mut() {
            *c = (*c as f32 * f).min(255.0) as u8;
        }
        let a = px[3];
        for c in px[..3].iter_mut() {
            *c = (*c).min(a);
        }
    }
}

/// Ebru: veins of the ink's own tones flowing through the letter.
fn ebru(layer: &mut Pixmap, lt: Transform, ink: u32) {
    let w = layer.width() as usize;
    let deep = mix(ink, 0x000000, 0.45);
    let pale = mix(ink, 0xfaf3e3, 0.72);
    let warm = mix(ink, 0xc9892e, 0.55);
    let stops = [(0.0, deep), (0.3, ink), (0.44, ink), (0.48, pale), (0.51, warm), (0.55, ink), (0.78, deep), (1.0, ink)];
    let data = layer.data_mut();
    for (k, px) in data.chunks_exact_mut(4).enumerate() {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let (x, y) = sheet_xy(lt, k % w, k / w);
        // a comb pattern dragged through swirling water
        let wx = x + 14.0 * (y / 19.0 + 1.6 * (x / 47.0).sin()).sin();
        let wy = y + 11.0 * (x / 23.0 + 1.9 * (y / 31.0).cos()).sin();
        let v = (wx / 7.5 + wy / 26.0 + 2.4 * (wy / 15.0 + wx / 61.0).sin()).sin();
        let (r, g, b) = lerp_stops(&stops, (v * 0.5 + 0.5).clamp(0.0, 1.0));
        let af = a as f32 / 255.0;
        px[0] = (r * af) as u8;
        px[1] = (g * af) as u8;
        px[2] = (b * af) as u8;
    }
}

// ------------------------------------------------------------------ 3D relief

/// Relief sizes in sheet units for a nib `w` wide: the bevel's width, the shadow's
/// distance and softness, and how much room they need round the letter.
fn relief_sizes(r: &Relief, w: f32) -> (f32, (f32, f32), f32) {
    if !r.is_on() {
        return (0.0, (0.0, 0.0), 0.0);
    }
    let bevel = w * 0.22;
    let dist = w * (0.07 + 0.22 * r.bump);
    let soft = w * (0.05 + 0.14 * r.bump);
    (bevel, (dist, soft), dist + soft * 2.5 + 1.0)
}

/// Three box blurs in a row (close to a Gaussian), radius in pixels.
fn blur3(src: &[f32], w: usize, h: usize, radius: f32) -> Vec<f32> {
    let r = (radius / 1.7).round().max(0.0) as usize;
    let mut a = src.to_vec();
    if r == 0 {
        return a;
    }
    let mut b = vec![0.0f32; a.len()];
    let norm = 1.0 / (2 * r + 1) as f32;
    for _ in 0..3 {
        // rows
        for y in 0..h {
            let row = &a[y * w..(y + 1) * w];
            let mut acc = row[0] * r as f32;
            for x in 0..=r.min(w - 1) {
                acc += row[x];
            }
            acc += row[w - 1] * (r.saturating_sub(w - 1)) as f32;
            for x in 0..w {
                b[y * w + x] = acc * norm;
                let add = row[(x + r + 1).min(w - 1)];
                let sub = row[x.saturating_sub(r)];
                acc += add - sub;
            }
        }
        // columns
        for x in 0..w {
            let at = |y: usize| b[y * w + x];
            let mut acc = at(0) * r as f32;
            for y in 0..=r.min(h - 1) {
                acc += at(y);
            }
            acc += at(h - 1) * (r.saturating_sub(h - 1)) as f32;
            for y in 0..h {
                a[y * w + x] = acc * norm;
                acc += at((y + r + 1).min(h - 1)) - at(y.saturating_sub(r));
            }
        }
    }
    a
}

/// A blurred copy of `src` (w × h) worked out at 1/f resolution (f = 1, 2 or 4 by the
/// radius), since a soft map loses nothing at lower resolution; read it back with `at`.
struct SoftMap {
    data: Vec<f32>,
    w: usize,
    h: usize,
    f: f32,
}

impl SoftMap {
    fn new(src: &[f32], w: usize, h: usize, radius: f32) -> SoftMap {
        let f: usize = if radius >= 16.0 { 4 } else if radius >= 6.0 { 2 } else { 1 };
        if f == 1 {
            return SoftMap { data: blur3(src, w, h, radius), w, h, f: 1.0 };
        }
        let (sw, sh) = (w.div_ceil(f), h.div_ceil(f));
        let mut small = vec![0.0f32; sw * sh];
        for y in 0..h {
            for x in 0..w {
                small[(y / f) * sw + x / f] += src[y * w + x];
            }
        }
        let k = 1.0 / (f * f) as f32;
        for v in small.iter_mut() {
            *v *= k;
        }
        SoftMap { data: blur3(&small, sw, sh, radius / f as f32), w: sw, h: sh, f: f as f32 }
    }

    /// The map at a full-resolution pixel position (bilinear).
    fn at(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (((x + 0.5) / self.f - 0.5).max(0.0), ((y + 0.5) / self.f - 0.5).max(0.0));
        let (x0, y0) = ((fx as usize).min(self.w - 1), (fy as usize).min(self.h - 1));
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let g = |xx: usize, yy: usize| self.data[yy * self.w + xx];
        let a = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * tx;
        let b = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * tx;
        a + (b - a) * ty
    }

    /// The map's slope at a pixel, per pixel.
    fn slope(&self, x: f32, y: f32) -> (f32, f32) {
        let d = self.f.max(1.0);
        ((self.at(x + d, y) - self.at(x - d, y)) / (2.0 * d), (self.at(x, y + d) - self.at(x, y - d)) / (2.0 * d))
    }
}

/// The light as a unit vector toward it (screen y down), from its angle; and the
/// half-way vector between it and the eye, for glints.
fn light_dirs(from_deg: f32) -> ((f32, f32, f32), (f32, f32, f32)) {
    let a = from_deg.to_radians();
    let (lx, ly, lz) = (a.cos(), -a.sin(), 1.0f32);
    let ln = (lx * lx + ly * ly + lz * lz).sqrt();
    let l = (lx / ln, ly / ln, lz / ln);
    let hn = (l.0 * l.0 + l.1 * l.1 + (l.2 + 1.0) * (l.2 + 1.0)).sqrt();
    (l, (l.0 / hn, l.1 / hn, (l.2 + 1.0) / hn))
}

/// Lights the letter as a raised surface and lays its shadow on the paper under it.
fn relief(layer: &mut Pixmap, lt: Transform, r: &Relief, nib_w: f32) {
    let (lw, lh) = (layer.width() as usize, layer.height() as usize);
    if lw < 3 || lh < 3 {
        return;
    }
    let scale = lt.sx.abs().max(1e-3);
    let (bevel, (dist, soft), _) = relief_sizes(r, nib_w);
    let alpha: Vec<f32> = layer.data().chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();

    // where the light comes from (screen y runs down) and where the shadow falls
    let a = r.light_from.to_radians();
    let (lx, ly) = (a.cos(), -a.sin());
    let (l, hv) = light_dirs(r.light_from);
    let flat_spec = hv.2.powf(40.0);

    // the raised surface: the letter's shape, rounded off at its edges
    let lit = r.bump > 0.0 && r.light > 0.0;
    let height = lit.then(|| SoftMap::new(&alpha, lw, lh, bevel * scale * 0.5));
    let hs = r.bump * bevel * scale * 0.9;

    // the shadow: the shape blurred and shifted away from the light
    let shadow = (r.shadow > 0.0).then(|| SoftMap::new(&alpha, lw, lh, soft * scale * 0.5));
    let (sdx, sdy) = (-lx * dist * scale, -ly * dist * scale);

    let data = layer.data_mut();
    for y in 0..lh {
        for x in 0..lw {
            let k = y * lw + x;
            let px = &mut data[k * 4..k * 4 + 4];
            let pa = px[3] as f32 / 255.0;
            if let (Some(hm), true) = (&height, pa > 0.0) {
                let (gx, gy) = hm.slope(x as f32, y as f32);
                let (dzx, dzy) = (gx * hs, gy * hs);
                let nl = (dzx * dzx + dzy * dzy + 1.0).sqrt();
                let n = (-dzx / nl, -dzy / nl, 1.0 / nl);
                let diff = n.0 * l.0 + n.1 * l.1 + n.2 * l.2;
                let delta = ((diff - l.2) / (1.0 - l.2 * 0.5)).clamp(-1.0, 1.0) * r.light;
                let ndh = n.0 * hv.0 + n.1 * hv.1 + n.2 * hv.2;
                let spec = if ndh > 0.86 { (ndh.powf(40.0) - flat_spec).max(0.0) * r.light } else { 0.0 };
                for c in px[..3].iter_mut() {
                    let v = if pa > 0.0 { *c as f32 / pa } else { 0.0 };
                    let mut v = if delta > 0.0 { v + (255.0 - v) * delta * 0.85 } else { v * (1.0 + delta * 0.8) };
                    v += 255.0 * spec * 0.7;
                    *c = (v.clamp(0.0, 255.0) * pa) as u8;
                }
            }
            if let (Some(sm), true) = (&shadow, pa < 1.0) {
                let (sx, sy) = (x as f32 - sdx, y as f32 - sdy);
                if sx >= 0.0 && sy >= 0.0 && sx < lw as f32 && sy < lh as f32 {
                    let sa = sm.at(sx, sy) * r.shadow * 0.95 * (1.0 - pa);
                    if sa > 0.002 {
                        // the shadow goes under the letter: only where the letter lets it show
                        let (sr, sg, sb) = (26.0, 20.0, 16.0);
                        px[0] = (px[0] as f32 + sr * sa).min(255.0) as u8;
                        px[1] = (px[1] as f32 + sg * sa).min(255.0) as u8;
                        px[2] = (px[2] as f32 + sb * sa).min(255.0) as u8;
                        px[3] = (px[3] as f32 + 255.0 * sa).min(255.0) as u8;
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ gold

/// Gold leaf: the metal's colour from how the letter's rounded surface meets the
/// light from the top left; brightest along the crest of thick strokes.
fn gold_shade(layer: &mut Pixmap, lt: Transform, nib_w: f32, light_from: f32) {
    let (lw, lh) = (layer.width() as usize, layer.height() as usize);
    if lw < 3 || lh < 3 {
        return;
    }
    let scale = lt.sx.abs().max(1e-3);
    let alpha: Vec<f32> = layer.data().chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();
    let crest = SoftMap::new(&alpha, lw, lh, nib_w * 0.16 * scale);
    let hs = nib_w * 0.3 * scale;
    let (l, hv) = light_dirs(light_from);
    let stops = [(0.0, 0x4e360a), (0.2, 0x8a6219), (0.42, 0xc4953a), (0.6, 0xe6c36a), (0.78, 0xfbe7a8), (0.9, 0xfff6d8), (1.0, 0xffffff)];
    let data = layer.data_mut();
    for y in 0..lh {
        for x in 0..lw {
            let k = y * lw + x;
            let pa = data[k * 4 + 3] as f32 / 255.0;
            if pa <= 0.0 {
                continue;
            }
            let (gx, gy) = crest.slope(x as f32, y as f32);
            let (dzx, dzy) = (gx * hs, gy * hs);
            let nl = (dzx * dzx + dzy * dzy + 1.0).sqrt();
            let n = (-dzx / nl, -dzy / nl, 1.0 / nl);
            let ndl = n.0 * l.0 + n.1 * l.1 + n.2 * l.2;
            let h = crest.at(x as f32, y as f32);
            let t = (0.36 + 0.9 * (ndl - l.2) + 0.42 * (h - 0.45)).clamp(0.0, 1.0);
            let ndh = n.0 * hv.0 + n.1 * hv.1 + n.2 * hv.2;
            let spec = if ndh > 0.9 { ndh.powf(60.0) * 0.35 } else { 0.0 };
            let (r, g, b) = lerp_stops(&stops, t);
            let px = &mut data[k * 4..k * 4 + 4];
            px[0] = ((r + (255.0 - r) * spec) * pa) as u8;
            px[1] = ((g + (255.0 - g) * spec) * pa) as u8;
            px[2] = ((b + (255.0 - b) * spec) * pa) as u8;
        }
    }
}

/// Gold's glints on the bright crest, and the contour drawn round it in the ink.
fn gold_finish(lp: &mut PixmapMut, nib: &Nib, ink: u32, seed: u32, lt: Transform) {
    let w = nib.width();
    let len = nib.len();
    let fill = |lp: &mut PixmapMut, path: &Option<tiny_skia::Path>, c: Color, mode: BlendMode| {
        if let Some(p) = path {
            lp.fill_path(p, &paint(c, mode), FillRule::Winding, lt, None);
        }
    };
    let mut pb = PathBuilder::new();
    let n = ((len / (w * 1.6)).ceil() as u32).max(1);
    for g in 0..n {
        if hash(seed, g, 31) > 0.55 {
            continue;
        }
        let a = (g as f32 + hash(seed, g, 32)) * w * 1.6;
        if a >= len {
            continue;
        }
        let i = nib.index_at(a);
        let u = -0.1 + 0.25 * hash(seed, g, 33);
        let p = nib.s[i];
        let (cx, cy) = (p[0] + nib.n[i].0 * u * nib.hw[i], p[1] + nib.n[i].1 * u * nib.hw[i]);
        let r = (w * 0.04).clamp(0.35, 2.0) * (0.6 + hash(seed, g, 34));
        pb.move_to(cx, cy - r * 2.4);
        pb.quad_to(cx, cy, cx + r * 2.4, cy);
        pb.quad_to(cx, cy, cx, cy + r * 2.4);
        pb.quad_to(cx, cy, cx - r * 2.4, cy);
        pb.quad_to(cx, cy, cx, cy - r * 2.4);
        pb.close();
    }
    fill(lp, &pb.finish(), color(0xfffbe8, 0.95), BlendMode::SourceOver);
    // the contour, on its own layer so it sits cleanly over the metal
    let m = (0.05 * w).clamp(0.3, 1.6);
    if let Some(mut rim) = Pixmap::new(lp.width(), lp.height()) {
        let mut rp = rim.as_mut();
        fill(&mut rp, &nib.whole(0.0), color(ink, 1.0), BlendMode::SourceOver);
        fill(&mut rp, &nib.whole(m), color(0, 1.0), BlendMode::DestinationOut);
        lp.draw_pixmap(0, 0, rim.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
}

// ------------------------------------------------------------------ the brush shader

/// For every pixel of a stroke's layer: how far along the stroke its ink was laid
/// (sheet units, NaN where none) and where across the nib it came from (−1 … 1).
/// Found by turning the nib's sweep inside out: each step the nib takes covers a
/// four-sided patch whose two ends are the nib before and after, and a pixel's place
/// in that patch gives both numbers. Later steps lie over earlier ones, as ink does.
struct Attrs {
    a: Vec<f32>,
    u: Vec<f32>,
}

fn cross(a: P, b: P) -> f32 {
    a.0 * b.1 - a.1 * b.0
}

/// Where p sits in the four-sided patch q (u along q0→q1, v along q0→q3), if inside.
fn inv_bilinear(p: P, q: [P; 4]) -> Option<(f32, f32)> {
    let e = (q[1].0 - q[0].0, q[1].1 - q[0].1);
    let f = (q[3].0 - q[0].0, q[3].1 - q[0].1);
    let g = (q[0].0 - q[1].0 + q[2].0 - q[3].0, q[0].1 - q[1].1 + q[2].1 - q[3].1);
    let h = (p.0 - q[0].0, p.1 - q[0].1);
    let k2 = cross(g, f);
    let k1 = cross(e, f) + cross(h, g);
    let k0 = cross(h, e);
    let u_of = |v: f32| {
        let (dx, dy) = (e.0 + g.0 * v, e.1 + g.1 * v);
        if dx.abs() > dy.abs() { (h.0 - f.0 * v) / dx } else { (h.1 - f.1 * v) / dy }
    };
    let ok = |u: f32, v: f32| (-0.03..=1.03).contains(&u) && (-0.03..=1.03).contains(&v);
    if k2.abs() < 1e-5 * (k1.abs() + 1e-6) {
        if k1.abs() < 1e-9 {
            return None;
        }
        let v = -k0 / k1;
        let u = u_of(v);
        return ok(u, v).then_some((u, v));
    }
    let disc = k1 * k1 - 4.0 * k0 * k2;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let ik2 = 0.5 / k2;
    let v = (-k1 - sq) * ik2;
    let u = u_of(v);
    if ok(u, v) {
        return Some((u, v));
    }
    let v = (-k1 + sq) * ik2;
    let u = u_of(v);
    ok(u, v).then_some((u, v))
}

impl Attrs {
    fn new(nib: &Nib, lt: Transform, w: usize, h: usize, alpha: &[u8]) -> Attrs {
        let mut at = Attrs { a: vec![f32::NAN; w * h], u: vec![0.0; w * h] };
        let px = |p: P| (p.0 * lt.sx + lt.tx, p.1 * lt.sy + lt.ty);
        let last = nib.last();
        // the nib's own thickness where it slides along itself, and at both ends
        for i in 0..=last {
            if i != 0 && i != last && nib.broad[i] > 0.45 {
                continue;
            }
            let c = nib.corners(i, -1.0, 1.0, 1.0, 0.0);
            let a = nib.arc[i];
            at.raster([px(c[0]), px(c[1]), px(c[2]), px(c[3])], w, h, false, |uu, _| (a, uu * 2.0 - 1.0));
        }
        // each step of the nib
        let ends: Vec<(P, P)> = (0..=last)
            .map(|i| {
                let (p, n, hw) = (nib.s[i], nib.n[i], nib.hw[i]);
                (px((p[0] - n.0 * hw, p[1] - n.1 * hw)), px((p[0] + n.0 * hw, p[1] + n.1 * hw)))
            })
            .collect();
        for i in 0..last {
            let (a0, a1) = (nib.arc[i], nib.arc[i + 1]);
            at.raster([ends[i].0, ends[i].1, ends[i + 1].1, ends[i + 1].0], w, h, true, |uu, v| (a0 + (a1 - a0) * v, uu * 2.0 - 1.0));
        }
        // edge pixels the patches just missed take their neighbour's values
        for _ in 0..2 {
            let mut fixes = vec![];
            for y in 0..h {
                for x in 0..w {
                    let k = y * w + x;
                    if alpha[k * 4 + 3] == 0 || !at.a[k].is_nan() {
                        continue;
                    }
                    let mut best: Option<usize> = None;
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                            let kk = ny as usize * w + nx as usize;
                            if !at.a[kk].is_nan() {
                                best = Some(kk);
                                break;
                            }
                        }
                    }
                    if let Some(kk) = best {
                        fixes.push((k, at.a[kk], at.u[kk]));
                    }
                }
            }
            for (k, a, u) in fixes {
                at.a[k] = a;
                at.u[k] = u;
            }
        }
        at
    }

    /// Writes the values `f(u, v)` for the pixels inside the patch q.
    fn raster(&mut self, q: [P; 4], w: usize, h: usize, overwrite: bool, f: impl Fn(f32, f32) -> (f32, f32)) {
        let miny = q.iter().fold(f32::MAX, |m, p| m.min(p.1)).floor().max(0.0) as usize;
        let maxy = (q.iter().fold(f32::MIN, |m, p| m.max(p.1)).ceil() as i64).min(h as i64 - 1);
        if maxy < 0 {
            return;
        }
        for y in miny..=maxy as usize {
            let yc = y as f32 + 0.5;
            let (mut x0, mut x1) = (f32::MAX, f32::MIN);
            for e in 0..4 {
                let (a, b) = (q[e], q[(e + 1) % 4]);
                if (a.1 <= yc && b.1 >= yc) || (b.1 <= yc && a.1 >= yc) {
                    let t = if (b.1 - a.1).abs() < 1e-6 { 0.0 } else { (yc - a.1) / (b.1 - a.1) };
                    let x = a.0 + (b.0 - a.0) * t;
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                }
            }
            if x0 > x1 {
                continue;
            }
            let xa = (x0 - 1.0).floor().max(0.0) as usize;
            let xb = ((x1 + 1.0).ceil() as i64).min(w as i64 - 1);
            if xb < 0 {
                continue;
            }
            for x in xa..=xb as usize {
                let k = y * w + x;
                if !overwrite && !self.a[k].is_nan() {
                    continue;
                }
                if let Some((uu, v)) = inv_bilinear((x as f32 + 0.5, yc), q) {
                    let (a, u) = f(uu.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
                    self.a[k] = a;
                    self.u[k] = u;
                }
            }
        }
    }
}

/// The five colours of the mosaic ink (indigo, teal, orange, saffron, crimson).
pub const MOSAIC: [u32; 5] = [0x34288a, 0x2aa3b6, 0xf08a1e, 0xf2c230, 0xb3202c];

/// Colours a brush-shaded ink per pixel from where along the stroke and where
/// across the nib its ink came from.
fn brush_shade(layer: &mut Pixmap, nib: &Nib, lt: Transform, fx: InkFx, ink: u32, seed: u32) {
    let (lw, lh) = (layer.width() as usize, layer.height() as usize);
    if lw == 0 || lh == 0 {
        return;
    }
    let w = nib.width().max(1e-3);
    let at = Attrs::new(nib, lt, lw, lh, layer.data());
    let scale = lt.sx.abs().max(1e-3);
    // watercolour's drying rim: the shape against a softened copy of itself
    let soft = (fx == InkFx::Watercolour).then(|| {
        let alpha: Vec<f32> = layer.data().chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();
        SoftMap::new(&alpha, lw, lh, (0.07 * w * scale).max(1.5))
    });
    let (ir, ig, ib) = rgb(ink);
    let salt = seed & 0xffff;
    let data = layer.data_mut();
    for y in 0..lh {
        for x in 0..lw {
            let k = y * lw + x;
            let cov = data[k * 4 + 3] as f32 / 255.0;
            if cov <= 0.0 {
                continue;
            }
            let (a, u) = if at.a[k].is_nan() { (0.0, 0.0) } else { (at.a[k], at.u[k]) };
            let (r, g, b, d);
            match fx {
                InkFx::Bristle => {
                    let load = 0.16 + 0.84 * (-a / (13.0 * w)).exp();
                    let dry = 1.0 - load;
                    let bristles = (w / 0.9).clamp(18.0, 80.0);
                    let across = (u + 1.0) * 0.5;
                    let nb = vnoise(across * bristles, a / (1.1 * w), 101 + salt);
                    let nl = vnoise(across * bristles * 0.35, a / (3.5 * w), 202 + salt);
                    let mut dd = load * (0.5 + 0.35 * nb + 0.3 * nl);
                    // bristles run dry one after another as the ink thins
                    let inked = smoothstep(dry * 0.85 - 0.08, dry * 0.85 + 0.04, nb * 0.6 + nl * 0.4);
                    dd *= 0.25 + 0.75 * inked;
                    // pigment gathers at the brush's two edges
                    dd = dd.max(smoothstep(0.80, 0.97, u.abs()) * (0.55 + 0.45 * load));
                    // the brush on its edge (hairlines) and the fresh dip stay dark
                    let thin = 1.0 - nib.broad[nib.index_at(a)];
                    dd = dd.max(thin * 0.85 * (0.4 + 0.6 * load)).max(smoothstep(0.9 * w, 0.0, a));
                    d = dd.clamp(0.0, 1.0);
                    (r, g, b) = (ir, ig, ib);
                }
                InkFx::Watercolour => {
                    let (sx, sy) = sheet_xy(lt, x, y);
                    let bloom = vnoise(a / (1.8 * w), (u + 1.0) * 1.2, 303 + salt);
                    let gran = vnoise(sx / 0.8, sy / 0.8, 404);
                    let mut dd = 0.5 + 0.2 * bloom + 0.08 * (gran - 0.5);
                    if let Some(sm) = &soft {
                        dd += (cov - sm.at(x as f32, y as f32)).max(0.0) * 2.4;
                    }
                    // the dry brush at the start, feathering along one side of the brush
                    if a < 1.4 * w && u > -0.15 {
                        let dr = 1.0 - a / (1.4 * w);
                        let streak = vnoise((u + 1.0) * w * 0.9, a / (0.35 * w), 505 + salt);
                        if streak < dr * 0.75 {
                            dd *= 0.08;
                        }
                    }
                    d = dd.clamp(0.0, 0.95);
                    let k = (0.25 * ((dd - 0.6) * 2.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    (r, g, b) = (ir * (1.0 - k), ig * (1.0 - k), ib * (1.0 - k));
                }
                _ => {
                    // mosaic: the stroke cut across into slanted pieces, some split in two
                    let seg = w;
                    let bound = |kk: i32| {
                        let hh = |salt: u32| hash(seed, kk as u32, salt);
                        kk as f32 * seg + (hh(1) - 0.5) * 0.5 * seg + (hh(2) * 2.0 - 1.0) * u * 0.45 * w
                    };
                    let mut kk = (a / seg).floor() as i32;
                    if a < bound(kk) {
                        kk -= 1;
                    } else if a >= bound(kk + 1) {
                        kk += 1;
                    }
                    let (b0, b1) = (bound(kk), bound(kk + 1));
                    let side = if hash(seed, kk as u32, 3) < 0.6 && b1 > b0 {
                        u32::from((a - b0) / (b1 - b0) > (u + 1.0) * 0.5)
                    } else {
                        0
                    };
                    let mut ci = (hash(seed, kk as u32, 10) * 5.0) as usize % 5;
                    if side == 1 {
                        let cj = (hash(seed, kk as u32, 11) * 4.0) as usize % 4;
                        ci = (ci + 1 + cj) % 5;
                    }
                    let c = rgb(MOSAIC[ci]);
                    (r, g, b) = c;
                    d = 1.0;
                }
            }
            let al = cov * d;
            let px = &mut data[k * 4..k * 4 + 4];
            px[0] = (r * al).min(255.0) as u8;
            px[1] = (g * al).min(255.0) as u8;
            px[2] = (b * al).min(255.0) as u8;
            px[3] = (255.0 * al).min(255.0) as u8;
        }
    }
}

// ------------------------------------------------------------------ splatter

/// Ink flicked off the reed: a spray of drops past the stroke's end in the way it was
/// moving, and a few beside the stroke, with tiny satellites round the bigger ones.
fn splatter(lp: &mut PixmapMut, nib: &Nib, ink: u32, seed: u32, amount: f32, lt: Transform) {
    let w = nib.width();
    let len = nib.len();
    let last = nib.last();
    if len < w * 0.5 {
        return;
    }
    let a = nib.s[nib.index_at((len - w * 0.6).max(0.0))];
    let e = nib.s[last];
    let (dx, dy) = (e[0] - a[0], e[1] - a[1]);
    let dl = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (fx, fy) = (dx / dl, dy / dl);
    let mut pb = PathBuilder::new();
    let drop = |pb: &mut PathBuilder, x: f32, y: f32, r: f32, salt: u32| {
        pb.push_circle(x, y, r.max(0.12));
        if r > w * 0.05 {
            for k in 0..(1 + (hash(seed, salt, 71) * 3.0) as u32) {
                let ang = hash(seed, salt + k, 72) * std::f32::consts::TAU;
                let dist = r * (1.6 + 1.6 * hash(seed, salt + k, 73));
                pb.push_circle(x + ang.cos() * dist, y + ang.sin() * dist, (r * (0.12 + 0.2 * hash(seed, salt + k, 74))).max(0.1));
            }
        }
    };
    let n_end = (amount * 11.0).round() as u32;
    for j in 0..n_end {
        let h = |salt: u32| hash(seed, j, salt);
        let d = w * (0.45 + 2.8 * h(1).powf(1.6));
        let side = (h(2) - 0.5) * w * (0.35 + 0.45 * d / w);
        let r = w * (0.025 + 0.11 * h(3).powf(2.5)) * (1.2 - d / (4.0 * w)).max(0.35);
        drop(&mut pb, e[0] + fx * d - fy * side, e[1] + fy * d + fx * side, r, j * 7 + 1);
    }
    let n_side = ((amount * len / w * 0.45).round() as u32).min(40);
    for j in 0..n_side {
        let h = |salt: u32| hash(seed ^ 0xA5A5, j, salt);
        let i = nib.index_at(h(1) * len);
        let p = nib.s[i];
        let sgn = if h(2) < 0.5 { -1.0 } else { 1.0 };
        let off = nib.hw[i] + w * (0.15 + 0.9 * h(3) * h(3));
        let r = w * (0.012 + 0.05 * h(4).powf(3.0));
        drop(&mut pb, p[0] + nib.n[i].0 * off * sgn, p[1] + nib.n[i].1 * off * sgn, r, 5000 + j * 7);
    }
    if let Some(path) = pb.finish() {
        lp.fill_path(&path, &paint(color(ink, 0.93), BlendMode::SourceOver), FillRule::Winding, lt, None);
    }
}
