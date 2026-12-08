//! The game-over card: how your time in office ended.

use crate::style::{ACCENT, palette};
use crate::style::{Type, TypeExt};
use crate::widgets::{big_button, card, changes_row_in, decision_map, run_chart, section, when};
use eframe::egui::{self, RichText};
use sim::{Ending, Game};

/// With `briefed` on, the truth about your ministers' figures comes out.
pub(crate) fn game_over_card(ui: &mut egui::Ui, game: &Game, briefed: bool) -> bool {
    let mut back = false;
    let content = &game.content;
    let cfg = &content.world.game;
    card(ui, |ui| {
        let (title, body) = match &game.state.ending {
            Some(Ending::Retired { terms }) => (
                "You leave office undefeated".to_string(),
                format!(
                    "After {terms} terms you hand over the keys to {}. History will judge — but you got to write the first draft.",
                    cfg.country
                ),
            ),
            Some(Ending::LostElection { term, share }) => {
                let why = game
                    .state
                    .elections
                    .last()
                    .and_then(|el| el.count.as_ref())
                    .map(|c| c.explain(content).join(" "))
                    .unwrap_or_default();
                (
                    "Defeated at the ballot box".to_string(),
                    format!(
                        "At the end of term {term} you won {share:.1}% of the vote, and it was not enough. {why} You concede shortly after midnight."
                    ),
                )
            }
            Some(Ending::CabinetCollapse { .. }) => {
                let names = game.resigned_names();
                (
                    "Your cabinet has abandoned you".to_string(),
                    format!(
                        "{}\n\nResigned: {}.",
                        content.world.cabinet.collapse_text,
                        names.join(", ")
                    ),
                )
            }
            Some(Ending::Collapse { text, .. }) => {
                ("Your government has fallen".to_string(), text.clone())
            }
            None => ("…".into(), String::new()),
        };
        ui.label(RichText::new(title).ty(Type::Title).color(ACCENT));
        ui.add_space(10.0);
        ui.label(RichText::new(body).ty(Type::Body));
        ui.add_space(16.0);
        ui.label(
            RichText::new(format!(
                "Months served: {} · Remembered as: {}",
                game.month(),
                game.lean_label()
            ))
            .color(palette().muted),
        );
        for el in &game.state.elections {
            ui.label(
                RichText::new(format!(
                    "Election {}: {:.1}% {}",
                    el.term,
                    el.share,
                    if el.won { "✔" } else { "✘" }
                ))
                .color(palette().muted),
            );
        }
        if briefed {
            let told = game.briefing_reveal();
            if !told.is_empty() {
                ui.add_space(14.0);
                section(ui, "WHAT YOU WERE TOLD");
                for line in told {
                    ui.label(RichText::new(line).ty(Type::Body));
                }
            }
        }
        history_books(ui, game);
        if game.state.trend.len() > 1 {
            ui.add_space(14.0);
            section(ui, "YOUR TIME IN OFFICE");
            run_chart(ui, game);
        }
        ui.add_space(14.0);
        let id = ui.scope_id().with("over_tab");
        let mut map = ui
            .data(|d| d.get_temp::<bool>(id))
            .unwrap_or(crate::screenshot::map_first());
        ui.horizontal(|ui| {
            if ui.selectable_label(!map, "Your legacy").clicked() {
                map = false;
            }
            if ui.selectable_label(map, "The road you took").clicked() {
                map = true;
            }
        });
        ui.data_mut(|d| d.insert_temp(id, map));
        if map {
            ui.add_space(6.0);
            if crate::screenshot::map_first() {
                ui.scroll_to_cursor(Some(egui::Align::TOP));
            }
            decision_map(ui, game);
        } else {
            legacy_recap(ui, game);
        }
        ui.add_space(20.0);
        let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
        if big_button(ui, &format!("Return to title ({enter})")).clicked() {
            back = true;
        }
    });
    back
}

/// "History will judge": three rival accounts of your time in office, one
/// tab each. The chosen tab lives in egui's memory; nothing touches the sim.
fn history_books(ui: &mut egui::Ui, game: &Game) {
    let accounts = sim::legacy::legacy(game);
    if accounts.is_empty() {
        return;
    }
    ui.add_space(14.0);
    section(ui, "HISTORY WILL JUDGE");
    let id = ui.scope_id().with("history_tab");
    let mut tab = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        for (i, a) in accounts.iter().enumerate() {
            if ui.selectable_label(tab == i, &a.title).clicked() {
                tab = i;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, tab));
    let Some(a) = accounts.get(tab) else {
        return;
    };
    ui.add_space(6.0);
    ui.label(RichText::new(&a.byline).italics().color(palette().muted));
    ui.add_space(4.0);
    for p in &a.paragraphs {
        ui.label(RichText::new(p).ty(Type::Small));
        ui.add_space(4.0);
    }
}

/// The legacy recap: the decisions that moved the country most and what
/// came of them, the press's slant, the walk-outs and the roads not taken.
fn legacy_recap(ui: &mut egui::Ui, game: &Game) {
    let r = sim::recap::recap(game);
    let pal = palette();
    let inks = (pal.good, pal.bad);
    ui.add_space(14.0);
    section(ui, "THE DECISIONS THAT DEFINED YOU");
    for d in &r.defining {
        let o = &d.origin;
        ui.label(
            RichText::new(format!(
                "{}  {} — {}",
                when(game, o.turn),
                o.title,
                o.choice
            ))
            .ty(Type::Body),
        );
        ui.indent(("defining", o.turn, &o.dilemma), |ui| {
            changes_row_in(ui, &game.content, &d.immediate, false, inks);
            for (turn, text, fx) in &d.echoes {
                ui.label(
                    RichText::new(format!("{}  because of it: {text}", when(game, *turn)))
                        .ty(Type::Caption)
                        .color(pal.echo),
                );
                changes_row_in(ui, &game.content, fx, false, inks);
            }
        });
        ui.add_space(4.0);
    }

    ui.add_space(10.0);
    section(ui, "YOUR POLITICS");
    ui.label(
        RichText::new(format!(
            "You governed {}.",
            game.lean_label().to_lowercase()
        ))
        .ty(Type::Small),
    );
    if let Some(p) = r.press {
        let q = if p.quarters == 1 {
            "quarter"
        } else {
            "quarters"
        };
        ui.label(
            RichText::new(format!(
                "The papers held your lean against you in {} {q}, costing {} Press.",
                p.quarters, -p.total
            ))
            .ty(Type::Small),
        );
    }

    if !r.resignations.is_empty() {
        ui.add_space(10.0);
        section(ui, "WHO WALKED OUT");
        for w in &r.resignations {
            let text = match &w.over {
                Some(o) => format!("{} resigned over {} ({}).", w.name, o.title, o.choice),
                None => format!("{} resigned.", w.name),
            };
            ui.label(RichText::new(text).ty(Type::Small));
        }
    }

    if r.unseen > 0 {
        ui.add_space(10.0);
        section(ui, "ROADS NOT TAKEN");
        let mut line = format!(
            "{} of {} dilemmas never reached your desk this time.",
            r.unseen, r.total
        );
        if let Some(t) = &r.missed_example {
            line.push_str(&format!(" You never faced \"{t}\"."));
        }
        ui.label(RichText::new(line).ty(Type::Small).color(pal.muted));
    }

    if game.state.history.len() > r.defining.len() {
        ui.add_space(6.0);
        egui::CollapsingHeader::new(format!("Every decision ({})", game.state.history.len()))
            .id_salt("every_decision")
            .show(ui, |ui| {
                for o in &game.state.history {
                    ui.label(
                        RichText::new(format!(
                            "{}  {} — {}",
                            when(game, o.turn),
                            o.title,
                            o.choice
                        ))
                        .ty(Type::Caption),
                    );
                }
            });
    }
}
