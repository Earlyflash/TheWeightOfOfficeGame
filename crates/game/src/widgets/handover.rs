//! The handover file (#446): the outgoing Cabinet Secretary's notes on the
//! ministers you start with. It comes out of the first red box, before the
//! first dilemma, and can be read again from the Ministries window; the
//! game-over card says which notes were right. Presentation only.

use super::frame::{Kind, Pixel};
use super::icons::{self, Icon};
use crate::lang;
use crate::portraits::Portraits;
use crate::style::{LineSpacing, Type, TypeExt, line_spacing, palette};
use eframe::egui::{self, RichText, vec2};
use sim::{DossierNote, Game};

/// Widest the file gets.
const WIDTH: f32 = 940.0;
/// The paper's margin, and the gap between its two columns.
const MARGIN: f32 = 18.0;
const GAP: f32 = 24.0;
/// Room for a portrait beside its note, and in the packed layout.
const FACE: f32 = 64.0;
const FACE_TIGHT: f32 = 48.0;
/// Rooms shorter than this many points use the packed layout.
const SHORT_BELOW: f32 = 760.0;

/// Where the player is with the file at the start of a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Handover {
    /// Still in the box.
    Unread,
    /// On the desk since an earlier frame, so Enter puts it away (and the
    /// key that skipped the red box doesn't).
    Open,
    /// Put away, or an automated run that never shows it.
    #[default]
    Read,
}

impl Handover {
    /// Whether the file is (or is about to be) on the desk instead of the
    /// first dilemma.
    pub(crate) fn due(self, game: &Game) -> bool {
        self != Handover::Read
            && game.state.turn == 0
            && game.state.history.is_empty()
            && game.content.world.dossier.is_some()
    }
}

fn request_id() -> egui::Id {
    egui::Id::unique("handover-requested")
}

/// Asks for the file's window (the button in the Ministries window).
pub(crate) fn request_handover(ctx: &egui::Context) {
    crate::memory::game(ctx).set(request_id(), true);
}

/// Whether the file was asked for since the last call.
pub(crate) fn take_handover_request(ctx: &egui::Context) -> bool {
    crate::memory::game(ctx)
        .take::<bool>(request_id())
        .unwrap_or(false)
}

/// The file on the desk in the first quarter. Moves `state` on; Enter
/// (`confirm`) or the button puts it away.
pub(crate) fn handover_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    confirm: bool,
    state: &mut Handover,
) {
    let mut done = confirm && *state == Handover::Open;
    *state = Handover::Open;
    ui.vertical_centered(|ui| {
        handover_file(ui, game, portraits, Some(lang::t("handover.title")), |ui| {
            let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
            let label = lang::fill("handover.go_on", &[("key", &enter)]);
            done |= super::big_button(ui, &label).clicked();
        });
    });
    if done {
        *state = Handover::Read;
    }
}

/// The file itself, under `title` and with `foot` below the notes.
pub(crate) fn handover_file(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    title: Option<&str>,
    foot: impl FnOnce(&mut egui::Ui),
) {
    let Some(cfg) = &game.content.world.dossier else {
        return;
    };
    let intro = game.handover_intro().trim();
    let tight = tight(ui);
    // The widest text in a short window needs every point.
    let widest =
        line_spacing() == LineSpacing::Wide && ui.ctx().content_rect().height() < SHORT_BELOW;
    let margin = match tight {
        true if widest => 7.0,
        true => 12.0,
        false => MARGIN,
    };
    let width = ui.available_width().min(WIDTH) - 2.0 * margin - 12.0;
    let notes = game.dossier();
    Pixel::new(Kind::Paper).margin(margin as i8).show(ui, |ui| {
        ui.set_width(width);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            let plain = ui.visuals().override_text_color;
            ui.visuals_mut().override_text_color = Some(palette().ink);
            if let Some(title) = title {
                ui.label(RichText::new(title).ty(Type::Heading));
                ui.add_space(if tight { 0.0 } else { 4.0 });
            }
            let intro = ui.label(RichText::new(intro).ty(Type::Small));
            ui.label(
                RichText::new(&cfg.signed)
                    .ty(Type::Small)
                    .color(palette().ink_aside),
            );
            if let Some(book) = game.handover_memoirs() {
                // There it only has room on hover, over the introduction.
                if widest {
                    intro.on_hover_text(book);
                } else {
                    ui.add_space(if tight { 0.0 } else { 4.0 });
                    ui.label(RichText::new(book).ty(Type::Small));
                }
            }
            ui.add_space(if tight { 2.0 } else { 12.0 });
            let column = (width - GAP) / 2.0;
            for pair in notes.chunks(2) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for n in pair {
                        ui.allocate_ui_with_layout(
                            vec2(column, 0.0),
                            egui::Layout::left_to_right(egui::Align::Min),
                            |ui| {
                                ui.set_width(column);
                                entry(ui, game, portraits, n, tight);
                            },
                        );
                    }
                });
                ui.add_space(if tight { 0.0 } else { 10.0 });
            }
            ui.visuals_mut().override_text_color = plain;
            foot(ui);
        });
    });
}

/// Short of room: a short window, or the dyslexia-friendly line spacing.
fn tight(ui: &egui::Ui) -> bool {
    ui.ctx().content_rect().height() < SHORT_BELOW || line_spacing() != LineSpacing::Normal
}

/// One minister: their portrait, name and department, and the note.
fn entry(ui: &mut egui::Ui, game: &Game, portraits: &mut Portraits, n: &DossierNote, tight: bool) {
    let here = game.dossier_seat(n).is_some();
    let face = if tight { FACE_TIGHT } else { FACE };
    ui.spacing_mut().item_spacing.x = 10.0;
    portraits.show(ui, &n.advisor, &n.name, face, !here);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&n.name).ty(Type::Label));
            let department = if here {
                n.department.clone()
            } else {
                lang::fill("handover.left_office", &[("department", &n.department)])
            };
            ui.label(
                RichText::new(department)
                    .ty(Type::Caption)
                    .color(palette().ink_aside),
            );
        });
        let ty = if tight { Type::Small } else { Type::Body };
        ui.label(RichText::new(&n.text).ty(ty));
    });
}

/// How many lines a page of the game-over card's "The truth" holds: notes
/// on ministers ([`handover_verdict`]) and shaded figures.
pub(crate) fn truth_page(ui: &egui::Ui) -> (usize, usize) {
    if tight(ui) { (4, 5) } else { (8, 10) }
}

/// Once the game is over: which notes were right, beside what each minister
/// was really like. Shows page `page`, counted from 0.
pub(crate) fn handover_verdict(ui: &mut egui::Ui, game: &Game, page: usize) {
    let notes = game.dossier();
    let right = notes.iter().filter(|n| n.right).count();
    ui.label(
        RichText::new(lang::fill(
            "handover.verdict",
            &[("right", &right), ("of", &notes.len())],
        ))
        .ty(Type::Small)
        .color(palette().muted),
    );
    ui.add_space(4.0);
    let (each, _) = truth_page(ui);
    for n in notes.iter().skip(page * each).take(each) {
        let mark = if n.right {
            (Icon::Tick, palette().good)
        } else {
            (Icon::Cross, palette().bad)
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            icons::icon_label(ui, mark, RichText::new(&n.text), Type::Small);
            ui.label(
                RichText::new(lang::fill(
                    "handover.truth",
                    &[
                        ("name", &n.name),
                        ("band", &n.band.label().to_lowercase()),
                        ("honesty", &n.honesty),
                        ("agenda", &n.agenda.label()),
                    ],
                ))
                .ty(Type::Caption)
                .color(palette().muted),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Arc;

    #[test]
    fn the_file_is_due_until_read_and_only_on_the_first_turn() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let content = Arc::new(sim::Content::load_dir(dir).unwrap());
        let mut game = Game::new(content, 3);
        assert!(Handover::Unread.due(&game) && Handover::Open.due(&game));
        assert!(!Handover::Read.due(&game));
        game.choose(0).unwrap();
        assert!(!Handover::Unread.due(&game));
    }
}
