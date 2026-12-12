//! The game's one pixel icon sheet (#183): small marks drawn on an 8x8
//! art grid from the palette, like the portraits and mood badges, so the
//! desk never mixes pixel art with font glyphs or smooth vector shapes.
//! Each art pixel is painted as a whole number of physical pixels and
//! snapped to the pixel grid, so icons stay crisp at any UI scale.
//! Presentation only.

use crate::assets;
use crate::style::palette;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Sense, vec2};

/// Icon size in art pixels (square).
pub(crate) const ICON: usize = 8;

type Grid = [&'static str; ICON];

/// One mark on the sheet. `#` pixels take the caller's colour; `o` pixels
/// are the shared dark outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Up,
    Down,
    Level,
    Tick,
    Cross,
}

impl Icon {
    #[cfg(test)]
    pub(crate) const ALL: [Icon; 5] = [Icon::Up, Icon::Down, Icon::Level, Icon::Tick, Icon::Cross];

    fn grid(self) -> &'static Grid {
        match self {
            Icon::Up => &UP,
            Icon::Down => &DOWN,
            Icon::Level => &LEVEL,
            Icon::Tick => &TICK,
            Icon::Cross => &CROSS,
        }
    }
}

const UP: Grid = [
    "........", "...oo...", "..o##o..", ".o####o.", "o######o", "oooooooo", "........", "........",
];
const DOWN: Grid = [
    "........", "........", "oooooooo", "o######o", ".o####o.", "..o##o..", "...oo...", "........",
];
const LEVEL: Grid = [
    "........", "..oooo..", ".o####o.", ".o####o.", ".o####o.", ".o####o.", "..oooo..", "........",
];
const TICK: Grid = [
    "......oo", ".....o#o", "o...o#o.", "#o.o#o..", "o#o#o...", ".o#o....", "..o.....", "........",
];
const CROSS: Grid = [
    "oo....oo", "o#o..o#o", ".o#oo#o.", "..o##o..", "..o##o..", ".o#oo#o.", "o#o..o#o", "oo....oo",
];

/// Physical pixels per art pixel for an icon about `points` tall.
pub(crate) fn icon_px(points: f32, ppp: f32) -> f32 {
    assets::whole_scale(ICON as f32, points, ppp) / ppp
}

/// Paints `icon` in `color` with its top-left at `at`, each art pixel `px`
/// points square, and returns the area it covers.
pub(crate) fn paint_icon(
    painter: &Painter,
    icon: Icon,
    color: Color32,
    at: Pos2,
    px: f32,
    ppp: f32,
) -> Rect {
    let at = assets::snap(at, ppp);
    // One mesh of plain quads: no edge feathering, so even one-physical-
    // pixel art pixels come out solid.
    let mut mesh = egui::Mesh::default();
    for (y, row) in icon.grid().iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            let fill = match c {
                b'#' => color,
                b'o' => palette().outline,
                _ => continue,
            };
            let min = at + vec2(x as f32 * px, y as f32 * px);
            mesh.add_colored_rect(Rect::from_min_size(min, vec2(px, px)), fill);
        }
    }
    painter.add(mesh);
    Rect::from_min_size(at, vec2(ICON as f32 * px, ICON as f32 * px))
}

/// An icon laid out inline, about `points` tall, e.g. beside a label.
pub(crate) fn icon(ui: &mut egui::Ui, icon: Icon, color: Color32, points: f32) -> egui::Response {
    let ppp = ui.ctx().pixels_per_point();
    let px = icon_px(points, ppp);
    let side = ICON as f32 * px;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_icon(ui.painter(), icon, color, rect.min, px, ppp);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_square_and_use_known_pixels() {
        for i in Icon::ALL {
            for row in i.grid() {
                assert_eq!(row.len(), ICON, "{i:?}");
                assert!(row.bytes().all(|c| matches!(c, b'.' | b'#' | b'o')));
            }
            assert!(
                i.grid().iter().any(|r| r.contains('#')),
                "{i:?} has no fill"
            );
        }
    }

    #[test]
    fn icons_draw_at_whole_physical_pixels() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let px = icon_px(12.0, ppp);
            assert_eq!((px * ppp).fract(), 0.0);
            assert!(px * ppp >= 1.0);
        }
    }
}
