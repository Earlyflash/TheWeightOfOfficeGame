//! "Who your voters are": the factions as a donut on the left panel. Each
//! slice is as wide as the faction's share of the vote, and is filled
//! outwards as far as their approval reaches, in the meters' own good,
//! middling and bad colours. With hidden stats the fill stops in the middle
//! of the faction's band, as the gauges' needles do, so it never shows a
//! number. Presentation only: nothing here touches the simulation.

use super::icons::{self, Rows};
use super::{Band, meter_reading};
use crate::lang;
use crate::style::{Type, palette};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};
use std::f32::consts::{PI, TAU};

/// Outer and inner radius of the ring at full size.
const OUTER: f32 = 44.0;
const INNER: f32 = 20.0;
/// About how many points one art pixel of the ring covers, as on the dials.
const PX: f32 = 2.0;
/// The smallest the ring shrinks to, to leave the legend room beside it.
const MIN_OUTER: f32 = 28.0;
/// Height of one legend row, at the least.
const ROW: f32 = 16.0;
/// The same in large text, where the panel has no height to spare and six
/// rows of voters must fit.
const LARGE_ROW: f32 = 14.0;
/// From the panel's left edge to the legend text: margin, ring, gap, swatch.
const PAD: f32 = 4.0 + 10.0 + 12.0;

/// One faction as the donut draws it.
pub(crate) struct Slice<'a> {
    pub name: &'a str,
    /// Share of the vote; 0 = an institution, in the legend but not the ring.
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

/// How the donut and its legend share the panel's width (#308). A wide
/// body font (dyslexic, or a big UI scale) makes the legend longer, so the
/// ring shrinks to keep every name and share beside it; when even the
/// smallest ring leaves too little room, the legend goes under the ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Layout {
    /// Legend beside a ring of this outer radius.
    Beside(f32),
    /// Full-size ring, legend underneath it.
    Below,
}

pub(crate) fn layout(width: f32, widest: f32) -> Layout {
    let room = (width - PAD - widest) / 2.0;
    if room >= OUTER {
        Layout::Beside(OUTER)
    } else if room >= MIN_OUTER {
        Layout::Beside(room.floor())
    } else {
        Layout::Below
    }
}

/// How far round the ring `off` (from the centre) lies, as a fraction of a
/// turn clockwise from twelve o'clock.
fn turn(off: Vec2) -> f32 {
    ((off.y.atan2(off.x) + PI / 2.0) / TAU).rem_euclid(1.0)
}

/// Which slice covers `t` of a turn.
fn slice_at(spans: &[(f32, f32)], t: f32) -> Option<usize> {
    spans.iter().position(|&(a, b)| t >= a && t < b)
}

/// Whether `off` lies on the edge where a slice starts, `half` points
/// either side of it.
fn on_edge(spans: &[(f32, f32)], off: Vec2, half: f32) -> bool {
    spans.iter().any(|&(from, _)| {
        let a = from * TAU - PI / 2.0;
        let dir = Vec2::new(a.cos(), a.sin());
        off.dot(dir) > 0.0 && (off.x * dir.y - off.y * dir.x).abs() < half
    })
}

/// The donut with a legend beside it (or under it, when the panel is narrow
/// for the font).
pub(crate) fn voter_donut(ui: &mut egui::Ui, slices: &[Slice]) {
    let width = ui.available_width();
    let spans = spans(&slices.iter().map(|s| s.weight).collect::<Vec<_>>());
    let font = Type::Caption.font();
    let lines: Vec<String> = slices
        .iter()
        .zip(&spans)
        .map(|(s, span)| {
            if s.weight > 0.0 {
                format!("{} {:.0}%", s.name, (span.1 - span.0) * 100.0)
            } else {
                lang::fill("meters.factions.slice_no_votes", &[("name", &s.name)])
            }
        })
        .collect();
    let galleys: Vec<_> = lines
        .into_iter()
        .map(|l| ui.painter().layout_no_wrap(l, font.clone(), palette().text))
        .collect();
    let widest = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let row = if crate::style::large_text() {
        LARGE_ROW
    } else {
        ROW
    };
    let legend_h = row * slices.len() as f32 + 4.0;
    let (outer, below) = match layout(width, widest) {
        Layout::Beside(r) => (r, false),
        Layout::Below => (OUTER, true),
    };
    let inner = outer * INNER / OUTER;
    let ring_h = 2.0 * outer + 8.0;
    let height = if below {
        ring_h + legend_h
    } else {
        ring_h.max(legend_h)
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect.expand(2.0));
    let centre = if below {
        Pos2::new(rect.center().x, rect.min.y + outer + 4.0)
    } else {
        Pos2::new(rect.min.x + outer + 4.0, rect.center().y)
    };

    let ppp = ui.ctx().pixels_per_point();
    let px = icons::cell_px(PX, ppp);
    let centre = crate::assets::snap(centre, ppp);

    // The ring, cell by cell on the dials' pixel grid (#183): a brass rim,
    // then each slice filled as far as its approval reaches, with dark edges
    // so neighbours stay apart in every palette.
    let fills: Vec<(f32, Color32)> = slices
        .iter()
        .map(|s| {
            let (_, _, color) = meter_reading(s.value, s.max, s.fail, s.band.as_ref());
            let reach = inner + (outer - inner) * fill(s.value, s.max, s.band.as_ref());
            (reach, palette().wood_dark.lerp_to_gamma(color, 0.85))
        })
        .collect();
    painter.add(icons::cells(centre, outer + px, Rows::All, px, |off| {
        let d = off.length();
        if d < inner - px || d > outer + 1.0 {
            None
        } else if d > outer - 1.0 {
            Some(palette().gold)
        } else if d < inner || on_edge(&spans, off, px / 2.0) {
            Some(palette().outline)
        } else {
            let slice = slice_at(&spans, turn(off)).and_then(|i| fills.get(i));
            Some(match slice {
                Some(&(reach, color)) if d <= reach => color,
                _ => palette().wood_dark,
            })
        }
    }));
    // The label in the hole, when the hole is big enough for it.
    let vote = painter.layout_no_wrap(
        lang::t("meters.factions.vote").into(),
        font.clone(),
        palette().muted,
    );
    if vote.size().x <= 2.0 * inner - 4.0 {
        painter.galley(centre - vote.size() / 2.0, vote, palette().muted);
    }

    // The legend: name and share, in the faction's reading colour.
    let (left, top) = if below {
        (
            rect.center().x - (widest + 12.0) / 2.0,
            rect.min.y + ring_h + 2.0,
        )
    } else {
        (
            centre.x + outer + 10.0,
            rect.center().y - row * slices.len() as f32 / 2.0,
        )
    };
    let mut rows = Vec::new();
    for (i, (s, galley)) in slices.iter().zip(galleys).enumerate() {
        let (_, reading, color) = meter_reading(s.value, s.max, s.fail, s.band.as_ref());
        let y = top + row * i as f32;
        let line = Rect::from_min_max(Pos2::new(left, y), Pos2::new(rect.max.x, y + row));
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(left + 4.0, line.center().y), Vec2::splat(8.0)),
            1.0,
            color,
        );
        let at = Pos2::new(left + 12.0, line.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, palette().text);
        rows.push((line, reading));
    }

    // Hover a slice or its legend row for the faction's tooltip.
    if let Some(p) = response.hover_pos() {
        let d = p - centre;
        let hit = if (inner..=outer + 2.0).contains(&d.length()) {
            slice_at(&spans, turn(d))
        } else {
            rows.iter().position(|(r, _)| r.contains(p))
        };
        if let Some(i) = hit {
            // The slice's stretch of rim thickens.
            let reach = outer + 3.0;
            painter.add(icons::cells(centre, reach, Rows::All, px, |off| {
                let d = off.length();
                let on = d > outer - 1.0 && d <= reach && slice_at(&spans, turn(off)) == Some(i);
                on.then_some(palette().gold)
            }));
            let s = &slices[i];
            response.on_hover_text(format!("{} ({})\n\n{}", s.name, rows[i].1, s.tip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_shrinks_before_the_legend_moves_under_it() {
        // Room to spare: full-size ring.
        assert_eq!(layout(240.0, 100.0), Layout::Beside(OUTER));
        // A wider legend (dyslexic font) takes room from the ring.
        assert_eq!(layout(240.0, 150.0), Layout::Beside(32.0));
        // Too wide even for the smallest ring: legend goes underneath.
        assert_eq!(layout(240.0, 170.0), Layout::Below);
        // Whatever it picks, the legend ends inside the panel.
        for widest in [80.0, 120.0, 150.0, 158.0] {
            if let Layout::Beside(r) = layout(240.0, widest) {
                assert!(2.0 * r + PAD + widest <= 240.0);
            }
        }
    }

    #[test]
    fn spans_follow_the_weights() {
        let s = spans(&[3.0, 1.0]);
        assert_eq!(s, vec![(0.0, 0.75), (0.75, 1.0)]);
        // An institution takes no room, and never sits under the pointer.
        let s = spans(&[3.0, 1.0, 0.0]);
        assert_eq!(s[2], (1.0, 1.0));
        assert_eq!(slice_at(&s, 0.999), Some(1));
        // No weight at all shares the ring evenly.
        assert_eq!(spans(&[0.0, 0.0]), vec![(0.0, 0.5), (0.5, 1.0)]);
    }

    #[test]
    fn turns_find_their_slice() {
        // Twelve, three, six and nine o'clock.
        assert_eq!(turn(Vec2::new(0.0, -5.0)), 0.0);
        assert_eq!(turn(Vec2::new(5.0, 0.0)), 0.25);
        assert_eq!(turn(Vec2::new(0.0, 5.0)), 0.5);
        assert_eq!(turn(Vec2::new(-5.0, 0.0)), 0.75);
        let s = spans(&[3.0, 1.0]);
        assert_eq!(slice_at(&s, 0.5), Some(0));
        assert_eq!(slice_at(&s, 0.8), Some(1));
        // The second slice starts at nine o'clock, not at three.
        assert!(on_edge(&s, Vec2::new(-30.0, 0.5), 1.0));
        assert!(!on_edge(&s, Vec2::new(30.0, 0.5), 1.0));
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
