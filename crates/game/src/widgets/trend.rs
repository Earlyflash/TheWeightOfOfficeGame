//! Where a meter is heading: a small sparkline of its last quarters and an
//! arrow for the change since last quarter, with a tooltip naming what
//! moved it. With hidden stats there is no sparkline (its shape would give
//! the numbers away) and the arrow shows only direction and rough size.
//! Presentation only: the history comes from `sim::Game`.

use super::delta_text;
use super::icons::{self, ICON, Icon};
use crate::style::{Type, palette};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use sim::{Game, MeterDef};

/// Quarters the sparkline covers (two years of play).
pub(crate) const QUARTERS: usize = 8;
/// Height of one trend row.
const HEIGHT: f32 = 14.0;
/// Width kept for the arrow and change at the right of the row.
const MARK_W: f32 = 34.0;

/// Whether a change is good news for this meter: up is good unless the
/// government falls when it rises too high.
fn good_news(m: &MeterDef, delta: i32) -> bool {
    if m.fail_above.is_some() && m.fail_below.is_none() {
        delta < 0
    } else {
        delta > 0
    }
}

/// The arrow and change since last quarter, and its colour.
pub(crate) fn mark(m: &MeterDef, delta: i32, hidden: bool) -> (String, Color32) {
    if delta == 0 {
        return ("–".into(), palette().muted);
    }
    let arrow = if delta > 0 { "▲" } else { "▼" };
    let text = if hidden {
        delta_text(delta, true)
    } else {
        format!("{arrow}{}", delta.abs())
    };
    let color = if good_news(m, delta) {
        palette().good
    } else {
        palette().bad
    };
    (text, color)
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
        let (_, color) = mark(m, q.delta, hidden);
        paint_mark(ui, rect, q.delta, hidden, color);
    }
    response.on_hover_text(tip(game, m, hidden))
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
    painter.circle_filled(last, 2.0, palette().text);
}

/// How many pixel arrows a change shows, and which way: one with the
/// number beside it, or with hidden stats one to three for its rough size
/// (the same steps as `delta_text`).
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

/// What moved the meter last quarter, one line per logged event.
pub(crate) fn tip(game: &Game, m: &MeterDef, hidden: bool) -> String {
    let Some(q) = game.last_quarter(&m.id) else {
        return format!("{}: no change yet.", m.name);
    };
    let mut lines = vec![if hidden {
        format!(
            "{} since your last decision: {}",
            m.name,
            mark(m, q.delta, true).0
        )
    } else {
        format!(
            "{} since your last decision: {:+} (now {})",
            m.name,
            q.delta,
            game.value(&m.id)
        )
    }];
    for (what, d) in &q.moves {
        lines.push(format!("{}  {what}", delta_text(*d, hidden)));
    }
    if q.unexplained != 0 {
        let why = if m.per_turn != 0 {
            "steady drift"
        } else {
            "held at the edge of the scale"
        };
        lines.push(format!("{}  {why}", delta_text(q.unexplained, hidden)));
    }
    if q.moves.is_empty() && q.unexplained == 0 {
        lines.push("Nothing moved it.".into());
    }
    lines.join("\n")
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
    fn hidden_mark_shows_no_number() {
        let m = meter(Some(5), None);
        assert_eq!(mark(&m, 4, false).0, "▲4");
        assert_eq!(mark(&m, -2, false).0, "▼2");
        let (hidden, _) = mark(&m, 4, true);
        assert!(!hidden.chars().any(|c| c.is_ascii_digit()));
        assert_eq!(mark(&m, 0, true).0, "–");
    }

    #[test]
    fn arrows_match_the_hidden_size_steps() {
        assert_eq!(arrows(0, true), (None, 0));
        assert_eq!(arrows(5, false), (Some(Icon::Up), 1));
        assert_eq!(arrows(-2, true), (Some(Icon::Down), 1));
        assert_eq!(arrows(6, true), (Some(Icon::Up), 2));
        assert_eq!(arrows(-12, true), (Some(Icon::Down), 3));
        // The same steps as the text form.
        for v in [-12, -6, -2, 2, 6, 12] {
            assert_eq!(arrows(v, true).1, delta_text(v, true).chars().count());
        }
    }
}
