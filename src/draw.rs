//! Small drawing helpers on top of tiny-skia. Coordinates are logical points;
//! `s` is the screen scale (2.0 on a Retina display).

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, PixmapMut, Point,
    Rect, Shader, SpreadMode, Stroke, StrokeDash, Transform,
};

pub fn color(hex: u32, a: f32) -> Color {
    Color::from_rgba8(
        ((hex >> 16) & 255) as u8,
        ((hex >> 8) & 255) as u8,
        (hex & 255) as u8,
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

fn sc(s: f32) -> Transform {
    Transform::from_scale(s, s)
}

pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.5523 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub fn fill_rrect(pm: &mut PixmapMut, s: f32, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    if let Some(p) = rrect_path(x, y, w, h, r) {
        pm.fill_path(&p, &solid(c), FillRule::Winding, sc(s), None);
    }
}

pub fn stroke_rrect(pm: &mut PixmapMut, s: f32, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, width: f32) {
    if let Some(p) = rrect_path(x, y, w, h, r) {
        let st = Stroke { width, ..Default::default() };
        pm.stroke_path(&p, &solid(c), &st, sc(s), None);
    }
}

pub fn dashed_rrect(pm: &mut PixmapMut, s: f32, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, width: f32) {
    if let Some(p) = rrect_path(x, y, w, h, r) {
        let st = Stroke { width, dash: StrokeDash::new(vec![5.0, 4.0], 0.0), ..Default::default() };
        pm.stroke_path(&p, &solid(c), &st, sc(s), None);
    }
}

/// Fills a rounded rectangle minus an inner rectangle (a shadow rim): only the rim
/// is touched, which is far cheaper than filling the whole area.
pub fn fill_ring(pm: &mut PixmapMut, s: f32, outer: (f32, f32, f32, f32, f32), inner: (f32, f32, f32, f32), c: Color) {
    let (x, y, w, h, r) = outer;
    let Some(o) = rrect_path(x, y, w, h, r) else { return };
    let mut pb = PathBuilder::new();
    pb.push_path(&o);
    if let Some(i) = Rect::from_xywh(inner.0, inner.1, inner.2, inner.3) {
        pb.push_rect(i);
    }
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, &solid(c), FillRule::EvenOdd, sc(s), None);
    }
}

pub fn grad_rrect(pm: &mut PixmapMut, s: f32, x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
    if let Some(p) = rrect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(bottom));
        pm.fill_path(&p, &paint, FillRule::Winding, sc(s), None);
    }
}

pub fn fill_circle(pm: &mut PixmapMut, s: f32, cx: f32, cy: f32, r: f32, c: Color) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r.max(0.1)) {
        pm.fill_path(&p, &solid(c), FillRule::Winding, sc(s), None);
    }
}

pub fn stroke_circle(pm: &mut PixmapMut, s: f32, cx: f32, cy: f32, r: f32, c: Color, width: f32) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r.max(0.1)) {
        let st = Stroke { width, ..Default::default() };
        pm.stroke_path(&p, &solid(c), &st, sc(s), None);
    }
}

pub fn fill_rect(pm: &mut PixmapMut, s: f32, x: f32, y: f32, w: f32, h: f32, c: Color) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        pm.fill_rect(r, &solid(c), sc(s), None);
    }
}

/// Colour at position t (0..1) along a list of stops.
pub fn lerp_stops(stops: &[(f32, u32)], t: f32) -> (f32, f32, f32) {
    let ch = |h: u32, sh: u32| ((h >> sh) & 255) as f32;
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t >= t0 && t <= t1 {
            let k = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
            return (
                ch(c0, 16) + (ch(c1, 16) - ch(c0, 16)) * k,
                ch(c0, 8) + (ch(c1, 8) - ch(c0, 8)) * k,
                ch(c0, 0) + (ch(c1, 0) - ch(c0, 0)) * k,
            );
        }
    }
    let c = stops.last().map(|s| s.1).unwrap_or(0);
    (ch(c, 16), ch(c, 8), ch(c, 0))
}

/// A disc coloured like a CSS conic gradient (0° = up, clockwise), drawn as thin
/// wedges inside an anti-aliased circle mask so the edge stays smooth.
pub fn conic_disc(pm: &mut PixmapMut, tf: Transform, cx: f32, cy: f32, radius: f32, stops: &[(f32, u32)], from_deg: f32, n: usize) {
    let Some(mut mask) = Mask::new(pm.width(), pm.height()) else { return };
    if let Some(circle) = PathBuilder::from_circle(cx, cy, radius) {
        mask.fill_path(&circle, FillRule::Winding, true, tf);
    }
    let pt = |deg: f32, r: f32| {
        let a = deg.to_radians();
        (cx + r * a.sin(), cy - r * a.cos())
    };
    for i in 0..n {
        let a0 = from_deg + 360.0 * i as f32 / n as f32;
        let a1 = from_deg + 360.0 * (i + 1) as f32 / n as f32 + 0.8;
        let (r, g, b) = lerp_stops(stops, (i as f32 + 0.5) / n as f32);
        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy);
        let (x0, y0) = pt(a0, radius + 2.0);
        let (x1, y1) = pt(a1, radius + 2.0);
        pb.line_to(x0, y0);
        pb.line_to(x1, y1);
        pb.close();
        if let Some(p) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color_rgba8(r as u8, g as u8, b as u8, 255);
            paint.anti_alias = false;
            pm.fill_path(&p, &paint, FillRule::Winding, tf, Some(&mask));
        }
    }
}
