//! Reshuffle night: once a term, sack a minister and choose who of those
//! in line takes the seat. Shown in the phone window under the press office. See
//! `sim::Game::reshuffle`.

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
    ctx.data_mut(|d| d.insert_temp(pick_id(), Some(advisor.to_string())));
}

/// Draws the reshuffle list. Returns the seat (advisor id) to reshuffle,
/// and the successor (index into its `successors`) to bring in, if one was
/// asked for.
pub(crate) fn reshuffle_section(ui: &mut egui::Ui, game: &Game) -> Option<(String, usize)> {
    let cab = &game.content.world.cabinet;
    if cab.reshuffles_per_term == 0 {
        return None;
    }
    ui.label(crate::style::section_text("The reshuffle"));
    if game.reshuffles_left() == 0 {
        ui.label(
            RichText::new("Done for this term.")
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
        .join(" and ");
    ui.label(
        RichText::new(format!(
            "Once a term: sack a minister and choose who replaces them. Costs {hurts}."
        ))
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
    let mut chosen: Option<String> = ui.data(|d| d.get_temp(memory)).flatten();
    if chosen
        .as_ref()
        .is_some_and(|p| !seats.iter().any(|a| &a.id == p))
    {
        chosen = None;
    }
    // Who you mean to bring in, kept between frames with the seat it's for.
    let pick_memory = egui::Id::unique("reshuffle-candidate");
    let mut pick: Option<(String, usize)> = ui.data(|d| d.get_temp(pick_memory)).flatten();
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
            .map_or("Choose a minister", |id| game.minister_name(id));
        egui::ComboBox::from_id_salt("reshuffle-pick")
            .selected_text(RichText::new(shown).ty(Type::Body))
            .width(170.0)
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
            .map(|s| (s.name.as_str(), s.bio.trim()));
        let hover = match (&ok, incoming) {
            (None, _) => "Pick a minister first.".to_string(),
            (Some(Ok(())), Some((name, bio))) => format!("{name} takes the seat. {bio}"),
            (Some(Err(ReshuffleError::NoReplacement)), _) => {
                "Nobody is lined up to replace them.".into()
            }
            (Some(Err(e)), _) => format!("Not now: {e}."),
            (Some(Ok(())), None) => String::new(),
        };
        let b = ui
            .add_enabled(matches!(ok, Some(Ok(()))), crate::style::button("Sack"))
            .on_hover_text(&hover)
            .on_disabled_hover_text(&hover);
        if b.clicked() {
            asked = picked.take().zip(candidate);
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
                .selected_text(RichText::new(shown).ty(Type::Body))
                .width(170.0)
                .show_ui(ui, |ui| {
                    for (i, s) in &in_line {
                        ui.selectable_value(
                            &mut candidate,
                            Some(*i),
                            RichText::new(&s.name).ty(Type::Body),
                        )
                        .on_hover_text(s.bio.trim());
                    }
                });
            ui.label(
                RichText::new("comes in")
                    .ty(Type::Caption)
                    .color(palette().muted),
            );
        });
    }
    pick = chosen.clone().zip(candidate);
    ui.data_mut(|d| {
        d.insert_temp(memory, chosen);
        d.insert_temp(pick_memory, pick);
    });
    asked
}
