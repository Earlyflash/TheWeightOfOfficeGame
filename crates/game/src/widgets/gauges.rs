//! The nation's meters as pixel-art dial gauges on the office wall: a
//! stepped brass-rimmed paper face with a red danger arc, a green arc for good health and an ink
//! needle. With hidden stats the needle only ever rests in the middle of a
//! band and the dial shows the band's word, never a number.
//! Presentation only: nothing here touches the simulation.

use super::{Band, meter_reading};
use crate::style::Type;
use crate::style::palette;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Vec2};
use std::f32::consts::PI;

/// Size of one gauge, label included. Two sit side by side in the left panel.
pub(crate) const GAUGE: Vec2 = Vec2::new(112.0, 86.0);
/// Radius of the dial.
const R: f32 = 38.0;
/// About how many points one art pixel of the dial covers.
const PX: f32 = 2.0;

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

/// The colour of the dial at `off` from its centre (y up is negative), or
/// `None` outside the face. Rings from the outside in: outline, brass rim,
/// danger/good zones, ticks, then paper; the needle and hub sit on top.
pub(crate) fn dial_cell(off: Vec2, dial: &Dial) -> Option<Color32> {
    let d = off.length();
    if d > R + 1.5 || off.y > 0.0 {
        return None;
    }
    let t = 1.0 - (-off.y).atan2(off.x) / PI;
    if d < 4.0 {
        return Some(if d < 2.0 {
            palette().gold
        } else {
            palette().ink
        });
    }
    // Distance from the needle's line, for cells along its length.
    let dir = on_arc(Pos2::ZERO, 1.0, dial.needle).to_vec2();
    let along = off.dot(dir);
    let across = (off - dir * along).length();
    if along > 0.0 && along < R - 8.0 && across < 2.2 {
        return Some(palette().ink);
    }
    if d > R {
        return Some(palette().outline);
    }
    if d > R - 3.0 {
        return Some(palette().gold);
    }
    let tick = (t * 10.0).round();
    let near_tick = (t - tick / 10.0).abs() * PI * d < 1.2;
    let tick_len = if tick as i32 % 5 == 0 { 14.0 } else { 10.0 };
    if near_tick && d > R - tick_len {
        return Some(palette().ink);
    }
    if d > R - 9.0 {
        if t < dial.danger {
            return Some(palette().ink_bad.gamma_multiply(0.85));
        }
        if t > dial.good {
            return Some(palette().ink_good.gamma_multiply(0.85));
        }
    }
    Some(palette().parchment)
}

/// Paints the upper half-disc of radius `reach` around `centre` on a pixel
/// grid of about `art_px` points per art pixel, each cell coloured by
/// `cell` (given its offset from the centre, y up negative; `None` leaves
/// it empty). Runs of one colour along a row are painted as one rect.
pub(super) fn paint_cells(
    painter: &egui::Painter,
    centre: Pos2,
    reach: f32,
    art_px: f32,
    ppp: f32,
    cell: impl Fn(Vec2) -> Option<Color32>,
) {
    let px = crate::assets::whole_scale(1.0, art_px, ppp) / ppp;
    let n = (reach / px).ceil() as i32;
    for gy in -n..=0 {
        let mut run: Option<(i32, Color32)> = None;
        for gx in -n..=n + 1 {
            let c = (gx <= n)
                .then(|| cell(Vec2::new((gx as f32 + 0.5) * px, (gy as f32 - 0.5) * px)))
                .flatten();
            if run.map(|r| r.1) != c {
                if let Some((x0, col)) = run {
                    let min = centre + Vec2::new(x0 as f32 * px, (gy - 1) as f32 * px);
                    let size = Vec2::new((gx - x0) as f32 * px, px);
                    painter.rect_filled(Rect::from_min_size(min, size), 0.0, col);
                }
                run = c.map(|c| (gx, c));
            }
        }
    }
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
    let ppp = ui.ctx().pixels_per_point();
    let centre = crate::assets::snap(Pos2::new(rect.center().x, rect.min.y + R + 4.0), ppp);

    // A dark plinth, then the face drawn cell by cell on a pixel grid
    // (#183): a stepped brass rim, chunky zones and ticks, and a needle
    // that moves in whole art pixels.
    let plinth = Rect::from_min_max(
        Pos2::new(centre.x - R - 4.0, centre.y - 2.0),
        Pos2::new(centre.x + R + 4.0, centre.y + 6.0),
    );
    painter.rect_filled(plinth, 0.0, palette().wood_dark);
    paint_cells(painter, centre, R + 2.0, PX, ppp, |off| {
        dial_cell(off, &dial)
    });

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
    fn pixel_dial_has_rim_zones_and_needle() {
        let d = Dial::new(50, 100, Some(5), None);
        // Straight up from the hub the needle (pointing at 0.5) is ink;
        // further out is the brass rim, and outside the face is empty.
        assert_eq!(dial_cell(Vec2::new(0.0, -20.0), &d), Some(palette().ink));
        assert_eq!(
            dial_cell(Vec2::new(0.0, -R + 1.0), &d),
            Some(palette().gold)
        );
        assert_eq!(dial_cell(Vec2::new(0.0, -R - 3.0), &d), None);
        assert_eq!(dial_cell(Vec2::new(0.0, 5.0), &d), None);
        // The far left of the face sits in the danger zone, the far right
        // in the good zone (between ticks).
        let zone = |t: f32| dial_cell(on_arc(Pos2::ZERO, R - 6.0, t).to_vec2(), &d);
        assert_eq!(zone(0.05), Some(palette().ink_bad.gamma_multiply(0.85)));
        assert_eq!(zone(0.85), Some(palette().ink_good.gamma_multiply(0.85)));
        assert_eq!(zone(0.45), Some(palette().parchment));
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
