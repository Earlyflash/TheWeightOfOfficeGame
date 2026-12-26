//! Where a meter is heading: a small sparkline of its last quarters and an
//! arrow for the change since last quarter, with a tooltip naming what
//! moved it. With hidden stats there is no sparkline (its shape would give
//! the numbers away) and the arrow shows only direction and rough size.
//! Presentation only: the history comes from `sim::Game`.

use super::delta_text;
use super::icons::{self, ICON, Icon};
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};
use sim::{Game, MeterDef};

/// Quarters the sparkline covers (two years of play).
pub(crate) const QUARTERS: usize = 8;
/// Height of one trend row.
const HEIGHT: f32 = 14.0;
/// Width kept for the arrow and change at the right of the row.
const MARK_W: f32 = 34.0;

/// Whether a change is good news for this meter: up is good unless the
/// government falls when it rises too high.
pub(super) fn good_news(m: &MeterDef, delta: i32) -> bool {
    if m.fail_above.is_some() && m.fail_below.is_none() {
        delta < 0
    } else {
        delta > 0
    }
}

/// The colour of a change: good or bad news for this meter, muted for none.
pub(crate) fn mark_color(m: &MeterDef, delta: i32) -> Color32 {
    if delta == 0 {
        palette().muted
    } else if good_news(m, delta) {
        palette().good
    } else {
        palette().bad
    }
}

/// One trend row `width` wide: the sparkline (unless hidden) and the mark.
/// Hover for what moved the meter last quarter.
pub(crate) fn trend_row(
    ui: &mut egui::Ui,
    game: &Game,
    m: &MeterDef,
    hidden: bool,
    width: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::hover());
    let Some(q) = game.last_quarter(&m.id) else {
        return response;
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if !hidden {
            let line = Rect::from_min_max(
                rect.min + Vec2::new(2.0, 2.0),
                Pos2::new(rect.max.x - MARK_W, rect.max.y - 2.0),
            );
            let values = game.recent_values(&m.id, QUARTERS);
            sparkline(painter, line, &values, m);
        }
        paint_mark(ui, rect, q.delta, hidden, mark_color(m, q.delta));
    }
    response.on_hover_ui(|ui| tip(ui, game, m, hidden))
}

/// A polyline of `values` scaled to the meter's range, with its fail line
/// dotted in when it falls inside the range shown.
fn sparkline(painter: &egui::Painter, rect: Rect, values: &[i32], m: &MeterDef) {
    if values.len() < 2 || rect.width() < 8.0 {
        return;
    }
    // Scale to the range shown, padded so a flat line sits mid-row and a
    // small wobble isn't blown up to full height.
    let lo = *values.iter().min().unwrap();
    let hi = *values.iter().max().unwrap();
    let pad = ((10 - (hi - lo)).max(0) as f32) / 2.0;
    let (lo, hi) = (lo as f32 - pad, hi as f32 + pad);
    let y = |v: f32| rect.max.y - (v - lo) / (hi - lo).max(1.0) * rect.height();
    let step = rect.width() / (QUARTERS - 1) as f32;
    // Right-aligned, so the latest quarter is always at the same place.
    let x0 = rect.max.x - step * (values.len() - 1) as f32;
    if let Some(f) = m.fail_below.or(m.fail_above) {
        let fy = y(f as f32);
        if (rect.min.y..=rect.max.y).contains(&fy) {
            let mut x = x0;
            while x < rect.max.x {
                painter.line_segment(
                    [Pos2::new(x, fy), Pos2::new((x + 2.0).min(rect.max.x), fy)],
                    Stroke::new(1.0, palette().bad.gamma_multiply(0.7)),
                );
                x += 5.0;
            }
        }
    }
    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| Pos2::new(x0 + step * i as f32, y(v as f32)))
        .collect();
    let last = *points.last().unwrap();
    painter.add(Shape::line(points, Stroke::new(1.5, palette().muted)));
    let ppp = painter.ctx().pixels_per_point();
    icons::paint_mark(painter, icons::MARK_POINT, palette().text, last, ppp);
}

/// How many pixel arrows a change shows, and which way: one with the
/// number beside it, or with hidden stats one to three for its rough size
/// (1-3, 4-8, 9 and more).
pub(crate) fn arrows(delta: i32, hidden: bool) -> (Option<Icon>, usize) {
    let icon = match delta.signum() {
        1 => Icon::Up,
        -1 => Icon::Down,
        _ => return (None, 0),
    };
    let n = if !hidden {
        1
    } else {
        match delta.unsigned_abs() {
            1..=3 => 1,
            4..=8 => 2,
            _ => 3,
        }
    };
    (Some(icon), n)
}

/// Paints the change mark into the right of `rect` (centred when hidden):
/// pixel arrows from the icon sheet, then the size of the change.
fn paint_mark(ui: &egui::Ui, rect: Rect, delta: i32, hidden: bool, color: Color32) {
    let painter = ui.painter();
    let (icon, n) = arrows(delta, hidden);
    let Some(icon) = icon else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "–",
            Type::Small.font(),
            color,
        );
        return;
    };
    let ppp = ui.ctx().pixels_per_point();
    let px = icons::icon_px(HEIGHT - 4.0, ppp);
    let side = ICON as f32 * px;
    let font = Type::Small.font();
    let num = if hidden {
        String::new()
    } else {
        delta.abs().to_string()
    };
    let num_w = painter
        .layout_no_wrap(num.clone(), font.clone(), color)
        .size()
        .x;
    let width = side * n as f32 + if hidden { 0.0 } else { 1.0 + num_w };
    let left = if hidden {
        rect.center().x - width / 2.0
    } else {
        rect.max.x - 2.0 - width
    };
    let top = rect.center().y - side / 2.0;
    for k in 0..n {
        let at = Pos2::new(left + k as f32 * side, top);
        icons::paint_icon(painter, icon, color, at, px, ppp);
    }
    if !hidden {
        let at = Pos2::new(rect.max.x - 2.0, rect.center().y);
        painter.text(at, Align2::RIGHT_CENTER, num, font, color);
    }
}

/// What moved the meter last quarter, one line per logged event, each
/// led by its change: a signed number, or with hidden stats pixel arrows.
fn tip(ui: &mut egui::Ui, game: &Game, m: &MeterDef, hidden: bool) {
    let text = |s: String| RichText::new(s).ty(Type::Body);
    let Some(q) = game.last_quarter(&m.id) else {
        ui.label(text(format!("{}: no change yet.", m.name)));
        return;
    };
    if hidden {
        ui.horizontal(|ui| {
            ui.label(text(format!("{} since your last decision:", m.name)));
            change(ui, m, q.delta, true);
        });
    } else {
        ui.label(text(format!(
            "{} since your last decision: {:+} (now {})",
            m.name,
            q.delta,
            game.value(&m.id)
        )));
    }
    let line = |ui: &mut egui::Ui, d: i32, what: &str| {
        ui.horizontal(|ui| {
            change(ui, m, d, hidden);
            ui.label(text(what.to_owned()));
        });
    };
    for (what, d) in &q.moves {
        line(ui, *d, what);
    }
    if q.unexplained != 0 {
        let budget = game.policy_drift(QUARTERS as u32, &[]).contains_key(&m.id);
        let why = match (m.per_turn != 0, budget) {
            (true, true) => "steady drift and your budget",
            (true, false) => "steady drift",
            (false, true) => "your budget",
            (false, false) => "held at the edge of the scale",
        };
        line(ui, q.unexplained, why);
    }
    if q.moves.is_empty() && q.unexplained == 0 {
        ui.label(text("Nothing moved it.".into()));
    }
}

/// One change laid out inline in its good/bad colour: `+5`, or with hidden
/// stats one to three pixel arrows set close together.
fn change(ui: &mut egui::Ui, m: &MeterDef, delta: i32, hidden: bool) {
    let color = mark_color(m, delta);
    match arrows(delta, hidden) {
        (Some(icon), n) if hidden => {
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 0.0;
            for k in 0..n {
                if k + 1 == n {
                    ui.spacing_mut().item_spacing.x = gap;
                }
                icons::icon(ui, icon, color, Type::Body.size() * 0.8);
            }
        }
        (None, _) => {
            ui.label(RichText::new("–").ty(Type::Body).color(color));
        }
        _ => {
            ui.label(RichText::new(delta_text(delta)).ty(Type::Body).color(color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meter(fail_below: Option<i32>, fail_above: Option<i32>) -> MeterDef {
        let mut m: MeterDef = toml::from_str("id = 'x'\nname = 'X'\nstart = 50").unwrap();
        m.fail_below = fail_below;
        m.fail_above = fail_above;
        m
    }

    #[test]
    fn rising_is_good_unless_the_ceiling_is_the_danger() {
        assert!(good_news(&meter(Some(5), None), 3));
        assert!(!good_news(&meter(Some(5), None), -3));
        assert!(!good_news(&meter(None, Some(90)), 3));
        assert!(good_news(&meter(None, None), 1));
    }

    #[test]
    fn change_colour_follows_good_news() {
        let m = meter(Some(5), None);
        assert_eq!(mark_color(&m, 4), palette().good);
        assert_eq!(mark_color(&m, -2), palette().bad);
        assert_eq!(mark_color(&m, 0), palette().muted);
        let ceiling = meter(None, Some(90));
        assert_eq!(mark_color(&ceiling, 4), palette().bad);
    }

    #[test]
    fn arrows_match_the_hidden_size_steps() {
        assert_eq!(arrows(0, true), (None, 0));
        assert_eq!(arrows(5, false), (Some(Icon::Up), 1));
        assert_eq!(arrows(-2, true), (Some(Icon::Down), 1));
        assert_eq!(arrows(6, true), (Some(Icon::Up), 2));
        assert_eq!(arrows(-12, true), (Some(Icon::Down), 3));
        assert_eq!(arrows(3, true).1, 1);
        assert_eq!(arrows(4, true).1, 2);
        assert_eq!(arrows(-8, true).1, 2);
        assert_eq!(arrows(9, true).1, 3);
    }
}
