//! Breaking news: an urgent dilemma arrives as a newspaper that spins onto
//! the desk, and a countdown bar runs under it. When the bar empties the
//! game takes the dilemma's default option ([`sim::Game::time_out`]).
//!
//! The sim has no clock. The countdown lives here, in egui memory, and only
//! runs while the game is in front of the player (not while paused or on
//! the phone to the pollsters). The "Countdown timers" option turns it off.

use super::View;
use crate::lang;
use crate::style::{Type, TypeExt, pixel_font};
use crate::style::{large_text, palette};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2};
use eframe::egui::{epaint::TextShape, vec2};
use sim::Game;

/// How long the newspaper takes to spin in, in seconds.
const SPIN: f32 = 0.8;
/// Height of the landed newspaper.
const PAPER_H: f32 = 74.0;
/// Its height on the packed layout for short windows (#289): the rules
/// under the headline close up, the type stays the same size.
const PAPER_H_COMPACT: f32 = 64.0;
/// Its height in large text on a narrow packed desk: the rules under the
/// headline go too (#672).
const PAPER_H_TIGHT: f32 = 52.0;

/// Draws the newspaper and the countdown for an urgent dilemma. Returns true
/// once time has run out. Does nothing for an ordinary dilemma.
pub(crate) fn breaking_news(ui: &mut egui::Ui, game: &Game, view: View) -> bool {
    let (Some(d), Some(u)) = (game.current_dilemma(), game.urgent()) else {
        return false;
    };
    // Kept per game: a second game in the same sitting gets the full time
    // (#500).
    let key = egui::Id::unique(("urgent-clock", d.id.as_str(), game.state.turn));
    let dt = ui.ctx().input(|i| i.stable_dt).min(0.1);
    // Screenshots and reduced motion skip the spin: the paper has landed.
    let start = if view.still || view.reduced_motion {
        SPIN
    } else {
        0.0
    };
    let mut elapsed: f32 = crate::memory::game(ui.ctx()).get(key).unwrap_or(start);
    // The spin-in always plays; the countdown only when timers are on.
    let running = !view.paused && (elapsed < SPIN || !view.no_timers);
    if running {
        elapsed += dt;
        crate::memory::game(ui.ctx()).set(key, elapsed);
        ui.ctx().request_repaint();
    }

    let width = ui.available_width();
    let paper_h = match (view.compact, view.narrow && large_text()) {
        (true, true) => PAPER_H_TIGHT,
        (true, false) => PAPER_H_COMPACT,
        _ => PAPER_H,
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width, paper_h), egui::Sense::hover());
    let t = (elapsed / SPIN).clamp(0.0, 1.0);
    if t < 1.0 {
        // Fly in from the middle of the screen, spinning, growing as it comes.
        let ease = 1.0 - (1.0 - t).powi(3);
        let screen = ui.ctx().content_rect();
        let centre = screen.center().lerp(rect.center(), ease);
        let scale = 0.25 + 0.75 * ease;
        let angle = (1.0 - ease) * std::f32::consts::TAU * 1.5 - 0.03;
        let painter = ui
            .ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Foreground, key));
        newspaper(
            &painter,
            centre,
            rect.size() * scale,
            angle,
            &d.title,
            scale,
        );
    } else {
        // A flatter tilt on the packed layout, whose slimmer margins would
        // let the paper's corners poke past the sheet.
        let tilt = if view.compact { -0.012 } else { -0.03 };
        newspaper(
            ui.painter(),
            rect.center(),
            rect.size(),
            tilt,
            &d.title,
            1.0,
        );
    }
    ui.add_space(if view.compact { 4.0 } else { 8.0 });

    if view.no_timers {
        return false;
    }
    let total = u.seconds as f32;
    let left = (total - (elapsed - SPIN).max(0.0)).max(0.0);
    countdown(ui, game, left / total, left, view);
    left <= 0.0
}

/// A newspaper front page centred on `c`, turned by `angle` radians.
fn newspaper(painter: &egui::Painter, c: Pos2, size: Vec2, angle: f32, headline: &str, k: f32) {
    let rot = egui::emath::Rot2::from_angle(angle);
    let at = |x: f32, y: f32| c + rot * vec2(x, y);
    let (hw, hh) = (size.x / 2.0, size.y / 2.0);
    let corners = |dx: f32, dy: f32, w: f32, h: f32| {
        vec![
            at(-w + dx, -h + dy),
            at(w + dx, -h + dy),
            at(w + dx, h + dy),
            at(-w + dx, h + dy),
        ]
    };
    painter.add(Shape::convex_polygon(
        corners(5.0 * k, 5.0 * k, hw, hh),
        crate::style::shade(120),
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        corners(0.0, 0.0, hw, hh),
        palette().parchment,
        Stroke::new(2.0 * k, palette().ink),
    ));
    // Masthead band and column rules.
    painter.add(Shape::convex_polygon(
        corners(0.0, -hh + 11.0 * k, hw - 4.0 * k, 7.0 * k),
        palette().ink,
        Stroke::NONE,
    ));
    let rules = [hh - 14.0 * k, hh - 8.0 * k];
    for y in rules.into_iter().filter(|_| size.y >= PAPER_H_COMPACT * k) {
        painter.line_segment(
            [at(-hw + 10.0 * k, y), at(hw - 10.0 * k, y)],
            Stroke::new(1.5 * k, palette().ink.gamma_multiply(0.35)),
        );
    }
    text(
        painter,
        at(0.0, -hh + 11.0 * k),
        angle,
        lang::t("breaking.masthead"),
        pixel_font(10.0 * k),
        palette().parchment,
        true,
    );
    text(
        painter,
        at(-hw + 14.0 * k, 6.0 * k),
        angle,
        lang::t("breaking.title"),
        pixel_font(22.0 * k),
        palette().stamp,
        false,
    );
    text(
        painter,
        at(-hw + 160.0 * k, 6.0 * k),
        angle,
        &headline.to_uppercase(),
        pixel_font(20.0 * k),
        palette().ink,
        false,
    );
}

/// Paints `s` turned by `angle`, centred on `pos` or with its left-centre
/// there.
fn text(
    painter: &egui::Painter,
    pos: Pos2,
    angle: f32,
    s: &str,
    font: FontId,
    color: Color32,
    centred: bool,
) {
    let galley = painter.layout_no_wrap(s.to_owned(), font, color);
    let size = galley.size();
    let offset = if centred {
        vec2(-size.x / 2.0, -size.y / 2.0)
    } else {
        vec2(0.0, -size.y / 2.0)
    };
    let corner = pos + egui::emath::Rot2::from_angle(angle) * offset;
    painter.add(TextShape::new(corner, galley, color).with_angle(angle));
}

/// The shortest the countdown bar may be with its words beside it.
const SHORTEST_BAR: f32 = 160.0;

/// The countdown bar: full at the start, empty when events decide. The
/// packed layout (#289) sets the words beside the bar instead of under it,
/// a line less, unless the desk is so narrow that they leave the bar too
/// little room.
fn countdown(ui: &mut egui::Ui, game: &Game, frac: f32, left: f32, view: View) {
    let fallback = game
        .urgent()
        .and_then(|u| u.default_option.checked_sub(1))
        .and_then(|i| game.current_dilemma()?.options.get(i))
        .map_or("", |c| c.label.as_str());
    let words = egui::RichText::new(lang::fill(
        "breaking.countdown",
        &[
            ("seconds", &format!("{:.0}", left.ceil())),
            ("fallback", &fallback),
        ],
    ))
    .ty(Type::Small)
    .color(palette().muted);
    let words = egui::WidgetText::from(words);
    let wide = (words.clone())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            Type::Small.font(),
        )
        .size()
        .x;
    let beside = ui.available_width() - wide - ui.spacing().item_spacing.x >= SHORTEST_BAR;
    if view.compact && (!view.narrow || beside) {
        ui.horizontal(|ui| {
            ui.label(words);
            bar(ui, frac);
        });
        ui.add_space(2.0);
        return;
    }
    bar(ui, frac);
    ui.add_space(3.0);
    ui.label(words);
    ui.add_space(if view.compact { 2.0 } else { 6.0 });
}

/// The bar itself, as wide as the room left, emptying from the right.
fn bar(ui: &mut egui::Ui, frac: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 14.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, palette().ink.gamma_multiply(0.5));
    let fill = if frac > 0.5 {
        palette().gold
    } else if frac > 0.2 {
        palette().ember
    } else {
        palette().bad
    };
    let bar = Rect::from_min_size(rect.min, vec2(rect.width() * frac.clamp(0.0, 1.0), 14.0));
    p.rect_filled(bar, 0.0, fill);
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.5, palette().ink),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_game_gets_the_full_countdown() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        // Plays `frames` frames of the desk; true once time has run out.
        let play = |game: &Game, frames: usize| {
            (0..frames).any(|_| {
                let mut out_of_time = false;
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    out_of_time = breaking_news(ui, game, View::default());
                });
                out.textures_delta.clear();
                out_of_time
            })
        };
        let dir = sim::find_content_dir().expect("content");
        let content = std::sync::Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let urgent = |seed: u64| {
            let mut g = Game::new(content.clone(), seed);
            let d = content.dilemmas.iter().find(|d| d.urgent.is_some());
            g.state.current = Some(d.expect("an urgent dilemma").id.clone());
            g
        };
        let first = urgent(1);
        let seconds = first.urgent().expect("urgent").seconds as usize;
        // A frame counts for 0.1 seconds at most, so this many can't run
        // the clock out, and at 60 a second twice the time surely does.
        assert!(!play(&first, seconds * 10));
        assert!(play(&first, seconds * 60 * 2));
        // Same sitting, same turn, same dilemma, another game: a full clock.
        crate::memory::new_game(&ctx);
        assert!(!play(&urgent(2), seconds * 10));
    }
}
