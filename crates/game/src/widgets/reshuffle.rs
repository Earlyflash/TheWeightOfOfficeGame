//! Reshuffle night: once a term, sack a minister and bring in the next in
//! line. Shown in the phone window under the press office. See
//! `sim::Game::reshuffle`.

use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText};
use sim::{Game, ReshuffleError};

/// Draws the reshuffle list. Returns the seat (advisor id) to reshuffle if
/// one was asked for.
pub(crate) fn reshuffle_section(ui: &mut egui::Ui, game: &Game) -> Option<String> {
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
            "Once a term: sack a minister and bring in the next in line. Costs {hurts}."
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
    let memory = egui::Id::unique("reshuffle-pick");
    let mut chosen: Option<String> = ui.data(|d| d.get_temp(memory)).flatten();
    if chosen
        .as_ref()
        .is_some_and(|p| !seats.iter().any(|a| &a.id == p))
    {
        chosen = None;
    }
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
        let hover = match (&ok, picked.as_deref().and_then(|id| next_in_line(game, id))) {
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
            asked = picked.take();
        }
    });
    ui.data_mut(|d| d.insert_temp(memory, chosen));
    asked
}

/// Name and bio of whoever would take `advisor`'s seat next.
fn next_in_line<'a>(game: &'a Game, advisor: &str) -> Option<(&'a str, &'a str)> {
    let n = game.state.appointed.get(advisor).copied().unwrap_or(0) as usize;
    let s = game.content.advisor(advisor)?.successors.get(n)?;
    Some((s.name.as_str(), s.bio.trim()))
}
