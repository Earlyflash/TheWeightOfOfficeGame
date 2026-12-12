//! Right panel: the chronicle of past events. Outside the classic layout it
//! is a ruled notebook: cream paper, a red margin, a spiral binding down the
//! left edge, and every entry written in ink.

use super::{changes_row_in, section, when};
use crate::fit::ShowFit;
use crate::style::{ECHO, palette};
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Pos2, RichText, Stroke};
use sim::Game;

/// Space between the notebook's ruled lines.
const RULE: f32 = 22.0;
/// The red margin line, from the panel's left edge.
const MARGIN: f32 = 30.0;

/// The panel's frame: the notebook's paper, with room for the binding.
pub(crate) fn notebook_frame() -> egui::Frame {
    super::Pixel::new(super::Kind::Paper)
        .fill(palette().parchment)
        .flat()
        .frame()
        .inner_margin(egui::Margin {
            left: MARGIN as i8 + 8,
            right: 10,
            top: 6,
            bottom: 6,
        })
}

pub(crate) fn log_panel(ui: &mut egui::Ui, game: &Game, hidden: bool, notebook: bool) {
    if notebook {
        notebook_page(ui);
        ui.visuals_mut().override_text_color = Some(palette().ink);
    }
    let (when_color, echo, inks) = if notebook {
        (
            palette().manila_dark,
            palette().ink_echo,
            (palette().ink_good, palette().ink_bad),
        )
    } else {
        (palette().muted, ECHO, (palette().good, palette().bad))
    };
    ui.add_space(10.0);
    if notebook {
        ui.label(
            RichText::new("Chronicle")
                .ty(Type::Label)
                .italics()
                .color(palette().ink),
        );
        ui.add_space(4.0);
    } else {
        section(ui, "CHRONICLE");
    }
    super::timeline(ui, game, notebook);
    ui.add_space(6.0);
    // Announced for a named month (`in_months`): the calendar pins them too.
    for u in game.upcoming() {
        ui.label(
            RichText::new(format!(
                "Expected {}: news of “{}”",
                sim::calendar::date_label(u.month),
                u.title
            ))
            .ty(Type::Caption)
            .italics()
            .color(when_color),
        );
    }
    egui::ScrollArea::vertical().show_fit(ui, "chronicle", |ui| {
        for e in game.state.log.iter().rev() {
            ui.label(
                RichText::new(when(game, e.turn))
                    .ty(Type::Caption)
                    .color(when_color),
            );
            ui.label(&e.text);
            if let Some(o) = &e.origin {
                ui.label(
                    RichText::new(format!(
                        "↩ because of: {} ({})",
                        o.title,
                        when(game, o.turn)
                    ))
                    .ty(Type::Caption)
                    .italics()
                    .color(echo),
                );
            }
            changes_row_in(ui, &game.content, &e.changes, hidden, inks);
            ui.add_space(6.0);
        }
    });
}

/// Paints the page behind the entries: ruled lines, the margin and the
/// spiral binding. Static, so it doesn't scroll with the text.
fn notebook_page(ui: &egui::Ui) {
    let page = ui.max_rect().expand2(egui::vec2(0.0, 6.0));
    let left = page.min.x - (MARGIN + 8.0);
    let painter = ui.painter();
    let mut y = page.min.y + 2.0 * RULE;
    while y < page.max.y {
        painter.hline(
            left..=page.max.x + 10.0,
            y,
            Stroke::new(1.0, palette().rule),
        );
        y += RULE;
    }
    let x = left + MARGIN;
    painter.vline(x, page.y_range(), Stroke::new(1.0, palette().margin));
    // The spiral: a punched hole and a wire loop over the edge every rule.
    let mut y = page.min.y + RULE / 2.0;
    while y < page.max.y {
        let hole = Pos2::new(left + 12.0, y);
        painter.circle_filled(hole, 3.5, palette().wall_dark);
        painter.line_segment(
            [Pos2::new(left - 1.0, y - 4.0), hole],
            Stroke::new(2.0, palette().muted),
        );
        y += RULE;
    }
}
