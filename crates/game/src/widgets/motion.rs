//! Small motion (#62): meters glide to their new value and flash the change
//! as a floating "+3" / "−5", screens fade in, and a new paper fades onto
//! the classic desk. Reduced motion (#63) and `--screenshot` turn it all
//! off, so a screenshot shows the settled state.
//! Presentation only: nothing here touches the simulation.

use super::{delta_text, icons, trend};
use crate::style::{Type, palette};
use eframe::egui::{self, Align2, Pos2, Rect, Vec2};

/// How long a meter takes to reach its new value, in seconds.
pub(crate) const GLIDE: f32 = 0.4;
/// How long the floating change stays up.
const FLOAT: f64 = 1.2;
/// How long a screen takes to fade in.
const FADE: f64 = 0.3;

fn still_key() -> egui::Id {
    egui::Id::unique("motion_still")
}

/// Screenshots (`--screenshot`) capture the settled state: no motion.
pub(crate) fn set_still(ctx: &egui::Context, on: bool) {
    crate::memory::sitting(ctx).set(still_key(), on);
}

/// No motion now: the player asked for reduced motion, or this is a
/// screenshot run.
pub(crate) fn calm(ctx: &egui::Context) -> bool {
    let on = |key| crate::memory::sitting(ctx).get(key).unwrap_or(false);
    on(super::hemicycle::calm_key()) || on(still_key())
}

/// `target` eased in over [`GLIDE`] seconds from wherever `id` last was
/// in this game.
pub(crate) fn glide(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    let time = if calm(ctx) { 0.0 } else { GLIDE };
    crate::memory::game(ctx).animate(id, target, time)
}

/// What a meter last read, the change that got it there and when.
#[derive(Clone, Copy)]
struct Seen {
    value: i32,
    change: i32,
    at: f64,
}

/// A change to the meter `id` that is still floating: its size and how far
/// through its life it is (0 = just happened, 1 = gone). The first reading
/// of a meter in a game is never a change.
pub(crate) fn change(ctx: &egui::Context, id: egui::Id, value: i32) -> Option<(i32, f32)> {
    let now = ctx.input(|i| i.time);
    let key = id.with("change");
    let seen = crate::memory::game(ctx).get::<Seen>(key);
    let seen = match seen {
        None => Seen {
            value,
            change: 0,
            at: f64::NEG_INFINITY,
        },
        Some(s) if s.value != value => Seen {
            value,
            change: value - s.value,
            at: now,
        },
        Some(s) => s,
    };
    crate::memory::game(ctx).set(key, seen);
    let age = life(now, seen.at, FLOAT)?;
    if seen.change == 0 || calm(ctx) {
        return None;
    }
    ctx.request_repaint();
    Some((seen.change, age))
}

/// How far (0..1) through a `span`-second life that started at `at` we are
/// at `now`, or `None` once it is over.
fn life(now: f64, at: f64, span: f64) -> Option<f32> {
    let t = (now - at) / span;
    (0.0..1.0).contains(&t).then_some(t as f32)
}

/// Flash `rect` green or red and float the change up from its right edge,
/// fading as it rises. With hidden stats the change is shown as pixel
/// arrows from the icon sheet.
pub(crate) fn paint_change(ui: &egui::Ui, rect: Rect, change: i32, age: f32, hidden: bool) {
    let colour = if change > 0 {
        palette().good
    } else {
        palette().bad
    };
    let fade = 1.0 - age;
    let flash = (1.0 - age * 3.0).max(0.0);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("meter_changes"),
    ));
    if flash > 0.0 {
        painter.rect_filled(rect.expand(2.0), 0.0, colour.gamma_multiply(0.35 * flash));
    }
    let pos = Pos2::new(rect.right() - 2.0, rect.top()) - Vec2::new(0.0, 14.0 * age);
    if hidden {
        // Pixel arrows from the icon sheet, right-aligned like the number.
        let (Some(icon), n) = trend::arrows(change, true) else {
            return;
        };
        let ppp = ui.ctx().pixels_per_point();
        let px = icons::icon_px(Type::Body.size() * 0.8, ppp);
        let side = icons::ICON as f32 * px;
        for k in 0..n {
            let at = Pos2::new(pos.x - side * (n - k) as f32, pos.y - side);
            icons::paint_icon_faded(&painter, icon, colour, at, (px, ppp), fade);
        }
        return;
    }
    let text = delta_text(change).replace('-', "−");
    painter.text(
        pos + Vec2::splat(1.0),
        Align2::RIGHT_BOTTOM,
        &text,
        Type::Body.font(),
        crate::style::shade(255).gamma_multiply(0.6 * fade),
    );
    painter.text(
        pos,
        Align2::RIGHT_BOTTOM,
        text,
        Type::Body.font(),
        colour.gamma_multiply(fade),
    );
}

/// How far (0..1) the thing in `slot` has faded in since it last became
/// `key`. 1 once settled or when there is no motion.
pub(crate) fn arrival(ctx: &egui::Context, slot: &str, key: egui::Id) -> f32 {
    let now = ctx.input(|i| i.time);
    let id = egui::Id::unique(("arrival", slot));
    let (last, at) = crate::memory::sitting(ctx)
        .get::<(egui::Id, f64)>(id)
        .unwrap_or((key, f64::NEG_INFINITY));
    let at = if last == key { at } else { now };
    crate::memory::sitting(ctx).set(id, (key, at));
    if calm(ctx) {
        return 1.0;
    }
    match life(now, at, FADE) {
        Some(t) => {
            ctx.request_repaint();
            // Ease out: quick at first, gentle at the end.
            1.0 - (1.0 - t).powi(2)
        }
        None => 1.0,
    }
}

/// Fade the whole window in from the background, `t` of the way (1 = done).
pub(crate) fn fade_in(ctx: &egui::Context, t: f32) {
    if t >= 1.0 {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("screen_fade"),
    ));
    painter.rect_filled(
        ctx.content_rect(),
        0.0,
        palette().wood_dark.gamma_multiply(1.0 - t),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn life_runs_from_zero_to_one_then_ends() {
        assert_eq!(life(10.0, 10.0, 2.0), Some(0.0));
        assert_eq!(life(11.0, 10.0, 2.0), Some(0.5));
        assert_eq!(life(12.0, 10.0, 2.0), None);
        assert_eq!(life(5.0, f64::NEG_INFINITY, 2.0), None);
    }

    #[test]
    fn a_change_floats_only_after_the_first_reading() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("treasury");
        assert_eq!(change(&ctx, id, 50), None);
        assert_eq!(change(&ctx, id, 50), None);
        assert_eq!(change(&ctx, id, 45), Some((-5, 0.0)));
        // Reduced motion: the change is not shown.
        super::super::set_reduced_motion(&ctx, true);
        assert_eq!(change(&ctx, id, 48), None);
    }

    #[test]
    fn arrival_is_settled_when_calm_and_fresh_otherwise() {
        let ctx = egui::Context::default();
        let a = egui::Id::unique("a");
        let b = egui::Id::unique("b");
        assert_eq!(arrival(&ctx, "screen", a), 1.0);
        assert_eq!(arrival(&ctx, "screen", b), 0.0);
        set_still(&ctx, true);
        assert_eq!(arrival(&ctx, "screen", a), 1.0);
    }

    #[test]
    fn a_second_game_shows_no_change_from_the_first() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("treasury");
        assert_eq!(change(&ctx, id, 20), None);
        assert_eq!(glide(&ctx, id, 0.2), 0.2);
        // The next game's meters start where they are: no flash, no glide.
        crate::memory::new_game(&ctx);
        assert_eq!(change(&ctx, id, 50), None);
        assert_eq!(glide(&ctx, id, 0.5), 0.5);
        // In the same game, both move.
        assert_eq!(change(&ctx, id, 45), Some((-5, 0.0)));
        assert!(glide(&ctx, id, 0.4) > 0.4);
    }
}
