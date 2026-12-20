//! Shared pixel frames (#182): one frame language for every screen.
//!
//! Four styles, all drawn from the [`palette`] with square corners, hard
//! unblurred shadows and a 2px pixel bevel inside a dark outline:
//!
//! - [`Kind::Panel`]: night with a gold bevel. Menus, options, pause, guide.
//! - [`Kind::Paper`]: manila, newsprint or parchment with a hard drop
//!   shadow. The dilemma folder, option slips, the report, street quotes.
//! - [`Kind::Bubble`]: speech bubbles, with a stepped pixel [`tail`].
//! - [`Kind::Plaque`]: a brass nameplate for headings ([`plaque`]).
//!
//! Use [`Pixel::show`] where you lay out widgets, [`Pixel::paint`] where you
//! paint with a painter, and [`Pixel::frame`] where egui wants a plain
//! `egui::Frame` (side panels).

use crate::style::{Type, TypeExt, palette};
use eframe::egui::{
    self, Color32, InnerResponse, Margin, Painter, Pos2, Rect, RichText, Shadow, Shape, Stroke,
    StrokeKind, Vec2, pos2, vec2,
};

/// The width of the outline and of the bevel inside it, in points.
pub(crate) const EDGE: f32 = 2.0;

/// The four frame styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Panel,
    Paper,
    Bubble,
    Plaque,
}

impl Kind {
    #[cfg(test)]
    pub(crate) const ALL: [Kind; 4] = [Kind::Panel, Kind::Paper, Kind::Bubble, Kind::Plaque];
}

/// A frame of one [`Kind`], with its colours picked from the palette.
/// Override the fill or outline per call site; the bevel follows the fill.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pixel {
    pub kind: Kind,
    pub fill: Color32,
    pub outline: Color32,
    /// The bevel's lit top-left edge.
    pub light: Color32,
    /// The bevel's shaded bottom-right edge.
    pub shade: Color32,
    pub shadow: Vec2,
    pub margin: Margin,
}

impl Pixel {
    pub(crate) fn new(kind: Kind) -> Pixel {
        let p = palette();
        match kind {
            Kind::Panel => Pixel {
                kind,
                fill: p.night,
                outline: p.outline,
                light: p.gold,
                shade: p.manila_dark,
                shadow: vec2(6.0, 6.0),
                margin: Margin::same(16),
            },
            Kind::Paper => Pixel {
                kind,
                fill: p.manila,
                outline: p.outline,
                light: lighten(p.manila),
                shade: p.manila_dark,
                shadow: vec2(4.0, 4.0),
                margin: Margin::same(12),
            },
            Kind::Bubble => Pixel {
                kind,
                fill: p.bubble,
                outline: p.outline,
                light: lighten(p.bubble),
                shade: p.outline,
                shadow: vec2(3.0, 3.0),
                margin: Margin::symmetric(12, 8),
            },
            Kind::Plaque => Pixel {
                kind,
                fill: p.accent,
                outline: p.outline,
                light: p.gold,
                shade: p.wood_dark,
                shadow: vec2(3.0, 3.0),
                margin: Margin::symmetric(14, 6),
            },
        }
    }

    /// A different fill. Paper and bubble bevels are re-lit to match it.
    pub(crate) fn fill(mut self, fill: Color32) -> Pixel {
        self.fill = fill;
        if matches!(self.kind, Kind::Paper | Kind::Bubble) {
            self.light = lighten(fill);
        }
        if self.kind == Kind::Paper {
            self.shade = darken(fill);
        }
        self
    }

    /// A different outline, e.g. a speaker's colour round their bubble.
    pub(crate) fn outline(mut self, outline: Color32) -> Pixel {
        self.outline = outline;
        self
    }

    pub(crate) fn margin(mut self, margin: impl Into<Margin>) -> Pixel {
        self.margin = margin.into();
        self
    }

    /// No drop shadow, for frames nested inside another frame.
    pub(crate) fn flat(mut self) -> Pixel {
        self.shadow = Vec2::ZERO;
        self
    }

    /// The plain egui frame: fill, outline, shadow and margin, without the
    /// bevel. The margin includes room for the bevel.
    pub(crate) fn frame(&self) -> egui::Frame {
        let bevel = EDGE as i8;
        egui::Frame::new()
            .fill(self.fill)
            .stroke(Stroke::new(EDGE, self.outline))
            .corner_radius(0.0)
            .inner_margin(Margin {
                left: self.margin.left + bevel,
                right: self.margin.right + bevel,
                top: self.margin.top + bevel,
                bottom: self.margin.bottom + bevel,
            })
            .shadow(Shadow {
                offset: [self.shadow.x as i8, self.shadow.y as i8],
                blur: 0,
                spread: 0,
                color: palette().outline.gamma_multiply(0.75),
            })
    }

    /// Lay out `add` inside the frame, then draw its bevel.
    pub(crate) fn show<R>(
        self,
        ui: &mut egui::Ui,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> InnerResponse<R> {
        let r = self.frame().show(ui, add);
        bevel(ui.painter(), r.response.rect, self.light, self.shade);
        r
    }

    /// Draw the bevel on a frame egui already laid out, such as a modal's.
    pub(crate) fn bevel_on(&self, ctx: &egui::Context, r: &egui::Response) {
        bevel(
            &ctx.layer_painter(r.layer_id),
            r.rect,
            self.light,
            self.shade,
        );
    }

    /// Paint the whole frame into `rect` with a painter: shadow, fill,
    /// outline and bevel.
    pub(crate) fn paint(&self, p: &Painter, rect: Rect) {
        p.extend(self.shapes(rect));
    }

    /// The frame's shapes for `rect`, for painting behind content later.
    pub(crate) fn shapes(&self, rect: Rect) -> Vec<Shape> {
        let mut v = Vec::with_capacity(7);
        if self.shadow != Vec2::ZERO {
            v.push(Shape::rect_filled(
                rect.translate(self.shadow),
                0.0,
                palette().outline.gamma_multiply(0.75),
            ));
        }
        v.push(Shape::rect_filled(rect, 0.0, self.fill));
        v.push(Shape::rect_stroke(
            rect,
            0.0,
            Stroke::new(EDGE, self.outline),
            StrokeKind::Inside,
        ));
        v.extend(bevel_shapes(rect, self.light, self.shade));
        v
    }
}

/// The 2px bevel just inside a frame's outline: lit along the top and left,
/// shaded along the bottom and right.
pub(crate) fn bevel(p: &Painter, rect: Rect, light: Color32, shade: Color32) {
    p.extend(bevel_shapes(rect, light, shade));
}

fn bevel_shapes(rect: Rect, light: Color32, shade: Color32) -> Vec<Shape> {
    let r = rect.shrink(EDGE);
    if r.width() < 2.0 * EDGE || r.height() < 2.0 * EDGE {
        return Vec::new();
    }
    let (l, t, rt, b) = (r.left(), r.top(), r.right(), r.bottom());
    let bar = |a: Pos2, z: Pos2, c| Shape::rect_filled(Rect::from_min_max(a, z), 0.0, c);
    vec![
        bar(pos2(l, t), pos2(rt, t + EDGE), light),
        bar(pos2(l, t), pos2(l + EDGE, b), light),
        bar(pos2(l + EDGE, b - EDGE), pos2(rt, b), shade),
        bar(pos2(rt - EDGE, t + EDGE), pos2(rt, b), shade),
    ]
}

/// The steps of a pixel tail hanging from `top` (the bubble's bottom edge,
/// centred on the tail) down to `tip`: rows of `step` points, each narrower
/// than the last and shifted toward the tip. A tail that slants far to the
/// side (#289) takes thinner rows, so each step still overlaps the next.
pub(crate) fn tail_steps(top: Pos2, tip: Pos2, half: f32, step: f32) -> Vec<Rect> {
    let depth = (tip.y - top.y).max(0.0);
    let shift = (tip.x - top.x).abs();
    let step = if shift > 0.0 {
        step.min((depth * half / shift).floor().max(1.0))
    } else {
        step
    };
    let rows = (depth / step).ceil().max(1.0) as usize;
    let lean = shift / rows as f32;
    (0..rows)
        .map(|i| {
            let f = i as f32 / rows as f32;
            let cx = top.x + (tip.x - top.x) * f;
            let w = (half * (1.0 - f)).max(step / 2.0).max(lean * 0.6);
            let y0 = top.y + i as f32 * step;
            let y1 = (y0 + step).min(tip.y.max(top.y + step));
            Rect::from_min_max(pos2(cx - w, y0), pos2(cx + w, y1))
        })
        .collect()
}

/// A stepped pixel tail from a bubble's bottom edge at `top` down to `tip`,
/// outlined like the bubble and filled to join it seamlessly.
pub(crate) fn tail(p: &Painter, top: Pos2, tip: Pos2, half: f32, fill: Color32, outline: Color32) {
    let (top, tip) = (top.round(), tip.round());
    let steps = tail_steps(top, tip, half, 4.0);
    for r in &steps {
        p.rect_filled(r.expand(EDGE), 0.0, outline);
    }
    for r in &steps {
        p.rect_filled(*r, 0.0, fill);
    }
    // Open the bubble's bottom outline where the tail joins it.
    if let Some(first) = steps.first() {
        p.rect_filled(
            Rect::from_min_max(
                pos2(first.left(), top.y - EDGE * 2.0),
                pos2(first.right(), top.y + 1.0),
            ),
            0.0,
            fill,
        );
    }
}

/// A brass nameplate holding a pixel heading, in dark ink.
pub(crate) fn plaque(ui: &mut egui::Ui, text: &str) -> egui::Response {
    Pixel::new(Kind::Plaque)
        .show(ui, |ui| {
            ui.label(RichText::new(text).ty(Type::Heading).color(palette().ink));
        })
        .response
}

pub(super) fn lighten(c: Color32) -> Color32 {
    mix(c, Color32::WHITE, 0.35)
}

pub(super) fn darken(c: Color32) -> Color32 {
    mix(c, Color32::BLACK, 0.3)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_is_square_outlined_and_hard_shadowed() {
        for k in Kind::ALL {
            let px = Pixel::new(k);
            let f = px.frame();
            assert_eq!(f.corner_radius, egui::CornerRadius::ZERO, "{k:?}");
            assert_eq!(f.stroke.width, EDGE, "{k:?}");
            assert_eq!(f.shadow.blur, 0, "{k:?} shadow is blurred");
            // The margin leaves room for the bevel.
            assert!(f.inner_margin.left >= px.margin.left + EDGE as i8);
            assert_ne!(px.light, px.shade, "{k:?} has no bevel");
        }
    }

    #[test]
    fn frames_take_their_colours_from_the_palette() {
        let p = palette();
        assert_eq!(Pixel::new(Kind::Panel).fill, p.night);
        assert_eq!(Pixel::new(Kind::Panel).light, p.gold);
        assert_eq!(Pixel::new(Kind::Paper).fill, p.manila);
        assert_eq!(Pixel::new(Kind::Bubble).fill, p.bubble);
        assert_eq!(Pixel::new(Kind::Plaque).fill, p.accent);
    }

    #[test]
    fn a_new_paper_fill_relights_its_bevel() {
        let paper = Pixel::new(Kind::Paper).fill(palette().newsprint);
        assert_eq!(paper.fill, palette().newsprint);
        assert_ne!(paper.light, Pixel::new(Kind::Paper).light);
        assert!(paper.light.r() >= paper.fill.r() && paper.shade.r() <= paper.fill.r());
        // Panels keep their gold bevel whatever the fill.
        let panel = Pixel::new(Kind::Panel).fill(palette().plum);
        assert_eq!(panel.light, palette().gold);
    }

    #[test]
    fn a_tail_steps_down_and_narrows_to_its_tip() {
        let top = pos2(100.0, 50.0);
        let tip = pos2(110.0, 70.0);
        let steps = tail_steps(top, tip, 10.0, 4.0);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0].top(), top.y);
        assert!(steps.last().unwrap().bottom() <= tip.y + 0.01);
        for w in steps.windows(2) {
            assert!(w[1].width() <= w[0].width(), "tail widens");
            assert!(w[1].top() > w[0].top());
            assert!(
                w[1].center().x >= w[0].center().x,
                "tail leans away from tip"
            );
        }
        // Edges sit on whole points, so the steps stay crisp.
        for r in &steps {
            assert_eq!(r.top().fract(), 0.0);
        }
    }

    #[test]
    fn a_far_slanting_tail_stays_in_one_piece() {
        // A bubble widened beside its speaker (#289): 90 across, 16 down.
        let top = pos2(683.0, 400.0);
        let tip = pos2(593.0, 416.0);
        let steps = tail_steps(top, tip, 7.0, 4.0);
        assert!(steps.last().unwrap().bottom() <= tip.y + 0.01);
        for w in steps.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(
                a.left() <= b.right() && b.left() <= a.right(),
                "steps {a:?} and {b:?} don't touch"
            );
            assert_eq!(a.top().fract(), 0.0);
        }
    }
}
