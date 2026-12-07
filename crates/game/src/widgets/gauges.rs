//! The nation's meters as dial gauges on the office wall: a brass-rimmed
//! paper face with a red danger arc, a green arc for good health and an ink
//! needle. With hidden stats the needle only ever rests in the middle of a
//! band and the dial shows the band's word, never a number.
//! Presentation only: nothing here touches the simulation.

use super::{Band, meter_reading};
use crate::style::Type;
use crate::style::palette;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::PI;

/// Size of one gauge, label included. Two sit side by side in the left panel.
pub(crate) const GAUGE: Vec2 = Vec2::new(112.0, 86.0);
/// Radius of the dial.
const R: f32 = 38.0;

/// Where on the dial (0 = far left, 1 = far right) the needle points, and
/// which stretches are painted as danger and as good health.
#[derive(Debug, PartialEq)]
pub(crate) struct Dial {
    pub needle: f32,
    pub danger: f32,
    pub good: f32,
}

impl Dial {
    pub(crate) fn new(value: i32, max: i32, fail: Option<i32>, band: Option<&Band>) -> Self {
        match band {
            Some(b) => {
                let n = b.count.max(1) as f32;
                Dial {
                    needle: (b.index as f32 + 0.5) / n,
                    danger: 1.0 / n,
                    good: (n - 1.0) / n,
                }
            }
            None => {
                let max = max.max(1) as f32;
                // The same line `in_danger` draws: within 15 of the fail
                // line, or under 25.
                let danger = fail.map_or(25, |f| (f + 15).max(25)) as f32;
                Dial {
                    needle: (value as f32 / max).clamp(0.0, 1.0),
                    danger: (danger / max).clamp(0.0, 1.0),
                    good: (60.0 / max).clamp(0.0, 1.0),
                }
            }
        }
    }
}

/// A point on the dial `radius` from `centre`, `t` of the way round from
/// the left end to the right end over the top.
pub(super) fn on_arc(centre: Pos2, radius: f32, t: f32) -> Pos2 {
    let a = PI * (1.0 - t);
    centre + Vec2::new(a.cos(), -a.sin()) * radius
}

pub(super) fn arc(centre: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = ((to - from) * 32.0).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|i| on_arc(centre, radius, from + (to - from) * i as f32 / steps as f32))
        .collect()
}

/// One dial gauge: draws it and returns its response (hover for the tip).
pub(crate) fn gauge(
    ui: &mut egui::Ui,
    name: &str,
    value: i32,
    max: i32,
    fail: Option<i32>,
    band: Option<Band>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(GAUGE, egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (_, text, color) = meter_reading(value, max, fail, band.as_ref());
    let mut dial = Dial::new(value, max, fail, band.as_ref());
    // The needle swings to its new reading and the change floats up (#62).
    let id = egui::Id::unique(("gauge", name));
    dial.needle = super::motion::glide(ui.ctx(), id, dial.needle);
    if let Some((change, age)) = super::motion::change(ui.ctx(), id, value) {
        super::motion::paint_change(ui, rect, change, age, band.is_some());
    }
    let painter = ui.painter();
    let centre = Pos2::new(rect.center().x, rect.min.y + R + 4.0);

    // The face: a paper half-disc with a brass rim on a dark plinth.
    let plinth = Rect::from_min_max(
        Pos2::new(centre.x - R - 4.0, centre.y - 2.0),
        Pos2::new(centre.x + R + 4.0, centre.y + 6.0),
    );
    painter.rect_filled(plinth, 2.0, palette().wood_dark);
    let mut face = arc(centre, R, 0.0, 1.0);
    face.push(centre);
    painter.add(Shape::convex_polygon(
        face,
        palette().parchment,
        Stroke::NONE,
    ));
    let zone = |from: f32, to: f32, c: Color32| {
        if to > from {
            painter.add(Shape::line(
                arc(centre, R - 6.0, from, to),
                Stroke::new(6.0, c),
            ));
        }
    };
    zone(0.0, dial.danger, palette().ink_bad.gamma_multiply(0.85));
    zone(dial.good, 1.0, palette().ink_good.gamma_multiply(0.85));
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        let inner = if i % 5 == 0 { R - 14.0 } else { R - 10.0 };
        painter.line_segment(
            [on_arc(centre, inner, t), on_arc(centre, R - 3.0, t)],
            Stroke::new(1.0, palette().ink),
        );
    }
    painter.add(Shape::line(
        arc(centre, R, 0.0, 1.0),
        Stroke::new(3.0, palette().gold),
    ));
    painter.add(Shape::line(
        arc(centre, R + 1.5, 0.0, 1.0),
        Stroke::new(1.0, palette().outline),
    ));

    // The needle and its hub.
    painter.line_segment(
        [centre, on_arc(centre, R - 8.0, dial.needle)],
        Stroke::new(2.0, palette().ink),
    );
    painter.circle_filled(centre, 4.0, palette().ink);
    painter.circle_filled(centre, 1.5, palette().gold);

    // The reading under the dial, then the meter's name.
    painter.text(
        Pos2::new(centre.x, centre.y + 8.0),
        Align2::CENTER_TOP,
        text,
        Type::Small.font(),
        color,
    );
    painter.text(
        Pos2::new(centre.x, centre.y + 25.0),
        Align2::CENTER_TOP,
        name,
        Type::Caption.font(),
        palette().muted,
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_dial_follows_the_value_and_the_fail_line() {
        let d = Dial::new(50, 100, Some(5), None);
        assert_eq!(d.needle, 0.5);
        assert_eq!(d.danger, 0.25);
        assert_eq!(d.good, 0.6);
        // A high fail line pushes the danger arc past 25.
        assert_eq!(Dial::new(0, 100, Some(30), None).danger, 0.45);
        // Out-of-range values pin the needle to the ends.
        assert_eq!(Dial::new(140, 100, None, None).needle, 1.0);
    }

    #[test]
    fn hidden_dial_rests_mid_band() {
        let b = Band {
            word: "tense",
            index: 1,
            count: 4,
        };
        let d = Dial::new(37, 100, Some(5), Some(&b));
        assert_eq!(d.needle, 0.375);
        assert_eq!(d.danger, 0.25);
        assert_eq!(d.good, 0.75);
    }
}
