//! The decision map on the game-over card: the road you took through the
//! decision tree (from [`sim::path`]), drawn with the painter. Drag to pan,
//! scroll to zoom, hover a node for the dilemma, your choice, its effects
//! and what it led to. Roads not taken show faded, as "???".

use crate::style::{Type, TypeExt, palette};
use crate::widgets::{changes_row_in, when};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind,
    Vec2, epaint::QuadraticBezierShape,
};
use sim::Game;
use sim::path::{DecisionGraph, Link, NodeKind, decision_graph};

const DX: f32 = 150.0;
const NODE: Vec2 = Vec2::new(124.0, 34.0);
const LANE: f32 = 62.0;
const STACK: f32 = 30.0;
const HEIGHT: f32 = 360.0;

#[derive(Clone, Copy)]
struct View {
    pan: Vec2,
    zoom: f32,
}

/// Where each node sits, in map units (decisions along y = 0, echoes
/// below, roads not taken above).
fn layout(map: &DecisionGraph, decisions: usize) -> Vec<Pos2> {
    let mut pos = vec![Pos2::ZERO; map.nodes.len()];
    for (i, p) in pos.iter_mut().enumerate().take(decisions) {
        *p = Pos2::new(i as f32 * DX, 0.0);
    }
    let mut below = vec![0usize; decisions.max(1)];
    let mut above = vec![0usize; decisions.max(1)];
    for (i, n) in map.nodes.iter().enumerate().skip(decisions) {
        match n.kind {
            NodeKind::Echo => {
                // Just after the last decision taken on or before its turn.
                let col = map.nodes[..decisions]
                    .iter()
                    .rposition(|d| d.turn <= n.turn)
                    .unwrap_or(0);
                let k = below[col];
                below[col] += 1;
                pos[i] = Pos2::new(col as f32 * DX + DX * 0.5, LANE + k as f32 * STACK);
            }
            NodeKind::Unseen => {
                let from = map.edges.iter().find(|e| e.to == i).map_or(0, |e| e.from);
                let k = above[from];
                above[from] += 1;
                pos[i] = Pos2::new(
                    from as f32 * DX + DX * 0.25,
                    -LANE - 10.0 - k as f32 * (NODE.y + 6.0),
                );
            }
            NodeKind::Decision => {}
        }
    }
    pos
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

pub(crate) fn decision_map(ui: &mut egui::Ui, game: &Game) {
    let map = decision_graph(game);
    let decisions = game.state.history.len();
    let pal = palette();
    if decisions == 0 {
        ui.label(RichText::new("You took no decisions.").color(pal.muted));
        return;
    }
    ui.label(
        RichText::new("Drag to move, scroll to zoom, hover a decision to see what it led to.")
            .ty(Type::Caption)
            .color(pal.muted),
    );
    let pos = layout(&map, decisions);

    let id = ui.scope_id().with("decision_map_view");
    let mut view = ui.data(|d| d.get_temp::<View>(id)).unwrap_or(View {
        pan: Vec2::new(NODE.x * 0.5 + 12.0, HEIGHT * 0.45),
        zoom: 1.0,
    });
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::drag());
    view.pan += resp.drag_delta();
    if resp.hovered() {
        let (scroll, pointer) = ui.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos()));
        if scroll != 0.0
            && let Some(p) = pointer
        {
            let old = view.zoom;
            view.zoom = (old * (1.0 + scroll * 0.002)).clamp(0.35, 2.0);
            // Zoom about the pointer.
            let at = p - rect.min;
            view.pan = at - (at - view.pan) * (view.zoom / old);
            ui.ctx().input_mut(|i| {
                i.smooth_scroll_delta = Vec2::ZERO;
            });
        }
    }
    ui.data_mut(|d| d.insert_temp(id, view));

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), pal.bubble);
    let to_screen = |p: Pos2| rect.min + view.pan + p.to_vec2() * view.zoom;
    let z = view.zoom;
    let size = NODE * z;

    // The spine: your decisions in order.
    for i in 1..decisions {
        painter.line_segment(
            [to_screen(pos[i - 1]), to_screen(pos[i])],
            Stroke::new(2.0 * z, pal.muted.gamma_multiply(0.35)),
        );
    }
    // Links.
    for e in &map.edges {
        let (a, b) = (to_screen(pos[e.from]), to_screen(pos[e.to]));
        match &e.link {
            Link::Flag(_) | Link::Followup => {
                let a = a - Vec2::new(0.0, size.y * 0.5);
                let b = b - Vec2::new(0.0, size.y * 0.5);
                let span = (e.to - e.from) as f32;
                let mid = Pos2::new((a.x + b.x) * 0.5, a.y - (18.0 + 14.0 * span.min(8.0)) * z);
                painter.add(QuadraticBezierShape::from_points_stroke(
                    [a, mid, b],
                    false,
                    Color32::TRANSPARENT,
                    Stroke::new(1.6 * z, pal.gold.gamma_multiply(0.85)),
                ));
                painter.circle_filled(b, 3.0 * z, pal.gold);
            }
            Link::Because => {
                painter.line_segment(
                    [a + Vec2::new(0.0, size.y * 0.5), b],
                    Stroke::new(1.2 * z, pal.echo.gamma_multiply(0.7)),
                );
            }
            Link::Untaken => {
                painter.extend(Shape::dashed_line(
                    &[
                        a - Vec2::new(0.0, size.y * 0.5),
                        b + Vec2::new(0.0, size.y * 0.5),
                    ],
                    Stroke::new(1.0 * z, pal.muted.gamma_multiply(0.5)),
                    5.0 * z,
                    4.0 * z,
                ));
            }
        }
    }

    // Nodes, noting which one is under the pointer.
    let font = crate::style::body_font((12.0 * z).max(6.0));
    let hover = resp.hover_pos();
    let mut hovered = None;
    for (i, n) in map.nodes.iter().enumerate() {
        let c = to_screen(pos[i]);
        let r = match n.kind {
            NodeKind::Echo => Rect::from_center_size(c, Vec2::splat(14.0 * z)),
            _ => Rect::from_center_size(c, size),
        };
        if !r.expand(60.0).intersects(rect) {
            continue;
        }
        if hover.is_some_and(|h| r.contains(h)) {
            hovered = Some(i);
        }
        let lit = hovered == Some(i);
        match n.kind {
            NodeKind::Decision => {
                painter.rect_filled(r, CornerRadius::same(3), pal.card);
                painter.rect_stroke(
                    r,
                    CornerRadius::same(3),
                    Stroke::new(if lit { 2.5 } else { 1.5 } * z, pal.gold),
                    StrokeKind::Inside,
                );
                painter.text(
                    r.center() - Vec2::new(0.0, 6.0 * z),
                    Align2::CENTER_CENTER,
                    short(&n.title, 18),
                    font.clone(),
                    pal.text,
                );
                painter.text(
                    r.center() + Vec2::new(0.0, 8.0 * z),
                    Align2::CENTER_CENTER,
                    when(game, n.turn),
                    crate::style::body_font((10.0 * z).max(5.0)),
                    pal.muted,
                );
            }
            NodeKind::Echo => {
                painter.circle_filled(c, if lit { 8.0 } else { 6.0 } * z, pal.echo);
            }
            NodeKind::Unseen => {
                painter.rect_filled(r, CornerRadius::same(3), pal.card.gamma_multiply(0.4));
                painter.rect_stroke(
                    r,
                    CornerRadius::same(3),
                    Stroke::new(
                        1.0 * z,
                        pal.muted.gamma_multiply(if lit { 0.9 } else { 0.5 }),
                    ),
                    StrokeKind::Inside,
                );
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "???",
                    font.clone(),
                    pal.muted.gamma_multiply(0.7),
                );
            }
        }
    }

    // `--decision-map` screenshots show the busiest decision's tooltip
    // wherever the pointer is.
    let demo = crate::screenshot::map_first()
        .then(|| {
            (0..decisions).max_by_key(|&i| {
                let out = map.edges.iter().filter(|e| e.from == i);
                let chains = out
                    .clone()
                    .filter(|e| matches!(e.link, Link::Flag(_) | Link::Followup))
                    .count();
                (chains, out.count(), usize::MAX - i)
            })
        })
        .flatten();
    let Some(i) = demo.or(hovered) else {
        return;
    };
    let n = &map.nodes[i];
    let inks = (pal.good, pal.bad);
    let tip = |ui: &mut egui::Ui| {
        ui.set_max_width(320.0);
        match n.kind {
            NodeKind::Decision => {
                ui.label(RichText::new(&n.title).strong());
                ui.label(
                    RichText::new(format!("{}  You chose: {}", when(game, n.turn), n.detail))
                        .ty(Type::Small),
                );
                changes_row_in(ui, &game.content, &n.changes, false, inks);
                let led: Vec<String> = map
                    .edges
                    .iter()
                    .filter(|e| e.from == i)
                    .filter_map(|e| match &e.link {
                        Link::Flag(_) | Link::Followup => Some(map.nodes[e.to].title.clone()),
                        Link::Because => Some(format!("because of it: {}", map.nodes[e.to].detail)),
                        Link::Untaken => None,
                    })
                    .collect();
                if !led.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("It led to:")
                            .ty(Type::Caption)
                            .color(pal.muted),
                    );
                    for l in led {
                        ui.label(RichText::new(format!("• {l}")).ty(Type::Caption));
                    }
                }
            }
            NodeKind::Echo => {
                ui.label(
                    RichText::new(format!("{}  because of {}", when(game, n.turn), n.title))
                        .ty(Type::Caption)
                        .color(pal.echo),
                );
                ui.label(RichText::new(&n.detail).ty(Type::Small));
                changes_row_in(ui, &game.content, &n.changes, false, inks);
            }
            NodeKind::Unseen => {
                ui.label(RichText::new("A road not taken").strong());
                ui.label(
                    RichText::new(format!(
                        "Had you chosen \"{}\", something else would have reached your desk.",
                        n.detail
                    ))
                    .ty(Type::Small)
                    .color(pal.muted),
                );
            }
        }
    };
    if demo.is_none() {
        resp.on_hover_ui_at_pointer(tip);
    } else {
        let at = to_screen(pos[i]) + Vec2::new(size.x * 0.3, size.y * 0.5);
        egui::containers::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), resp.id, at)
            .show(tip);
    }
}
