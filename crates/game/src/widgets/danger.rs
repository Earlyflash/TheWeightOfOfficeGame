//! Warnings when a meter is one typical bad decision from its fail line
//! (#218). The sim decides what is in danger (`Game::in_danger`,
//! `Game::would_sink`); this only draws it, with no numbers, so it reads
//! the same with hidden stats.

use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Align2, Pos2, RichText, Shape, Stroke, Vec2};
use sim::{Game, MeterDef};

/// A small warning triangle with an exclamation mark, inline.
pub(crate) fn warn_icon(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    let c = rect.center();
    let points = vec![
        Pos2::new(c.x, rect.min.y + 1.0),
        Pos2::new(rect.max.x - 0.5, rect.max.y - 1.0),
        Pos2::new(rect.min.x + 0.5, rect.max.y - 1.0),
    ];
    ui.painter()
        .add(Shape::convex_polygon(points, color, Stroke::NONE));
    ui.painter().text(
        Pos2::new(c.x, c.y + 1.5),
        Align2::CENTER_CENTER,
        "!",
        crate::style::pixel_font(8.0),
        crate::style::palette().icon_white,
    );
}

/// A red frame around a gauge or bar whose meter is in danger.
pub(crate) fn danger_outline(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(
        rect.expand(2.0),
        3.0,
        Stroke::new(2.0, palette().bad),
        egui::StrokeKind::Outside,
    );
}

/// The minister's warning for one meter in danger: their line in quotes and
/// who said it, or a plain line when the meter has none (or the minister
/// has gone and nobody holds the seat).
pub(crate) fn danger_note(ui: &mut egui::Ui, game: &Game, m: &MeterDef) {
    let speaker = m
        .danger_advisor
        .as_deref()
        .filter(|a| game.in_cabinet(a) && !m.danger_text.trim().is_empty());
    ui.horizontal_top(|ui| {
        warn_icon(ui, palette().bad);
        ui.vertical(|ui| match speaker {
            Some(a) => {
                ui.label(
                    RichText::new(format!("“{}”", m.danger_text.trim()))
                        .ty(Type::Small)
                        .color(palette().bad),
                );
                let role = game.content.advisor(a).map_or("", |d| d.role.as_str());
                ui.label(
                    RichText::new(format!("— {}, {role}", game.minister_name(a)))
                        .ty(Type::Caption)
                        .color(palette().muted),
                );
            }
            None => {
                ui.label(
                    RichText::new(format!(
                        "{} is one bad decision from bringing the government down.",
                        m.name
                    ))
                    .ty(Type::Small)
                    .color(palette().bad),
                );
            }
        });
    })
    .response
    .on_hover_text(format!(
        "{}\n\nOne more typical blow could cross the line. Options that would are marked.",
        m.fail_text.trim()
    ));
    ui.add_space(4.0);
}

/// The line on an option slip whose effects would cross a fail line: "Could
/// bring the government down (Treasury)", in the slip's ink.
pub(crate) fn sink_line(
    ui: &mut egui::Ui,
    game: &Game,
    c: &sim::content::Choice,
    ink: egui::Color32,
) {
    let sinks = game.would_sink(c);
    if sinks.is_empty() {
        return;
    }
    let names: Vec<&str> = sinks.iter().map(|m| m.name.as_str()).collect();
    ui.horizontal(|ui| {
        warn_icon(ui, ink);
        ui.label(
            RichText::new(format!(
                "Could bring the government down ({})",
                names.join(", ")
            ))
            .ty(Type::Small)
            .strong()
            .color(ink),
        );
    })
    .response
    .on_hover_text(
        "Your ministers warn that this would cross a line the government cannot survive.",
    );
}
