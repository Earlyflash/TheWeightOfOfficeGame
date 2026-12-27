//! The end-of-run chart: your projected vote and every meter, quarter by
//! quarter, with the elections marked. Drawn with the painter (no plotting
//! crate); hover for the values in a quarter, click a chip to show or hide
//! a line.

use super::icons::{self, Icon};
use crate::style::Type;
use crate::style::palette;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use sim::Game;
use std::collections::BTreeSet;

/// One line on the chart.
struct Series {
    id: String,
    name: String,
    colour: Color32,
    points: Vec<f32>,
}

const VOTE: &str = "__vote";

/// One per meter, so no two lines share a colour.
fn line_colours() -> [Color32; 11] {
    let p = palette();
    [
        p.echo,
        p.ember,
        p.good,
        p.bad,
        p.parchment,
        p.manila,
        p.accent,
        p.stamp,
        p.muted,
        p.wood,
        p.parties[4],
    ]
}

fn series(game: &Game) -> Vec<Series> {
    let trend = &game.state.trend;
    let mut out = vec![Series {
        id: VOTE.into(),
        name: "Projected vote %".into(),
        colour: palette().gold,
        points: trend.iter().map(|s| s.vote).collect(),
    }];
    let colours = line_colours();
    for (i, m) in game.content.meters().enumerate() {
        out.push(Series {
            id: m.id.clone(),
            name: m.name.clone(),
            colour: colours[i % colours.len()],
            points: trend
                .iter()
                .map(|s| s.values.get(&m.id).copied().unwrap_or(0) as f32)
                .collect(),
        });
    }
    out
}

/// Which lines are hidden: the player's choice, so it outlives a game. Starts with the factions hidden, so the first
/// view is the vote and the state of the nation.
fn hidden_key() -> egui::Id {
    egui::Id::unique("run_chart_hidden")
}

fn hidden(ui: &egui::Ui, game: &Game) -> BTreeSet<String> {
    let factions = || game.content.world.factions.iter().map(|f| f.id.clone());
    crate::memory::sitting(ui.ctx())
        .get(hidden_key())
        .unwrap_or_else(|| factions().collect())
}

/// The whole chart: toggle chips, then the plot, `height` tall. Nothing if the game has
/// no record (a save from before the record existed).
pub(crate) fn run_chart(ui: &mut egui::Ui, game: &Game, height: f32) {
    if game.state.trend.len() < 2 {
        return;
    }
    let all = series(game);
    let mut off = hidden(ui, game);
    let before = off.clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        for s in &all {
            let on = !off.contains(&s.id);
            let ink = if on {
                s.colour
            } else {
                palette().muted.gamma_multiply(0.6)
            };
            if chart_chip(ui, &s.name, ink, on, egui::Role::CheckBox).clicked() {
                if on {
                    off.insert(s.id.clone());
                } else {
                    off.remove(&s.id);
                }
            }
        }
    });
    if off != before {
        crate::memory::sitting(ui.ctx()).set(hidden_key(), off.clone());
    }
    ui.add_space(6.0);
    let shown: Vec<&Series> = all.iter().filter(|s| !off.contains(&s.id)).collect();
    plot(ui, game, &shown, height);
}

/// A legend chip: the series' pixel dot from the icon sheet and its name,
/// filled while it is `on`.
pub(crate) fn chart_chip(
    ui: &mut egui::Ui,
    name: &str,
    ink: Color32,
    on: bool,
    role: egui::Role,
) -> egui::Response {
    let font = Type::Caption.font();
    let ppp = ui.ctx().pixels_per_point();
    let side = icons::ICON as f32 * icons::icon_px(font.size, ppp);
    let gap = (font.size * 0.3).round();
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font.clone(), ink);
    let pad = ui.spacing().button_padding;
    let size = Vec2::new(side + gap + galley.size().x, galley.size().y.max(side)) + pad * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(role, ui.is_enabled(), on, name));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let fill = if on {
            palette().bubble
        } else if response.hovered() {
            palette().bubble.gamma_multiply(0.4)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, visuals.corner_radius, fill);
        icons::paint_with_text(
            ui.painter(),
            rect.center(),
            egui::Align2::CENTER_CENTER,
            (Icon::Dot, ink),
            true,
            name.to_owned(),
            font,
            ink,
        );
    }
    response
}

/// The empty chart in `rect`: its backing, and a line every 25 points of a
/// 0 to 100 scale. Returns the part the lines go in.
pub(crate) fn chart_grid(painter: &egui::Painter, rect: Rect) -> Rect {
    // Room for the y labels on the left and quarter labels underneath.
    let area = Rect::from_min_max(
        rect.min + Vec2::new(30.0, 16.0),
        rect.max - Vec2::new(8.0, 22.0),
    );
    painter.rect_filled(area, 0.0, palette().night.gamma_multiply(0.6));
    let y_of = |v: f32| area.bottom() - area.height() * (v.clamp(0.0, 100.0) / 100.0);
    let small = Type::Caption.font();
    // Grid: every 25 points.
    for v in [0, 25, 50, 75, 100] {
        let y = y_of(v as f32);
        painter.line_segment(
            [Pos2::new(area.left(), y), Pos2::new(area.right(), y)],
            Stroke::new(1.0, palette().muted.gamma_multiply(0.15)),
        );
        painter.text(
            Pos2::new(area.left() - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            v.to_string(),
            small.clone(),
            palette().muted,
        );
    }
    area
}

fn plot(ui: &mut egui::Ui, game: &Game, shown: &[&Series], height: f32) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let area = chart_grid(&painter, rect);
    let n = game.state.trend.len();
    let last = (n - 1).max(1) as f32;
    let x_of = |i: usize| area.left() + area.width() * i as f32 / last;
    let y_of = |v: f32| area.bottom() - area.height() * (v.clamp(0.0, 100.0) / 100.0);
    let small = Type::Caption.font();

    // Terms and elections.
    let tpt = game.content.world.game.turns_per_term.max(1) as usize;
    let mut t = tpt;
    while t < n {
        let x = x_of(t);
        painter.line_segment(
            [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
            Stroke::new(1.5, palette().parchment.gamma_multiply(0.35)),
        );
        let term = (t / tpt) as u32;
        let anchor = Pos2::new(x.min(area.right()), rect.top());
        let align = if t + 1 == n {
            egui::Align2::RIGHT_TOP
        } else {
            egui::Align2::CENTER_TOP
        };
        match game.state.elections.iter().find(|e| e.term == term) {
            Some(e) => {
                let mark = if e.won {
                    (Icon::Tick, palette().good)
                } else {
                    (Icon::Cross, palette().bad)
                };
                icons::paint_with_text(
                    &painter,
                    anchor,
                    align,
                    mark,
                    false,
                    format!("Election {term} {:.0}%", e.share),
                    small.clone(),
                    palette().parchment,
                );
            }
            None => {
                painter.text(
                    anchor,
                    align,
                    format!("Term {}", term + 1),
                    small.clone(),
                    palette().parchment,
                );
            }
        }
        t += tpt;
    }
    // Date labels: the start of each term.
    let mut t = 0;
    while t < n && !(game.is_over() && t + 1 == n) {
        painter.text(
            Pos2::new(x_of(t), area.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            crate::widgets::when(game, t as u32),
            small.clone(),
            palette().muted,
        );
        t += tpt;
    }
    if game.is_over() {
        painter.text(
            Pos2::new(area.right(), area.bottom() + 4.0),
            egui::Align2::RIGHT_TOP,
            "the end",
            small.clone(),
            palette().muted,
        );
    }

    // Resignations: a red tick on the floor of the chart in the quarter
    // each one landed.
    let trend = &game.state.trend;
    for i in 1..n {
        let gone = trend[i]
            .resignations
            .saturating_sub(trend[i - 1].resignations);
        if gone > 0 {
            let x = x_of(i);
            painter.line_segment(
                [
                    Pos2::new(x, area.bottom()),
                    Pos2::new(x, area.bottom() - 14.0),
                ],
                Stroke::new(2.0, palette().bad),
            );
            painter.text(
                Pos2::new(x, area.bottom() - 16.0),
                if i + 1 == n {
                    egui::Align2::RIGHT_BOTTOM
                } else {
                    egui::Align2::CENTER_BOTTOM
                },
                if gone > 1 {
                    format!("{gone} resign")
                } else {
                    "resigns".into()
                },
                small.clone(),
                palette().bad,
            );
        }
    }

    // Lines, the vote last so it sits on top.
    let mut order: Vec<&&Series> = shown.iter().collect();
    order.sort_by_key(|s| s.id == VOTE);
    for s in order {
        let pts: Vec<Pos2> = s
            .points
            .iter()
            .enumerate()
            .map(|(i, v)| Pos2::new(x_of(i), y_of(*v)))
            .collect();
        let w = if s.id == VOTE { 3.0 } else { 1.8 };
        painter.add(egui::Shape::line(pts, Stroke::new(w, s.colour)));
    }

    // Hover: the values in the nearest quarter.
    if let Some(pos) = resp.hover_pos()
        && area.x_range().contains(pos.x)
    {
        let i = (((pos.x - area.left()) / area.width()) * last).round() as usize;
        let i = i.min(n - 1);
        let x = x_of(i);
        painter.line_segment(
            [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
            Stroke::new(1.0, palette().icon_white.gamma_multiply(0.5)),
        );
        let when = if game.is_over() && i == n - 1 {
            "At the end".to_string()
        } else {
            format!(
                "Term {}, {}",
                i / tpt + 1,
                sim::calendar::date_label(game.month_at(i as u32))
            )
        };
        resp.on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(when).strong());
            for s in shown {
                let v = s.points[i];
                let text = if s.id == VOTE {
                    format!("{}: {v:.1}", s.name)
                } else {
                    format!("{}: {v:.0}", s.name)
                };
                ui.label(RichText::new(text).color(s.colour));
            }
        });
    }
}
