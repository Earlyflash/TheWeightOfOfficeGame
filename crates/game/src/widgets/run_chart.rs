//! The end-of-run chart: your projected vote and every meter, quarter by
//! quarter, with the elections marked. Drawn with the painter (no plotting
//! crate); hover for the values in a quarter, click a chip to show or hide
//! a line.

use super::icons::{self, Icon};
use crate::lang;
use crate::style::Type;
use crate::style::palette;
use eframe::egui::{self, Color32, Galley, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use sim::Game;
use std::collections::BTreeSet;
use std::sync::Arc;

/// One line on the chart.
struct Series {
    id: String,
    name: String,
    colour: Color32,
    points: Vec<f32>,
}

const VOTE: &str = "__vote";

/// The least space between two labels under the chart.
const LABEL_GAP: f32 = 8.0;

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
        name: lang::t("chart.vote").into(),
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

/// The labels under a chart, left to right, and where each one's top left
/// corner goes: every date centred on its `x`, then "the end" at the right
/// edge once the game is over. A date that would run into the label after it
/// moves left until it clears it; one with no room to move is left out.
fn date_labels(
    painter: &egui::Painter,
    area: Rect,
    dates: Vec<(f32, String)>,
    over: bool,
) -> Vec<(Pos2, Arc<Galley>)> {
    let lay = |text: String| painter.layout_no_wrap(text, Type::Caption.font(), palette().muted);
    let top = area.bottom() + 4.0;
    let mut out = Vec::new();
    // The furthest right a label may reach.
    let mut limit = f32::INFINITY;
    if over {
        let end = lay(lang::t("chart.end").into());
        let left = area.right() - end.size().x;
        out.push((Pos2::new(left, top), end));
        limit = left - LABEL_GAP;
    }
    for (x, text) in dates.into_iter().rev() {
        let date = lay(text);
        let half = date.size().x / 2.0;
        let left = (x - half).min(limit - date.size().x);
        // Further than its own width from its line, it would read as an
        // earlier date.
        if left + 2.0 * date.size().x < x {
            continue;
        }
        out.push((Pos2::new(left, top), date));
        limit = left - LABEL_GAP;
    }
    out.reverse();
    out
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
                    lang::fill(
                        "chart.election",
                        &[("term", &term), ("share", &format!("{:.0}", e.share))],
                    ),
                    small.clone(),
                    palette().parchment,
                );
            }
            None => {
                painter.text(
                    anchor,
                    align,
                    lang::fill("chart.term", &[("n", &(term + 1))]),
                    small.clone(),
                    palette().parchment,
                );
            }
        }
        t += tpt;
    }
    // Date labels: the start of each term, and the end.
    let dates: Vec<(f32, String)> = (0..n)
        .step_by(tpt)
        .filter(|t| !(game.is_over() && t + 1 == n))
        .map(|t| (x_of(t), crate::widgets::when(game, t as u32)))
        .collect();
    for (pos, galley) in date_labels(&painter, area, dates, game.is_over()) {
        painter.galley(pos, galley, palette().muted);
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
                    lang::fill("chart.resign", &[("n", &gone)])
                } else {
                    lang::t("chart.resigns").into()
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
            lang::t("chart.at_the_end").to_string()
        } else {
            lang::fill(
                "chart.at",
                &[
                    ("term", &(i / tpt + 1)),
                    ("date", &sim::calendar::date_label(game.month_at(i as u32))),
                ],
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::BodyFont;

    const TERM: usize = 12;

    /// The spans of the labels under a chart `width` wide, of a game with `n`
    /// quarters on record.
    fn spans(ctx: &egui::Context, width: f32, n: usize, over: bool) -> Vec<(String, f32, f32)> {
        let area = Rect::from_min_size(Pos2::new(30.0, 16.0), Vec2::new(width, 220.0));
        let mut spans = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let dates = (0..n)
                .step_by(TERM)
                .filter(|t| !(over && t + 1 == n))
                .map(|t| {
                    let x = area.left() + width * t as f32 / (n - 1) as f32;
                    (x, format!("Jan Y{}", t / 4 + 1))
                })
                .collect();
            spans = date_labels(ui.painter(), area, dates, over)
                .into_iter()
                .map(|(p, g)| (g.text().to_owned(), p.x, p.x + g.size().x))
                .collect();
        });
        out.textures_delta.clear();
        spans
    }

    #[test]
    fn labels_under_the_chart_never_overlap() {
        for body in [BodyFont::Readable, BodyFont::Dyslexic] {
            for scale in [1.0, 1.5] {
                let ctx = egui::Context::default();
                crate::style::setup_style(&ctx);
                // Not `set_body_font`: that is process-wide, and other tests
                // measure text at the same time.
                ctx.set_fonts(crate::style::fonts(body));
                ctx.set_pixels_per_point(scale);
                // The card's plot is about 620 points wide at every walk size.
                for width in [400.0, 620.0, 900.0] {
                    for (n, over) in (2..=5 * TERM).flat_map(|n| [(n, false), (n, true)]) {
                        let s = spans(&ctx, width, n, over);
                        for pair in s.windows(2) {
                            assert!(
                                pair[0].2 + LABEL_GAP <= pair[1].1 + 0.1,
                                "{body:?} x{scale}, {width} wide, {n} quarters: {pair:?}"
                            );
                        }
                    }
                    // One to three turns after January the date is still there.
                    for after in 1..=3 {
                        let s = spans(&ctx, width, TERM + after + 1, true);
                        let names: Vec<&str> = s.iter().map(|l| l.0.as_str()).collect();
                        assert_eq!(names, ["Jan Y1", "Jan Y4", "the end"], "{after} after");
                    }
                }
            }
        }
    }

    #[test]
    fn a_date_with_room_stays_centred_on_its_line() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let s = spans(&ctx, 620.0, 2 * TERM + 1, false);
        for (i, (_, left, right)) in s.iter().enumerate() {
            let x = 30.0 + 310.0 * i as f32;
            assert!(((left + right) / 2.0 - x).abs() < 1.0);
        }
    }
}
