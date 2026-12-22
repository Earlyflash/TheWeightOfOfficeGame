//! Opinion polls: the latest reading as ranges, and buttons to commission
//! another. Shown in the pollsters' window, which opens when you pick up the
//! phone on your desk. With hidden stats, polls are the way to put numbers
//! on the factions.

use super::your_mark;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, RichText};
use sim::Game;
use sim::content::FACTION_BANDS;

/// Draws the polls section. Returns the id of a tier the player asked for.
pub(crate) fn polls_section(ui: &mut egui::Ui, game: &Game) -> Option<String> {
    let content = &game.content;
    let polls = &content.world.polls;
    if polls.tiers.is_empty() {
        return None;
    }
    if let Some(poll) = game.latest_poll() {
        let fresh = game.poll_freshness(poll);
        // Ages from full colour to a faint grey.
        let fade = |c: Color32| c.gamma_multiply(0.3 + 0.7 * fresh);
        let name = game
            .poll_tier(&poll.tier)
            .map(|t| t.name.as_str())
            .unwrap_or(&poll.tier);
        let age = match game.state.turn.saturating_sub(poll.turn) {
            0 => format!("this {}", content.world.game.turn_label.to_lowercase()),
            1 => format!("1 {} ago", content.world.game.turn_label.to_lowercase()),
            n => format!("{n} {}s ago", content.world.game.turn_label.to_lowercase()),
        };
        ui.label(
            RichText::new(format!("{name} (±{:.0}) · {age}", poll.margin))
                .ty(Type::Caption)
                .color(fade(palette().muted)),
        );
        egui::Grid::new("poll").num_columns(2).show(ui, |ui| {
            for f in &content.world.factions {
                if let Some(r) = poll.factions.get(&f.id) {
                    ui.label(RichText::new(&f.name).color(fade(palette().muted)));
                    ui.label(
                        RichText::new(format!("{:.0}% ±{:.0}", r.estimate, poll.margin))
                            .color(fade(palette().accent)),
                    )
                    .on_hover_text({
                        // Same thresholds as the hidden-stats words.
                        let (lo, hi) = (
                            f.band(r.low.floor() as i32, &FACTION_BANDS),
                            f.band(r.high.ceil() as i32, &FACTION_BANDS),
                        );
                        let words = if lo == hi {
                            lo.to_string()
                        } else {
                            format!("somewhere between {lo} and {hi}")
                        };
                        format!(
                            "Somewhere from {:.0}% to {:.0}%: {words}.",
                            r.low.floor(),
                            r.high.ceil()
                        )
                    });
                    ui.end_row();
                }
            }
            let v = poll.vote;
            let [low_wins, mid_wins, high_wins] = poll.governs;
            let color = if low_wins {
                palette().good
            } else if !high_wins {
                palette().bad
            } else {
                palette().accent
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let why = "Your party's share of the national vote.";
                your_mark(ui, fade(palette().muted), Type::Body).on_hover_text(why);
                ui.label(
                    RichText::new(format!("{} vote", content.world.election.party))
                        .strong()
                        .color(fade(palette().muted)),
                )
                .on_hover_text(why);
            });
            ui.label(
                RichText::new(format!("{:.0}% ±{:.0}", v.estimate, (v.high - v.low) / 2.0))
                    .strong()
                    .color(fade(color)),
            )
            .on_hover_text(format!(
                "Somewhere from {:.0}% to {:.0}%. {}",
                v.low.floor(),
                v.high.ceil(),
                match (low_wins, mid_wins, high_wins) {
                    (true, _, _) => "Enough to form a government.",
                    (_, _, false) => "Not enough to form a government.",
                    (_, true, _) => "Probably enough to form a government.",
                    _ => "Probably not enough to form a government.",
                }
            ));
            ui.end_row();
        });
        ui.add_space(4.0);
    } else {
        ui.label(
            RichText::new(
                "No polls yet. Until you commission one, the factions' moods are guesswork.",
            )
            .ty(Type::Caption)
            .color(palette().muted),
        );
    }
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        let labels: Vec<String> = polls.tiers.iter().map(tier_label).collect();
        let names: Vec<&str> = labels.iter().map(String::as_str).collect();
        let width = crate::style::button_group_width(ui, &names);
        for (t, label) in polls.tiers.iter().zip(labels.iter()) {
            let price: Vec<String> = t
                .cost
                .iter()
                .map(|(k, v)| {
                    let m = content.meter(k).map(|m| m.name.as_str()).unwrap_or(k);
                    format!("{v:+} {m}")
                })
                .collect();
            let price = if price.is_empty() {
                "free".to_string()
            } else {
                price.join(", ")
            };
            let ok = game.can_poll(&t.id);
            let mut hover = format!(
                "{}\nReadings within ±{:.0}. Cost: {price}.",
                t.description, t.margin
            );
            if let Err(e) = &ok {
                hover.push_str(&format!("\nNot now: {e}."));
            }
            let b = ui
                .add_enabled(
                    ok.is_ok(),
                    crate::style::button(label.as_str()).min_size(egui::vec2(width, 0.0)),
                )
                .on_hover_text(&hover)
                .on_disabled_hover_text(&hover);
            if b.clicked() {
                asked = Some(t.id.clone());
            }
        }
    });
    asked
}

/// A poll tier's button label, e.g. "Street ±6".
fn tier_label(t: &sim::content::PollTier) -> String {
    format!("{} ±{:.0}", short_name(&t.name), t.margin)
}

/// "Street poll" -> "Street", for compact buttons.
fn short_name(name: &str) -> &str {
    name.strip_suffix(" poll").unwrap_or(name)
}
