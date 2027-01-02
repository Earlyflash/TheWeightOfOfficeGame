//! Opinion polls: the latest reading as ranges, and buttons to commission
//! another. Shown in the pollsters' window, which opens when you pick up the
//! phone on your desk. With hidden stats, polls are the way to put numbers
//! on the factions.

use super::your_mark;
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, RichText};
use sim::content::{Effects, FACTION_BANDS};
use sim::{Game, Poll, PollBy, PollReading};

/// Draws the polls section. Returns the poll the player asked for: a tier's
/// id and how to break it down.
pub(crate) fn polls_section(ui: &mut egui::Ui, game: &Game) -> Option<(String, PollBy)> {
    let content = &game.content;
    if content.world.polls.tiers.is_empty() {
        return None;
    }
    ui.label(crate::style::section_text(lang::t("polls.title")));
    if let Some(poll) = game.latest_poll() {
        latest(ui, game, poll);
        ui.add_space(4.0);
    } else {
        ui.label(
            RichText::new(lang::t("polls.none"))
                .ty(Type::Caption)
                .color(palette().muted),
        );
    }
    commission(ui, game)
}

/// The latest poll's readings, fading as it ages.
fn latest(ui: &mut egui::Ui, game: &Game, poll: &Poll) {
    let content = &game.content;
    let fresh = game.poll_freshness(poll);
    // Ages from full colour to a faint grey.
    let fade = |c: Color32| c.gamma_multiply(0.3 + 0.7 * fresh);
    let name = game
        .poll_tier(&poll.tier)
        .map(|t| t.name.as_str())
        .unwrap_or(&poll.tier);
    let turn = content.world.game.turn_label.to_lowercase();
    let age = match game.state.turn.saturating_sub(poll.turn) {
        0 => lang::fill("polls.now", &[("turn", &turn)]),
        1 => lang::fill("polls.one_ago", &[("turn", &turn)]),
        n => lang::fill("polls.ago", &[("n", &n), ("turn", &turn)]),
    };
    ui.label(
        RichText::new(format!("{name} (±{:.0}) · {age}", poll.margin))
            .ty(Type::Caption)
            .color(fade(palette().muted)),
    );
    let reading = |ui: &mut egui::Ui, name: &str, r: &PollReading, words: &str| {
        ui.label(RichText::new(name).color(fade(palette().muted)));
        ui.label(
            RichText::new(format!("{:.0}% ±{:.0}", r.estimate, poll.margin))
                .color(fade(palette().accent)),
        )
        .on_hover_text(lang::fill(
            "polls.range",
            &[
                ("low", &format!("{:.0}", r.low.floor())),
                ("high", &format!("{:.0}", r.high.ceil())),
                ("words", &words),
            ],
        ));
        ui.end_row();
    };
    egui::Grid::new("poll").num_columns(2).show(ui, |ui| {
        for f in &content.world.factions {
            if let Some(r) = poll.factions.get(&f.id) {
                // Same thresholds as the hidden-stats words.
                let (lo, hi) = (
                    f.band(r.low.floor() as i32, &FACTION_BANDS),
                    f.band(r.high.ceil() as i32, &FACTION_BANDS),
                );
                let words = if lo == hi {
                    format!(": {lo}")
                } else {
                    lang::fill("polls.between", &[("low", &lo), ("high", &hi)])
                };
                reading(ui, &f.name, r, &words);
            }
        }
        vote_row(ui, game, poll, &fade);
        // The breakdown the poll was asked for, in content order.
        let world = &content.world;
        let cells: Vec<(&str, &str)> = match poll.by {
            PollBy::Nation => Vec::new(),
            PollBy::Region => (world.election.regions.iter())
                .map(|r| (r.id.as_str(), r.name.as_str()))
                .collect(),
            PollBy::Wealth => (world.electorate.wealth.iter())
                .map(|b| (b.id.as_str(), b.name.as_str()))
                .collect(),
        };
        for (id, name) in cells {
            if let Some(r) = poll.cells.get(id) {
                reading(ui, name, r, lang::t("polls.approve"));
            }
        }
    });
}

/// Your party's share of the vote, coloured by whether it would govern.
fn vote_row(ui: &mut egui::Ui, game: &Game, poll: &Poll, fade: &dyn Fn(Color32) -> Color32) {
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
        let why = lang::t("polls.vote_hint");
        your_mark(ui, fade(palette().muted), Type::Body).on_hover_text(why);
        ui.label(
            RichText::new(lang::fill(
                "polls.vote",
                &[("party", &game.content.world.election.party)],
            ))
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
    .on_hover_text(lang::fill(
        "polls.vote_range",
        &[
            ("low", &format!("{:.0}", v.low.floor())),
            ("high", &format!("{:.0}", v.high.ceil())),
            (
                "verdict",
                &match (low_wins, mid_wins, high_wins) {
                    (true, _, _) => lang::t("polls.verdict.enough"),
                    (_, _, false) => lang::t("polls.verdict.not_enough"),
                    (_, true, _) => lang::t("polls.verdict.probably"),
                    _ => lang::t("polls.verdict.probably_not"),
                },
            ),
        ],
    ));
    ui.end_row();
}

/// Buttons to commission another poll, and what to break it down by.
fn commission(ui: &mut egui::Ui, game: &Game) -> Option<(String, PollBy)> {
    let polls = &game.content.world.polls;
    let mut by = PollBy::Nation;
    if !polls.breakdowns.is_empty() {
        let key = egui::Id::unique("poll-breakdown");
        by = crate::memory::game(ui.ctx()).get(key).unwrap_or_default();
        let choices: Vec<PollBy> = std::iter::once(PollBy::Nation)
            .chain(polls.breakdowns.iter().map(|b| b.by))
            .collect();
        let labels: Vec<&str> = std::iter::once(lang::t("polls.national"))
            .chain(polls.breakdowns.iter().map(|b| b.name.as_str()))
            .collect();
        let at = choices.iter().position(|b| *b == by).unwrap_or(0);
        if let Some(n) = crate::style::tab_strip(ui, &labels, at) {
            by = choices[n];
            crate::memory::game(ui.ctx()).set(key, by);
        }
        let about = match polls.breakdowns.iter().find(|b| b.by == by) {
            Some(b) => lang::fill(
                "polls.by_about",
                &[("about", &b.description), ("cost", &price(game, &b.cost))],
            ),
            None => lang::t("polls.national_about").to_string(),
        };
        ui.label(
            RichText::new(about)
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
            let cost = game.poll_price(&t.id, by).unwrap_or_default();
            let ok = game.can_poll_by(&t.id, by);
            let mut hover = lang::fill(
                "polls.hint",
                &[
                    ("about", &t.description),
                    ("margin", &format!("{:.0}", t.margin)),
                    ("cost", &price(game, &cost)),
                ],
            );
            if let Err(e) = &ok {
                hover.push_str(&lang::fill("polls.not_now", &[("why", &e)]));
            }
            let b = ui
                .add_enabled(
                    ok.is_ok(),
                    crate::style::button(label.as_str()).min_size(egui::vec2(width, 0.0)),
                )
                .on_hover_text(&hover)
                .on_disabled_hover_text(&hover);
            if b.clicked() {
                asked = Some((t.id.clone(), by));
            }
        }
    });
    asked
}

/// A cost in words: "-3 Treasury", or "free".
fn price(game: &Game, cost: &Effects) -> String {
    let parts: Vec<String> = cost
        .iter()
        .map(|(k, v)| {
            let m = game
                .content
                .meter(k)
                .map_or(k.as_str(), |m| m.name.as_str());
            format!("{v:+} {m}")
        })
        .collect();
    if parts.is_empty() {
        lang::t("polls.free").to_string()
    } else {
        parts.join(", ")
    }
}

/// A poll tier's button label, e.g. "Street ±6".
fn tier_label(t: &sim::content::PollTier) -> String {
    format!("{} ±{:.0}", short_name(&t.name), t.margin)
}

/// "Street poll" -> "Street", for compact buttons.
fn short_name(name: &str) -> &str {
    name.strip_suffix(" poll").unwrap_or(name) // lang-ok: as the content names them
}
