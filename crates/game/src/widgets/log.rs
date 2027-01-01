//! Right panel: the chronicle of past events. Outside the classic layout it
//! is a ruled notebook: cream paper, a red margin, a spiral binding down the
//! left edge, and every entry written in ink.

use super::icons::{self, Rows};
use super::{changes_row_in, section, when};
use crate::fit::ShowFit;
use crate::lang;
use crate::style::{Type, TypeExt};
use crate::style::{button, palette};
use eframe::egui::{self, Pos2, RichText, Stroke};
use sim::Game;

/// Space between the notebook's ruled lines.
const RULE: f32 = 22.0;
/// The red margin line, from the panel's left edge.
const MARGIN: f32 = 30.0;

/// The panel's frame: the notebook's paper, with room for the binding.
pub(crate) fn notebook_frame() -> egui::Frame {
    super::Pixel::new(super::Kind::Paper)
        .fill(palette().parchment)
        .flat()
        .frame()
        .inner_margin(egui::Margin {
            left: MARGIN as i8 + 8,
            right: 10,
            top: 6,
            bottom: 6,
        })
}

pub(crate) fn log_panel(ui: &mut egui::Ui, game: &Game, hidden: bool, notebook: bool) {
    if notebook {
        notebook_page(ui);
        ui.visuals_mut().override_text_color = Some(palette().ink);
    }
    let (when_color, echo, inks) = if notebook {
        (
            palette().manila_dark,
            palette().ink_echo,
            (palette().ink_good, palette().ink_bad),
        )
    } else {
        (
            palette().muted,
            palette().echo,
            (palette().good, palette().bad),
        )
    };
    ui.add_space(10.0);
    if notebook {
        ui.label(
            RichText::new(lang::t("chronicle.title"))
                .ty(Type::Label)
                .color(palette().ink),
        );
        ui.add_space(4.0);
    } else {
        section(ui, lang::t("chronicle.title_capitals"));
    }
    super::timeline(ui, game, notebook);
    ui.add_space(6.0);
    // Announced for a named month (`in_months`): the calendar pins them too.
    for u in game.upcoming() {
        ui.label(
            RichText::new(lang::fill(
                "chronicle.expected",
                &[
                    ("date", &sim::calendar::date_label(u.month)),
                    ("title", &u.title),
                ],
            ))
            .ty(Type::Caption)
            .italics()
            .color(when_color),
        );
    }
    // The entries, newest first, a page at a time: as many as fit above
    // the page turner, never a scrollbar (#173).
    let entry = |ui: &mut egui::Ui, e: &sim::game::LogEntry, small: bool| {
        let date = when(game, e.turn);
        let date = match super::crisis::entry_of(game, e) {
            Some(crisis) => lang::fill("chronicle.crisis", &[("date", &date), ("crisis", &crisis)]),
            None => date,
        };
        ui.label(RichText::new(date).ty(Type::Caption).color(when_color));
        if small {
            ui.label(RichText::new(&e.text).ty(Type::Caption));
        } else {
            ui.label(&e.text);
        }
        if let Some(o) = &e.origin {
            super::icons::icon_label(
                ui,
                (super::icons::Icon::Echo, echo),
                RichText::new(lang::fill(
                    "chronicle.because",
                    &[("cause", &o.cause()), ("date", &when(game, o.turn))],
                ))
                .italics()
                .color(echo),
                Type::Caption,
            );
        }
        changes_row_in(ui, &game.content, &e.changes, hidden, inks);
        ui.add_space(6.0);
    };
    let room = ui.available_height() - TURNER;
    let entries: Vec<_> = game.state.log.iter().rev().collect();
    let width = ui.available_width();
    let mut measure = |small: bool| -> Vec<f32> {
        entries
            .iter()
            .enumerate()
            .map(|(n, e)| {
                let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, 10_000.0));
                let mut probe = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("chronicle-measure", n, small))
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min))
                        .sizing_pass()
                        .invisible(),
                );
                probe.set_width(width);
                entry(&mut probe, e, small);
                probe.min_rect().height() + probe.spacing().item_spacing.y
            })
            .collect()
    };
    let mut heights = measure(false);
    // An entry too long for a page of its own, in large text on a short
    // window, sets the whole list a size down.
    let small = heights.iter().any(|h| *h > room);
    if small {
        heights = measure(true);
    }
    let pages = crate::screens::paginate(&heights, room);
    let last = pages.len().saturating_sub(1);
    let key = egui::Id::unique("chronicle-page");
    let mut page = crate::memory::game(ui.ctx())
        .get::<usize>(key)
        .unwrap_or(0)
        .min(last);
    let shown = pages.get(page).cloned().unwrap_or(0..0);
    let out = egui::ScrollArea::vertical()
        .max_height(room)
        .show_fit(ui, "chronicle", |ui| {
            ui.set_width(width);
            for e in &entries[shown] {
                entry(ui, e, small);
            }
        });
    // Every page must fit, not just the one showing.
    let worst = pages
        .iter()
        .map(|p| heights[p.clone()].iter().sum::<f32>() - room)
        .fold(out.content_size.y - out.inner_rect.height(), f32::max);
    crate::fit::note("chronicle", worst);
    if pages.len() > 1 {
        ui.horizontal(|ui| {
            // The buttons keep their own light text, not the notebook's ink.
            ui.visuals_mut().override_text_color = None;
            let count = lang::fill(
                "chronicle.count",
                &[("n", &(page + 1)), ("of", &pages.len())],
            );
            // The count goes between the buttons when there is room for it
            // (a narrow Chronicle with a large font has none), and always
            // in the buttons' tooltips.
            let label_w = |t: &str, ty: Type| {
                ui.painter()
                    .layout_no_wrap(t.to_string(), ty.font(), when_color)
                    .size()
                    .x
            };
            let pad = 2.0 * ui.spacing().button_padding.x;
            let gaps = 2.0 * ui.spacing().item_spacing.x;
            let row = label_w(lang::t("chronicle.newer"), Type::Label)
                + label_w(lang::t("chronicle.older"), Type::Label)
                + 2.0 * pad
                + gaps
                + label_w(&count, Type::Caption);
            let room = row <= ui.available_width();
            let newer = ui.add_enabled(page > 0, button(lang::t("chronicle.newer")));
            if newer
                .on_hover_text(&count)
                .on_disabled_hover_text(&count)
                .clicked()
            {
                page -= 1;
            }
            if room {
                ui.label(RichText::new(&count).ty(Type::Caption).color(when_color));
            }
            let older = ui.add_enabled(page < last, button(lang::t("chronicle.older")));
            if older
                .on_hover_text(&count)
                .on_disabled_hover_text(&count)
                .clicked()
            {
                page += 1;
            }
        });
    }
    crate::memory::game(ui.ctx()).set(key, page);
}

/// Height kept under the entries for the page turner.
const TURNER: f32 = 34.0;

/// Paints the page behind the entries: ruled lines, the margin and the
/// spiral binding. Static, so it doesn't scroll with the text.
fn notebook_page(ui: &egui::Ui) {
    let page = ui.max_rect().expand2(egui::vec2(0.0, 6.0));
    let left = page.min.x - (MARGIN + 8.0);
    let painter = ui.painter();
    let mut y = page.min.y + 2.0 * RULE;
    while y < page.max.y {
        painter.hline(
            left..=page.max.x + 10.0,
            y,
            Stroke::new(1.0, palette().rule),
        );
        y += RULE;
    }
    let x = left + MARGIN;
    painter.vline(x, page.y_range(), Stroke::new(1.0, palette().margin));
    // The spiral: a punched hole and a wire loop over the edge every rule.
    let ppp = ui.ctx().pixels_per_point();
    let px = icons::cell_px(1.0, ppp);
    let mut y = page.min.y + RULE / 2.0;
    while y < page.max.y {
        let hole = Pos2::new(left + 12.0, y);
        painter.add(icons::cells(
            crate::assets::snap(hole, ppp),
            14.0,
            Rows::All,
            px,
            |off| {
                let wire = (-13.0..0.0).contains(&off.x) && (off.y - off.x * 0.3).abs() <= px;
                if wire {
                    Some(palette().muted)
                } else {
                    (off.length() <= 4.0).then_some(palette().wall_dark)
                }
            },
        ));
        y += RULE;
    }
}
