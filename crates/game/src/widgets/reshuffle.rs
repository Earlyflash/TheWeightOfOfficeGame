//! Reshuffle night: once a term, sack a minister and choose who of those
//! in line takes the seat, or swap two ministers' departments. Shown in the
//! phone window under the press office. See `sim::Game::reshuffle` and
//! `sim::Game::swap`.

use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText};
use sim::{Game, ReshuffleError};

/// Where the minister picked in the list is kept between frames.
fn pick_id() -> egui::Id {
    egui::Id::unique("reshuffle-pick")
}

/// Start with `advisor` picked in the list (for screenshots).
pub(crate) fn preselect_sacking(ctx: &egui::Context, advisor: &str) {
    crate::memory::game(ctx).set(pick_id(), Some(advisor.to_string()));
}

/// What the player asked for on Reshuffle night.
pub(crate) enum ReshuffleAsk {
    /// Sack the minister in this seat and bring in this successor (index
    /// into the seat's `successors`).
    Sack(String, usize),
    /// Swap the ministers in these two seats.
    Swap(String, String),
}

/// Draws the reshuffle list. Returns what was asked for, if anything.
pub(crate) fn reshuffle_section(ui: &mut egui::Ui, game: &Game) -> Option<ReshuffleAsk> {
    let cab = &game.content.world.cabinet;
    if cab.reshuffles_per_term == 0 {
        return None;
    }
    ui.label(crate::style::section_text(lang::t("reshuffle.title")));
    if game.reshuffles_left() == 0 {
        ui.label(
            RichText::new(lang::t("reshuffle.done"))
                .ty(Type::Caption)
                .color(palette().muted),
        );
        return None;
    }
    // Which meters it hurts, in words: the numbers stay hidden.
    let hurts = cab
        .reshuffle_effects
        .keys()
        .map(|k| {
            game.content
                .meter(k)
                .map_or(k.as_str(), |m| m.name.as_str())
        })
        .collect::<Vec<_>>()
        .join(lang::t("common.and_between"));
    ui.label(
        RichText::new(lang::fill("reshuffle.about", &[("cost", &hurts)]))
            .ty(Type::Caption)
            .color(palette().muted),
    );
    let seats: Vec<_> = game
        .content
        .world
        .advisors
        .iter()
        .filter(|a| game.in_cabinet(&a.id))
        .collect();
    // The minister picked in the list, kept between frames.
    let memory = pick_id();
    let mut chosen: Option<String> = crate::memory::game(ui.ctx()).get(memory).flatten();
    if chosen
        .as_ref()
        .is_some_and(|p| !seats.iter().any(|a| &a.id == p))
    {
        chosen = None;
    }
    // Who you mean to bring in, kept between frames with the seat it's for.
    let pick_memory = egui::Id::unique("reshuffle-candidate");
    let mut pick: Option<(String, usize)> =
        crate::memory::game(ui.ctx()).get(pick_memory).flatten();
    let in_line = chosen
        .as_deref()
        .map(|id| game.candidates(id))
        .unwrap_or_default();
    let mut candidate = match (&pick, chosen.as_deref()) {
        (Some((seat, i)), Some(id)) if seat == id && in_line.iter().any(|(j, _)| j == i) => {
            Some(*i)
        }
        _ => in_line.first().map(|(i, _)| *i),
    };
    let picked = &mut chosen;
    let mut asked = None;
    ui.horizontal(|ui| {
        let shown = picked
            .as_deref()
            .map_or(lang::t("reshuffle.choose"), |id| game.minister_name(id));
        egui::ComboBox::from_id_salt("reshuffle-pick")
            .selected_text(RichText::new(shown).ty(Type::Label))
            .width(170.0)
            .icon(super::icons::drop_icon)
            .show_ui(ui, |ui| {
                for a in &seats {
                    let text = format!("{} ({})", game.minister_name(&a.id), a.role);
                    ui.selectable_value(
                        picked,
                        Some(a.id.clone()),
                        RichText::new(text).ty(Type::Body),
                    );
                }
            });
        let ok = picked.as_deref().map(|id| game.can_reshuffle(id));
        let incoming = picked
            .as_deref()
            .zip(candidate)
            .and_then(|(id, i)| game.content.advisor(id)?.successors.get(i))
            .map(|s| (s.name.as_str(), s.blurb()));
        let hover = match (&ok, incoming) {
            (None, _) => lang::t("reshuffle.pick_first").to_string(),
            (Some(Ok(())), Some((name, bio))) => {
                lang::fill("reshuffle.replaces", &[("name", &name), ("bio", &bio)])
            }
            (Some(Err(ReshuffleError::NoReplacement)), _) => lang::t("reshuffle.nobody").into(),
            (Some(Err(e)), _) => lang::fill("reshuffle.not_now", &[("why", &e)]),
            (Some(Ok(())), None) => String::new(),
        };
        let b = ui
            .add_enabled(
                matches!(ok, Some(Ok(()))),
                crate::style::button(lang::t("reshuffle.sack")).min_size(action_size(ui)),
            )
            .on_hover_text(&hover)
            .on_disabled_hover_text(&hover);
        if b.clicked() {
            asked = picked
                .take()
                .zip(candidate)
                .map(|(id, i)| ReshuffleAsk::Sack(id, i));
        }
    });
    // With more than one in line, you choose who comes in; the one you
    // pass over stays in line for the seat.
    if chosen.is_some() && in_line.len() > 1 {
        ui.horizontal(|ui| {
            let shown = in_line
                .iter()
                .find(|(i, _)| Some(*i) == candidate)
                .map_or("", |(_, s)| s.name.as_str());
            egui::ComboBox::from_id_salt("reshuffle-candidate")
                .selected_text(RichText::new(shown).ty(Type::Label))
                .width(170.0)
                .icon(super::icons::drop_icon)
                .show_ui(ui, |ui| {
                    for (i, s) in &in_line {
                        ui.selectable_value(
                            &mut candidate,
                            Some(*i),
                            RichText::new(&s.name).ty(Type::Body),
                        )
                        .on_hover_text(s.blurb());
                    }
                });
            ui.label(
                RichText::new(lang::t("reshuffle.comes_in"))
                    .ty(Type::Caption)
                    .color(palette().muted),
            );
        });
    }
    if asked.is_none()
        && let Some(id) = chosen.as_deref()
    {
        asked =
            swap_row(ui, game, id, &seats).map(|other| ReshuffleAsk::Swap(id.to_string(), other));
    }
    pick = chosen.clone().zip(candidate);
    let kept = crate::memory::game(ui.ctx());
    kept.set(memory, chosen);
    kept.set(pick_memory, pick);
    asked
}

/// "Swap with …": move the picked minister into another department and
/// that department's minister into theirs. Returns the other seat when the
/// swap is asked for.
fn swap_row(
    ui: &mut egui::Ui,
    game: &Game,
    id: &str,
    seats: &[&sim::content::AdvisorDef],
) -> Option<String> {
    let memory = egui::Id::unique("reshuffle-swap");
    let mut other: Option<String> = crate::memory::game(ui.ctx()).get(memory).flatten();
    if other
        .as_deref()
        .is_some_and(|o| o == id || !seats.iter().any(|a| a.id == o))
    {
        other = None;
    }
    let mut asked = None;
    ui.horizontal(|ui| {
        let shown = other
            .as_deref()
            .map_or(lang::t("reshuffle.swap_with"), |o| game.minister_name(o));
        egui::ComboBox::from_id_salt("reshuffle-swap")
            .selected_text(RichText::new(shown).ty(Type::Label))
            .width(170.0)
            .icon(super::icons::drop_icon)
            .show_ui(ui, |ui| {
                for a in seats.iter().filter(|a| a.id != id) {
                    let text = format!("{} ({})", game.minister_name(&a.id), a.role);
                    ui.selectable_value(
                        &mut other,
                        Some(a.id.clone()),
                        RichText::new(text).ty(Type::Body),
                    );
                }
            });
        let ok = other.as_deref().map(|o| game.can_swap(id, o));
        let role = |seat: &str| game.content.advisor(seat).map_or("", |a| a.role.as_str());
        let hover = match (&ok, other.as_deref()) {
            (Some(Ok(())), Some(o)) => {
                let sore = if game.move_grudge(id) + game.move_grudge(o) < 0 {
                    lang::t("reshuffle.grudge")
                } else {
                    ""
                };
                lang::fill(
                    "reshuffle.swap_hint",
                    &[
                        ("name", &game.minister_name(id)),
                        ("role", &role(o)),
                        ("other", &game.minister_name(o)),
                        ("other_role", &role(id)),
                        ("grudge", &sore),
                    ],
                )
            }
            (Some(Err(e)), _) => lang::fill("reshuffle.not_now", &[("why", &e)]),
            _ => lang::t("reshuffle.pick_swap").to_string(),
        };
        let b = ui
            .add_enabled(
                matches!(ok, Some(Ok(()))),
                crate::style::button(lang::t("reshuffle.swap")).min_size(action_size(ui)),
            )
            .on_hover_text(&hover)
            .on_disabled_hover_text(&hover);
        if b.clicked() {
            asked = other.take();
        }
    });
    crate::memory::game(ui.ctx()).set(memory, other);
    asked
}

/// Sack and Swap share one width so the reshuffle's two rows line up.
fn action_size(ui: &egui::Ui) -> egui::Vec2 {
    egui::vec2(
        crate::style::button_group_width(
            ui,
            &[lang::t("reshuffle.sack"), lang::t("reshuffle.swap")],
        ),
        0.0,
    )
}
