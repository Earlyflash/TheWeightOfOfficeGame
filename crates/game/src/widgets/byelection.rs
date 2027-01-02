//! The by-election's page in the paper (#242): a small map with the seat's
//! region in the winner's colour, the votes, what your two ministers had
//! told you beside what happened, and what it does to parliament. See
//! `sim::byelection`.

use super::hemicycle::party_colour;
use super::results_map::{paint_map, party_name};
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{self, RichText, Sense, Stroke, Vec2};
use sim::byelection::grouped;
use sim::{Byelection, Game};

/// The most room the map takes, and what is left of it in large text.
const MAP: Vec2 = Vec2::new(280.0, 168.0);
const MAP_TIGHT: Vec2 = Vec2::new(170.0, 100.0);
/// Between the map and the votes.
const GAP: f32 = 18.0;
/// How thick a party's bar is.
const BAR: f32 = 8.0;

pub(super) fn byelection_page(ui: &mut egui::Ui, game: &Game, b: &Byelection) {
    let content = &game.content;
    let regions = &content.world.election.regions;
    let place = regions.iter().position(|r| r.id == b.region);
    let tight = super::report::tight(ui);
    let ink = if b.held() {
        palette().ink_good
    } else {
        palette().ink_bad
    };
    let name = place.map_or("", |i| regions[i].name.as_str());
    super::report::kicker(
        ui,
        &lang::fill("byelection.title", &[("name", &name)]),
        palette().stamp,
    );
    ui.label(
        RichText::new(b.headline(content))
            .ty(if tight { Type::Lead } else { Type::Heading })
            .strong()
            .color(ink),
    );
    ui.add_space(if tight { 4.0 } else { 10.0 });
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if place.is_some() && !content.world.election.map.is_empty() {
            let colour = |i: usize| (Some(i) == place).then(|| party_colour(b.winner));
            let max = if tight { MAP_TIGHT } else { MAP };
            paint_map(ui, game, colour, place, 1.0, max).on_hover_text(name);
        }
        ui.vertical(|ui| votes(ui, game, b));
    });
    ui.add_space(if tight { 4.0 } else { 10.0 });
    let size = if tight { Type::Small } else { Type::Body };
    let told = b.reckoning();
    if !told.is_empty() {
        super::report::kicker(ui, lang::t("byelection.told"), palette().ink);
        ui.label(RichText::new(told).ty(size));
        ui.add_space(if tight { 2.0 } else { 6.0 });
    }
    super::report::kicker(ui, lang::t("byelection.parliament"), palette().ink);
    ui.label(RichText::new(b.arithmetic(content)).ty(size));
}

/// Every party that stood, the winner first: its name, its votes and a bar.
fn votes(ui: &mut egui::Ui, game: &Game, b: &Byelection) {
    let mut order: Vec<usize> = (0..b.votes.len()).filter(|&i| b.votes[i] > 0).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(b.votes[i]));
    let cast: u32 = b.votes.iter().sum();
    let most = b.votes.iter().copied().max().unwrap_or(1).max(1);
    ui.spacing_mut().item_spacing.y = 2.0;
    for i in order {
        let n = b.votes[i];
        let share = 100.0 * n as f32 / cast.max(1) as f32;
        let words = |text: String| {
            let text = RichText::new(text).ty(Type::Small).color(palette().ink);
            if i == b.winner { text.strong() } else { text }
        };
        egui::Sides::new().shrink_left().truncate().show(
            ui,
            |ui| ui.label(words(party_name(game, i))),
            |ui| ui.label(words(format!("{} ({share:.0}%)", grouped(n)))),
        );
        let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), BAR), Sense::hover());
        let long = (row.width() * n as f32 / most as f32).max(2.0);
        let bar = egui::Rect::from_min_size(row.min, Vec2::new(long, BAR));
        ui.painter().rect(
            bar,
            0.0,
            party_colour(i),
            Stroke::new(1.0, palette().ink),
            egui::StrokeKind::Inside,
        );
        ui.add_space(4.0);
    }
}
