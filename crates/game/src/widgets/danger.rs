//! Warnings when a meter is one typical bad decision from its fail line
//! (#218). The sim decides what is in danger (`Game::in_danger`,
//! `Game::would_sink`); this only draws it, with no numbers, so it reads
//! the same with hidden stats.

use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText, Stroke};
use sim::{Game, MeterDef};

/// A small pixel warning triangle with an exclamation mark, inline.
fn warn_icon(ui: &mut egui::Ui, color: egui::Color32) {
    super::icons::icon(ui, super::icons::Icon::Warn, color, 16.0);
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
/// has gone and nobody holds the seat). A `brief` one is the quote's first
/// sentence alone; its tip has the rest, for when several share the panel.
pub(crate) fn danger_note(ui: &mut egui::Ui, game: &Game, m: &MeterDef, brief: bool) {
    let speaker = m
        .danger_advisor
        .as_deref()
        .filter(|a| game.in_cabinet(a) && !m.danger_text.trim().is_empty());
    let quote = m.danger_text.trim();
    let byline = speaker.map(|a| {
        let role = game.content.advisor(a).map_or("", |d| d.role.as_str());
        format!("— {}, {role}", game.minister_name(a))
    });
    let mut tip = format!(
        "{}\n\nOne more typical blow could cross the line. Options that would are marked.",
        m.fail_text.trim()
    );
    if let Some(byline) = byline.as_ref().filter(|_| brief) {
        tip = format!("“{quote}”\n{byline}\n\n{tip}");
    }
    ui.horizontal_top(|ui| {
        warn_icon(ui, palette().bad);
        ui.vertical(|ui| match &byline {
            Some(byline) => {
                let words = if brief { first_sentence(quote) } else { quote };
                ui.label(
                    RichText::new(format!("“{words}”"))
                        .ty(Type::Small)
                        .color(palette().bad),
                );
                if !brief {
                    ui.label(
                        RichText::new(byline)
                            .ty(Type::Caption)
                            .color(palette().muted),
                    );
                }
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
    .on_hover_text(tip);
    ui.add_space(4.0);
}

/// `text` up to the end of its first sentence.
fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |end| &text[..=end])
}

/// The line on an option slip whose effects would cross a fail line: "Could
/// bring the government down (Treasury)", in the slip's ink. `spend` is the
/// political capital set aside for it.
pub(crate) fn sink_line(
    ui: &mut egui::Ui,
    game: &Game,
    c: &sim::content::Choice,
    spend: Option<sim::Spend>,
    ink: egui::Color32,
) {
    let sinks = game.would_sink_with(c, spend);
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

#[cfg(test)]
mod tests {
    use super::first_sentence;

    #[test]
    fn a_brief_warning_is_its_first_sentence() {
        assert_eq!(first_sentence("No more. One hit."), "No more.");
        assert_eq!(first_sentence("Only one here."), "Only one here.");
    }
}
