//! Question time (#208): the opposition's questions, one at a time, before
//! the evening's paper. You pick a tone and see how it landed, whether the
//! question was fair and what it cost, then the next one is asked. The rules
//! are in `sim::questions`; the caller gives the answer.

use super::budget::{arrow, ink};
use super::frame::{EDGE, Kind, Pixel};
use super::{DILEMMA_WIDTH, View, advisor_name, delta_text, icons};
use crate::keys::{self, Keys};
use crate::lang;
use crate::pad::{Prompt, active, prompt};
use crate::portraits::Portraits;
use crate::style::{Type, TypeExt, large_text, palette};
use eframe::egui::{self, Align, Key, Layout, Modifiers, RichText, Stroke, vec2};
use sim::game::Consequence;
use sim::questions::Answered;
use sim::{Game, Tone};

/// Between the three answers, and inside each.
const GAP: f32 = 14.0;
const MARGIN: f32 = 12.0;
pub(super) const FACE: f32 = 64.0;

/// The last answer while its landing is on show, and the turn's sitting put
/// off by an automated run.
fn landing_id() -> egui::Id {
    egui::Id::unique("question-landing")
}

fn closed_id(game: &Game) -> egui::Id {
    egui::Id::unique(("question-time-closed", game.state.turn))
}

fn picked_id(game: &Game) -> egui::Id {
    egui::Id::unique(("question-picked", game.state.turn, game.asked_today().len()))
}

fn landing(ctx: &egui::Context, game: &Game) -> Option<Answered> {
    crate::memory::game(ctx)
        .get::<Option<Answered>>(landing_id())
        .flatten()
        .filter(|a| a.asked.turn == game.state.turn)
}

/// Whether the chamber is sitting, or the last answer is still on show.
pub(crate) fn questions_open(ctx: &egui::Context, game: &Game) -> bool {
    let closed = crate::memory::game(ctx).get(closed_id(game)) == Some(true);
    !closed && (landing(ctx, game).is_some() || game.question().is_some())
}

/// Stay away from the chamber this turn (automated runs, which only show it
/// with `--questions`).
pub(crate) fn close_questions(ctx: &egui::Context, game: &Game) {
    crate::memory::game(ctx).set(closed_id(game), true);
}

/// You answered: show how it landed.
pub(crate) fn question_answered(ctx: &egui::Context, a: Answered) {
    crate::memory::game(ctx).set(landing_id(), Some(a));
}

/// Start with answer `n` (from 0) picked, for screenshots.
pub(crate) fn pick_tone(ctx: &egui::Context, game: &Game, n: usize) {
    crate::memory::game(ctx).set(picked_id(game), Some(n));
}

/// Running text, a size down when large text needs the room.
pub(super) fn running() -> Type {
    if large_text() {
        Type::Small
    } else {
        Type::Body
    }
}

/// Question time on the desk. Returns the tone you answer in.
pub(crate) fn question_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
) -> Option<Tone> {
    let mut tone = None;
    let margin = if view.compact { 16.0 } else { 28.0 };
    let landed = landing(ui.ctx(), game);
    super::card_sized(ui, DILEMMA_WIDTH, margin, |ui| {
        let cfg = &game.content.world.question_time;
        // The landing belongs to the question before the one waiting now.
        let number = game.asked_today().len() + usize::from(landed.is_none());
        ui.horizontal(|ui| {
            let title = RichText::new(&cfg.title).ty(Type::Heading);
            ui.label(title.color(palette().accent));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = lang::fill("questions.count", &[("n", &number), ("of", &cfg.questions)]);
                ui.label(RichText::new(text).ty(Type::Small).color(palette().muted));
            });
        });
        ui.add_space(4.0);
        match landed {
            Some(a) => landed_page(ui, game, portraits, view, keys, &a),
            None => tone = asked_page(ui, game, portraits, view, keys),
        }
    });
    tone
}

/// `text` with the player's leader written in.
pub(super) fn say(game: &Game, text: &str) -> String {
    game.content.leader_text(text.trim(), true)
}

/// A paper slip across the card, for what is said in the chamber.
pub(super) fn slip(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width() - 2.0 * (MARGIN + EDGE);
    Pixel::new(Kind::Paper)
        .fill(palette().parchment)
        .margin((MARGIN - EDGE) as i8)
        .show(ui, |ui| {
            ui.set_width(width);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.visuals_mut().override_text_color = Some(palette().ink);
                ui.spacing_mut().item_spacing.y = 4.0;
                add(ui);
            });
        });
}

pub(super) fn topic(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .ty(Type::Label)
            .strong()
            .color(palette().ink),
    );
}

/// The question, what the minister makes of it, and three ways to answer.
fn asked_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
) -> Option<Tone> {
    let ctx = ui.ctx().clone();
    let cfg = &game.content.world.question_time;
    let q = game.question()?;
    let picked: Option<usize> = crate::memory::game(&ctx).get(picked_id(game)).flatten();
    let mut picked = pick(&ctx, view, keys, Tone::ALL.len(), picked);
    let mut give = keys.confirm;
    let rival = game
        .chief_rival()
        .map_or(lang::t("questions.opposition"), |p| p.name.as_str());
    ui.label(RichText::new(cfg.intro.trim().replace("{rival}", rival)).ty(running()));
    ui.add_space(if view.compact { 8.0 } else { 14.0 });
    slip(ui, |ui| {
        topic(ui, &q.def.topic);
        let text = format!("“{}”", say(game, &q.def.text));
        let ty = if large_text() { Type::Body } else { Type::Lead };
        ui.label(RichText::new(text).ty(ty).color(palette().ink));
    });
    ui.add_space(8.0);
    if !q.note.is_empty() {
        let seat = q.def.minister.as_str();
        let (name, role) = advisor_name(game, seat);
        ui.horizontal(|ui| {
            portraits.show(ui, &game.portrait_id(seat), name, FACE, false);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(lang::fill(
                        "questions.note",
                        &[("name", &name), ("role", &role)],
                    ))
                    .ty(Type::Small)
                    .color(palette().muted),
                );
                ui.label(RichText::new(format!("“{}”", q.note)).ty(running()));
            });
        });
    }
    ui.add_space(8.0);
    let words: Vec<[String; 3]> = (Tone::ALL.into_iter())
        .map(|tone| {
            let def = cfg.tone(tone);
            let said = say(game, q.def.answer(tone));
            [def.name.clone(), said, def.hint.clone()]
        })
        .collect();
    picked = answers(ui, &q.def.id, &words, picked);
    ui.add_space(if view.compact { 10.0 } else { 18.0 });
    let hint = pick_hint(&ctx, words.len());
    let off = lang::t("questions.pick_first");
    give |= foot(
        ui,
        lang::t("questions.answer"),
        &hint,
        picked.is_some().then_some(off),
    );
    crate::memory::game(&ctx).set(picked_id(game), picked);
    picked.filter(|_| give).map(|n| Tone::ALL[n])
}

/// What the keys make of `picked`, out of `n` answers.
pub(super) fn pick(
    ctx: &egui::Context,
    view: View,
    keys: Keys,
    n: usize,
    picked: Option<usize>,
) -> Option<usize> {
    if view.paused {
        return picked;
    }
    // The answers lie side by side, so left and right move between them.
    let side = ctx.input_mut(|i| {
        i32::from(i.consume_key(Modifiers::NONE, Key::ArrowRight))
            - i32::from(i.consume_key(Modifiers::NONE, Key::ArrowLeft))
    });
    let step = if side == 0 { keys.step } else { side };
    let all: Vec<usize> = (0..n).collect();
    keys::select(&all, picked, Keys { step, ..keys })
}

/// The answers side by side, each its name, what you would say and what it
/// risks. Returns the one picked, `picked` unless another was clicked.
pub(super) fn answers(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    words: &[[String; 3]],
    mut picked: Option<usize>,
) -> Option<usize> {
    // Every answer is as tall as the wordiest, measured a frame earlier.
    let width = ui.available_width();
    let tall_id = egui::Id::unique(("question-height", salt, width as i32));
    let tall: f32 = crate::memory::game(ui.ctx()).get(tall_id).unwrap_or(0.0);
    let mut tallest: f32 = 0.0;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.columns(words.len(), |cols| {
            for (n, words) in words.iter().enumerate() {
                let (used, clicked) = answer(&mut cols[n], n, words, picked == Some(n), tall);
                tallest = tallest.max(used);
                if clicked {
                    picked = Some(n);
                }
            }
        });
    });
    if (tallest - tall).abs() > 0.5 {
        crate::memory::game(ui.ctx()).set(tall_id, tallest);
        ui.ctx().request_repaint();
    }
    picked
}

/// Which keys pick one of `n` answers, and which gives it.
pub(super) fn pick_hint(ctx: &egui::Context, n: usize) -> String {
    let pick = if active(ctx) {
        lang::fill("dilemma.keys.pick", &[("key", &prompt(ctx, Prompt::Move))])
    } else {
        lang::fill("dilemma.keys.pick_number", &[("last", &n)])
    };
    lang::fill(
        "questions.keys",
        &[("pick", &pick), ("key", &prompt(ctx, Prompt::Confirm))],
    )
}

/// The card's one button, on the right, with the keys for it on the left.
/// `ready` is `None` while the button is off. Returns true when clicked.
pub(super) fn foot(ui: &mut egui::Ui, label: &str, hint: &str, ready: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = egui::Button::new(RichText::new(label).ty(Type::Label).strong())
                .fill(palette().accent.gamma_multiply(0.35))
                .stroke(Stroke::new(1.5, palette().accent));
            clicked = ui.add_enabled(ready.is_some(), button).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(
                    RichText::new(hint)
                        .ty(Type::Small)
                        .color(palette().muted.gamma_multiply(0.8)),
                );
            });
        });
    });
    clicked
}

/// One way to answer: its name, what you would say and what it risks.
/// Returns the height its words need, and whether it was clicked.
fn answer(
    ui: &mut egui::Ui,
    n: usize,
    [name, words, hint]: &[String; 3],
    on: bool,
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
            // Columns justify their text; an answer's words are ragged right.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                ui.visuals_mut().override_text_color = Some(palette().ink);
                ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
                let top = ui.cursor().top();
                topic(ui, &format!("{}. {name}", n + 1));
                ui.label(RichText::new(format!("“{words}”")).ty(running()));
                ui.add_space(4.0);
                ui.label(RichText::new(hint).ty(Type::Caption).color(palette().ink));
                used = ui.cursor().top() - top;
                ui.add_space((tall - used).max(0.0));
            });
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

/// What an answer moved, and why, on a paper slip.
pub(super) fn effects(ui: &mut egui::Ui, game: &Game, hidden: bool, moved: &[Consequence]) {
    for c in moved {
        let Some(m) = game.content.meter(&c.meter) else {
            continue;
        };
        let name = if hidden {
            m.name.clone()
        } else {
            format!("{} {}", m.name, delta_text(c.delta))
        };
        let text = say(game, &format!("{name}: {}", c.why));
        let mark = (arrow(c.delta), ink(m, c.delta));
        icons::icon_label(ui, mark, RichText::new(text), Type::Small);
    }
}

/// How your answer landed, and the truth of the question.
fn landed_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
    a: &Answered,
) {
    let Some(def) = game.content.question(&a.asked.question) else {
        crate::memory::game(ui.ctx()).set(landing_id(), None::<Answered>);
        return;
    };
    ui.add_space(if view.compact { 4.0 } else { 10.0 });
    slip(ui, |ui| {
        topic(ui, &def.topic);
        let said = format!("“{}”", say(game, def.answer(a.asked.tone)));
        ui.label(RichText::new(said).ty(running()).color(palette().ink));
        ui.add_space(4.0);
        ui.label(RichText::new(say(game, &a.text)).ty(running()));
        ui.add_space(4.0);
        super::report::section_rule(ui);
        let verdict = if a.asked.fair {
            lang::t("questions.fair")
        } else {
            lang::t("questions.unfair")
        };
        topic(ui, verdict);
        let truth = format!("{} {}", a.truth, a.misled);
        ui.label(RichText::new(say(game, &truth)).ty(running()));
        effects(ui, game, view.hidden_stats, &a.consequences);
    });
    if (a.minister, a.cabinet) != (0, 0) {
        ui.add_space(8.0);
        let (name, _) = advisor_name(game, &def.minister);
        ui.horizontal(|ui| {
            portraits.show(ui, &game.portrait_id(&def.minister), name, FACE, false);
            let moved = if a.minister == 0 {
                a.cabinet
            } else {
                a.minister
            };
            let color = if moved < 0 {
                palette().bad
            } else {
                palette().good
            };
            let text = RichText::new(say(game, &a.cabinet_why));
            ui.vertical(|ui| {
                icons::icon_label(ui, (arrow(moved), color), text, running());
            });
        });
    }
    let sketch = game.sketch();
    if let Some(s) = &sketch {
        ui.add_space(8.0);
        slip(ui, |ui| {
            topic(ui, lang::t("questions.papers"));
            ui.label(RichText::new(say(game, s)).ty(running()));
        });
    }
    ui.add_space(if view.compact { 10.0 } else { 18.0 });
    let label = match sketch {
        Some(_) => lang::t("questions.done"),
        None => lang::t("questions.next"),
    };
    let hint = lang::fill(
        "questions.go_on",
        &[("key", &prompt(ui.ctx(), Prompt::Confirm))],
    );
    if foot(ui, label, &hint, Some("")) || keys.confirm {
        crate::memory::game(ui.ctx()).set(landing_id(), None::<Answered>);
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// The first game to reach a question time.
    fn game() -> Game {
        let dir = sim::find_content_dir().expect("content");
        let content = Arc::new(sim::Content::load_dir(dir).expect("loads"));
        for seed in 0..50 {
            let mut g = Game::new(Arc::clone(&content), seed);
            while !g.is_over() && g.forming_government().is_none() && g.state.turn < 9 {
                if g.question().is_some() {
                    return g;
                }
                g.choose(0).expect("option 0 is there");
            }
        }
        panic!("no question time in 50 games");
    }

    fn draw(ctx: &egui::Context, g: &Game, keys: Keys) -> Option<Tone> {
        let mut portraits = Portraits::new(None);
        let mut tone = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            tone = question_card(ui, g, &mut portraits, View::default(), keys);
        });
        out.textures_delta.clear();
        tone
    }

    #[test]
    fn three_questions_each_with_its_landing_and_then_the_desk() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let mut g = game();
        let none = Keys::default();
        let confirm = Keys {
            confirm: true,
            ..none
        };
        let third = Keys {
            number: Some(3),
            ..none
        };
        for _ in 0..3 {
            assert!(questions_open(&ctx, &g));
            // Enter does nothing until an answer is picked.
            assert_eq!(draw(&ctx, &g, confirm), None);
            assert_eq!(draw(&ctx, &g, third), None);
            assert_eq!(draw(&ctx, &g, confirm), Some(Tone::Concede));
            let a = g.answer(Tone::Concede).unwrap();
            question_answered(&ctx, a);
            // How it landed stays up until you go on.
            assert_eq!(draw(&ctx, &g, none), None);
            assert!(landing(&ctx, &g).is_some());
            assert_eq!(draw(&ctx, &g, confirm), None);
            assert!(landing(&ctx, &g).is_none());
        }
        assert!(!questions_open(&ctx, &g));
        // An automated run stays away altogether.
        let g = game();
        assert!(questions_open(&ctx, &g));
        close_questions(&ctx, &g);
        assert!(!questions_open(&ctx, &g));
        crate::memory::new_game(&ctx);
        assert!(questions_open(&ctx, &g));
    }
}
