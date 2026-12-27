//! Conflicting briefings (#210): the row under the cabinet room where you
//! say whose account of the facts you believe, and the small squares that
//! show how often each minister's accounts have held up.

use crate::keys::Keys;
use crate::pad::{Prompt, prompt};
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Painter, Pos2, Rect, RichText, Stroke, Vec2};
use sim::Game;

/// Most calls shown as squares: the latest ones.
const SHOWN: usize = 6;
/// A square's side and the gap to the next, in points.
const MARK: f32 = 6.0;
const GAP: f32 = 2.0;

/// "3 of 4 accounts proved right", or `None` before any was tested.
pub(super) fn record_text(game: &Game, advisor: &str) -> Option<String> {
    let (right, all) = game.track_record(advisor);
    match all {
        0 => None,
        1 if right == 1 => Some("Their one tested account proved right".into()),
        1 => Some("Their one tested account proved wrong".into()),
        n => Some(format!("{right} of {n} accounts proved right")),
    }
}

/// How wide `advisor`'s squares are.
fn marks_width(game: &Game, advisor: &str) -> f32 {
    let n = (game.track_record(advisor).1 as usize).min(SHOWN);
    (n as f32 * (MARK + GAP) - GAP).max(0.0)
}

/// `advisor`'s latest calls as squares centred on `at`, oldest first: solid
/// for an account that proved right, hollow for one that proved wrong, so
/// they differ by shape as well as colour.
pub(super) fn paint_marks(painter: &Painter, game: &Game, advisor: &str, at: Pos2) {
    if game.track_record(advisor).1 == 0 {
        return;
    }
    let calls = game.calls(advisor);
    let latest = &calls[calls.len().saturating_sub(SHOWN)..];
    let ppp = painter.ctx().pixels_per_point();
    let left = at - Vec2::new(marks_width(game, advisor), MARK) / 2.0;
    let left = crate::assets::snap(left, ppp);
    for (n, right) in latest.iter().enumerate() {
        let min = left + Vec2::new(n as f32 * (MARK + GAP), 0.0);
        let r = Rect::from_min_size(min, Vec2::splat(MARK));
        if *right {
            painter.rect_filled(r, 0.0, palette().ink_good);
        } else {
            let edge = Stroke::new(1.5, palette().ink_bad);
            painter.rect_stroke(r, 0.0, edge, egui::StrokeKind::Inside);
        }
    }
}

/// `advisor`'s squares as a widget in a row of text; nothing before any of
/// their accounts was tested.
pub(super) fn marks(ui: &mut egui::Ui, game: &Game, advisor: &str) {
    let Some(text) = record_text(game, advisor) else {
        return;
    };
    // Paper under the squares, so the inks read on dark panels too.
    let size = Vec2::new(marks_width(game, advisor) + 6.0, MARK + 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette().parchment);
    paint_marks(ui.painter(), game, advisor, rect.center());
    resp.on_hover_text(text);
}

/// The next minister to believe after the current choice, then nobody.
fn next(game: &Game) -> Option<String> {
    let accounts = game.accounts();
    let at = match game.backing() {
        None => 0,
        Some(id) => accounts.iter().position(|a| a.advisor == id)? + 1,
    };
    accounts.get(at).map(|a| a.advisor.clone())
}

/// The row: "Whose word do you take?" and a button for each minister.
/// Returns the new choice (`Some(None)` = nobody) when it changes.
pub(super) fn accounts_row(
    ui: &mut egui::Ui,
    game: &Game,
    keys: Keys,
    compact: bool,
) -> Option<Option<String>> {
    let accounts = game.accounts();
    if accounts.is_empty() {
        return None;
    }
    let mut picked = keys.back.then(|| next(game));
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding.y = if compact { 2.0 } else { 5.0 };
        // As tall as the buttons, so the words sit on their middle.
        ui.set_min_height(Type::Label.size() + 2.0 * ui.spacing().button_padding.y + 3.0);
        let ask = format!(
            "Whose word do you take? ({})",
            prompt(ui.ctx(), Prompt::Believe)
        );
        ui.label(RichText::new(ask).ty(Type::Small).color(palette().muted));
        for a in accounts {
            let on = game.backing() == Some(a.advisor.as_str());
            let role = game.content.advisor(&a.advisor).map_or("", |d| &d.role);
            let text = RichText::new(super::ministry::card_name(role)).ty(Type::Label);
            let (text, fill, edge) = if on {
                (text.color(palette().ink), palette().gold, palette().gold)
            } else {
                (
                    text.color(palette().muted),
                    palette().muted.gamma_multiply(0.12),
                    palette().muted.gamma_multiply(0.7),
                )
            };
            let button = egui::Button::new(text.strong())
                .fill(fill)
                .stroke(Stroke::new(1.5, edge));
            let record = record_text(game, &a.advisor)
                .unwrap_or("None of their accounts has been tested yet".into());
            let tip = format!(
                "{}: “{}”\n\n{record}.\n\nTheir account may not be true. Believe the \
                 right minister and you will be ready when the truth comes out; the \
                 wrong one, and the papers will ask why. The minister you doubt \
                 minds. You may also decide without believing either.",
                game.minister_name(&a.advisor),
                a.text
            );
            if ui.add(button).on_hover_text(tip).clicked() {
                picked = Some((!on).then(|| a.advisor.clone()));
            }
            marks(ui, game, &a.advisor);
        }
    });
    picked
}
