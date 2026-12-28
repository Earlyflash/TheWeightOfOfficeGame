//! Conflicting briefings (#210): the row under the cabinet room where you
//! say whose account of the facts you believe or ask for one of them in
//! writing (#624), and the small squares that show how often each minister's accounts have held up.

use super::dilemma::Decision;
use super::icons::{ICON, Icon, icon_px, paint_icon};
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

/// The button that asks for an account in writing: words, or a pen where the
/// row has no room for them.
const ASK: &str = "In writing?";
/// Side of the pen, in points.
const PEN: f32 = 16.0;

/// Whose account the in-writing key asks for: the one you believe.
fn asked_by_key(game: &Game, keys: Keys) -> Option<String> {
    let id = game.backing().filter(|_| keys.write)?;
    game.can_ask_in_writing(id).then(|| id.to_string())
}

/// The row: "Whose word do you take?", then each minister with a button to
/// believe them and one to ask for it in writing, or how they answered.
/// Returns what the player did, if anything.
pub(super) fn accounts_row(
    ui: &mut egui::Ui,
    game: &Game,
    keys: Keys,
    compact: bool,
) -> Option<Decision> {
    let accounts = game.accounts();
    if accounts.is_empty() {
        return None;
    }
    let mut picked = keys.back.then(|| Decision::Back(next(game)));
    if let Some(id) = asked_by_key(game, keys) {
        picked = Some(Decision::Write(id));
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding.y = if compact { 2.0 } else { 5.0 };
        // As tall as the buttons, so the words sit on their middle.
        ui.set_min_height(Type::Label.size() + 2.0 * ui.spacing().button_padding.y + 3.0);
        let ask = format!(
            "Whose word do you take? ({})",
            prompt(ui.ctx(), Prompt::Believe)
        );
        let words = in_words(ui, game, &ask);
        ui.label(RichText::new(ask).ty(Type::Small).color(palette().muted));
        for a in accounts {
            let on = game.backing() == Some(a.advisor.as_str());
            let text = RichText::new(department(game, a)).ty(Type::Label);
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
                picked = Some(Decision::Back((!on).then(|| a.advisor.clone())));
            }
            marks(ui, game, &a.advisor);
            if game.can_ask_in_writing(&a.advisor) && ask_button(ui, game, a, words) {
                picked = Some(Decision::Write(a.advisor.clone()));
            }
            answer(ui, game, a);
        }
    });
    picked
}

fn department(game: &Game, a: &sim::Account) -> String {
    let role = game.content.advisor(&a.advisor).map_or("", |d| &d.role);
    super::ministry::card_name(role)
}

/// Whether the row has room for [`ASK`] in words after `ask` and the
/// ministers' own buttons.
fn in_words(ui: &egui::Ui, game: &Game, ask: &str) -> bool {
    let space = ui.spacing().item_spacing.x;
    let pad = 2.0 * ui.spacing().button_padding.x + space;
    let label = ui
        .painter()
        .layout_no_wrap(ask.to_string(), Type::Small.font(), palette().muted)
        .size()
        .x;
    let each = |a: &sim::Account| {
        let own = super::dilemma::text_width(ui, &department(game, a)) + pad;
        let record = marks_width(game, &a.advisor) + 6.0 + space;
        own + record + super::dilemma::text_width(ui, ASK) + pad
    };
    label + space + game.accounts().iter().map(each).sum::<f32>() <= ui.available_width()
}

/// The button that asks `a`'s minister to put it in writing.
fn ask_button(ui: &mut egui::Ui, game: &Game, a: &sim::Account, words: bool) -> bool {
    let tip = format!(
        "Ask {} to put it in writing. ({}, once you have picked them.)\n\nA minister \
         who is right nearly always signs. One who isn't usually finds some \
         caveats, but not always. A signature counts when the truth comes out.\n\n\
         Nobody likes being asked: it costs {} of their confidence in you, and \
         you may ask only one of the two, once.",
        game.minister_name(&a.advisor),
        prompt(ui.ctx(), Prompt::Write),
        game.content.world.briefings.writing.cost,
    );
    let edge = Stroke::new(1.5, palette().muted.gamma_multiply(0.7));
    if words {
        let text = RichText::new(ASK).ty(Type::Label).color(palette().accent);
        let button = egui::Button::new(text)
            .fill(egui::Color32::TRANSPARENT)
            .stroke(edge);
        return ui.add(button).on_hover_text(tip).clicked();
    }
    let ppp = ui.ctx().pixels_per_point();
    let px = icon_px(PEN, ppp);
    let height = Type::Label.size() + 2.0 * ui.spacing().button_padding.y + 3.0;
    let button = crate::style::button("")
        .fill(egui::Color32::TRANSPARENT)
        .stroke(edge)
        .min_size(Vec2::new(ICON as f32 * px + 10.0, height));
    let resp = ui.add(button);
    let at = resp.rect.center() - Vec2::splat(ICON as f32 * px / 2.0);
    paint_icon(ui.painter(), Icon::Pen, palette().accent, at, px, ppp);
    resp.on_hover_text(tip).clicked()
}

/// How `a`'s minister answered, if you asked them: signed (a tick) or hedged
/// (a question of wording, so no cross: a hedge proves nothing).
fn answer(ui: &mut egui::Ui, game: &Game, a: &sim::Account) {
    let Some(note) = game
        .note()
        .filter(|n| game.accounts()[n.account].advisor == a.advisor)
    else {
        return;
    };
    let (icon, word, color) = if note.signed {
        (Icon::Tick, "Signed", palette().good)
    } else {
        (Icon::Pen, "Hedged", palette().accent)
    };
    let ppp = ui.ctx().pixels_per_point();
    let px = icon_px(PEN, ppp);
    let side = ICON as f32 * px;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
    paint_icon(ui.painter(), icon, color, rect.min, px, ppp);
    ui.label(RichText::new(word).ty(Type::Small).color(color))
        .on_hover_text(format!(
            "In writing, from {}: “{}”",
            note.minister, note.text
        ));
}
