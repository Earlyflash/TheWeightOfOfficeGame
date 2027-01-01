//! The press office: how each paper feels about you, and the one press move
//! a quarter you may make (court it, hand it a story, or attack it). Shown
//! in the phone window under the polls. See `sim::newsroom`.

use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, RichText};
use sim::Game;

/// A paper's goodwill in words: the pillar is that you never see the number.
fn mood(goodwill: i32) -> (&'static str, Color32) {
    match goodwill {
        i32::MIN..=-3 => (lang::t("press.mood.war"), palette().bad),
        -2 => (lang::t("press.mood.hostile"), palette().bad),
        -1 => (lang::t("press.mood.cool"), palette().muted),
        0 => (lang::t("press.mood.watching"), palette().muted),
        1 => (lang::t("press.mood.warm"), palette().good),
        2 => (lang::t("press.mood.friendly"), palette().good),
        _ => (lang::t("press.mood.on_side"), palette().good),
    }
}

/// Draws the press office. Returns (move id, paper id) if one was asked for.
pub(crate) fn press_section(ui: &mut egui::Ui, game: &Game) -> Option<(String, String)> {
    let n = &game.content.world.newsroom;
    if n.moves.is_empty() || n.paper.is_empty() {
        return None;
    }
    let mut asked = None;
    ui.label(crate::style::section_text(lang::t("press.title")));
    let done = game
        .state
        .press_moves
        .last()
        .filter(|m| m.turn == game.state.turn);
    if let Some(m) = done {
        let label = n
            .moves
            .iter()
            .find(|x| x.id == m.action)
            .map(|x| x.label.to_lowercase())
            .unwrap_or_default();
        ui.label(
            RichText::new(lang::fill("press.done", &[("label", &label)]))
                .ty(Type::Caption)
                .color(palette().muted),
        );
    }
    let labels: Vec<&str> = n.moves.iter().map(|m| m.label.as_str()).collect();
    let width = crate::style::button_group_width(ui, &labels);
    for desk in &n.paper {
        let Some(paper) = game.content.press.paper.iter().find(|p| p.id == desk.id) else {
            continue;
        };
        let (word, colour) = mood(game.goodwill(&desk.id));
        ui.horizontal(|ui| {
            ui.label(RichText::new(&paper.name).color(palette().muted));
            ui.label(RichText::new(word).ty(Type::Caption).color(colour));
        });
        ui.horizontal_wrapped(|ui| {
            for m in &n.moves {
                let ok = game.can_press_move(&m.id, &desk.id).is_ok();
                let b = ui
                    .add_enabled(
                        ok,
                        crate::style::button(m.label.as_str()).min_size(egui::vec2(width, 0.0)),
                    )
                    .on_hover_text(&m.description);
                if b.clicked() {
                    asked = Some((m.id.clone(), desk.id.clone()));
                }
            }
        });
    }
    asked
}
