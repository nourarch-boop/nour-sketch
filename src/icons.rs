//! Line icons on a 24-point grid, the same drawings as on the concept board.

use std::collections::HashMap;
use std::sync::OnceLock;

use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, PixmapMut, Stroke, StrokeDash, Transform};

use crate::draw::{color, solid};

type Parts = &'static [(&'static str, bool)];

const ICONS: &[(&str, Parts)] = &[
    ("pencil", &[("M4 20L5.2 15.6L15.8 5A2 2 0 0 1 18.6 5L19 5.4A2 2 0 0 1 19 8.2L8.4 18.8L4 20Z", false), ("M14 6.8L17.2 10", false)]),
    ("marker", &[("M16 3.5L20.5 8L11.5 17L7 12.5Z", false), ("M7 12.5L4.5 17.5L6.5 19.5L11.5 17", false), ("M13.6 6L18 10.4", false)]),
    ("eraser", &[("M8.5 19.5L3.9 14.9A1.5 1.5 0 0 1 3.9 12.8L12.3 4.4A1.5 1.5 0 0 1 14.4 4.4L19.6 9.6A1.5 1.5 0 0 1 19.6 11.7L11.6 19.5", false), ("M8 10.7L13.3 16", false), ("M8.5 19.5L20 19.5", false)]),
    ("fineliner", &[("M18.5 3.5L20.5 5.5L9 17L6 18L7 15Z", false), ("M6 18L3.5 20.5", false), ("M16 6L18 8", false)]),
    ("brush", &[("M20.5 3.5C17 5.1 12.5 9.5 10.5 12.3L12.7 14.5C15.5 12.5 19.9 8 21.5 4.5Z", false), ("M10.2 12.6C7.6 12.4 5.8 14 5.6 16.4C5.5 18 4.7 19 3.5 19.5C6.8 20.4 10.9 19.7 11.9 15.9", false)]),
    ("qalam", &[("M4 20L7.5 11.5L17 4L20 7L12.5 16.5Z", false), ("M4 20L12 12", false), ("M13.5 6.5L17.5 10.5", false)]),
    ("charcoal", &[("M6 14.5L15 5.5L18.5 9L9.5 18Z", false), ("M4.5 20.5L4.51 20.5M7.5 21L7.51 21M10.5 20.6L10.51 20.6M13.5 21L13.51 21", false)]),
    ("line", &[("M5.5 18.5L18.5 5.5", false), ("M3.3 19A1.7 1.7 0 1 0 6.7 19A1.7 1.7 0 1 0 3.3 19Z", false), ("M17.3 5A1.7 1.7 0 1 0 20.7 5A1.7 1.7 0 1 0 17.3 5Z", false)]),
    ("shape", &[("M4.5 11.5L11.5 11.5A1 1 0 0 1 12.5 12.5L12.5 19.5A1 1 0 0 1 11.5 20.5L4.5 20.5A1 1 0 0 1 3.5 19.5L3.5 12.5A1 1 0 0 1 4.5 11.5Z", false), ("M10.5 8.5A5 5 0 1 0 20.5 8.5A5 5 0 1 0 10.5 8.5Z", false)]),
    ("lasso", &[("M3.5 9.5A8.5 5 0 1 0 20.5 9.5A8.5 5 0 1 0 3.5 9.5Z", true), ("M6.8 13.7C5.8 15.3 6.4 17 8.1 17.7C9.5 18.3 9.6 19.6 8.5 20.5", false)]),
    ("hand", &[("M8 12.5L8 6A1.5 1.5 0 0 1 11 6L11 11.5", false), ("M11 11L11 4.5A1.5 1.5 0 0 1 14 4.5L14 11", false), ("M14 11L14 6A1.5 1.5 0 0 1 17 6L17 13.5C17 17.6 14.1 20.5 10.4 20.5C7.8 20.5 6.1 19.3 4.8 17.2L2.8 13.9A1.5 1.5 0 0 1 5.3 12.3L8 14", false)]),
    ("image", &[("M4.5 5L19.5 5A1.5 1.5 0 0 1 21 6.5L21 17.5A1.5 1.5 0 0 1 19.5 19L4.5 19A1.5 1.5 0 0 1 3 17.5L3 6.5A1.5 1.5 0 0 1 4.5 5Z", false), ("M3 16L8 11L12 15L15 12L21 17.5", false), ("M14 9A1.5 1.5 0 1 0 17 9A1.5 1.5 0 1 0 14 9Z", false)]),
    ("share", &[("M12 15L12 3.5", false), ("M7.5 8L12 3.5L16.5 8", false), ("M5 12.5L5 20L19 20L19 12.5", false)]),
    ("undo", &[("M9 14L4 9L9 4", false), ("M4 9L14.5 9A5.5 5.5 0 0 1 14.5 20L11 20", false)]),
    ("redo", &[("M15 14L20 9L15 4", false), ("M20 9L9.5 9A5.5 5.5 0 0 0 9.5 20L13 20", false)]),
    // a push pin: its head, collar and point
    ("pin", &[("M9 3.5L15 3.5L14 9.5L17.5 13L17.5 14.5L6.5 14.5L6.5 13L10 9.5Z", false), ("M12 14.5L12 21", false)]),
    ("newsheet", &[("M6 3L14 3L18 7L18 21L6 21Z", false), ("M14 3L14 7L18 7", false), ("M9.5 14L14.5 14", false), ("M12 11.5L12 16.5", false)]),
];

fn to_path(d: &str) -> Option<Path> {
    let bez = kurbo::BezPath::from_svg(d).ok()?;
    let mut pb = PathBuilder::new();
    for el in bez.elements() {
        match *el {
            kurbo::PathEl::MoveTo(p) => pb.move_to(p.x as f32, p.y as f32),
            kurbo::PathEl::LineTo(p) => pb.line_to(p.x as f32, p.y as f32),
            kurbo::PathEl::QuadTo(a, b) => pb.quad_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32),
            kurbo::PathEl::CurveTo(a, b, c) => pb.cubic_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32, c.x as f32, c.y as f32),
            kurbo::PathEl::ClosePath => pb.close(),
        }
    }
    pb.finish()
}

static CACHE: OnceLock<HashMap<&'static str, Vec<(Path, bool)>>> = OnceLock::new();

/// Draws icon `id` centred on (cx, cy), `size` points wide.
#[allow(clippy::too_many_arguments)]
pub fn draw(pm: &mut PixmapMut, id: &str, cx: f32, cy: f32, size: f32, rgb: u32, alpha: f32, s: f32) {
    let map = CACHE.get_or_init(|| {
        ICONS
            .iter()
            .map(|(k, parts)| (*k, parts.iter().filter_map(|(d, dash)| to_path(d).map(|p| (p, *dash))).collect()))
            .collect()
    });
    let Some(parts) = map.get(id) else { return };
    let k = size / 24.0 * s;
    let tf = Transform::from_row(k, 0.0, 0.0, k, (cx - size / 2.0) * s, (cy - size / 2.0) * s);
    let paint = solid(color(rgb, alpha));
    for (p, dash) in parts {
        let mut st = Stroke { width: 1.6, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        if *dash {
            st.dash = StrokeDash::new(vec![2.2, 2.2], 0.0);
        }
        pm.stroke_path(p, &paint, &st, tf, None);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_icon_parses() {
        for (name, parts) in super::ICONS {
            for (d, _) in *parts {
                assert!(super::to_path(d).is_some(), "icon {name} part {d} did not parse");
            }
        }
    }
}
