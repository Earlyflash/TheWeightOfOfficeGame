//! "Who your voters are": the factions as a donut on the left panel. Each
//! slice is as wide as the faction's share of the vote, and is filled
//! outwards as far as their approval reaches, in the meters' own good,
//! middling and bad colours. With hidden stats the fill stops in the middle
//! of the faction's band, as the gauges' needles do, so it never shows a
//! number. Presentation only: nothing here touches the simulation.

use super::{Band, meter_reading};
use crate::style::{Type, palette};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

/// Outer and inner radius of the ring.
const OUTER: f32 = 44.0;
const INNER: f32 = 20.0;
/// Height of one legend row.
const ROW: f32 = 17.0;

/// One faction as the donut draws it.
pub(crate) struct Slice<'a> {
    pub name: &'a str,
    pub weight: f32,
    pub value: i32,
    pub max: i32,
    pub fail: Option<i32>,
    pub band: Option<Band<'a>>,
    /// Hover text for the slice and its legend row.
    pub tip: String,
}

/// Where each slice starts and ends, as fractions of a full turn clockwise
/// from twelve o'clock. Weights that sum to nothing share the ring evenly.
pub(crate) fn spans(weights: &[f32]) -> Vec<(f32, f32)> {
    let total: f32 = weights.iter().map(|w| w.max(0.0)).sum();
    let n = weights.len().max(1) as f32;
    let mut at = 0.0;
    weights
        .iter()
        .map(|w| {
            let share = if total > 0.0 {
                w.max(0.0) / total
            } else {
                1.0 / n
            };
            let span = (at, at + share);
            at += share;
            span
        })
        .collect()
}

/// How far out from the inner edge a slice is filled (0..1). With a band
/// the fill rests in the middle of it, like the gauges' needles.
pub(crate) fn fill(value: i32, max: i32, band: Option<&Band>) -> f32 {
    match band {
        Some(b) => (b.index as f32 + 0.5) / b.count.max(1) as f32,
        None => (value as f32 / max.max(1) as f32).clamp(0.0, 1.0),
    }
}

/// The point `radius` from `centre`, `t` of a turn clockwise from twelve.
fn at(centre: Pos2, radius: f32, t: f32) -> Pos2 {
    let a = t * TAU - PI / 2.0;
    centre + Vec2::new(a.cos(), a.sin()) * radius
}

/// Paint an annular sector as one triangle strip (no seams between steps).
fn sector(painter: &egui::Painter, centre: Pos2, r0: f32, r1: f32, span: (f32, f32), c: Color32) {
    let steps = ((span.1 - span.0) * 64.0).ceil().max(1.0) as u32;
    let mut mesh = egui::Mesh::default();
    for i in 0..=steps {
        let t = span.0 + (span.1 - span.0) * i as f32 / steps as f32;
        mesh.colored_vertex(at(centre, r0, t), c);
        mesh.colored_vertex(at(centre, r1, t), c);
        if i > 0 {
            let k = 2 * i;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The donut with a legend beside it.
pub(crate) fn voter_donut(ui: &mut egui::Ui, slices: &[Slice]) {
    let width = ui.available_width();
    let height = (2.0 * OUTER + 8.0).max(ROW * slices.len() as f32 + 4.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect.expand(2.0));
    let centre = Pos2::new(rect.min.x + OUTER + 4.0, rect.center().y);
    let spans = spans(&slices.iter().map(|s| s.weight).collect::<Vec<_>>());

    // The empty ring, then each slice filled as far as its approval reaches.
    sector(
        &painter,
        centre,
        INNER,
        OUTER,
        (0.0, 1.0),
        palette().wood_dark,
    );
    for (s, &span) in slices.iter().zip(&spans) {
        let (_, _, color) = meter_reading(s.value, s.max, s.fail, s.band.as_ref());
        let reach = INNER + (OUTER - INNER) * fill(s.value, s.max, s.band.as_ref());
        sector(
            &painter,
            centre,
            INNER,
            reach,
            span,
            color.gamma_multiply(0.85),
        );
    }
    // Slice edges and rims, so neighbours stay apart in every palette.
    for &(from, _) in &spans {
        painter.line_segment(
            [at(centre, INNER, from), at(centre, OUTER, from)],
            Stroke::new(1.5, palette().outline),
        );
    }
    painter.circle_stroke(centre, OUTER, Stroke::new(2.0, palette().gold));
    painter.circle_stroke(centre, INNER, Stroke::new(1.0, palette().outline));
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        "VOTE",
        Type::Caption.font(),
        palette().muted,
    );

    // The legend: name and share, in the faction's reading colour.
    let left = centre.x + OUTER + 10.0;
    let top = rect.center().y - ROW * slices.len() as f32 / 2.0;
    let mut rows = Vec::new();
    for (i, (s, span)) in slices.iter().zip(&spans).enumerate() {
        let (_, reading, color) = meter_reading(s.value, s.max, s.fail, s.band.as_ref());
        let y = top + ROW * i as f32;
        let row = Rect::from_min_max(Pos2::new(left, y), Pos2::new(rect.max.x, y + ROW));
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(left + 4.0, row.center().y), Vec2::splat(8.0)),
            1.0,
            color,
        );
        painter.text(
            Pos2::new(left + 12.0, row.center().y),
            Align2::LEFT_CENTER,
            format!("{} {:.0}%", s.name, (span.1 - span.0) * 100.0),
            Type::Caption.font(),
            palette().text,
        );
        rows.push((row, reading));
    }

    // Hover a slice or its legend row for the faction's tooltip.
    if let Some(p) = response.hover_pos() {
        let d = p - centre;
        let hit = if (INNER..=OUTER + 2.0).contains(&d.length()) {
            let t = ((d.y.atan2(d.x) + PI / 2.0) / TAU).rem_euclid(1.0);
            spans.iter().position(|&(a, b)| t >= a && t < b)
        } else {
            rows.iter().position(|(r, _)| r.contains(p))
        };
        if let Some(i) = hit {
            let (from, to) = spans[i];
            sector(
                &painter,
                centre,
                OUTER,
                OUTER + 3.0,
                (from, to),
                palette().gold,
            );
            let s = &slices[i];
            response.on_hover_text(format!("{} ({})\n\n{}", s.name, rows[i].1, s.tip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_follow_the_weights() {
        let s = spans(&[3.0, 1.0]);
        assert_eq!(s, vec![(0.0, 0.75), (0.75, 1.0)]);
        // No weight at all shares the ring evenly.
        assert_eq!(spans(&[0.0, 0.0]), vec![(0.0, 0.5), (0.5, 1.0)]);
    }

    #[test]
    fn fill_hides_the_number_behind_a_band() {
        assert_eq!(fill(50, 100, None), 0.5);
        assert_eq!(fill(150, 100, None), 1.0);
        let b = Band {
            word: "uneasy",
            index: 1,
            count: 4,
        };
        assert_eq!(fill(31, 100, Some(&b)), 0.375);
        assert_eq!(fill(44, 100, Some(&b)), 0.375);
    }
}
