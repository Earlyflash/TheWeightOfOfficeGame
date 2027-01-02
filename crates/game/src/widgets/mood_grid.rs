//! "The mood of the country" (#234): each voter type's mood in each region,
//! as the ministers' own mood badges, in a window opened from "Your voters"
//! in the nation panel. The badges say no more than the meters' words do;
//! numbers join them only when exact stats are shown. With "Ministers brief
//! the numbers" on, a whole row is off by as much as its minister is.

use super::mood::{MOOD, paint_mood};
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{self, FontId, Rect, RichText, Sense, Vec2, pos2, vec2};
use sim::content::{FACTION_BANDS, band_index};
use sim::{Game, MeterDef};

/// Least width of a region's column.
const COLUMN: f32 = 84.0;
/// Height of a voter type's row.
const ROW: f32 = 34.0;
/// Points per art pixel of a badge.
const PX: f32 = 2.0;

fn hover() -> &'static str {
    lang::t("mood.hint")
}

/// Whether there is a grid to show: regions with voters in them.
fn has_regions(game: &Game) -> bool {
    !game.content.world.election.regions.is_empty()
}

/// The slip beside the "Your voters" heading. Returns whether it was clicked.
pub(super) fn slip(ui: &mut egui::Ui, game: &Game, heading: Rect) -> bool {
    let words = [
        lang::t("mood.slip").to_string(),
        lang::t("mood.slip_short").to_string(),
    ];
    has_regions(game)
        && super::bureau::paper_slip(ui, "mood-slip", heading, &words, palette().ink, hover())
}

/// The same way in from the "Faction approval" heading, which leaves room
/// for a badge only.
pub(super) fn badge_button(ui: &mut egui::Ui, game: &Game, heading: Rect) -> bool {
    if !has_regions(game) {
        return false;
    }
    let size = MOOD as f32 * PX;
    let min = pos2(
        ui.max_rect().right() - size,
        heading.center().y - size / 2.0,
    );
    let rect = Rect::from_min_size(min, Vec2::splat(size));
    let r = ui
        .interact(rect, egui::Id::unique("mood-badge"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang::t("mood.title")));
    let ppp = ui.ctx().pixels_per_point();
    let drawn = paint_mood(ui.painter(), 2, rect.min, PX, ppp);
    if r.hovered() || r.has_focus() {
        let edge = egui::Stroke::new(2.0, palette().gold);
        (ui.painter()).rect_stroke(drawn, 0.0, edge, egui::StrokeKind::Outside);
    }
    r.clicked()
}

/// What the grid shows for `f`'s voters in `region`: their approval as the
/// player's world sees it. `None` where none of them live.
fn cell(game: &Game, f: &MeterDef, region: &str, briefed: bool) -> Option<i32> {
    let truth =
        game.approval_among(|g| g.faction == f.id && g.region.as_deref() == Some(region))?;
    let told = if briefed {
        game.reported(&f.id) - game.value(&f.id)
    } else {
        0
    };
    Some((truth.round() as i32 + told).clamp(f.min, f.max))
}

/// Which of the four badges a type's approval earns.
fn badge(f: &MeterDef, value: i32) -> usize {
    band_index(value, f.band_floor(), f.max, FACTION_BANDS.len())
}

/// The window's contents.
pub(crate) fn mood_grid(ui: &mut egui::Ui, game: &Game, hidden: bool, briefed: bool) {
    let content = &game.content;
    let regions = &content.world.election.regions;
    let types: Vec<&MeterDef> = (content.world.factions.iter())
        .filter(|f| f.votes())
        .collect();
    let small = Type::Small.font();
    let body = Type::Body.font();
    let wide = |ui: &egui::Ui, text: &str, font: &FontId| {
        (ui.painter()
            .layout_no_wrap(text.into(), font.clone(), palette().text))
        .size()
        .x
    };
    // Columns share one width: room for the longest word of any region.
    let names = types.iter().map(|f| wide(ui, &f.name, &body));
    let left = names.fold(0.0, f32::max) + 14.0;
    let longest = regions.iter().flat_map(|r| r.name.split(' '));
    let column = longest
        .map(|w| wide(ui, w, &small) + 10.0)
        .fold(COLUMN, f32::max);
    let width = left + column * regions.len() as f32;
    ui.set_width(width);

    let heads: Vec<_> = regions
        .iter()
        .map(|r| {
            let mut job = egui::text::LayoutJob::simple(
                r.name.clone(),
                small.clone(),
                palette().muted,
                column - 8.0,
            );
            job.halign = egui::Align::Center;
            ui.painter().layout_job(job)
        })
        .collect();
    let head_h = heads.iter().map(|g| g.size().y).fold(0.0, f32::max) + 6.0;
    let (head, _) = ui.allocate_exact_size(vec2(width, head_h), Sense::hover());
    for (n, g) in heads.into_iter().enumerate() {
        let x = head.left() + left + column * (n as f32 + 0.5);
        let y = head.bottom() - 6.0 - g.size().y;
        ui.painter().galley(pos2(x, y), g, palette().muted);
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    let ppp = ui.ctx().pixels_per_point();
    for (i, f) in types.iter().enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
        if i % 2 == 0 {
            (ui.painter()).rect_filled(row, 0.0, palette().text.gamma_multiply(0.05));
        }
        ui.painter().text(
            row.left_center() + vec2(6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &f.name,
            body.clone(),
            palette().text,
        );
        for (n, r) in regions.iter().enumerate() {
            let at = Rect::from_min_size(
                pos2(row.left() + left + column * n as f32, row.top()),
                vec2(column, ROW),
            );
            let value = cell(game, f, &r.id, briefed);
            let tip = match value {
                None => lang::fill(
                    "mood.nobody",
                    &[("voters", &f.name.to_lowercase()), ("region", &r.within())],
                ),
                Some(v) => {
                    let word = FACTION_BANDS[badge(f, v)];
                    let number = if hidden {
                        String::new()
                    } else {
                        format!(" ({v})")
                    };
                    lang::fill(
                        "mood.cell",
                        &[
                            ("voters", &f.name),
                            ("region", &r.within()),
                            ("mood", &word),
                            ("number", &number),
                        ],
                    )
                }
            };
            let resp = ui.interact(at, ui.scope_id().with(("mood", i, n)), Sense::hover());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &tip));
            resp.on_hover_text(&tip);
            let Some(v) = value else {
                ui.painter().text(
                    at.center(),
                    egui::Align2::CENTER_CENTER,
                    "–",
                    body.clone(),
                    palette().muted,
                );
                continue;
            };
            let size = MOOD as f32 * PX;
            let number = (!hidden).then(|| {
                (ui.painter()).layout_no_wrap(v.to_string(), body.clone(), palette().text)
            });
            let extra = number.as_ref().map_or(0.0, |g| g.size().x + 6.0);
            let min = at.center() - vec2(size + extra, size) / 2.0;
            let drawn = paint_mood(ui.painter(), badge(f, v), min, PX, ppp);
            if let Some(g) = number {
                let y = at.center().y - g.size().y / 2.0;
                ui.painter()
                    .galley(pos2(drawn.right() + 6.0, y), g, palette().text);
            }
        }
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (n, word) in FACTION_BANDS.iter().enumerate() {
            let size = Vec2::splat(MOOD as f32 * PX);
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            paint_mood(ui.painter(), n, r.min, PX, ppp);
            ui.label(
                RichText::new(*word)
                    .ty(Type::Caption)
                    .color(palette().muted),
            );
            ui.add_space(8.0);
        }
    });
    let note = if briefed {
        lang::t("mood.briefed")
    } else {
        lang::t("mood.heard")
    };
    ui.label(RichText::new(note).ty(Type::Caption).color(palette().muted));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn game() -> Game {
        let dir = sim::find_content_dir().expect("content");
        Game::new(Arc::new(sim::Content::load_dir(dir).expect("loads")), 3)
    }

    #[test]
    fn moods_differ_by_region_once_your_record_moves() {
        let mut g = game();
        let content = Arc::clone(&g.content);
        let f = content.meter("farmers").expect("farmers");
        let at = |g: &Game, r: &str| cell(g, f, r, false);
        assert_eq!(at(&g, "varn_valley"), at(&g, "kessel"));
        assert_eq!(at(&g, "capital"), None, "no farmers there");
        g.state.records.insert("tradition".into(), 100);
        assert!(at(&g, "varn_valley") > at(&g, "kessel"));
    }

    #[test]
    fn a_briefed_row_is_off_by_what_the_minister_shaded() {
        for seed in 0..20 {
            let g = Game::new(Arc::clone(&game().content), seed);
            for f in g.content.world.factions.iter().filter(|f| f.votes()) {
                let off = g.reported(&f.id) - g.value(&f.id);
                let (told, truth) = (cell(&g, f, "north", true), cell(&g, f, "north", false));
                assert_eq!(told, truth.map(|v| (v + off).clamp(f.min, f.max)));
            }
        }
    }
}
