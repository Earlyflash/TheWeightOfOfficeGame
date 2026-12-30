//! The great projects (#578): the sheet that lays them before you on the
//! third paper of a career, where you put your name to one or to none, and
//! the project's strip on every budget after that (see `super::budget`).
//! The rules are in `sim::projects`. Presentation only: the caller makes the
//! moves these return.

use super::budget::{effect_lines, projection, reasons};
use super::frame::{EDGE, Kind, Pixel};
use super::{View, advisor_name, changes_row_in};
use crate::keys::{self, Keys};
use crate::pad::{Prompt, prompt};
use crate::portraits::Portraits;
use crate::style::{Type, TypeExt, large_text, palette};
use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind, vec2};
use sim::content::{Advice, Effects, Stance};
use sim::{Game, MeterDef, ProjectDef, ProjectMove};

/// Widest the sheet gets, normally and packed, its list, and the gap
/// between the two.
const WIDTH: f32 = 900.0;
const WIDTH_PACKED: f32 = 1040.0;
const LIST: f32 = 270.0;
const GAP: f32 = 24.0;
/// Inside a row of the list.
const PAD: f32 = 8.0;
/// A minister's portrait beside their advice.
const FACE: f32 = 56.0;
/// Meters side by side in "when it is done".
const ACROSS: usize = 3;
/// A stage on the budget strip.
const PIP: egui::Vec2 = vec2(14.0, 12.0);

fn picked_id() -> egui::Id {
    egui::Id::unique("project-picked")
}

fn closed_id() -> egui::Id {
    egui::Id::unique("project-closed")
}

/// Whether the projects lie on the desk, ahead of the paper.
pub(crate) fn projects_open(ctx: &egui::Context, game: &Game) -> bool {
    game.project_due() && crate::memory::game(ctx).get(closed_id()) != Some(true)
}

/// Leave them unanswered and go on (automated runs, which only show the
/// sheet with `--projects`).
pub(crate) fn close_projects(ctx: &egui::Context) {
    crate::memory::game(ctx).set(closed_id(), true);
}

/// Start with project `n` (from 0) picked, for `--projects N`.
pub(crate) fn pick_project(ctx: &egui::Context, n: usize) {
    crate::memory::game(ctx).set(picked_id(), Some(n));
}

/// The projects this career is long enough for.
fn offered(game: &Game) -> Vec<&ProjectDef> {
    let start = |p: &ProjectDef| ProjectMove::Start {
        project: p.id.clone(),
    };
    let all = game.content.projects().iter();
    all.filter(|p| game.can_move_project(&start(p)).is_ok())
        .collect()
}

/// The sheet with every project on offer. Returns the answer once it is
/// given: the one you start, or none.
pub(crate) fn project_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
) -> Option<ProjectMove> {
    let ctx = ui.ctx().clone();
    let defs = offered(game);
    let all: Vec<usize> = (0..defs.len()).collect();
    let mut picked: Option<usize> = crate::memory::game(&ctx).get(picked_id()).flatten();
    if !view.paused {
        picked = keys::select(&all, picked, keys);
    }
    let packed = large_text();
    let widest = if packed { WIDTH_PACKED } else { WIDTH };
    let margin = if view.compact || packed { 12.0 } else { 20.0 };
    let mut start = keys.confirm;
    let mut none = false;
    ui.vertical_centered(|ui| {
        let width = ui.available_width().min(widest) - 2.0 * (margin + EDGE) - 8.0;
        Pixel::new(Kind::Paper).margin(margin as i8).show(ui, |ui| {
            ui.set_width(width);
            ui.visuals_mut().override_text_color = Some(palette().ink);
            ui.spacing_mut().item_spacing.y = if view.compact || packed { 3.0 } else { 6.0 };
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new("One great project").ty(Type::Heading));
                ui.label(
                    RichText::new(
                        "You may put your name to one of these, now or never. It has to be paid \
                         for every year, and none is finished inside one term.",
                    )
                    .ty(Type::Small),
                );
                ui.add_space(if packed { 2.0 } else { 8.0 });
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    ui.vertical(|ui| {
                        ui.set_width(LIST);
                        for (n, p) in defs.iter().enumerate() {
                            if row(ui, n, p, picked == Some(n)) {
                                picked = Some(n);
                            }
                        }
                        ui.add_space(6.0);
                        let ink = ui.visuals_mut().override_text_color.take();
                        let size = vec2(LIST, 30.0);
                        let enter = prompt(&ctx, Prompt::Confirm);
                        let label = format!("Start it ({enter})");
                        let button = crate::style::button(label).min_size(size);
                        start |= ui
                            .add_enabled(picked.is_some(), button)
                            .on_disabled_hover_text("Pick a project first.")
                            .clicked();
                        none = ui
                            .add(crate::style::button("None of these").min_size(size))
                            .on_hover_text("They won't be offered again.")
                            .clicked();
                        ui.visuals_mut().override_text_color = ink;
                    });
                    ui.vertical(|ui| {
                        let width = width - LIST - GAP;
                        ui.set_width(width);
                        match picked.and_then(|n| defs.get(n)) {
                            Some(p) => file(ui, game, portraits, p, width, view.hidden_stats),
                            None => {
                                ui.label(
                                    RichText::new("Pick one to read its file.")
                                        .ty(Type::Body)
                                        .color(palette().ink_aside),
                                );
                            }
                        }
                    });
                });
            });
        });
    });
    crate::memory::game(&ctx).set(picked_id(), picked);
    if none {
        return Some(ProjectMove::Decline);
    }
    picked
        .filter(|_| start)
        .and_then(|n| defs.get(n))
        .map(|p| ProjectMove::Start {
            project: p.id.clone(),
        })
}

/// One project in the list. Whether it was clicked.
fn row(ui: &mut egui::Ui, n: usize, p: &ProjectDef, on: bool) -> bool {
    let edge = if on {
        palette().ink
    } else {
        palette().manila_dark
    };
    let frame = egui::Frame::NONE
        .fill(if on {
            palette().parchment
        } else {
            egui::Color32::TRANSPARENT
        })
        .stroke(Stroke::new(EDGE, edge))
        .inner_margin(PAD - EDGE)
        .show(ui, |ui| {
            ui.set_width(LIST - 2.0 * PAD);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(format!("{}. {}", n + 1, p.name)).ty(Type::Label));
            ui.label(
                RichText::new(format!("{} years of work", p.stage.len()))
                    .ty(Type::Caption)
                    .color(palette().ink_aside),
            );
        })
        .response;
    let resp = ui
        .interact(frame.rect, frame.id.with("click"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() && !on {
        let ink = palette().ink.gamma_multiply(0.6);
        ui.painter()
            .rect_stroke(frame.rect, 0.0, Stroke::new(EDGE, ink), StrokeKind::Inside);
    }
    resp.clicked()
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text)
            .ty(Type::Label)
            .color(palette().ink_aside),
    );
}

/// Everything about one project: its bill, what it builds, what that comes
/// to, and a minister on each side of it.
fn file(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    p: &ProjectDef,
    width: f32,
    hidden: bool,
) {
    let running = if large_text() {
        Type::Small
    } else {
        Type::Body
    };
    ui.label(RichText::new(&p.description).ty(running));
    heading(ui, "EACH YEAR OF WORK");
    reasons(ui, &effect_lines(game, &p.cost, &p.why), Type::Small);
    heading(ui, "WHAT IT BUILDS");
    let stages: Vec<&str> = p.stage.iter().map(|s| s.name.as_str()).collect();
    ui.label(RichText::new(stages.join(" · ")).ty(Type::Small));
    heading(ui, "WHEN IT IS DONE, BILLS PAID");
    let all = p.in_all();
    let moved: Vec<&MeterDef> = game
        .content
        .meters()
        .filter(|m| all.contains_key(&m.id))
        .collect();
    let line = Type::Small
        .line_height()
        .unwrap_or(Type::Small.size() * 1.4);
    for meters in moved.chunks(ACROSS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for m in meters {
                let cell = vec2(width / ACROSS as f32, line);
                let across = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(cell, across, |ui| {
                    ui.set_width(cell.x);
                    ui.label(RichText::new(&m.name).ty(Type::Small));
                    ui.add_space(6.0);
                    projection(ui, m, all[&m.id], hidden, Type::Small);
                });
            }
        });
    }
    heading(ui, "FOR AND AGAINST");
    for a in &p.advice {
        advice(ui, game, portraits, a);
    }
}

fn advice(ui: &mut egui::Ui, game: &Game, portraits: &mut Portraits, a: &Advice) {
    let (name, role) = advisor_name(game, &a.advisor);
    let (side, ink) = match a.stance {
        Stance::For => ("for", palette().ink_good),
        Stance::Against => ("against", palette().ink_bad),
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if !large_text() {
            portraits.show(ui, &game.portrait_id(&a.advisor), name, FACE, false);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new(format!("{name}, {role}, {side}"))
                    .ty(Type::Small)
                    .strong()
                    .color(ink),
            );
            ui.label(RichText::new(format!("“{}”", a.text)).ty(Type::Small));
        });
    });
}

/// What this year's budget can do about the project under way, in the order
/// the buttons stand. The first (`None`) leaves it as it is.
pub(super) fn choices(game: &Game) -> Vec<Option<ProjectMove>> {
    if game.project().is_none() {
        return Vec::new();
    }
    let moves = [
        ProjectMove::Pause,
        ProjectMove::Resume,
        ProjectMove::Protect,
        ProjectMove::Cancel,
    ];
    let open = moves
        .into_iter()
        .filter(|m| game.can_move_project(m).is_ok());
    std::iter::once(None).chain(open.map(Some)).collect()
}

/// The project's strip on the budget sheet: how far it has got, and a
/// button for each choice. `at` is the choice made so far; returns the one
/// clicked.
pub(super) fn strip(
    ui: &mut egui::Ui,
    game: &Game,
    at: &Option<ProjectMove>,
    lit: bool,
    width: f32,
    hidden: bool,
) -> Option<Option<ProjectMove>> {
    let (def, run) = game.project()?;
    let mut clicked = None;
    let edge = if lit {
        palette().ink
    } else {
        palette().manila_dark
    };
    egui::Frame::NONE
        .stroke(Stroke::new(EDGE, edge))
        .inner_margin(PAD - EDGE)
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * PAD);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(&def.name).ty(Type::Label))
                    .on_hover_text(&def.description);
                pips(ui, run.built, def.stage.len());
                if let Some(next) = def.stage.get(run.built) {
                    let next = if run.paused && *at != Some(ProjectMove::Resume) {
                        format!("Paused before: {}", next.name)
                    } else {
                        format!("This year: {}", next.name)
                    };
                    ui.label(RichText::new(next).ty(Type::Small))
                        .on_hover_text("Built when the year ends, if it is paid for.");
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let ink = ui.visuals().override_text_color;
                ui.visuals_mut().override_text_color = None;
                for mv in choices(game) {
                    let label = match &mv {
                        None if run.paused => "Leave paused".to_string(),
                        None => "Pay".to_string(),
                        Some(ProjectMove::Pause) => "Pause".to_string(),
                        Some(ProjectMove::Resume) => "Start again".to_string(),
                        Some(ProjectMove::Protect) => "Protect".to_string(),
                        _ => "Cancel".to_string(),
                    };
                    let mut button = crate::style::button(label);
                    if mv == *at {
                        button = button
                            .fill(palette().selected)
                            .stroke(Stroke::new(1.5, palette().accent));
                    }
                    if ui.add(button).on_hover_text(tip(&mv, def)).clicked() {
                        clicked = Some(mv);
                    }
                }
                ui.visuals_mut().override_text_color = ink;
                // What that choice costs, before any stage is built.
                let fx = year_effects(game, at);
                let inks = (palette().ink_good, palette().ink_bad);
                changes_row_in(ui, &game.content, &fx, hidden, inks);
            });
        });
    clicked
}

/// What the choice `mv` about the project under way does to the meters over
/// the year, before any stage is built. The strip shows it, and "the year
/// ahead" below counts it.
pub(super) fn year_effects(game: &Game, mv: &Option<ProjectMove>) -> Effects {
    let Some((def, run)) = game.project() else {
        return Effects::new();
    };
    let fx = match mv {
        Some(ProjectMove::Cancel) => &def.cancelled.effects,
        Some(ProjectMove::Pause) => &def.paused.effects,
        None if run.paused => &def.paused.effects,
        _ => &def.cost,
    };
    fx.clone()
}

fn tip(mv: &Option<ProjectMove>, def: &ProjectDef) -> String {
    let text = match mv {
        None => "Go on as it is.",
        Some(ProjectMove::Pause) => "No bill and no work until you start it again.",
        Some(ProjectMove::Resume) => "The bill and the work begin again this year.",
        Some(ProjectMove::Protect) => {
            return format!(
                "Spend {} political capital: this year's work is done even if its money is \
                 taken or runs out.",
                def.protect_cost
            );
        }
        _ => "The work stops today, and never starts again.",
    };
    text.to_string()
}

/// A square per stage, filled when it is built.
fn pips(ui: &mut egui::Ui, built: usize, all: usize) {
    let step = PIP.x + 3.0;
    let size = vec2(step * all as f32, PIP.y);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    for n in 0..all {
        let at = rect.min + vec2(n as f32 * step, 0.0);
        let pip = egui::Rect::from_min_size(at, PIP);
        if n < built {
            ui.painter().rect_filled(pip, 0.0, palette().ink_good);
        }
        let edge = Stroke::new(EDGE, palette().ink_aside);
        ui.painter().rect_stroke(pip, 0.0, edge, StrokeKind::Inside);
    }
    resp.on_hover_text(format!("{built} of {all} stages built"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Content;
    use std::sync::Arc;

    /// The shipped game, `turns` decisions in.
    fn game(turns: usize) -> Game {
        let dir = sim::find_content_dir().expect("content dir");
        let content = Content::load_dir(dir).expect("content loads");
        let mut g = Game::new(Arc::new(content.with_projects(true)), 3);
        for _ in 0..turns {
            g.choose(0).unwrap();
        }
        g
    }

    fn draw(ctx: &egui::Context, g: &Game, keys: Keys) -> Option<ProjectMove> {
        let mut portraits = Portraits::new(None);
        let mut answer = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            answer = project_card(ui, g, &mut portraits, View::default(), keys);
        });
        out.textures_delta.clear();
        answer
    }

    #[test]
    fn one_is_picked_and_then_started() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        assert!(!projects_open(&ctx, &game(0)));
        let mut g = game(2);
        assert!(projects_open(&ctx, &g));
        let none = Keys::default();
        let confirm = Keys {
            confirm: true,
            ..none
        };
        let second = Keys {
            number: Some(2),
            ..none
        };
        assert_eq!(draw(&ctx, &g, confirm), None, "nothing is picked yet");
        assert_eq!(draw(&ctx, &g, second), None);
        let start = draw(&ctx, &g, confirm).expect("an answer");
        let project = g.content.projects()[1].id.clone();
        assert_eq!(start, ProjectMove::Start { project });
        g.move_project(start).unwrap();
        assert!(!projects_open(&ctx, &g));
    }

    #[test]
    fn the_budget_offers_what_can_be_done() {
        let mut g = game(2);
        assert!(choices(&g).is_empty());
        let project = g.content.projects()[0].id.clone();
        g.move_project(ProjectMove::Start { project }).unwrap();
        // Started this year: it can't be paused before the next.
        assert!(!choices(&g).contains(&Some(ProjectMove::Pause)));
        while g.month() < 12 {
            g.choose(0).unwrap();
        }
        let open = choices(&g);
        assert_eq!(open[0], None);
        assert!(open.contains(&Some(ProjectMove::Pause)));
        assert!(open.contains(&Some(ProjectMove::Cancel)));
        assert!(!open.contains(&Some(ProjectMove::Resume)));
    }
}
