//! Election night's results map, swingometer and list of declarations,
//! drawn by the full-screen election night (`super::election_night`).
//!
//! The map is a pixel-art Calder drawn from `[election] map` in content:
//! regions colour in one at a time as they "declare", in
//! the colour of the party that carried them, and the region still
//! counting pulses. The big swingometer swings from your last result to
//! tonight's, wobbling while the count is on. Presentation only: the
//! regions are a breakdown of the national vote (`sim::election::regions`),
//! not a second model.

use super::gauges::{on_arc, paint_cells};
use super::hemicycle::{on_side, party_colour};
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use sim::Game;
use sim::election::{Count, RegionResult};
use sim::game::ElectionResult;
use std::f32::consts::PI;

/// Swing, in points of vote share, at which the needle hits the end stop.
const SWING_RANGE: f32 = 10.0;
/// About how many points one art pixel of the swingometer covers.
const SWING_PX: f32 = 2.0;
/// The swingometer's coloured band, as a share of its radius.
const SWING_BAND: f32 = 0.28;
pub(super) const DIAL: Vec2 = Vec2::new(200.0, 132.0);

/// True when the world and this result have a map to draw.
pub(super) fn has_map(game: &Game, el: &ElectionResult) -> bool {
    let defs = &game.content.world.election.regions;
    !el.regions.is_empty()
        && el.regions.len() == defs.len()
        && !game.content.world.election.map.is_empty()
}

/// Regions smallest first, as on a real night when the big cities count
/// last; ties keep content order. Election night declares in this order
/// when it has too many regions to pick a suspenseful one.
pub(super) fn declare_order(regions: &[RegionResult]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..regions.len()).collect();
    order.sort_by(|&a, &b| regions[a].size.total_cmp(&regions[b].size).then(a.cmp(&b)));
    order
}

/// Election night's map, at most `max` in size. `counting` is the region
/// still counting, outlined in a pulsing white (`pulse` 0..1). Returns true
/// when clicked.
pub(super) fn draw_map(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    declared: &[usize],
    counting: Option<usize>,
    pulse: f32,
    max: Vec2,
) -> bool {
    let world = &game.content.world.election;
    let colour = |ri: usize| {
        let in_yet = declared.contains(&ri);
        in_yet.then(|| party_colour(el.regions[ri].winner()))
    };
    let resp = paint_map(ui, game, colour, counting, pulse, max);
    let resp = resp.on_hover_ui(|ui| {
        for (i, def) in world.regions.iter().enumerate() {
            let r = &el.regions[i];
            let text = if declared.contains(&i) {
                let p = r.winner();
                format!("{}: {} {:.0}%", def.name, party_name(game, p), r.votes[p])
            } else if counting == Some(i) {
                lang::fill("election.map.now", &[("region", &def.name)])
            } else {
                lang::fill("election.map.still", &[("region", &def.name)])
            };
            ui.label(text);
        }
    });
    resp.clicked()
}

/// The pixel map of Calder, at most `max` in size, each region in the
/// `colour` it has, if any, and one of them (`lit`) outlined in white,
/// `pulse` (0..1) bright.
pub(super) fn paint_map(
    ui: &mut egui::Ui,
    game: &Game,
    colour: impl Fn(usize) -> Option<Color32>,
    lit: Option<usize>,
    pulse: f32,
    max: Vec2,
) -> egui::Response {
    let world = &game.content.world.election;
    let rows: Vec<Vec<char>> = world.map.iter().map(|r| r.chars().collect()).collect();
    let (w, h) = (rows[0].len(), rows.len());
    let cell = (max.x / w as f32)
        .min(max.y / h as f32)
        .clamp(4.0, 40.0)
        .floor();
    let size = Vec2::new(w as f32 * cell, h as f32 * cell);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, palette().night);

    let region_of = |ch: char| world.regions.iter().position(|r| r.key == ch);
    let fill = |ri: usize| colour(ri).unwrap_or(palette().wall);
    let at = |x: usize, y: usize| {
        Rect::from_min_size(
            rect.min + Vec2::new(x as f32, y as f32) * cell,
            Vec2::splat(cell),
        )
    };

    // Land, cell by cell, with a faint pixel grid on undeclared ground.
    for (y, row) in rows.iter().enumerate() {
        for (x, &ch) in row.iter().enumerate() {
            let Some(ri) = region_of(ch) else {
                continue;
            };
            let r = at(x, y);
            painter.rect_filled(r, 0.0, fill(ri));
            if colour(ri).is_none() {
                painter.rect_stroke(
                    r.shrink(cell * 0.3),
                    0.0,
                    Stroke::new(1.0, palette().wall_dark),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
    // Borders: an edge between two different cells (or land and sea).
    let border = Stroke::new((cell / 6.0).max(1.0), palette().outline);
    let highlight = Stroke::new(
        (cell / 4.0).max(1.5),
        palette().icon_white.gamma_multiply(0.35 + 0.65 * pulse),
    );
    let key_at = |x: isize, y: isize| -> char {
        if x < 0 || y < 0 {
            return '.';
        }
        rows.get(y as usize)
            .and_then(|r| r.get(x as usize))
            .copied()
            .unwrap_or('.')
    };
    let latest_key = lit.map(|i| world.regions[i].key);
    for (y, row) in rows.iter().enumerate() {
        for (x, &ch) in row.iter().enumerate() {
            if ch == '.' {
                continue;
            }
            let r = at(x, y);
            let (xi, yi) = (x as isize, y as isize);
            let edges = [
                (key_at(xi, yi - 1), [r.left_top(), r.right_top()]),
                (key_at(xi, yi + 1), [r.left_bottom(), r.right_bottom()]),
                (key_at(xi - 1, yi), [r.left_top(), r.left_bottom()]),
                (key_at(xi + 1, yi), [r.right_top(), r.right_bottom()]),
            ];
            for (other, seg) in edges {
                if other != ch {
                    let stroke = if Some(ch) == latest_key {
                        highlight
                    } else {
                        border
                    };
                    painter.line_segment(seg, stroke);
                }
            }
        }
    }
    resp
}

/// The colour of the election-night swingometer at `off` from its hub (y up
/// is negative), or `None` where it is empty: a band split into the swing
/// against you (left) and to you (right), ticks every 5 points, the needle
/// and its hub. On the same pixel grid as the desk's dials (#183).
fn swing_dial_cell(off: Vec2, radius: f32, needle: f32) -> Option<Color32> {
    let d = off.length();
    if off.y > 0.0 || d > radius + 4.0 {
        return None;
    }
    if d < 9.0 {
        return Some(if d < 7.0 {
            palette().gold
        } else {
            palette().outline
        });
    }
    let dir = on_arc(Pos2::ZERO, 1.0, needle).to_vec2();
    let along = off.dot(dir);
    let across = (off - dir * along).length();
    if along > 0.0 && along < radius - 4.0 && across < 3.2 {
        return Some(if across < 1.3 {
            palette().parchment
        } else {
            palette().outline
        });
    }
    if d < radius * (1.0 - SWING_BAND) {
        return None;
    }
    let t = 1.0 - (-off.y).atan2(off.x) / PI;
    let tick = (t * 4.0).round() / 4.0;
    if (t - tick).abs() * PI * d < 1.2 {
        return Some(palette().outline);
    }
    if d > radius {
        return None;
    }
    if d > radius - 2.0 {
        return Some(palette().outline);
    }
    Some(if t < 0.5 {
        party_colour(1).gamma_multiply(0.75)
    } else {
        party_colour(0).gamma_multiply(0.85)
    })
}

/// The big swingometer: the needle on the swing in your vote share since
/// your last result (or since you took office), `shown` (0..1) of the way
/// there. Returns true when clicked.
pub(super) fn draw_swingometer(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    count: &Count,
    shown: f32,
) -> bool {
    let before = previous_share(game, el);
    let swing = count.yours().votes - before;
    let (rect, resp) = ui.allocate_exact_size(DIAL, Sense::click());
    let painter = ui.painter_at(rect);
    let radius = DIAL.x / 2.0 - 24.0;
    let centre = Pos2::new(rect.center().x, rect.top() + radius + 20.0);

    // The needle eases out to tonight's swing, wobbling while results come in.
    let wobble = (shown * 26.0).sin() * (1.0 - shown) * 2.5;
    let reading = (swing * shown + wobble).clamp(-SWING_RANGE, SWING_RANGE);
    let needle = 0.5 + reading / (2.0 * SWING_RANGE);
    let ppp = ui.ctx().pixels_per_point();
    let centre = crate::assets::snap(centre, ppp);
    paint_cells(&painter, centre, radius + 6.0, SWING_PX, ppp, |off| {
        swing_dial_cell(off, radius, needle)
    });

    // Labels every 5 points, except the middle.
    for s in [-10.0, -5.0, 5.0, 10.0_f32] {
        let t = 0.5 + s / (2.0 * SWING_RANGE);
        // The arc ends lie flat, so a label above them would sit on the
        // band: hang the end labels below the band's middle instead.
        let (at, align) = if s.abs() >= SWING_RANGE {
            (
                on_arc(centre, radius * (1.0 - SWING_BAND / 2.0), t) + Vec2::new(0.0, 4.0),
                egui::Align2::CENTER_TOP,
            )
        } else {
            (on_arc(centre, radius + 6.0, t), egui::Align2::CENTER_BOTTOM)
        };
        painter.text(
            at,
            align,
            format!("{s:+.0}"),
            Type::Caption.font(),
            palette().muted,
        );
    }

    ui.label(crate::style::section_text(lang::t("election.map.swing")));
    let party = &game.content.world.election.party;
    let text = if shown < 1.0 {
        lang::fill("election.map.party_counting", &[("party", &party)])
    } else {
        lang::fill(
            "election.map.points",
            &[("party", &party), ("swing", &format!("{swing:+.1}"))],
        )
    };
    ui.label(
        RichText::new(text)
            .strong()
            .color(if shown >= 1.0 && swing >= 0.0 {
                palette().good
            } else {
                palette().text
            }),
    );
    let mut shares = format!("{before:.1}% {}", since(game, el));
    if shown >= 1.0 {
        shares += &format!(" → {:.1}%", count.yours().votes);
    }
    ui.label(
        RichText::new(shares)
            .color(palette().muted)
            .ty(Type::Caption),
    );
    resp.clicked()
}

/// Regions declared so far, latest first, and who carried each.
pub(super) fn tally(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    count: &Count,
    declared: &[usize],
) {
    let defs = &game.content.world.election.regions;
    // `max` also turns the empty sum's -0 into 0.
    let counted: f32 = declared
        .iter()
        .map(|&i| el.regions[i].size)
        .sum::<f32>()
        .max(0.0);
    ui.label(
        RichText::new(lang::fill(
            "election.map.counted",
            &[("share", &format!("{counted:.0}"))],
        ))
        .color(palette().muted)
        .ty(Type::Caption),
    );
    for &i in declared.iter().rev() {
        let r = &el.regions[i];
        let p = r.winner();
        ui.horizontal(|ui| {
            let (sw, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().rect_filled(sw, 1.0, party_colour(p));
            let ours = p == 0 || on_side(count, &count.parties[p], false);
            let mut carried = party_name(game, p);
            if p == 0 && super::hemicycle::long_name(&carried) {
                carried = lang::t("election.seats.your_party").into();
            }
            ui.label(
                RichText::new(format!("{}: {carried}", defs[i].name))
                    .ty(Type::Small)
                    .color(if ours { palette().good } else { palette().text }),
            );
        });
    }
}

pub(super) fn party_name(game: &Game, index: usize) -> String {
    let el = &game.content.world.election;
    if index == 0 {
        el.party.clone()
    } else {
        el.parties.get(index - 1).map_or_else(
            || lang::t("election.map.opposition").into(),
            |p| p.name.clone(),
        )
    }
}

/// Your share at the last election, or the projected share when you took
/// office for the first one.
fn previous_share(game: &Game, el: &ElectionResult) -> f32 {
    game.state
        .elections
        .iter()
        .rfind(|e| e.term < el.term)
        .map(|e| e.share)
        .or_else(|| game.state.trend.first().map(|s| s.vote))
        .unwrap_or(50.0)
}

fn since(game: &Game, el: &ElectionResult) -> &'static str {
    if game.state.elections.iter().any(|e| e.term < el.term) {
        lang::t("election.map.last_time")
    } else {
        lang::t("election.map.took_office")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_declare_smallest_first() {
        let r = |size: f32| RegionResult {
            id: String::new(),
            size,
            votes: vec![50.0, 50.0],
        };
        let regions = [r(30.0), r(10.0), r(20.0), r(10.0)];
        assert_eq!(declare_order(&regions), vec![1, 3, 2, 0]);
    }

    #[test]
    fn pixel_swing_dial_splits_at_the_middle() {
        let r = 76.0;
        let at = |radius: f32, t: f32| on_arc(Pos2::ZERO, radius, t).to_vec2();
        // Mid-band either side of zero, clear of the ticks and the needle.
        let against = Some(party_colour(1).gamma_multiply(0.75));
        let to_you = Some(party_colour(0).gamma_multiply(0.85));
        assert_eq!(swing_dial_cell(at(r - 10.0, 0.4), r, 0.9), against);
        assert_eq!(swing_dial_cell(at(r - 10.0, 0.6), r, 0.9), to_you);
        // The needle runs from the hub across the empty middle.
        let needle = Some(palette().parchment);
        assert_eq!(swing_dial_cell(at(30.0, 0.9), r, 0.9), needle);
        assert_eq!(swing_dial_cell(at(30.0, 0.4), r, 0.9), None);
        assert_eq!(swing_dial_cell(at(r + 8.0, 0.4), r, 0.9), None);
        assert_eq!(swing_dial_cell(Vec2::new(0.0, 3.0), r, 0.9), None);
    }
}
