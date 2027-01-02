//! Under oath (#727): the inquiry's hearing, before the evening's paper. The
//! Justice Minister says what they think it has, then the chair asks three
//! questions about one decision of yours, each followed by what the chair
//! made of the answer, or by the evidence that it wasn't so. Two turns later
//! its report has a front page of its own. The rules are in `sim::inquiry`;
//! the caller gives the answer.

use super::frame::tail;
use super::hearing_scene::{Mood, hearing_room};
use super::question_time::{
    FACE, answers, effects, foot, pick, pick_hint, running, say, slip, topic,
};
use super::{DILEMMA_WIDTH, View, advisor_name, when};
use crate::keys::Keys;
use crate::lang;
use crate::pad::{Prompt, prompt};
use crate::portraits::Portraits;
use crate::style::{Type, TypeExt, large_text, palette, section_text};
use eframe::egui::{self, Align, Layout, RichText, pos2, vec2};
use sim::game::{Consequence, LogEntry};
use sim::{Evidence, Finding, Game, Hearing, Proof, Reply, Testified, Topic};

/// The Justice Minister's face at the door.
const COUNSEL: f32 = 96.0;
/// The narrowest card that keeps the room in large text on a short window.
const SCENE_FROM: f32 = 800.0;
/// How far their bubble's tail hangs.
const TAIL: f32 = 14.0;

/// The last answer while the chair's reaction is on show.
fn landing_id() -> egui::Id {
    egui::Id::unique("hearing-landing")
}

/// An automated run stays away from this turn's hearing.
fn closed_id(game: &Game) -> egui::Id {
    egui::Id::unique(("hearing-closed", game.state.turn))
}

/// You have gone in.
fn entered_id(game: &Game) -> egui::Id {
    egui::Id::unique(("hearing-entered", game.state.turn))
}

fn picked_id(game: &Game, number: u32) -> egui::Id {
    egui::Id::unique(("hearing-picked", game.state.turn, number))
}

fn landing(ctx: &egui::Context, game: &Game) -> Option<Testified> {
    let (turn, t) = crate::memory::game(ctx)
        .get::<Option<(u32, Testified)>>(landing_id())
        .flatten()?;
    (turn == game.state.turn).then_some(t)
}

/// Whether the inquiry is sitting, or its last reaction is still on show.
pub(crate) fn hearing_open(ctx: &egui::Context, game: &Game) -> bool {
    let closed = crate::memory::game(ctx).get(closed_id(game)) == Some(true);
    !closed && (landing(ctx, game).is_some() || game.hearing().is_some())
}

/// Stay away this turn (automated runs, which only show it with
/// `--inquiry`).
pub(crate) fn close_hearing(ctx: &egui::Context, game: &Game) {
    crate::memory::game(ctx).set(closed_id(game), true);
}

/// Go straight in, past the Justice Minister.
pub(crate) fn enter_hearing(ctx: &egui::Context, game: &Game) {
    crate::memory::game(ctx).set(entered_id(game), true);
}

/// You answered: show what the chair makes of it.
pub(crate) fn testified(ctx: &egui::Context, game: &Game, t: Testified) {
    crate::memory::game(ctx).set(landing_id(), Some((game.state.turn, t)));
}

/// Start with answer `n` (from 0) picked, for screenshots.
pub(crate) fn pick_reply(ctx: &egui::Context, game: &Game, n: usize) {
    if let Some(h) = game.hearing() {
        crate::memory::game(ctx).set(picked_id(game, h.number), Some(n));
    }
}

/// The hearing on the desk. Returns the answer you give.
pub(crate) fn hearing_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
) -> Option<Reply> {
    let landed = landing(ui.ctx(), game);
    let waiting = game.hearing();
    let mut reply = None;
    let margin = if view.compact { 16.0 } else { 28.0 };
    super::card_sized(ui, DILEMMA_WIDTH, margin, |ui| {
        let entered = crate::memory::game(ui.ctx()).get(entered_id(game)) == Some(true);
        let door = (waiting.as_ref()).filter(|h| h.number == 1 && landed.is_none() && !entered);
        // The landing belongs to the question before the one waiting now.
        let given = (game.state.inquiry.as_ref()).map_or(0, |i| i.given.len());
        let number = given + usize::from(landed.is_none());
        ui.horizontal(|ui| {
            let title = &game.content.world.inquiry.title;
            ui.label(
                RichText::new(title)
                    .ty(Type::Heading)
                    .color(palette().accent),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = match door {
                    Some(_) => lang::t("hearing.before").to_string(),
                    None => lang::fill(
                        "questions.count",
                        &[("n", &number), ("of", &Topic::ALL.len())],
                    ),
                };
                ui.label(RichText::new(text).ty(Type::Small).color(palette().muted));
            });
        });
        ui.add_space(4.0);
        let mood = match &landed {
            None => Mood::Asking,
            Some(t) if t.given.proved.is_some() => Mood::Proving,
            Some(t) => match t.given.reply {
                Reply::Truth => Mood::Writing,
                Reply::HalfTruth => Mood::Doubting,
                Reply::DontRecall => Mood::Surprised,
            },
        };
        // Large text in the narrow card beside an open chronicle needs the
        // room's height for the answers.
        let crowded = view.compact && large_text() && ui.available_width() < SCENE_FROM;
        if !crowded {
            hearing_room(ui, mood, if view.compact { 96.0 } else { 150.0 });
        }
        ui.add_space(if view.compact { 6.0 } else { 12.0 });
        match (landed, door, &waiting) {
            (Some(t), ..) => landed_page(ui, game, portraits, view, keys, &t),
            (None, Some(h), _) => door_page(ui, game, portraits, view, keys, h),
            (None, None, Some(h)) => reply = asked_page(ui, game, view, keys, h),
            (None, None, None) => {}
        }
    });
    reply
}

/// The decision it is about and when you took it, and nothing more: what
/// you said and were told is yours to remember.
fn about(ui: &mut egui::Ui, game: &Game, h: &Hearing) {
    let date = when(game, h.origin.turn);
    ui.horizontal(|ui| {
        ui.label(section_text(lang::t("hearing.decision")));
        let text = lang::fill(
            "hearing.about",
            &[("title", &h.origin.title), ("date", &date)],
        );
        ui.label(RichText::new(text).ty(Type::Body));
    });
}

/// Outside the room: what it is about, and what the Justice Minister thinks
/// they have on you.
fn door_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
    h: &Hearing,
) {
    ui.label(RichText::new(say(game, &h.intro)).ty(running()));
    ui.add_space(4.0);
    about(ui, game, h);
    if let Some((name, says)) = &h.counsel {
        ui.add_space(if view.compact { 8.0 } else { 16.0 });
        let bubble = ui.vertical(|ui| {
            slip(ui, |ui| {
                let ty = if large_text() { Type::Body } else { Type::Lead };
                let says = format!("“{}”", say(game, says));
                ui.label(RichText::new(says).ty(ty).color(palette().ink));
            });
        });
        let under = bubble.response.rect.left_bottom();
        ui.add_space(TAIL);
        let seat = game.content.world.inquiry.counsel.minister.as_str();
        let (_, role) = advisor_name(game, seat);
        ui.horizontal(|ui| {
            let face = portraits.show(ui, &game.portrait_id(seat), name, COUNSEL, false);
            let x = face.rect.center().x;
            tail(
                ui.painter(),
                pos2(x, under.y),
                pos2(x, face.rect.top() + 4.0),
                10.0,
                palette().parchment,
                palette().outline,
            );
            let who = lang::fill("hearing.counsel", &[("name", name), ("role", &role)]);
            ui.label(RichText::new(who).ty(Type::Small).color(palette().muted));
        });
    }
    ui.add_space(if view.compact { 10.0 } else { 18.0 });
    let hint = lang::fill(
        "hearing.go_in_keys",
        &[("key", &prompt(ui.ctx(), Prompt::Confirm))],
    );
    if foot(ui, lang::t("hearing.go_in"), &hint, Some("")) || keys.confirm {
        enter_hearing(ui.ctx(), game);
        ui.ctx().request_repaint();
    }
}

/// The chair's question, and three ways to answer.
fn asked_page(
    ui: &mut egui::Ui,
    game: &Game,
    view: View,
    keys: Keys,
    h: &Hearing,
) -> Option<Reply> {
    let ctx = ui.ctx().clone();
    let cfg = &game.content.world.inquiry;
    let id = picked_id(game, h.number);
    let picked: Option<usize> = crate::memory::game(&ctx).get(id).flatten();
    let mut picked = pick(&ctx, view, keys, Reply::ALL.len(), picked);
    about(ui, game, h);
    ui.add_space(if view.compact { 6.0 } else { 12.0 });
    slip(ui, |ui| {
        topic(ui, lang::t("hearing.chair"));
        let ty = if large_text() { Type::Body } else { Type::Lead };
        let text = format!("“{}”", say(game, &h.text));
        ui.label(RichText::new(text).ty(ty).color(palette().ink));
    });
    ui.add_space(8.0);
    let words: Vec<[String; 3]> = (Reply::ALL.into_iter().zip(&h.replies))
        .map(|(r, said)| {
            let def = cfg.reply(r);
            [def.name.clone(), say(game, said), def.hint.clone()]
        })
        .collect();
    picked = answers(ui, ("hearing", h.number), &words, picked);
    ui.add_space(if view.compact { 10.0 } else { 18.0 });
    let off = lang::t("questions.pick_first");
    let give = foot(
        ui,
        lang::t("questions.answer"),
        &pick_hint(&ctx, words.len()),
        picked.is_some().then_some(off),
    );
    crate::memory::game(&ctx).set(id, picked);
    picked
        .filter(|_| give || keys.confirm)
        .map(|n| Reply::ALL[n])
}

/// What the chair made of your answer, and the evidence if it wasn't so.
fn landed_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
    t: &Testified,
) {
    slip(ui, |ui| {
        if let Some(said) = game.testimony(&t.given) {
            topic(ui, lang::t("hearing.you"));
            ui.label(RichText::new(format!("“{}”", say(game, &said))).ty(running()));
            ui.add_space(4.0);
        }
        topic(ui, lang::t("hearing.chair"));
        ui.label(RichText::new(say(game, &t.chair)).ty(running()));
        effects(ui, game, view.hidden_stats, &t.consequences);
        if t.revealed {
            let told = RichText::new(lang::t("hearing.revealed")).ty(Type::Small);
            ui.label(told.color(palette().ink_bad));
        }
    });
    if let Some(e) = game.evidence_shown(&t.given) {
        ui.add_space(8.0);
        evidence(ui, game, portraits, &e);
    }
    ui.add_space(if view.compact { 10.0 } else { 18.0 });
    let label = match game.hearing() {
        Some(_) => lang::t("hearing.next"),
        None => lang::t("hearing.done"),
    };
    let hint = lang::fill(
        "questions.go_on",
        &[("key", &prompt(ui.ctx(), Prompt::Confirm))],
    );
    if foot(ui, label, &hint, Some("")) || keys.confirm {
        crate::memory::game(ui.ctx()).set(landing_id(), None::<(u32, Testified)>);
        ui.ctx().request_repaint();
    }
}

/// The signed note, the statement of a minister who left, the line the
/// papers printed or the clerk's page, on a slip of its own.
fn evidence(ui: &mut egui::Ui, game: &Game, portraits: &mut Portraits, e: &Evidence) {
    let name = e.minister.as_ref().map_or("", |(name, _)| name.as_str());
    let what = match e.proof {
        Proof::Note => lang::fill("hearing.evidence.note", &[("name", &name)]),
        Proof::Witness => lang::fill("hearing.evidence.witness", &[("name", &name)]),
        Proof::Out => lang::t("hearing.evidence.out").to_string(),
        Proof::Record => lang::t("hearing.evidence.record").to_string(),
    };
    slip(ui, |ui| {
        ui.label(
            RichText::new(lang::t("hearing.evidence.title").to_uppercase())
                .ty(Type::Label)
                .color(palette().stamp),
        );
        let words = |ui: &mut egui::Ui| {
            topic(ui, &what);
            let text = if e.text.is_empty() {
                RichText::new(lang::t("hearing.evidence.record_text"))
            } else {
                RichText::new(format!("“{}”", say(game, &e.text))).italics()
            };
            ui.label(text.ty(running()));
        };
        match &e.minister {
            Some((name, face)) => {
                ui.horizontal(|ui| {
                    portraits.show(ui, face, name, FACE, false);
                    ui.vertical(words);
                });
            }
            None => words(ui),
        }
    });
}

/// The report's front page in the Courier: the finding, the three answers
/// you gave, and how the country took it.
pub(super) fn inquiry_page(
    ui: &mut egui::Ui,
    game: &Game,
    finding: Finding,
    e: &LogEntry,
    hidden: bool,
) {
    // The picture goes when the words need its room.
    let bare = super::report::runs_off(ui, "inquiry-measure", |ui| {
        story(ui, game, finding, e, hidden, true);
    });
    ui.scope(|ui| story(ui, game, finding, e, hidden, !bare));
}

fn story(
    ui: &mut egui::Ui,
    game: &Game,
    finding: Finding,
    e: &LogEntry,
    hidden: bool,
    picture: bool,
) {
    let tight = super::report::tight(ui);
    let cfg = &game.content.world.inquiry;
    let (head, ink) = match finding {
        Finding::Candid => (lang::t("hearing.report.candid"), palette().ink_good),
        Finding::Evasive => (lang::t("hearing.report.evasive"), palette().ink),
        Finding::Misled => (lang::t("hearing.report.misled"), palette().ink_bad),
    };
    super::report::kicker(ui, lang::t("hearing.report.kicker"), palette().stamp);
    ui.label(RichText::new(head).ty(Type::Heading).strong().color(ink));
    ui.add_space(4.0);
    if picture {
        let mood = match finding {
            Finding::Candid => Mood::Asking,
            Finding::Evasive => Mood::Doubting,
            Finding::Misled => Mood::Proving,
        };
        hearing_room(ui, mood, 96.0);
        ui.add_space(4.0);
    }
    let lead = match (tight, large_text()) {
        (true, true) => Type::Small,
        (false, true) => Type::Body,
        (_, false) => Type::Lead,
    };
    ui.label(RichText::new(&e.text).ty(lead));
    ui.add_space(if tight { 2.0 } else { 8.0 });
    super::report::kicker(ui, lang::t("hearing.report.answers"), palette().ink);
    let given = (game.state.inquiry.as_ref()).map_or(&[][..], |run| &run.given);
    let size = if large_text() {
        Type::Small
    } else {
        Type::Body
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
        for t in Topic::ALL {
            let asked = match t {
                Topic::Told => lang::t("hearing.report.topic.told"),
                Topic::Knew => lang::t("hearing.report.topic.knew"),
                Topic::Why => lang::t("hearing.report.topic.why"),
            };
            let answer = given.iter().find(|g| g.topic == t);
            let (words, ink) = match answer {
                None => (
                    lang::t("hearing.report.unanswered").to_string(),
                    palette().ink_faded,
                ),
                Some(g) => {
                    let name = &cfg.reply(g.reply).name;
                    match g.proved {
                        Some(_) => (
                            lang::fill("hearing.report.disproved", &[("reply", name)]),
                            palette().ink_bad,
                        ),
                        None => (name.clone(), palette().ink),
                    }
                }
            };
            egui::Sides::new().shrink_left().truncate().show(
                ui,
                |ui| ui.label(RichText::new(asked).ty(size)),
                |ui| ui.label(RichText::new(words).ty(size).strong().color(ink)),
            );
        }
    });
    ui.add_space(if tight { 2.0 } else { 8.0 });
    let why = &cfg.finding(finding).why;
    let moved: Vec<Consequence> = (e.changes.iter())
        .map(|(meter, delta)| Consequence {
            meter: meter.clone(),
            delta: *delta,
            why: why.get(meter).cloned().unwrap_or_default(),
        })
        .collect();
    effects(ui, game, hidden, &moved);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// The first game whose inquiry sits, with every account believed.
    fn game() -> Game {
        let dir = sim::find_content_dir().expect("content");
        let content = sim::Content::load_dir(dir).expect("loads");
        let content = Arc::new(content.with_inquiry(true));
        for seed in 0..400 {
            let mut g = Game::new(Arc::clone(&content), seed);
            for step in 0..40 {
                if g.hearing().is_some() {
                    return g;
                }
                if g.is_over() {
                    break;
                }
                if g.forming_government().is_some() {
                    let deal = g.default_government();
                    g.form_government(deal).expect("a default deal");
                    continue;
                }
                // The inquiry never sits on an evening the chamber does.
                while g.answer(sim::Tone::Deflect).is_ok() {}
                if let Some(a) = g.accounts().first().map(|a| a.advisor.clone()) {
                    let _ = g.back(Some(&a));
                }
                let opts = g.available_options();
                g.choose(opts[step % opts.len()].0).expect("on offer");
            }
        }
        panic!("no inquiry in 400 games");
    }

    fn draw(ctx: &egui::Context, g: &Game, keys: Keys) -> Option<Reply> {
        let mut portraits = Portraits::new(None);
        let mut reply = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            reply = hearing_card(ui, g, &mut portraits, View::default(), keys);
        });
        out.textures_delta.clear();
        reply
    }

    #[test]
    fn the_door_then_three_questions_and_then_the_desk() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let mut g = game();
        let none = Keys::default();
        let confirm = Keys {
            confirm: true,
            ..none
        };
        let second = Keys {
            number: Some(2),
            ..none
        };
        // The Justice Minister first; no answer can be given there.
        assert_eq!(draw(&ctx, &g, second), None);
        assert_eq!(draw(&ctx, &g, confirm), None);
        for _ in 0..3 {
            assert!(hearing_open(&ctx, &g));
            // Enter does nothing until an answer is picked.
            assert_eq!(draw(&ctx, &g, confirm), None);
            assert_eq!(draw(&ctx, &g, second), None);
            assert_eq!(draw(&ctx, &g, confirm), Some(Reply::HalfTruth));
            let t = g.testify(Reply::HalfTruth).unwrap();
            assert!(g.testimony(&t.given).is_some_and(|s| !s.is_empty()));
            testified(&ctx, &g, t);
            // The chair's reaction stays up until you go on.
            assert_eq!(draw(&ctx, &g, none), None);
            assert!(landing(&ctx, &g).is_some());
            assert_eq!(draw(&ctx, &g, confirm), None);
            assert!(landing(&ctx, &g).is_none());
        }
        assert!(!hearing_open(&ctx, &g));
    }

    #[test]
    fn an_automated_run_stays_away() {
        let ctx = egui::Context::default();
        let g = game();
        assert!(hearing_open(&ctx, &g));
        close_hearing(&ctx, &g);
        assert!(!hearing_open(&ctx, &g));
        crate::memory::new_game(&ctx);
        assert!(hearing_open(&ctx, &g));
    }
}
