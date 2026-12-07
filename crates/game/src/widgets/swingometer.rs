//! The top bar's re-election chance: a small swingometer with the winning
//! line marked at the top, the needle on the seats your government would
//! hold, and the chance of keeping office beside it.
//!
//! The chance is a reading of the simulation, not a new rule: it counts the
//! projected election across evenly spaced national swings, as wide as the
//! election-day noise plus a point for every turn still to play.
//! Presentation only: nothing here changes the game.

use super::gauges::{arc, on_arc};
use crate::style::palette;
use eframe::egui::{self, Pos2, Rect, Shape, Stroke, Vec2};
use sim::Game;
use sim::election::Count;

/// Size of the little swingometer.
pub(crate) const SWING: Vec2 = Vec2::new(52.0, 30.0);
const R: f32 = 24.0;
/// Seats either side of the winning line at which the needle hits the end.
const SEAT_RANGE: f32 = 30.0;
/// Swings sampled for the chance.
const SAMPLES: u32 = 41;
/// Extra swing, in approval points, each turn before the election allows.
const SWING_PER_TURN: f32 = 1.0;

/// What the top bar shows about the next election.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Outlook {
    /// 0-100: share of plausible swings in which you keep office.
    pub chance: f32,
    /// Seats your government would hold now: you and your partners if you
    /// would govern, otherwise you and every party willing to join you.
    pub seats: u32,
    pub majority: u32,
    /// How far the vote could still swing either way, in approval points.
    pub spread: f32,
    pub turns_left: u32,
}

impl Outlook {
    pub(crate) fn of(game: &Game) -> Self {
        let cfg = &game.content.world.game;
        let turns_left = cfg.turns_per_term.saturating_sub(game.turn_in_term()) + 1;
        let spread = cfg.election_noise.max(0.0) + SWING_PER_TURN * turns_left as f32;
        let now = game.projected_election(0.0);
        Outlook {
            chance: chance(spread, |s| game.projected_election(s).won),
            seats: reach(&now),
            majority: now.majority,
            spread,
            turns_left,
        }
    }

    /// Where the needle points: 0 = far left (lost), 0.5 = the winning line,
    /// 1 = far right. Exactly a majority sits just right of the line.
    pub(crate) fn needle(&self) -> f32 {
        let margin = self.seats as f32 - self.majority as f32 + 0.5;
        (0.5 + margin / (2.0 * SEAT_RANGE)).clamp(0.0, 1.0)
    }
}

/// Seats you would govern with, or the most you could reach if not.
fn reach(count: &Count) -> u32 {
    if count.won {
        return count.coalition_seats();
    }
    count.yours().seats
        + count
            .parties
            .iter()
            .skip(1)
            .filter(|p| p.willing)
            .map(|p| p.seats)
            .sum::<u32>()
}

/// Percentage of evenly spaced swings in `[-spread, spread]` that `wins`.
fn chance(spread: f32, wins: impl Fn(f32) -> bool) -> f32 {
    let won = (0..SAMPLES)
        .filter(|&i| {
            let t = i as f32 / (SAMPLES - 1) as f32;
            wins(-spread + 2.0 * spread * t)
        })
        .count();
    100.0 * won as f32 / SAMPLES as f32
}

/// Draws the swingometer with its needle at `needle` (0..1).
pub(crate) fn swingometer(ui: &mut egui::Ui, needle: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(SWING, egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let centre = Pos2::new(rect.center().x, rect.max.y - 3.0);
    let plinth = Rect::from_min_max(
        Pos2::new(centre.x - R - 2.0, centre.y - 1.0),
        Pos2::new(centre.x + R + 2.0, centre.y + 3.0),
    );
    painter.rect_filled(plinth, 1.0, palette().wood_dark);
    let mut face = arc(centre, R, 0.0, 1.0);
    face.push(centre);
    painter.add(Shape::convex_polygon(
        face,
        palette().parchment,
        Stroke::NONE,
    ));
    // Losing half red, winning half green, the line between them in ink.
    painter.add(Shape::line(
        arc(centre, R - 4.0, 0.0, 0.5),
        Stroke::new(4.0, palette().ink_bad.gamma_multiply(0.85)),
    ));
    painter.add(Shape::line(
        arc(centre, R - 4.0, 0.5, 1.0),
        Stroke::new(4.0, palette().ink_good.gamma_multiply(0.85)),
    ));
    painter.line_segment(
        [on_arc(centre, R - 9.0, 0.5), on_arc(centre, R + 1.0, 0.5)],
        Stroke::new(1.5, palette().ink),
    );
    painter.add(Shape::line(
        arc(centre, R, 0.0, 1.0),
        Stroke::new(2.0, palette().gold),
    ));
    painter.line_segment(
        [centre, on_arc(centre, R - 5.0, needle)],
        Stroke::new(1.5, palette().ink),
    );
    painter.circle_filled(centre, 2.5, palette().ink);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outlook(seats: u32) -> Outlook {
        Outlook {
            chance: 50.0,
            seats,
            majority: 76,
            spread: 3.0,
            turns_left: 1,
        }
    }

    #[test]
    fn needle_sits_on_the_winning_line() {
        assert!(outlook(75).needle() < 0.5);
        assert!(outlook(76).needle() > 0.5);
        assert_eq!(outlook(0).needle(), 0.0);
        assert_eq!(outlook(151).needle(), 1.0);
    }

    #[test]
    fn chance_counts_the_winning_swings() {
        assert_eq!(chance(3.0, |_| true), 100.0);
        assert_eq!(chance(3.0, |_| false), 0.0);
        // Winning from the middle swing upwards: 21 of 41 samples.
        let c = chance(3.0, |s| s >= 0.0);
        assert!((c - 100.0 * 21.0 / 41.0).abs() < 1e-3);
    }

    #[test]
    fn chance_is_real_for_a_new_game() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let content = sim::Content::load_dir(&dir).expect("content loads");
        let game = Game::new(std::sync::Arc::new(content), 3);
        let o = Outlook::of(&game);
        assert!((0.0..=100.0).contains(&o.chance));
        assert_eq!(o.majority, 76);
        assert!(o.spread > game.content.world.game.election_noise);
    }
}
