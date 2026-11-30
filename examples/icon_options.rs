//! Six sketch-themed app-icon options for Nour Sketch, plus a contact sheet.
//!
//!   cargo run --release --example icon_options -- <out_dir>
//!
//! Writes option-A.png … option-F.png (1024 × 1024, macOS icon grid) and
//! icon-options.png (all six, large and at Dock sizes).

use std::f32::consts::PI;

use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, PixmapPaint, Point, Shader, SpreadMode, Stroke, Transform,
};

#[path = "../src/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../src/knob.rs"]
#[allow(dead_code)]
mod knob;
#[path = "../src/text.rs"]
#[allow(dead_code)]
mod text;

use draw::color;

const RED: u32 = 0xe5252a;
const INK: u32 = 0x2a2f35;

// ------------------------------------------------------------------ helpers

fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

fn tile_path() -> Path {
    draw::rrect_path(100.0, 100.0, 824.0, 824.0, 185.0).expect("tile")
}

fn new_icon() -> (Pixmap, Mask) {
    let pm = Pixmap::new(1024, 1024).expect("icon");
    let mut mask = Mask::new(1024, 1024).expect("mask");
    mask.fill_path(&tile_path(), FillRule::Winding, true, Transform::identity());
    (pm, mask)
}

fn vgrad(y0: f32, y1: f32, stops: &[(f32, u32)]) -> Shader<'static> {
    LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        stops.iter().map(|(t, c)| GradientStop::new(*t, color(*c, 1.0))).collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(color(stops[0].1, 1.0)))
}

/// The rounded tile with a soft shadow under it and a hairline edge.
fn tile_bg(pm: &mut Pixmap, top: u32, bottom: u32, edge: Color) {
    for (g, a) in [(22.0, 0.045), (12.0, 0.06), (5.0, 0.09)] {
        if let Some(p) = draw::rrect_path(100.0 - g * 0.5, 100.0 + g * 0.7, 824.0 + g, 824.0 + g * 0.5, 185.0 + g * 0.5) {
            pm.fill_path(&p, &solid(color(0, a)), FillRule::Winding, Transform::identity(), None);
        }
    }
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = vgrad(100.0, 924.0, &[(0.0, top), (1.0, bottom)]);
    pm.fill_path(&tile_path(), &paint, FillRule::Winding, Transform::identity(), None);
    if let Some(p) = draw::rrect_path(101.0, 101.0, 822.0, 822.0, 184.0) {
        let st = Stroke { width: 2.0, ..Default::default() };
        pm.stroke_path(&p, &solid(edge), &st, Transform::identity(), None);
    }
}

fn poly(pts: &[(f32, f32)]) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish().expect("poly")
}

fn fill(pm: &mut Pixmap, p: &Path, paint: &Paint, tf: Transform, mask: Option<&Mask>) {
    pm.fill_path(p, paint, FillRule::Winding, tf, mask);
}

/// Smooth curve through the points (Catmull-Rom), sampled.
fn spline(pts: &[(f32, f32)], per: usize) -> Vec<(f32, f32)> {
    let n = pts.len();
    let mut out = vec![];
    for i in 0..n - 1 {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 < n { pts[i + 2] } else { pts[n - 1] };
        for k in 0..per {
            let t = k as f32 / per as f32;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(pts[n - 1]);
    out
}

fn line(pm: &mut Pixmap, pts: &[(f32, f32)], c: Color, w: f32, mask: Option<&Mask>) {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    if let Some(p) = pb.finish() {
        let st = Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        pm.stroke_path(&p, &solid(c), &st, Transform::identity(), mask);
    }
}

/// A filled stroke whose width follows `wf(t)` along the curve (t = 0..1).
fn tapered(pm: &mut Pixmap, pts: &[(f32, f32)], wf: &dyn Fn(f32) -> f32, c: Color, mask: Option<&Mask>) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let mut left = vec![];
    let mut right = vec![];
    for i in 0..n {
        let a = pts[i.saturating_sub(1)];
        let b = pts[(i + 1).min(n - 1)];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        let (nx, ny) = (-dy / l, dx / l);
        let w = wf(i as f32 / (n - 1) as f32) / 2.0;
        left.push((pts[i].0 + nx * w, pts[i].1 + ny * w));
        right.push((pts[i].0 - nx * w, pts[i].1 - ny * w));
    }
    let mut all = left.clone();
    all.extend(right.iter().rev());
    fill(pm, &poly(&all), &solid(c), Transform::identity(), mask);
    for (i, t) in [(0usize, 0.0f32), (n - 1, 1.0)] {
        let r = wf(t) / 2.0;
        if r > 0.6 {
            if let Some(p) = PathBuilder::from_circle(pts[i].0, pts[i].1, r) {
                fill(pm, &p, &solid(c), Transform::identity(), mask);
            }
        }
    }
}

/// A tapered stroke laid down once at `alpha`, with graphite grain when `grain` > 0.
fn ink(pm: &mut Pixmap, pts: &[(f32, f32)], wf: &dyn Fn(f32) -> f32, rgb: u32, alpha: f32, grain: f32, mask: Option<&Mask>) {
    let mut layer = Pixmap::new(pm.width(), pm.height()).expect("layer");
    tapered(&mut layer, pts, wf, color(rgb, 1.0), None);
    if grain > 0.0 {
        let mut seed: u32 = 0x2468_ace1;
        for px in layer.data_mut().chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let u = (seed & 0xffff) as f32 / 65535.0;
            if u < grain {
                let k = 0.35 + 0.4 * ((seed >> 16) & 255) as f32 / 255.0;
                for ch in px.iter_mut() {
                    *ch = (*ch as f32 * k) as u8;
                }
            }
        }
    }
    let pp = PixmapPaint { opacity: alpha, ..Default::default() };
    pm.draw_pixmap(0, 0, layer.as_ref(), &pp, Transform::identity(), mask);
}

fn swell(lo: f32, hi: f32) -> impl Fn(f32) -> f32 {
    move |t: f32| lo + (hi - lo) * (PI * t).sin().max(0.0).powf(0.6)
}

struct PencilStyle {
    body: [u32; 3],
    wood: (u32, u32),
    lead: u32,
    eraser: Option<(u32, u32)>,
}

const PENCIL_GREY: PencilStyle = PencilStyle {
    body: [0x5a6168, 0x444a51, 0x2e3338],
    wood: (0xf0d7a8, 0xc8a06a),
    lead: 0x2a2f35,
    eraser: Some((0xf0575c, 0xc81f24)),
};

/// A sharpened pencil, tip at `tip`, pointing back along `ang_deg`.
fn pencil(pm: &mut Pixmap, mask: Option<&Mask>, tip: (f32, f32), ang_deg: f32, len: f32, w: f32, st: &PencilStyle) {
    let a = ang_deg.to_radians();
    let (c, s) = (a.cos(), a.sin());
    let tf = Transform::from_row(c, s, -s, c, tip.0, tip.1);
    let hw = w / 2.0;
    let cl = 1.45 * w;
    let gl = cl * 0.30;
    let fb = len - 0.95 * w;
    let fe = fb + 0.42 * w;

    // shadow on the paper
    let outline = poly(&[(0.0, 0.0), (cl, -hw), (len, -hw), (len, hw), (cl, hw)]);
    for (off, al) in [(34.0, 0.05), (22.0, 0.07), (12.0, 0.09)] {
        let sh = Transform::from_row(c, s, -s, c, tip.0 + off * 0.35, tip.1 + off);
        fill(pm, &outline, &solid(color(0, al)), sh, mask);
    }
    // eraser first, the ferrule covers its front
    if let Some((light, dark)) = st.eraser {
        if let Some(p) = draw::rrect_path(fe - 0.2 * w, -hw, len - fe + 0.2 * w, w, 0.2 * w) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = vgrad(-hw, hw, &[(0.0, light), (1.0, dark)]);
            fill(pm, &p, &paint, tf, mask);
        }
    }
    // sharpened wood
    let wood_end = cl + 0.3 * w;
    let mut wood = Paint::default();
    wood.anti_alias = true;
    wood.shader = vgrad(-hw, hw, &[(0.0, st.wood.0), (0.55, st.wood.0), (1.0, st.wood.1)]);
    fill(pm, &poly(&[(gl * 0.9, -hw * gl / cl), (cl, -hw), (wood_end, -hw), (wood_end, hw), (cl, hw), (gl * 0.9, hw * gl / cl)]), &wood, tf, mask);
    // lead
    fill(pm, &poly(&[(0.0, 0.0), (gl, -hw * gl / cl), (gl, hw * gl / cl)]), &solid(color(st.lead, 1.0)), tf, mask);
    // painted body: three facets with the scalloped front edge of a sharpened pencil
    let body_end = if st.eraser.is_some() { fb + 1.0 } else { len };
    for k in 0..3 {
        let y0 = -hw + k as f32 * w / 3.0;
        let y1 = y0 + w / 3.0;
        let mut pts = vec![];
        for i in 0..=12 {
            let y = y0 + (y1 - y0) * i as f32 / 12.0;
            let u = (y + hw) / w;
            pts.push((cl + 0.26 * w * (1.0 - (3.0 * PI * u).sin().abs()), y));
        }
        pts.push((body_end, y1));
        pts.push((body_end, y0));
        fill(pm, &poly(&pts), &solid(color(st.body[k], 1.0)), tf, mask);
    }
    // ferrule
    if st.eraser.is_some() {
        if let Some(r) = tiny_skia::Rect::from_xywh(fb, -hw - 1.0, fe - fb, w + 2.0) {
            let mut metal = Paint::default();
            metal.anti_alias = true;
            metal.shader = vgrad(-hw, hw, &[(0.0, 0xf4f5f6), (0.35, 0xb9bec3), (0.6, 0xe6e8ea), (1.0, 0x6f757b)]);
            fill(pm, &PathBuilder::from_rect(r), &metal, tf, mask);
            for x in [fb + 0.12 * w, fb + 0.27 * w] {
                let p = poly(&[(x, -hw), (x + 3.0, -hw), (x + 3.0, hw), (x, hw)]);
                fill(pm, &p, &solid(color(0, 0.28)), tf, mask);
            }
        }
    }
}

/// A slim black fineliner, tip at `tip`.
fn fineliner(pm: &mut Pixmap, mask: Option<&Mask>, tip: (f32, f32), ang_deg: f32, len: f32, w: f32) {
    let a = ang_deg.to_radians();
    let (c, s) = (a.cos(), a.sin());
    let tf = Transform::from_row(c, s, -s, c, tip.0, tip.1);
    let hw = w / 2.0;
    let outline = poly(&[(0.0, 0.0), (1.6 * w, -hw), (len, -hw), (len, hw), (1.6 * w, hw)]);
    for (off, al) in [(30.0, 0.05), (18.0, 0.07), (9.0, 0.09)] {
        let sh = Transform::from_row(c, s, -s, c, tip.0 + off * 0.35, tip.1 + off);
        fill(pm, &outline, &solid(color(0, al)), sh, mask);
    }
    let mut metal = Paint::default();
    metal.anti_alias = true;
    metal.shader = vgrad(-hw, hw, &[(0.0, 0xf2f3f4), (0.45, 0xaab0b6), (1.0, 0x5d6268)]);
    // needle tip and metal cone
    fill(pm, &poly(&[(0.0, -0.05 * w), (0.55 * w, -0.07 * w), (0.55 * w, 0.07 * w), (0.0, 0.05 * w)]), &solid(color(0x8f959b, 1.0)), tf, mask);
    fill(pm, &poly(&[(0.5 * w, -0.1 * w), (1.6 * w, -0.42 * w), (1.6 * w, 0.42 * w), (0.5 * w, 0.1 * w)]), &metal, tf, mask);
    // grip and body
    let mut grip = Paint::default();
    grip.anti_alias = true;
    grip.shader = vgrad(-hw, hw, &[(0.0, 0x55595e), (1.0, 0x24272b)]);
    if let Some(p) = draw::rrect_path(1.55 * w, -0.44 * w, 1.7 * w, 0.88 * w, 0.12 * w) {
        fill(pm, &p, &grip, tf, mask);
    }
    let mut body = Paint::default();
    body.anti_alias = true;
    body.shader = vgrad(-hw, hw, &[(0.0, 0x3d4247), (0.3, 0x2a2e33), (1.0, 0x16181b)]);
    if let Some(p) = draw::rrect_path(3.2 * w, -hw, len - 3.2 * w, w, 0.35 * w) {
        fill(pm, &p, &body, tf, mask);
    }
    // pocket clip
    if let Some(p) = draw::rrect_path(len - 2.6 * w, -hw - 0.16 * w, 2.2 * w, 0.2 * w, 0.08 * w) {
        fill(pm, &p, &metal, tf, mask);
    }
}

fn knob_at(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, mask: Option<&Mask>) {
    let img = knob::image(r, 1.0);
    let pad = knob::pad(r, 1.0);
    pm.draw_pixmap((cx - r - pad).round() as i32, (cy - r - pad).round() as i32, img.as_ref(), &PixmapPaint::default(), Transform::identity(), mask);
}

fn polar(cx: f32, cy: f32, r: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + r * a.sin(), cy - r * a.cos())
}

// ------------------------------------------------------------------ the six options

/// A — a graphite pencil finishing a loose line on warm paper.
fn option_a() -> Pixmap {
    let (mut pm, mask) = new_icon();
    tile_bg(&mut pm, 0xfcfbf7, 0xe8e3d6, color(0, 0.08));
    let guide = spline(&[(185.0, 720.0), (330.0, 712.0), (470.0, 718.0)], 12);
    ink(&mut pm, &guide, &swell(4.0, 8.0), INK, 0.45, 0.3, Some(&mask));
    let path = spline(&[(190.0, 610.0), (245.0, 505.0), (330.0, 470.0), (395.0, 540.0), (440.0, 630.0), (520.0, 650.0)], 26);
    ink(&mut pm, &path, &swell(10.0, 30.0), INK, 0.92, 0.22, Some(&mask));
    pencil(&mut pm, Some(&mask), (520.0, 650.0), -45.0, 500.0, 118.0, &PENCIL_GREY);
    pm
}

/// B — the Tool Knob, its red dot drawing a pencil line out onto the tile.
fn option_b() -> Pixmap {
    let (mut pm, mask) = new_icon();
    tile_bg(&mut pm, 0xf4f5f7, 0xd9dce1, color(0, 0.08));
    let (cx, cy, r) = (565.0, 415.0, 172.0);
    let start = polar(cx, cy, r * 1.02, 212.0);
    let path = spline(&[start, (395.0, 640.0), (330.0, 735.0), (430.0, 800.0), (610.0, 775.0), (790.0, 690.0)], 26);
    ink(&mut pm, &path, &|t| 8.0 + 26.0 * (PI * t.powf(0.8)).sin().max(0.0).powf(0.7), INK, 0.92, 0.22, Some(&mask));
    knob_at(&mut pm, cx, cy, r, Some(&mask));
    knob::dot(&mut pm.as_mut(), 1.0, cx, cy, r, 212.0, RED);
    pm
}

/// C — a spiral-bound sketchbook with a quick perspective box (architect's pad).
fn option_c() -> Pixmap {
    let (mut pm, mask) = new_icon();
    tile_bg(&mut pm, 0xe9ecef, 0xd2d6db, color(0, 0.08));
    let (pcx, pcy) = (512.0, 548.0);
    let a = (-5.0f32).to_radians();
    let (c, s) = (a.cos(), a.sin());
    let tf = Transform::from_row(c, s, -s, c, pcx, pcy);
    let tp = |x: f32, y: f32| (pcx + c * x - s * y, pcy + s * x + c * y);
    let (pw, ph) = (560.0, 580.0);
    // page shadow, page thickness, page
    for (off, al) in [(30.0, 0.05), (18.0, 0.07), (8.0, 0.09)] {
        if let Some(p) = draw::rrect_path(-pw / 2.0 + off * 0.3, -ph / 2.0 + off, pw, ph, 22.0) {
            fill(&mut pm, &p, &solid(color(0, al)), tf, Some(&mask));
        }
    }
    if let Some(p) = draw::rrect_path(-pw / 2.0 + 6.0, -ph / 2.0 + 10.0, pw, ph, 22.0) {
        fill(&mut pm, &p, &solid(color(0xe7e3d9, 1.0)), tf, Some(&mask));
    }
    if let Some(p) = draw::rrect_path(-pw / 2.0, -ph / 2.0, pw, ph, 22.0) {
        fill(&mut pm, &p, &solid(color(0xfdfcf8, 1.0)), tf, Some(&mask));
    }
    // the sketch: a two-point perspective box with overshooting construction lines
    let g = |pm: &mut Pixmap, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, al: f32| {
        let (ux, uy) = ((x2 - x1), (y2 - y1));
        let l = (ux * ux + uy * uy).sqrt();
        let (ux, uy) = (ux / l, uy / l);
        let o = 16.0;
        let pts = [tp(x1 - ux * o, y1 - uy * o), tp(x2 + ux * o, y2 + uy * o)];
        let path = spline(&pts, 4);
        ink(pm, &path, &|_| w, INK, al, 0.2, Some(&mask));
    };
    g(&mut pm, -210.0, 60.0, 210.0, 60.0, 7.0, 0.45); // horizon
    let (nx, nt, nb) = (-20.0, -140.0, 190.0);
    g(&mut pm, nx, nt, nx, nb, 17.0, 0.95);
    g(&mut pm, nx, nt, -190.0, -60.0, 17.0, 0.95);
    g(&mut pm, nx, nb, -190.0, 140.0, 17.0, 0.95);
    g(&mut pm, -190.0, -60.0, -190.0, 140.0, 17.0, 0.95);
    g(&mut pm, nx, nt, 190.0, -70.0, 17.0, 0.95);
    g(&mut pm, nx, nb, 190.0, 145.0, 17.0, 0.95);
    g(&mut pm, 190.0, -70.0, 190.0, 145.0, 17.0, 0.95);
    // red marker shade on the right face
    let band = [tp(nx + 14.0, nt + 40.0), tp(176.0, -42.0), tp(176.0, 126.0), tp(nx + 14.0, nb - 18.0)];
    let mut layer = Pixmap::new(1024, 1024).expect("layer");
    fill(&mut layer, &poly(&band), &solid(color(RED, 1.0)), Transform::identity(), None);
    pm.draw_pixmap(0, 0, layer.as_ref(), &PixmapPaint { opacity: 0.30, ..Default::default() }, Transform::identity(), Some(&mask));
    // spiral rings along the top edge
    for i in 0..7 {
        let x = -210.0 + i as f32 * 70.0;
        let y = -ph / 2.0;
        if let Some(p) = PathBuilder::from_circle(x, y + 30.0, 11.0) {
            fill(&mut pm, &p, &solid(color(0x3a3f45, 0.85)), tf, Some(&mask));
        }
        if let Some(p) = draw::rrect_path(x - 9.0, y - 38.0, 18.0, 76.0, 9.0) {
            let mut metal = Paint::default();
            metal.anti_alias = true;
            metal.shader = LinearGradient::new(Point::from_xy(x - 9.0, 0.0), Point::from_xy(x + 9.0, 0.0), vec![GradientStop::new(0.0, color(0x6f757b, 1.0)), GradientStop::new(0.45, color(0xeef0f2, 1.0)), GradientStop::new(1.0, color(0x8f959b, 1.0))], SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(color(0x8f959b, 1.0)));
            fill(&mut pm, &p, &metal, tf, Some(&mask));
        }
    }
    pm
}

/// D — one confident red marker stroke over a light pencil line, on warm paper (it reads as an N for Nour).
fn option_d() -> Pixmap {
    let (mut pm, mask) = new_icon();
    tile_bg(&mut pm, 0xfcfbf7, 0xebe5d7, color(0, 0.08));
    let guide = spline(&[(220.0, 700.0), (420.0, 676.0), (620.0, 690.0), (800.0, 668.0)], 16);
    ink(&mut pm, &guide, &swell(5.0, 11.0), INK, 0.55, 0.25, Some(&mask));
    let sw = spline(&[(250.0, 610.0), (330.0, 470.0), (430.0, 430.0), (480.0, 540.0), (560.0, 640.0), (680.0, 560.0), (780.0, 330.0)], 30);
    ink(&mut pm, &sw, &|t| 14.0 + 92.0 * (PI * t).sin().max(0.0).powf(0.55) * (1.0 - 0.45 * t), RED, 0.9, 0.0, Some(&mask));
    // a darker core where the marker went over twice
    let core: Vec<(f32, f32)> = sw.iter().skip(sw.len() / 3).take(sw.len() / 3).copied().collect();
    ink(&mut pm, &core, &swell(4.0, 30.0), 0xb3161b, 0.35, 0.0, Some(&mask));
    pm
}

/// E — tracing paper over a sheet, a floor-plan corner with a dimension line, and a fineliner.
fn option_e() -> Pixmap {
    let (mut pm, mask) = new_icon();
    tile_bg(&mut pm, 0xedf0ee, 0xd6dcd8, color(0, 0.08));
    let sheet = |pm: &mut Pixmap, deg: f32, col: Color, edge: Color, sh: bool| {
        let a = deg.to_radians();
        let (c, s) = (a.cos(), a.sin());
        let tf = Transform::from_row(c, s, -s, c, 512.0, 520.0);
        if sh {
            for (off, al) in [(24.0, 0.05), (12.0, 0.07)] {
                if let Some(p) = draw::rrect_path(-300.0 + off * 0.3, -300.0 + off, 600.0, 600.0, 14.0) {
                    fill(pm, &p, &solid(color(0, al)), tf, Some(&mask));
                }
            }
        }
        if let Some(p) = draw::rrect_path(-300.0, -300.0, 600.0, 600.0, 14.0) {
            fill(pm, &p, &solid(col), tf, Some(&mask));
            let st = Stroke { width: 2.0, ..Default::default() };
            pm.stroke_path(&p, &solid(edge), &st, tf, Some(&mask));
        }
    };
    sheet(&mut pm, 7.0, color(0xffffff, 1.0), color(0, 0.06), true);
    sheet(&mut pm, -5.0, color(0xf4f7f4, 0.62), color(0x7f8a84, 0.25), false);
    // plan: walls with a door, and a dimension line
    let wall = color(INK, 1.0);
    line(&mut pm, &[(300.0, 300.0), (300.0, 640.0), (380.0, 640.0)], wall, 30.0, Some(&mask));
    line(&mut pm, &[(500.0, 640.0), (610.0, 640.0)], wall, 30.0, Some(&mask));
    line(&mut pm, &[(500.0, 640.0), (500.0, 520.0)], wall, 9.0, Some(&mask));
    let arc: Vec<(f32, f32)> = (0..=24).map(|i| polar(500.0, 640.0, 120.0, 270.0 + 90.0 * i as f32 / 24.0)).collect();
    line(&mut pm, &arc, color(INK, 0.6), 6.0, Some(&mask));
    let dim = color(INK, 0.85);
    line(&mut pm, &[(300.0, 672.0), (300.0, 742.0)], dim, 6.0, Some(&mask));
    line(&mut pm, &[(610.0, 672.0), (610.0, 742.0)], dim, 6.0, Some(&mask));
    line(&mut pm, &[(280.0, 720.0), (630.0, 720.0)], dim, 7.0, Some(&mask));
    for x in [300.0, 610.0] {
        line(&mut pm, &[(x - 16.0, 736.0), (x + 16.0, 704.0)], dim, 9.0, Some(&mask));
    }
    // the red revision cloud mark, small
    if let Some(p) = PathBuilder::from_circle(455.0, 720.0, 13.0) {
        fill(&mut pm, &p, &solid(color(RED, 1.0)), Transform::identity(), Some(&mask));
    }
    fineliner(&mut pm, Some(&mask), (612.0, 704.0), -58.0, 470.0, 70.0);
    pm
}

/// F — dark Photoshop-style tile: the knob in the corner, a white line flowing from its red dot.
fn option_f() -> Pixmap {
    let (mut pm, mask) = new_icon();
    tile_bg(&mut pm, 0x343434, 0x1b1b1b, color(0xffffff, 0.10));
    let (cx, cy, r) = (800.0, 805.0, 330.0);
    knob_at(&mut pm, cx, cy, r, Some(&mask));
    let start = polar(cx, cy, r * 0.77, 300.0);
    let path = spline(&[start, (455.0, 590.0), (335.0, 600.0), (265.0, 500.0), (300.0, 375.0), (420.0, 300.0), (560.0, 290.0)], 26);
    ink(&mut pm, &path, &|t| 9.0 + 24.0 * (PI * t.powf(0.7)).sin().max(0.0).powf(0.7), 0xeeeeee, 0.95, 0.18, Some(&mask));
    {
        let mut m = pm.as_mut();
        knob::dot(&mut m, 1.0, cx, cy, r, 300.0, RED);
    }
    pm
}

// ------------------------------------------------------------------ contact sheet

fn halve(p: &Pixmap) -> Pixmap {
    let (w, h) = (p.width() / 2, p.height() / 2);
    let mut o = Pixmap::new(w, h).expect("half");
    let src = p.data();
    let sw = p.width() as usize;
    let dst = o.data_mut();
    for y in 0..h as usize {
        for x in 0..w as usize {
            for ch in 0..4 {
                let at = |yy: usize, xx: usize| src[(yy * sw + xx) * 4 + ch] as u32;
                let s = at(2 * y, 2 * x) + at(2 * y, 2 * x + 1) + at(2 * y + 1, 2 * x) + at(2 * y + 1, 2 * x + 1);
                dst[(y * w as usize + x) * 4 + ch] = ((s + 2) / 4) as u8;
            }
        }
    }
    o
}

fn scaled(p: &Pixmap, size: u32) -> Pixmap {
    let mut cur = p.clone();
    while cur.width() / 2 >= size {
        cur = halve(&cur);
    }
    if cur.width() == size {
        return cur;
    }
    let mut o = Pixmap::new(size, size).expect("scaled");
    let k = size as f32 / cur.width() as f32;
    o.draw_pixmap(0, 0, cur.as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() }, Transform::from_scale(k, k), None);
    o
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&out).expect("out dir");
    let options: Vec<(&str, &str, Pixmap)> = vec![
        ("A", "Pencil on paper", option_a()),
        ("B", "The knob draws", option_b()),
        ("C", "Sketchbook", option_c()),
        ("D", "Red marker N", option_d()),
        ("E", "Tracing and plan", option_e()),
        ("F", "Dark studio", option_f()),
    ];
    for (l, _, pm) in &options {
        pm.save_png(format!("{out}/option-{l}.png")).expect("save");
    }

    let fonts = text::Fonts::load();
    let (cw, ch) = (460u32, 430u32);
    let (w, h) = (40 + 3 * cw, 130 + 2 * ch);
    let mut sheet = Pixmap::new(w, h).expect("sheet");
    sheet.fill(color(0xf1f3f5, 1.0));
    {
        let mut m = sheet.as_mut();
        fonts.draw(&mut m, "NOUR SKETCH · APP ICON", 40.0, 52.0, 12.0, text::Weight::Bold, 0x6b727a, 1.0, 0.16, 1.0);
        fonts.draw(&mut m, "Six sketch icon options", 40.0, 92.0, 30.0, text::Weight::Regular, INK, 1.0, 0.0, 1.0);
    }
    for (i, (l, name, pm)) in options.iter().enumerate() {
        let x0 = 20 + (i as u32 % 3) * cw;
        let y0 = 120 + (i as u32 / 3) * ch;
        let big = scaled(pm, 320);
        sheet.draw_pixmap(x0 as i32, y0 as i32, big.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        // Dock sizes beside it
        let s64 = scaled(pm, 64);
        let s32 = scaled(pm, 32);
        sheet.draw_pixmap((x0 + 335) as i32, (y0 + 170) as i32, s64.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        sheet.draw_pixmap((x0 + 351) as i32, (y0 + 250) as i32, s32.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        let mut m = sheet.as_mut();
        let lx = x0 as f32 + 34.0;
        let ly = y0 as f32 + 352.0;
        let adv = fonts.draw(&mut m, l, lx, ly, 22.0, text::Weight::Bold, INK, 1.0, 0.0, 1.0);
        fonts.draw(&mut m, name, lx + adv + 12.0, ly, 16.0, text::Weight::Regular, 0x6b727a, 1.0, 0.0, 1.0);
        fonts.draw(&mut m, "64 · 32 px", (x0 + 330) as f32, (y0 + 304) as f32, 11.0, text::Weight::Regular, 0x8f959b, 1.0, 0.0, 1.0);
    }
    sheet.save_png(format!("{out}/icon-options.png")).expect("save sheet");
    println!("wrote 6 options and icon-options.png to {out}");
}
