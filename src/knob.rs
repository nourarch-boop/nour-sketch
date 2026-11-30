//! The Tool Knob: aluminium rim, black felt face, an indicator dot in the ink colour.

use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, Paint, PathBuilder, Pattern, Pixmap, PixmapMut, Point,
    RadialGradient, Shader, SpreadMode, Transform,
};

use crate::draw::{color, conic_disc, fill_circle, stroke_circle};

/// Brushed aluminium, as a conic gradient starting at 20°.
pub const RIM: &[(f32, u32)] = &[
    (0.0, 0xe9ebed), (0.10, 0x8d9298), (0.22, 0xf5f6f7), (0.34, 0xa2a7ac), (0.47, 0xe2e5e7),
    (0.60, 0x7e848a), (0.73, 0xeff0f1), (0.86, 0x9da2a7), (1.0, 0xe9ebed),
];

pub const RAINBOW: &[(f32, u32)] = &[
    (0.0, 0xe5252a), (0.125, 0xf7a416), (0.25, 0xfbd616), (0.375, 0x2fa84f), (0.5, 0x12a9d6),
    (0.625, 0x2470e8), (0.75, 0x8f3fd0), (0.875, 0xe0409a), (1.0, 0xe5252a),
];

fn radial(cx: f32, cy: f32, fx: f32, fy: f32, r: f32, stops: &[(f32, Color)]) -> Shader<'static> {
    RadialGradient::new(
        Point::from_xy(fx, fy),
        Point::from_xy(cx, cy),
        r,
        stops.iter().map(|(t, c)| GradientStop::new(*t, *c)).collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(stops[0].1))
}

fn felt_noise() -> Pixmap {
    let n = 96;
    let mut pm = Pixmap::new(n, n).expect("noise");
    let mut seed: u32 = 0x1234_5678;
    for px in pm.data_mut().chunks_exact_mut(4) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let v = (seed & 255) as f32 / 255.0;
        let a = ((seed >> 8) & 255) as f32 / 255.0 * 0.16;
        px[0] = (v * 255.0 * a) as u8;
        px[1] = (v * 255.0 * a) as u8;
        px[2] = (v * 255.0 * a) as u8;
        px[3] = (a * 255.0) as u8;
    }
    pm
}

/// Extra room around the knob for its shadow, chosen so the centre lands on a whole device pixel.
pub fn pad(r: f32, s: f32) -> f32 {
    (r * 1.5 * s).ceil() / s - r
}

/// The still parts of the knob (shadow, rim, face), drawn once per size and scale.
pub fn image(r: f32, s: f32) -> Pixmap {
    let pad = pad(r, s);
    let size = ((r + pad) * 2.0 * s).round() as u32;
    let mut pm = Pixmap::new(size, size).expect("knob image");
    let c = r + pad;
    {
        let mut m = pm.as_mut();
        let tf = Transform::from_scale(s, s);
        // soft shadow under the puck
        let mut sh = Paint::default();
        sh.anti_alias = true;
        sh.shader = radial(c, c + r * 0.12, c, c + r * 0.12, r * 1.3, &[
            (0.0, color(0, 0.40)),
            (0.72, color(0, 0.22)),
            (1.0, color(0, 0.0)),
        ]);
        if let Some(p) = PathBuilder::from_circle(c, c + r * 0.12, r * 1.3) {
            m.fill_path(&p, &sh, FillRule::Winding, tf, None);
        }
        // aluminium rim
        conic_disc(&mut m, tf, c, c, r, RIM, 20.0, 240);
        stroke_circle(&mut m, s, c, c, r - 0.4, color(0, 0.22), 0.8);
        // felt face
        let fr = r * 0.92;
        let mut face = Paint::default();
        face.anti_alias = true;
        face.shader = radial(c, c, c - fr * 0.24, c - fr * 0.40, fr * 1.05, &[
            (0.0, color(0x2c2c2c, 1.0)),
            (0.56, color(0x121212, 1.0)),
            (1.0, color(0x060606, 1.0)),
        ]);
        if let Some(p) = PathBuilder::from_circle(c, c, fr) {
            m.fill_path(&p, &face, FillRule::Winding, tf, None);
            let noise = felt_noise();
            let mut np = Paint::default();
            np.anti_alias = true;
            np.shader = Pattern::new(noise.as_ref(), SpreadMode::Repeat, FilterQuality::Nearest, 1.0, Transform::from_scale(1.0 / s, 1.0 / s));
            m.fill_path(&p, &np, FillRule::Winding, tf, None);
        }
        // the face sits a little lower than the rim: dark inner edge, faint top light
        stroke_circle(&mut m, s, c, c + r * 0.01, fr - r * 0.02, color(0, 0.55), r * 0.04);
        stroke_circle(&mut m, s, c, c, fr, color(0xffffff, 0.07), 1.0);
    }
    pm
}

/// The indicator dot at `ang_deg` (0 = up, clockwise), glowing in the ink colour.
pub fn dot(pm: &mut PixmapMut, s: f32, cx: f32, cy: f32, r: f32, ang_deg: f32, ink: u32) {
    let a = ang_deg.to_radians();
    let rr = r * 0.77;
    let (x, y) = (cx + rr * a.sin(), cy - rr * a.cos());
    let dr = r * 0.072;
    let mut glow = Paint::default();
    glow.anti_alias = true;
    glow.shader = radial(x, y, x, y, dr * 2.8, &[(0.0, color(ink, 0.55)), (1.0, color(ink, 0.0))]);
    if let Some(p) = PathBuilder::from_circle(x, y, dr * 2.8) {
        pm.fill_path(&p, &glow, FillRule::Winding, Transform::from_scale(s, s), None);
    }
    fill_circle(pm, s, x, y, dr, color(ink, 1.0));
    stroke_circle(pm, s, x, y + dr * 0.08, dr * 0.85, color(0, 0.28), dr * 0.25);
}

/// The colour satellite's badge: a rainbow ring around the ink colour.
pub fn colour_badge(pm: &mut PixmapMut, s: f32, cx: f32, cy: f32, ro: f32, ink: u32, bg: u32) {
    // drawn on a small layer so the ring's mask stays tiny
    let size = ((ro * 2.0 + 4.0) * s).ceil() as u32;
    let Some(mut layer) = Pixmap::new(size, size) else { return };
    let c = ro + 2.0;
    {
        let mut m = layer.as_mut();
        conic_disc(&mut m, Transform::from_scale(s, s), c, c, ro, RAINBOW, 0.0, 48);
        fill_circle(&mut m, s, c, c, ro * 0.56, color(bg, 1.0));
        fill_circle(&mut m, s, c, c, ro * 0.5, color(ink, 1.0));
        stroke_circle(&mut m, s, c, c, ro * 0.5, color(0, 0.18), 0.8);
    }
    let x = ((cx - c) * s).round() as i32;
    let y = ((cy - c) * s).round() as i32;
    pm.draw_pixmap(x, y, layer.as_ref(), &Default::default(), Transform::identity(), None);
}
