//! Two papers, one evening (#568): when more than one paper reaches the desk,
//! this card comes before the dilemma. The papers lie side by side, each with
//! the minister who settles it if you don't, and you open one. That is
//! final: there is only time to read one. The rules are in `sim::evenings`.

use super::frame::{EDGE, Kind, Pixel};
use super::{DILEMMA_WIDTH, View, advisor_name};
use crate::keys::{self, Keys};
use crate::lang;
use crate::pad::{Prompt, active, prompt};
use crate::portraits::Portraits;
use crate::style::{Type, TypeExt, large_text, palette};
use eframe::egui::{self, Align, Key, Layout, Modifiers, RichText, Stroke, vec2};
use sim::Game;
use sim::content::Dilemma;

/// The gap between two sheets, and a sheet's margin.
const GAP: f32 = 20.0;
const MARGIN: f32 = 14.0;
/// The event picture and the minister's portrait, at most this wide.
const PICTURE: f32 = 96.0;
const FACE: f32 = 64.0;

/// In large text, sheets narrower than this are cramped.
const NARROW: f32 = 270.0;

/// How much room a sheet has for its words.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Room {
    Full,
    /// Large text: the picture gives its place to the words.
    Packed,
    /// Large text on a narrow sheet: the portrait goes too.
    Cramped,
}

impl Room {
    fn running(self) -> Type {
        match self {
            Room::Full => Type::Body,
            Room::Packed => Type::Small,
            Room::Cramped => Type::Caption,
        }
    }
}

fn picked_id(game: &Game) -> egui::Id {
    egui::Id::unique(("evening-picked", game.state.turn))
}

fn opened_id(game: &Game) -> egui::Id {
    egui::Id::unique(("evening-opened", game.state.turn))
}

/// Whether tonight's papers still wait for you to open one.
pub(crate) fn evening_open(ctx: &egui::Context, game: &Game) -> bool {
    game.papers().len() > 1
        && game.vote().is_none()
        && crate::memory::game(ctx).get(opened_id(game)) != Some(true)
}

/// Go straight to the open paper: you have made your choice.
pub(crate) fn close_evening(ctx: &egui::Context, game: &Game) {
    crate::memory::game(ctx).set(opened_id(game), true);
}

/// Start with sheet `n` (from 0) picked, for `--papers N`.
pub(crate) fn pick_paper(ctx: &egui::Context, game: &Game, n: usize) {
    crate::memory::game(ctx).set(picked_id(game), Some(n));
}

/// The choice between tonight's papers. Returns the id of the one to open.
pub(crate) fn evening_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
) -> Option<String> {
    let ctx = ui.ctx().clone();
    let papers = game.papers();
    let all: Vec<usize> = (0..papers.len()).collect();
    let mut picked: Option<usize> = crate::memory::game(&ctx).get(picked_id(game)).flatten();
    if !view.paused {
        // The sheets lie side by side, so left and right move between them.
        let side = ctx.input_mut(|i| {
            i32::from(i.consume_key(Modifiers::NONE, Key::ArrowRight))
                - i32::from(i.consume_key(Modifiers::NONE, Key::ArrowLeft))
        });
        let step = if side == 0 { keys.step } else { side };
        picked = keys::select(&all, picked, Keys { step, ..keys });
    }
    let mut open = keys.confirm;
    let margin = if view.compact { 16.0 } else { 28.0 };
    super::card_sized(ui, DILEMMA_WIDTH, margin, |ui| {
        let title = match papers.len() {
            2 => lang::t("evening.two"),
            _ => lang::t("evening.three"),
        };
        ui.label(
            RichText::new(title)
                .ty(Type::Heading)
                .color(palette().accent),
        );
        ui.add_space(4.0);
        // Large text gives the pictures' room to the words.
        let narrow = ui.available_width() / (papers.len() as f32) < NARROW;
        let room = match (large_text(), narrow) {
            (false, _) => Room::Full,
            (true, false) => Room::Packed,
            (true, true) => Room::Cramped,
        };
        let running = room.running();
        ui.label(RichText::new(game.content.world.evenings.intro.trim()).ty(running));
        ui.add_space(if view.compact { 8.0 } else { 16.0 });
        // Every sheet is as tall as the wordiest, measured a frame earlier.
        let width = ui.available_width();
        let tall_id = egui::Id::unique(("evening-height", game.state.turn, width as i32));
        let tall: f32 = crate::memory::game(&ctx).get(tall_id).unwrap_or(0.0);
        let mut tallest: f32 = 0.0;
        ui.spacing_mut().item_spacing.x = GAP;
        ui.columns(papers.len(), |cols| {
            for (n, d) in papers.iter().enumerate() {
                let on = picked == Some(n);
                let (used, clicked) = sheet(&mut cols[n], game, portraits, d, n, (on, room), tall);
                tallest = tallest.max(used);
                if clicked {
                    picked = Some(n);
                }
            }
        });
        if (tallest - tall).abs() > 0.5 {
            crate::memory::game(&ctx).set(tall_id, tallest);
            ctx.request_repaint();
        }
        ui.add_space(if view.compact { 10.0 } else { 18.0 });
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = egui::Button::new(
                    RichText::new(lang::t("evening.open"))
                        .ty(Type::Label)
                        .strong(),
                )
                .fill(palette().accent.gamma_multiply(0.35))
                .stroke(Stroke::new(1.5, palette().accent));
                let resp = ui
                    .add_enabled(picked.is_some(), button)
                    .on_disabled_hover_text(lang::t("evening.pick_first"));
                open |= resp.clicked();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let hint = if active(&ctx) {
                        lang::fill("dilemma.keys.pick", &[("key", &prompt(&ctx, Prompt::Move))])
                    } else {
                        lang::fill("dilemma.keys.pick_number", &[("last", &papers.len())])
                    };
                    let hint = lang::fill(
                        "evening.keys",
                        &[("pick", &hint), ("key", &prompt(&ctx, Prompt::Confirm))],
                    );
                    ui.label(
                        RichText::new(hint)
                            .ty(Type::Small)
                            .color(palette().muted.gamma_multiply(0.8)),
                    );
                });
            });
        });
    });
    crate::memory::game(&ctx).set(picked_id(game), picked);
    picked
        .filter(|_| open)
        .and_then(|n| papers.get(n))
        .map(|d| d.id.clone())
}

/// One paper: its picture, title and first line, and who settles it if you
/// leave it. Returns the height its words need, and whether it was clicked.
fn sheet(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    d: &Dilemma,
    n: usize,
    (on, room): (bool, Room),
    tall: f32,
) -> (f32, bool) {
    let (fill, outline) = if on {
        (palette().parchment, palette().stamp)
    } else {
        (palette().parchment.gamma_multiply(0.9), palette().outline)
    };
    let mut used = 0.0;
    let frame = Pixel::new(Kind::Paper)
        .fill(fill)
        .outline(outline)
        .margin((MARGIN - EDGE) as i8)
        .show(ui, |ui| {
            let width = ui.available_width();
            // Columns justify their text; a sheet's words are ragged right.
            let words = |ui: &mut egui::Ui| {
                ui.set_width(width);
                ui.visuals_mut().override_text_color = Some(palette().ink);
                ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
                let top = ui.cursor().top();
                if room == Room::Full {
                    crate::pictures::show(ui, portraits, d, PICTURE);
                }
                ui.label(
                    RichText::new(format!("{}. {}", n + 1, d.title))
                        .ty(Type::Label)
                        .strong()
                        .color(palette().ink),
                );
                ui.label(RichText::new(d.gist()).ty(room.running()));
                ui.add_space(6.0);
                super::report::section_rule(ui);
                if let Some(seat) = game.decides(d) {
                    let (name, role) = advisor_name(game, seat);
                    let hint = RichText::new(game.delegate_hint(d))
                        .ty(Type::Small)
                        .italics();
                    ui.horizontal_top(|ui| {
                        if room != Room::Cramped {
                            portraits.show(ui, &game.portrait_id(seat), name, FACE, false);
                        }
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(lang::t("evening.leave"))
                                    .ty(Type::Caption)
                                    .color(palette().ink_faded),
                            );
                            ui.label(
                                RichText::new(format!("{name}, {role}"))
                                    .ty(Type::Small)
                                    .strong()
                                    .color(palette().ink),
                            );
                            if room == Room::Full {
                                ui.label(hint.clone());
                            }
                        });
                    });
                    if room != Room::Full {
                        ui.label(hint);
                    }
                }
                used = ui.cursor().top() - top;
                ui.add_space((tall - used).max(0.0));
            };
            ui.with_layout(Layout::top_down(Align::Min), words);
        })
        .response;
    let resp = ui
        .interact(frame.rect, frame.id.with("click"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() && !on {
        ui.painter().rect_stroke(
            frame.rect,
            0.0,
            Stroke::new(1.5, palette().ink.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    }
    (used, resp.clicked())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A game whose desk holds papers from `n` ministers.
    fn game(n: usize) -> Game {
        let dir = sim::find_content_dir().expect("content");
        let content = Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let mut desk: Vec<&Dilemma> = Vec::new();
        for d in content.dilemmas.iter().filter(|d| d.delegable()) {
            if desk.len() < n && desk.iter().all(|p| p.advisor != d.advisor) {
                desk.push(d);
            }
        }
        let evening: Vec<String> = desk.iter().map(|d| d.id.clone()).collect();
        let mut g = Game::new(Arc::clone(&content), 1);
        g.state.current = evening.first().cloned();
        g.state.evening = evening;
        g
    }

    /// Draw the card; the paper it opened.
    fn draw(ctx: &egui::Context, g: &Game, keys: Keys) -> Option<String> {
        let mut portraits = Portraits::new(None);
        let mut opened = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            opened = evening_card(ui, g, &mut portraits, View::default(), keys);
        });
        out.textures_delta.clear();
        opened
    }

    #[test]
    fn a_paper_is_picked_and_then_opened() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let g = game(2);
        let none = Keys::default();
        let confirm = Keys {
            confirm: true,
            ..none
        };
        let second = Keys {
            number: Some(2),
            ..none
        };
        assert!(evening_open(&ctx, &g));
        // Enter does nothing until a paper is picked.
        assert_eq!(draw(&ctx, &g, confirm), None);
        assert_eq!(draw(&ctx, &g, second), None);
        let opened = draw(&ctx, &g, confirm);
        assert_eq!(opened.as_ref(), g.state.evening.get(1));
        close_evening(&ctx, &g);
        assert!(!evening_open(&ctx, &g));
        // Another game on the same turn asks again; one paper never does.
        crate::memory::new_game(&ctx);
        assert!(evening_open(&ctx, &g));
        assert!(!evening_open(&ctx, &game(1)));
    }
}
