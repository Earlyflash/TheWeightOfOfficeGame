//! In-world dressing for the parts of the game screen outside the office
//! scene (#184), so no bare egui background shows anywhere:
//!
//! - the top bar is a dark wooden strip with a brass rail and rivets, like
//!   the nameplate along the front of a desk ([`top_bar`]);
//! - "The Nation" column is a leather desk blotter with tooled gold edging
//!   and stitched corner pockets, lying on the desk's wood ([`blotter`]);
//! - the cabinet-room prototype stands in front of the office's panelled
//!   wall ([`panelled_wall`]).
//!
//! Everything is painted with the office's whole-number art-pixel scale
//! (taken from the window height, so the pixels match the office's) and
//! the palette, so the colourblind and high-contrast palettes reach it.
//! Static, like the office: no animation, no repaints. Presentation only.

use super::office_scene::{scale, wall};
use super::title_scene::{Canvas, lerp};
use crate::assets;
use crate::style::{art::BRASS, palette};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, vec2};

/// Art pixels collected as shapes, so a panel can paint them under widgets
/// it has already laid out (into a slot reserved before them).
struct Shapes {
    origin: Pos2,
    s: f32,
    out: Vec<Shape>,
}

impl Shapes {
    /// Art pixels over `rect` at the office's scale for a window `window_h`
    /// points tall, with `rect`'s size in art pixels.
    fn new(rect: Rect, window_h: f32, ppp: f32) -> (Shapes, f32, f32) {
        let s = scale(window_h, ppp);
        let shapes = Shapes {
            origin: assets::snap(rect.min, ppp),
            s,
            out: Vec::new(),
        };
        (
            shapes,
            (rect.width() / s).ceil(),
            (rect.height() / s).ceil(),
        )
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        let min = self.origin + vec2(x.round(), y.round()) * self.s;
        let size = vec2(w.round(), h.round()) * self.s;
        self.out
            .push(Shape::rect_filled(Rect::from_min_size(min, size), 0.0, c));
    }

    fn px(&mut self, x: f32, y: f32, c: Color32) {
        self.rect(x, y, 1.0, 1.0, c);
    }

    fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        self.rect(x, y, w, 1.0, c);
        self.rect(x, y + h - 1.0, w, 1.0, c);
        self.rect(x, y, 1.0, h, c);
        self.rect(x + w - 1.0, y, 1.0, h, c);
    }
}

/// The top bar's wood: the desk's dark wood, darkened so the bar's light
/// text keeps its contrast.
fn strip_wood() -> Color32 {
    lerp(palette().wood_dark, palette().outline, 0.65)
}

/// The blotter's leather: the chairs' leather, darkened for the same reason.
fn blotter_leather() -> Color32 {
    lerp(palette().leather, palette().outline, 0.65)
}

/// A side or top panel's frame with `fill`, keeping egui's own margins so
/// the layout inside doesn't move.
fn panel_frame(style: &egui::Style, fill: Color32) -> egui::Frame {
    egui::Frame::side_top_panel(style)
        .fill(fill)
        .stroke(egui::Stroke::NONE)
}

/// The top bar's frame (its fill is the strip's wood).
pub(crate) fn top_bar_frame(style: &egui::Style) -> egui::Frame {
    panel_frame(style, strip_wood())
}

/// Clear leather between the blotter's tooled edging and the text inside it.
/// Less above and below, where a line of text brings its own headroom.
const BLOTTER_PAD: egui::Vec2 = egui::Vec2::new(6.0, 3.0);

/// The blotter column's frame (its fill is the leather), its contents kept
/// [`BLOTTER_PAD`] clear of the tooled edging, two art pixels in, for a
/// window `window_h` points tall.
pub(crate) fn blotter_frame(style: &egui::Style, window_h: f32, ppp: f32) -> egui::Frame {
    let edging = 2.0 * scale(window_h, ppp);
    let pad = |clear: f32| (edging + clear).ceil() as i8;
    let mut f = panel_frame(style, blotter_leather());
    f.inner_margin = egui::Margin::symmetric(pad(BLOTTER_PAD.x), pad(BLOTTER_PAD.y));
    f
}

/// The top bar's brass rail and rivets, painted over its wooden fill.
/// `rect` is the whole bar; put the shapes in a slot reserved before the
/// bar's widgets.
pub(crate) fn top_bar(rect: Rect, window_h: f32, ppp: f32) -> Shape {
    let (mut c, w, ht) = Shapes::new(rect, window_h, ppp);
    let wood = strip_wood();
    // Faint grain: a lighter line every few rows.
    let grain = lerp(wood, palette().wood_dark, 0.5);
    let mut y = 2.0;
    while y < ht - 3.0 {
        c.rect(0.0, y, w, 1.0, grain);
        y += 4.0;
    }
    // The brass rail along the bottom, lit on top, with a dark edge under.
    c.rect(0.0, ht - 3.0, w, 1.0, palette().gold);
    c.rect(0.0, ht - 2.0, w, 1.0, BRASS);
    c.rect(0.0, ht - 1.0, w, 1.0, palette().outline);
    // A rivet at each end of the rail.
    for x in [2.0, w - 4.0] {
        c.rect(x, ht - 3.0, 2.0, 2.0, palette().wood_dark);
        c.px(x, ht - 3.0, palette().gold);
    }
    Shape::Vec(c.out)
}

/// The leather blotter under "The Nation", painted over its leather fill.
/// `rect` is the whole column; put the shapes in a slot reserved before
/// the column's widgets.
pub(crate) fn blotter(rect: Rect, window_h: f32, ppp: f32) -> Shape {
    let (mut c, w, ht) = Shapes::new(rect, window_h, ppp);
    let p = palette();
    let leather = blotter_leather();
    let lw = w;
    // Tooled gold edging one art pixel inside the leather.
    let tooling = lerp(BRASS, leather, 0.55);
    c.outline(1.0, 1.0, lw - 2.0, ht - 2.0, tooling);
    // Corner pockets: darker leather triangles, stitched along the edge.
    let pocket = lerp(leather, p.outline, 0.45);
    let size = 5.0;
    for row in 0..size as u32 {
        let r = row as f32;
        let span = size - r;
        // Top-left and top-right.
        c.rect(0.0, r, span, 1.0, pocket);
        c.rect(lw - span, r, span, 1.0, pocket);
        // Bottom-left and bottom-right.
        c.rect(0.0, ht - 1.0 - r, span, 1.0, pocket);
        c.rect(lw - span, ht - 1.0 - r, span, 1.0, pocket);
        // The stitched diagonal: every other step.
        if row % 2 == 0 {
            c.px(span, r, tooling);
            c.px(lw - span - 1.0, r, tooling);
            c.px(span, ht - 1.0 - r, tooling);
            c.px(lw - span - 1.0, ht - 1.0 - r, tooling);
        }
    }
    Shape::Vec(c.out)
}

/// The office's panelled wall filling `rect`, for the cabinet-room
/// prototype: wallpaper down to a wooden rail at screen y `rail` (the
/// table's lower edge), dark wainscot panels below it, then a skirting
/// board and the floor if the window is taller still.
pub(crate) fn panelled_wall(painter: &Painter, rect: Rect, rail: f32) {
    let painter = painter.with_clip_rect(rect);
    let ppp = painter.pixels_per_point();
    let s = scale(rect.height(), ppp);
    let c = Canvas {
        painter: &painter,
        origin: assets::snap(rect.min, ppp),
        s,
    };
    let (w, ht) = ((rect.width() / s).ceil(), (rect.height() / s).ceil());
    // The office's wall puts its rail this many art pixels above its foot.
    let wainscot = 52.0;
    let foot = ((rail - rect.min.y) / s).round() + wainscot;
    c.rect(0.0, 0.0, w, ht, palette().wall_dark);
    wall(&c, w, foot);
    // A skirting board along the foot, and the floor under it.
    c.rect(0.0, foot, w, 3.0, palette().wood_dark);
    c.rect(0.0, foot, w, 1.0, palette().wood);
    c.rect(
        0.0,
        foot + 3.0,
        w,
        (ht - foot - 3.0).max(0.0),
        palette().outline,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: egui::Color32) -> f32 {
        let f = |v: u8| (v as f32 / 255.0).powf(2.2);
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn panel_text_stays_readable_on_the_wood_and_leather() {
        for bg in [strip_wood(), blotter_leather()] {
            for fg in [
                palette().text,
                palette().accent,
                palette().muted,
                palette().good,
                palette().bad,
            ] {
                assert!(
                    contrast(fg, bg) >= 4.5,
                    "{fg:?} on {bg:?} is only {:.1}:1",
                    contrast(fg, bg)
                );
            }
        }
    }
}
