//! "The road" on the game-over card: the decisions you took, as a vertical
//! timeline read top to bottom, one row per decision (from
//! [`sim::path`]). Each row gives the date, the dilemma, what you chose
//! and what came of it, in words rather than icons. Long reigns page
//! instead of scrolling; hover a row for its effects and the roads you
//! didn't take.

use crate::style::{Type, TypeExt, palette};
use crate::widgets::icons::{ICON, Icon, icon_px, paint_icon};
use crate::widgets::{bullet, changes_row_in, when};
use eframe::egui::{self, Align2, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use sim::Game;
use sim::path::{DecisionGraph, Link, NodeKind, decision_graph};

/// The whole page: legend, timeline and page buttons.
const HEIGHT: f32 = 360.0;
/// The date column, left of the line.
const DATE_W: f32 = 64.0;
/// Space between rows.
const GAP: f32 = 6.0;

fn line(t: Type, ui: &egui::Ui) -> f32 {
    t.line_height()
        .unwrap_or_else(|| ui.fonts_mut(|f| f.row_height(&t.font())))
}

/// What came of decision `i`, in one line, and whether it led on to a
/// later dilemma (drawn gold) rather than only a delayed consequence.
fn outcome_line(map: &DecisionGraph, i: usize) -> (String, bool) {
    let out = || map.edges.iter().filter(move |e| e.from == i);
    let led: Vec<&str> = out()
        .filter(|e| matches!(e.link, Link::Flag(_) | Link::Followup))
        .map(|e| map.nodes[e.to].title.as_str())
        .collect();
    let later: Vec<&str> = out()
        .filter(|e| e.link == Link::Because)
        .map(|e| map.nodes[e.to].detail.as_str())
        .collect();
    let untaken = out().filter(|e| e.link == Link::Untaken).count();
    let mut parts = Vec::new();
    if !led.is_empty() {
        parts.push(format!("Led to: {}", led.join(", ")));
    }
    if let Some(l) = later.first() {
        parts.push(format!("Later: {l}"));
    }
    if !parts.is_empty() {
        return (parts.join("  ·  "), !led.is_empty());
    }
    let text = match untaken {
        0 => "Nothing more came of it.".to_string(),
        1 => "Another choice would have opened a different road.".to_string(),
        n => format!("Other choices would have opened {n} different roads."),
    };
    (text, false)
}

pub(crate) fn decision_map(ui: &mut egui::Ui, game: &Game) {
    let map = decision_graph(game);
    let decisions = game.state.history.len();
    let pal = palette();
    if decisions == 0 {
        ui.label(RichText::new("You took no decisions.").color(pal.muted));
        return;
    }
    let top = ui.cursor().top();
    ui.label(
        RichText::new("Every decision you took, oldest first, and what came of it. Hover one for its effects.")
            .ty(Type::Caption)
            .color(pal.muted),
    );
    ui.add_space(4.0);

    let (body, small, caption) = (
        line(Type::Body, ui),
        line(Type::Small, ui),
        line(Type::Caption, ui),
    );
    let row_h = body + small + caption + GAP;
    let pager_h = ui.spacing().interact_size.y + 8.0;
    let room = (HEIGHT - (ui.cursor().top() - top) - pager_h).max(row_h);
    let per_page = ((room - 8.0) / row_h).floor().max(1.0) as usize;
    let pages = decisions.div_ceil(per_page);

    let id = ui.scope_id().with("road_page");
    let mut page = crate::memory::game(ui.ctx())
        .get::<usize>(id)
        .unwrap_or(0)
        .min(pages - 1);
    let shown = page * per_page..((page + 1) * per_page).min(decisions);

    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), room), Sense::hover());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, CornerRadius::ZERO, pal.bubble);
    let spine_x = area.left() + DATE_W + 14.0;
    let text_x = spine_x + 14.0;
    let row_top = |k: usize| area.top() + 8.0 + k as f32 * row_h;
    let dot_y = |k: usize| row_top(k) + body * 0.5;

    // The line: dashed in from earlier pages and on to later ones.
    let n = shown.len();
    let first = if page > 0 { area.top() } else { dot_y(0) };
    let last = if page + 1 < pages {
        area.bottom()
    } else {
        dot_y(n - 1)
    };
    painter.line_segment(
        [Pos2::new(spine_x, first), Pos2::new(spine_x, last)],
        Stroke::new(2.0, pal.muted.gamma_multiply(0.5)),
    );

    let mut hovered = None;
    for (k, i) in shown.clone().enumerate() {
        let node = &map.nodes[i];
        debug_assert_eq!(node.kind, NodeKind::Decision);
        let y = row_top(k);
        let row = Rect::from_min_max(
            Pos2::new(area.left(), y - GAP * 0.5),
            Pos2::new(area.right(), y + row_h - GAP * 0.5),
        );
        let resp = ui.interact(row, id.with(i), Sense::hover());
        if resp.hovered() {
            hovered = Some((i, resp.clone()));
        }
        painter.text(
            Pos2::new(spine_x - 12.0, dot_y(k)),
            Align2::RIGHT_CENTER,
            when(game, node.turn),
            Type::Caption.font(),
            pal.muted,
        );
        let ppp = ui.ctx().pixels_per_point();
        let px = icon_px(12.0, ppp);
        let dot = Pos2::new(spine_x, dot_y(k)) - Vec2::splat(ICON as f32 * px / 2.0);
        paint_icon(&painter, Icon::Dot, pal.gold, dot, px, ppp);
        let w = area.right() - text_x - 10.0;
        let put = |ui: &mut egui::Ui, y: f32, _h: f32, text: RichText| {
            let galley = egui::WidgetText::from(text).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                w,
                egui::FontSelection::Default,
            );
            painter.galley(Pos2::new(text_x, y), galley, pal.text);
        };
        put(
            ui,
            y,
            body,
            RichText::new(&node.title)
                .ty(Type::Body)
                .strong()
                .color(pal.text),
        );
        put(
            ui,
            y + body,
            small,
            RichText::new(format!("You chose: {}", node.detail))
                .ty(Type::Small)
                .color(pal.text),
        );
        let (what, led) = outcome_line(&map, i);
        let ink = if led {
            pal.gold
        } else if what.starts_with("Later") {
            pal.echo
        } else {
            pal.muted
        };
        put(
            ui,
            y + body + small,
            caption,
            RichText::new(what).ty(Type::Caption).color(ink),
        );
    }

    // Page buttons, only when the road runs over more than one page.
    ui.add_space(6.0);
    if pages > 1 {
        ui.horizontal(|ui| {
            let w = crate::style::button_group_width(ui, &["Earlier", "Later"]);
            if ui
                .add_enabled(
                    page > 0,
                    crate::style::button("Earlier").min_size(Vec2::new(w, 0.0)),
                )
                .clicked()
            {
                page -= 1;
            }
            ui.label(
                RichText::new(format!("Page {} of {pages}", page + 1))
                    .ty(Type::Caption)
                    .color(pal.muted),
            );
            if ui
                .add_enabled(
                    page + 1 < pages,
                    crate::style::button("Later").min_size(Vec2::new(w, 0.0)),
                )
                .clicked()
            {
                page += 1;
            }
        });
    }
    crate::memory::game(ui.ctx()).set(id, page);

    // `--decision-map` screenshots show the busiest decision's tooltip on
    // the page showing.
    let demo = crate::screenshot::map_first()
        .then(|| {
            shown.clone().max_by_key(|&i| {
                let out = map.edges.iter().filter(|e| e.from == i);
                (
                    out.clone().filter(|e| e.link != Link::Untaken).count(),
                    usize::MAX - i,
                )
            })
        })
        .flatten();
    let inks = (pal.good, pal.bad);
    let tip = |i: usize| {
        let map = &map;
        move |ui: &mut egui::Ui| {
            let n = &map.nodes[i];
            ui.set_max_width(340.0);
            ui.label(RichText::new(&n.title).strong());
            ui.label(
                RichText::new(format!("{}  You chose: {}", when(game, n.turn), n.detail))
                    .ty(Type::Small),
            );
            changes_row_in(ui, &game.content, &n.changes, false, inks);
            let out: Vec<_> = map.edges.iter().filter(|e| e.from == i).collect();
            let mut section = |head: &str, lines: Vec<String>| {
                if lines.is_empty() {
                    return;
                }
                ui.add_space(4.0);
                ui.label(RichText::new(head).ty(Type::Caption).color(pal.muted));
                for l in lines {
                    bullet(
                        ui,
                        RichText::new("•").ty(Type::Caption),
                        RichText::new(l).ty(Type::Caption),
                    );
                }
            };
            section(
                "It led to:",
                out.iter()
                    .filter(|e| matches!(e.link, Link::Flag(_) | Link::Followup))
                    .map(|e| map.nodes[e.to].title.clone())
                    .collect(),
            );
            section(
                "Later, because of it:",
                out.iter()
                    .filter(|e| e.link == Link::Because)
                    .map(|e| map.nodes[e.to].detail.clone())
                    .collect(),
            );
            section(
                "Roads not taken:",
                out.iter()
                    .filter(|e| e.link == Link::Untaken)
                    .map(|e| {
                        format!(
                            "\"{}\" would have brought something else to your desk.",
                            map.nodes[e.to].detail
                        )
                    })
                    .collect(),
            );
        }
    };
    if let Some(i) = demo {
        let k = i - shown.start;
        let at = Pos2::new(area.right() - 340.0, row_top(k) + row_h);
        egui::containers::Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            id.with("demo"),
            at,
        )
        .show(tip(i));
    } else if let Some((i, resp)) = hovered {
        resp.on_hover_ui_at_pointer(tip(i));
    }
}
