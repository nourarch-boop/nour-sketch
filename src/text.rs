//! Text drawn straight into the frame with ab_glyph, using the system UI font
//! (San Francisco on the Mac, as Nour Studio does when Inter is not installed).

use ab_glyph::{point, Font, FontVec, GlyphId, PxScale, ScaleFont, VariableFont};
use tiny_skia::PixmapMut;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Regular,
    Bold,
    /// Georgia, for dialog headlines (Nour Standard).
    Head,
}

pub struct Fonts {
    regular: FontVec,
    bold: FontVec,
    head: Option<FontVec>,
}

fn read(path: &str, index: u32) -> Option<FontVec> {
    let data = std::fs::read(path).ok()?;
    FontVec::try_from_vec_and_index(data, index).ok()
}

/// Asks fontconfig (Linux) which font file answers `pattern`, e.g. "sans-serif:weight=80".
#[cfg(target_os = "linux")]
fn fc_match(pattern: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
    let p = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!p.is_empty() && std::path::Path::new(&p).exists()).then_some(p)
}

/// A font from a file, set to `weight` when it is a variable font.
#[cfg(target_os = "linux")]
fn read_weight(path: &str, weight: f32) -> Option<FontVec> {
    let mut f = read(path, 0)?;
    let _ = f.set_variation(b"wght", weight);
    Some(f)
}

impl Fonts {
    pub fn load() -> Fonts {
        let mut f = Self::load_ui();
        f.head = [
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            "C:\\Windows\\Fonts\\georgia.ttf",
            "/usr/share/fonts/msttcore/georgia.ttf",
            "/usr/share/fonts/google-noto-vf/NotoSerif[wght].ttf",
            "/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf",
        ]
        .iter()
        .find_map(|p| read(p, 0));
        #[cfg(target_os = "linux")]
        if f.head.is_none() {
            f.head = fc_match("serif").and_then(|p| read_weight(&p, 400.0));
        }
        f
    }

    fn load_ui() -> Fonts {
        // Variable fonts with a weight axis: one file gives both weights.
        let variable = [
            "/System/Library/Fonts/SFNS.ttf",
            "/usr/share/fonts/google-noto-vf/NotoSans[wght].ttf",
            "/usr/share/fonts/rsms-inter-vf-fonts/InterVariable.ttf",
            "/usr/share/fonts/google-inter-fonts/InterVariable.ttf",
        ];
        for p in variable {
            if let (Some(mut r), Some(mut b)) = (read(p, 0), read(p, 0)) {
                if r.set_variation(b"wght", 400.0) && b.set_variation(b"wght", 600.0) {
                    return Fonts { regular: r, bold: b, head: None };
                }
            }
        }
        let pairs = [
            ("C:\\Windows\\Fonts\\segoeui.ttf", 0, "C:\\Windows\\Fonts\\seguisb.ttf", 0),
            ("/System/Library/Fonts/HelveticaNeue.ttc", 0, "/System/Library/Fonts/HelveticaNeue.ttc", 1),
            ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", 0, "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf", 0),
            ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0, "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
        ];
        for (a, ai, b, bi) in pairs {
            if let (Some(r), Some(bo)) = (read(a, ai), read(b, bi)) {
                return Fonts { regular: r, bold: bo, head: None };
            }
        }
        // Linux: whatever the desktop uses for sans-serif (fontconfig weights: 80 regular, 180 semibold)
        #[cfg(target_os = "linux")]
        {
            let r = fc_match("sans-serif:weight=80").and_then(|p| read_weight(&p, 400.0));
            let b = fc_match("sans-serif:weight=180").and_then(|p| read_weight(&p, 600.0));
            if let (Some(r), Some(b)) = (r, b) {
                return Fonts { regular: r, bold: b, head: None };
            }
        }
        panic!("Nour Sketch could not find a system font to draw its text");
    }

    fn f(&self, w: Weight) -> &FontVec {
        match w {
            Weight::Regular => &self.regular,
            Weight::Bold => &self.bold,
            Weight::Head => self.head.as_ref().unwrap_or(&self.regular),
        }
    }

    /// ab_glyph scales by the font's full height; this gives a CSS-like em size.
    fn px(f: &FontVec, size: f32) -> PxScale {
        let upm = f.units_per_em().unwrap_or(1000.0);
        PxScale::from(size * f.height_unscaled() / upm)
    }

    /// Width in logical points. `track` is extra spacing in em (0.14 = spaced capitals).
    pub fn measure(&self, text: &str, size: f32, w: Weight, track: f32) -> f32 {
        let f = self.f(w);
        let sf = f.as_scaled(Self::px(f, size));
        let mut x = 0.0;
        let mut prev: Option<GlyphId> = None;
        let mut n = 0;
        for c in text.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            x += sf.h_advance(id) + track * size;
            prev = Some(id);
            n += 1;
        }
        if n > 0 {
            x -= track * size;
        }
        x
    }

    /// Draws text with its baseline at `y`; returns the width drawn (logical points).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, pm: &mut PixmapMut, text: &str, x: f32, y: f32, size: f32, w: Weight, rgb: u32, alpha: f32, track: f32, s: f32) -> f32 {
        let f = self.f(w);
        let scale = Self::px(f, size * s);
        let sf = f.as_scaled(scale);
        let pw = pm.width() as i32;
        let ph = pm.height() as i32;
        let data = pm.data_mut();
        let (r, g, b) = (((rgb >> 16) & 255) as f32, ((rgb >> 8) & 255) as f32, (rgb & 255) as f32);
        let mut caret = x * s;
        let mut prev: Option<GlyphId> = None;
        let mut n = 0;
        for c in text.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                caret += sf.kern(p, id);
            }
            let glyph = id.with_scale_and_position(scale, point(caret, y * s));
            caret += sf.h_advance(id) + track * size * s;
            prev = Some(id);
            n += 1;
            if let Some(og) = f.outline_glyph(glyph) {
                let bb = og.px_bounds();
                og.draw(|gx, gy, cov| {
                    let px = bb.min.x as i32 + gx as i32;
                    let py = bb.min.y as i32 + gy as i32;
                    if px < 0 || py < 0 || px >= pw || py >= ph {
                        return;
                    }
                    let a = (cov * alpha).clamp(0.0, 1.0);
                    if a <= 0.0 {
                        return;
                    }
                    let i = ((py * pw + px) * 4) as usize;
                    let inv = 1.0 - a;
                    data[i] = (r * a + data[i] as f32 * inv).round() as u8;
                    data[i + 1] = (g * a + data[i + 1] as f32 * inv).round() as u8;
                    data[i + 2] = (b * a + data[i + 2] as f32 * inv).round() as u8;
                    data[i + 3] = (255.0 * a + data[i + 3] as f32 * inv).round() as u8;
                });
            }
        }
        if n > 0 {
            caret -= track * size * s;
        }
        caret / s - x
    }

    /// Draws text centred on `cx`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_c(&self, pm: &mut PixmapMut, text: &str, cx: f32, y: f32, size: f32, w: Weight, rgb: u32, alpha: f32, track: f32, s: f32) {
        let tw = self.measure(text, size, w, track);
        self.draw(pm, text, cx - tw / 2.0, y, size, w, rgb, alpha, track, s);
    }
}
