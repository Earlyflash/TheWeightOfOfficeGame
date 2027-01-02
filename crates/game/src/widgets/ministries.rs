//! The Ministries overview (#97): every seat at the cabinet table with its
//! minister, what the ministry is responsible for and the meters it cares
//! about. Opened by clicking a name card on the cabinet table; shown in a
//! window over the desk. Presentation only.

use super::ministry::{self, ICON};
use crate::fit::ShowFit;
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText, vec2};
use sim::Game;

/// Width of one ministry's entry.
const COLUMN: f32 = 270.0;
/// Entries side by side, so eight seats fit in three rows, or in two rows
/// on a short window that is wide enough (1280x800 or 150% zoom, #289).
const COLUMNS: usize = 3;
const COLUMNS_SHORT: usize = 4;
/// Windows shorter than this many points use `COLUMNS_SHORT` if they fit.
const SHORT_BELOW: f32 = 900.0;

/// Where a click on a name card asks for the window, picked up by the desk.
fn request_id() -> egui::Id {
    egui::Id::unique("ministries-requested")
}

/// Asks for the Ministries window (a name card was clicked).
pub(crate) fn request_ministries(ctx: &egui::Context) {
    crate::memory::game(ctx).set(request_id(), true);
}

/// Whether a name card asked for the Ministries window since the last call.
pub(crate) fn take_ministries_request(ctx: &egui::Context) -> bool {
    crate::memory::game(ctx)
        .take::<bool>(request_id())
        .unwrap_or(false)
}

/// The window's contents: the ministries in columns, in seat order.
pub(crate) fn ministries_section(ui: &mut egui::Ui, game: &Game) {
    ui.horizontal(|ui| {
        // As tall as the button, so the words sit on its middle.
        ui.set_min_height(Type::Label.size() + 2.0 * ui.spacing().button_padding.y);
        ui.label(
            RichText::new(lang::t("ministries.about"))
                .ty(Type::Small)
                .color(palette().muted),
        );
        if game.content.world.dossier.is_some()
            && ui
                .add(crate::style::button(lang::t("handover.title")))
                .on_hover_text(lang::t("ministries.handover_hint"))
                .clicked()
        {
            super::handover::request_handover(ui.ctx());
        }
    });
    ui.add_space(6.0);
    let screen = ui.ctx().content_rect();
    let max = (screen.height() - 120.0).max(200.0);
    let gap = 18.0;
    let wide = |n: usize| n as f32 * (COLUMN + gap) + 80.0;
    let columns = if screen.height() < SHORT_BELOW && wide(COLUMNS_SHORT) <= screen.width() {
        COLUMNS_SHORT
    } else {
        COLUMNS
    };
    egui::ScrollArea::vertical()
        .max_height(max)
        .min_scrolled_height(max)
        .auto_shrink([true, true])
        .show_fit(ui, "ministries", |ui| {
            egui::Grid::new("ministries-grid")
                .num_columns(columns)
                .spacing(vec2(gap, 12.0))
                .show(ui, |ui| {
                    for (i, a) in game.content.world.advisors.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.set_width(COLUMN);
                            entry(ui, game, a);
                        });
                        if i % columns == columns - 1 {
                            ui.end_row();
                        }
                    }
                });
        });
}

/// One ministry: icon and title, its minister, its remit and its meters.
fn entry(ui: &mut egui::Ui, game: &Game, a: &sim::content::AdvisorDef) {
    let ppp = ui.ctx().pixels_per_point();
    let px = (2.0 * ppp).round().max(1.0) / ppp;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            vec2(ICON as f32 * px, ICON as f32 * px),
            egui::Sense::hover(),
        );
        ministry::paint_icon(ui.painter(), &a.id, rect.min, px, ppp);
        ui.label(
            RichText::new(ministry::card_name(&a.role))
                .ty(Type::Label)
                .color(palette().gold),
        );
        // How often their accounts of the facts held up (#210).
        if let Some(text) = super::accounts::record_text(game, &a.id) {
            let (right, all) = game.track_record(&a.id);
            ui.label(
                RichText::new(lang::fill(
                    "ministries.right",
                    &[("right", &right), ("of", &all)],
                ))
                .ty(Type::Caption),
            )
            .on_hover_text(text);
        }
    });
    let who = if game.in_cabinet(&a.id) {
        match game.minister_party(&a.id) {
            Some((_, p)) => lang::fill(
                "ministries.partner",
                &[
                    ("name", &game.minister_name(&a.id)),
                    ("party", &p.name),
                    ("role", &a.role),
                ],
            ),
            None => format!("{}, {}", game.minister_name(&a.id), a.role),
        }
    } else {
        lang::fill("ministries.seat_empty", &[("role", &a.role)])
    };
    ui.label(RichText::new(who).ty(Type::Small).strong());
    if !a.remit.is_empty() {
        ui.label(RichText::new(&a.remit).ty(Type::Small));
    }
    if !a.cares.is_empty() {
        let meters = a
            .cares
            .iter()
            .map(|m| {
                game.content
                    .meter(m)
                    .map_or(m.as_str(), |x| x.name.as_str())
            })
            .collect::<Vec<_>>()
            .join(" · ");
        ui.label(
            RichText::new(lang::fill("ministries.cares", &[("meters", &meters)]))
                .ty(Type::Caption)
                .color(palette().muted),
        );
    }
}
