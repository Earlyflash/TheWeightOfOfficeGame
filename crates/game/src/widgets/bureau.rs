//! The statistics bureau's bulletin (#241): a small dated slip beside "The
//! nation", and the window it opens with last quarter's true figures. With
//! "Ministers brief the numbers" on it also names any minister whose
//! briefing that quarter was off. See `sim::bureau`.

use super::{advisor_name, icons, when};
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{self, Align2, Rect, RichText, Sense, Vec2};
use sim::{Bulletin, Game};

/// Space between the slip's edge and its words.
const PAD: Vec2 = Vec2::new(5.0, 1.0);
/// Width of the window's text.
const WIDTH: f32 = 322.0;
/// Least gap between the panel's heading and the slip.
const GAP: f32 = 6.0;

/// Whether a minister's briefing disagrees with the bulletin. Only worth
/// saying when the ministers' own numbers are what you see.
fn contradicted(b: &Bulletin, briefed: bool) -> bool {
    briefed && b.figures.iter().any(|f| f.contradicts.is_some())
}

/// The slip at the right of the heading drawn in `heading`, within `room`'s
/// width, so it takes no height of its own. Returns whether it was clicked.
pub(super) fn slip(ui: &mut egui::Ui, game: &Game, heading: Rect, briefed: bool) -> bool {
    let bulletin = game.bulletin();
    let (words, off, hover) = match &bulletin {
        Some(b) => {
            let off = contradicted(b, briefed);
            let hover = if off {
                lang::t("bureau.slip.disagrees")
            } else {
                lang::t("bureau.slip.latest")
            };
            let date = when(game, b.turn);
            let month = date.chars().take(3).collect();
            (
                vec![
                    lang::fill("bureau.slip.figures", &[("date", &date)]),
                    date,
                    month,
                ],
                off,
                hover,
            )
        }
        None if game.figures_held() => (
            vec![
                lang::t("bureau.slip.held").to_string(),
                lang::t("bureau.slip.held_short").to_string(),
            ],
            false,
            lang::t("bureau.slip.held_hint"),
        ),
        None => return false,
    };
    let ink = if off {
        palette().ink_bad
    } else {
        palette().ink
    };
    paper_slip(ui, "bureau-slip", heading, &words, ink, hover)
}

/// A slip of paper at the right of the heading drawn in `heading`, showing
/// the longest of `words` (longest first) that clears it. Returns whether it
/// was clicked.
pub(super) fn paper_slip(
    ui: &mut egui::Ui,
    id: &str,
    heading: Rect,
    words: &[String],
    ink: egui::Color32,
    hover: &str,
) -> bool {
    let right = ui.max_rect().right();
    // A large reading font (#289) has room only for the shortest.
    let room = right - heading.right() - GAP - 2.0 * PAD.x;
    let mut laid = words.iter().map(|w| {
        let font = Type::Caption.font();
        ui.painter().layout_no_wrap(w.clone(), font, ink)
    });
    let Some(first) = laid.next() else {
        return false;
    };
    let text = laid.fold(
        first,
        |best, next| {
            if best.size().x <= room { best } else { next }
        },
    );
    let size = text.size() + 2.0 * PAD;
    let ppp = ui.ctx().pixels_per_point();
    let min = egui::pos2(right - size.x, heading.center().y - size.y / 2.0);
    let rect = Rect::from_min_size(crate::assets::snap(min, ppp), size);
    let r = ui
        .interact(rect, egui::Id::unique(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words[0]));
    let p = ui.painter();
    p.rect_filled(rect.translate(Vec2::splat(2.0)), 0.0, palette().outline);
    p.rect_filled(rect, 0.0, palette().parchment);
    if r.hovered() || r.has_focus() {
        let edge = egui::Stroke::new(2.0, palette().gold);
        p.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Outside);
    }
    p.galley(rect.min + PAD, text, ink);
    r.clicked()
}

/// The bulletin itself: the window's contents.
pub(crate) fn bulletin_section(ui: &mut egui::Ui, game: &Game, briefed: bool) {
    ui.set_width(WIDTH);
    let Some(cfg) = &game.content.world.bureau else {
        return;
    };
    ui.label(crate::style::section_text(&cfg.name));
    let Some(b) = game.bulletin() else {
        ui.label(if game.figures_held() {
            lang::t("bureau.held")
        } else {
            lang::t("bureau.none_yet")
        });
        return;
    };
    let date = |turn| sim::calendar::date_label(game.month_at(turn));
    ui.label(
        RichText::new(lang::fill(
            "bureau.dates",
            &[
                ("covers", &date(b.turn)),
                ("published", &date(game.state.turn)),
            ],
        ))
        .ty(Type::Caption)
        .color(palette().muted),
    );
    ui.add_space(4.0);
    for f in &b.figures {
        let name = game
            .content
            .meter(&f.meter)
            .map_or(f.meter.as_str(), |m| m.name.as_str());
        let line = Type::Lead.size() + 6.0;
        let (row, r) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), line), Sense::hover());
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name}: {}", f.value))
        });
        let p = ui.painter();
        p.text(
            row.left_center(),
            Align2::LEFT_CENTER,
            name,
            Type::Body.font(),
            palette().text,
        );
        p.text(
            row.right_center(),
            Align2::RIGHT_CENTER,
            f.value,
            Type::Lead.font(),
            palette().accent,
        );
        if let Some((seat, said)) = f.contradicts.as_ref().filter(|_| briefed) {
            let (_, role) = advisor_name(game, seat);
            ui.horizontal_top(|ui| {
                // Level with the first line of the words.
                let size = Type::Small.size();
                let line = Type::Small.line_height().unwrap_or(size * 1.3);
                ui.vertical(|ui| {
                    ui.add_space((line - size) / 2.0);
                    icons::icon(ui, icons::Icon::Warn, palette().bad, size);
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(lang::fill(
                            "bureau.contradicts",
                            &[
                                ("role", &role),
                                ("name", &name.to_lowercase()),
                                ("said", &said),
                                ("figure", &f.value),
                            ],
                        ))
                        .ty(Type::Small)
                        .color(palette().bad),
                    )
                    .wrap(),
                );
            });
        }
        ui.add_space(2.0);
    }
    ui.add_space(4.0);
    let note = if game.state.flags.contains(sim::bureau::CAPTURED) {
        lang::t("bureau.captured")
    } else {
        lang::t("bureau.independent")
    };
    ui.label(RichText::new(note).ty(Type::Caption).color(palette().muted));
}
