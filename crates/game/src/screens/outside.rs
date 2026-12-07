//! The view from the office window (#68): the capital through the seasons,
//! and the country's mood in the street below. Snow lies on the roofs from
//! December to February, the tree by the window blossoms, leafs and turns;
//! a low Stability greys the sky with rain (and smoke once things boil
//! over), an angry faction marches with banners, an election poster goes
//! up in the run-up to the vote, and fireworks light the sky on a win.
//!
//! Presentation only: worked out from the game state each frame, drawn
//! without animation (so screenshots stay byte-stable), and never fed back
//! into the simulation.

use super::title_scene::{Canvas, h2, lerp};
use crate::style::palette;
use eframe::egui::Color32;
use sim::Game;

/// The season of a month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Season {
    Winter,
    Spring,
    #[default]
    Summer,
    Autumn,
}

impl Season {
    /// The season of `month` (months since January, Year 1).
    pub(crate) fn of_month(month: u32) -> Season {
        match month % 12 {
            11 | 0 | 1 => Season::Winter,
            2..=4 => Season::Spring,
            5..=7 => Season::Summer,
            _ => Season::Autumn,
        }
    }
}

/// The sky over the capital, from the Stability meter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Weather {
    #[default]
    Clear,
    /// Stability is low: a grey sky and rain.
    Grey,
    /// Stability is boiling over: rain, and smoke over the rooftops.
    Smoke,
}

/// Everything the window shows beyond the time of day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Outside {
    pub season: Season,
    pub weather: Weather,
    /// A faction is very angry: banners in the street.
    pub protest: bool,
    /// The election is at most a quarter away: a poster on the wall.
    pub poster: bool,
    /// The game ended in a win.
    pub fireworks: bool,
}

/// Stability (as a share of its range) at or below which the sky greys.
const GREY_BELOW: f32 = 0.35;
/// ... and at or below which smoke rises over the city.
const SMOKE_BELOW: f32 = 0.2;
/// A faction's approval (share of its range) at or below which it marches.
const PROTEST_BELOW: f32 = 0.25;
/// Months before the election that the posters go up.
const POSTER_MONTHS: u32 = 3;

impl Outside {
    pub(crate) fn of(game: &Game) -> Outside {
        let share = |m: &sim::MeterDef| {
            let span = (m.max - m.min).max(1) as f32;
            (game.value(&m.id) - m.min) as f32 / span
        };
        let stability = game.content.meter("stability").map_or(1.0, share);
        let weather = if stability <= SMOKE_BELOW {
            Weather::Smoke
        } else if stability <= GREY_BELOW {
            Weather::Grey
        } else {
            Weather::Clear
        };
        let over = game.is_over();
        Outside {
            season: Season::of_month(game.month()),
            weather,
            protest: game
                .content
                .world
                .factions
                .iter()
                .any(|f| share(f) <= PROTEST_BELOW),
            poster: !over && game.election_month().saturating_sub(game.month()) <= POSTER_MONTHS,
            fireworks: game.state.ending.as_ref().is_some_and(|e| e.is_win()),
        }
    }

    /// The glass colours after the season and weather: winter skies are
    /// paler, and a grey sky keeps the hour's brightness but loses its
    /// colour.
    pub(crate) fn sky(self, c: Color32) -> Color32 {
        let c = if self.season == Season::Winter {
            lerp(c, grey(c), 0.3)
        } else {
            c
        };
        if self.weather == Weather::Clear {
            c
        } else {
            lerp(c, grey(c), 0.75)
        }
    }

    /// Whether the sun or moon shows through the cloud.
    pub(crate) fn clear(self) -> bool {
        self.weather == Weather::Clear
    }
}

/// `c` with its colour taken out, the same brightness.
fn grey(c: Color32) -> Color32 {
    let l = (0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32).round() as u8;
    Color32::from_rgb(l, l, l.saturating_add(6))
}

const SNOW: Color32 = Color32::from_rgb(236, 240, 248);
const RAIN: Color32 = Color32::from_rgb(150, 170, 196);
const SMOKE: Color32 = Color32::from_rgb(92, 90, 96);
const TRUNK: Color32 = Color32::from_rgb(70, 48, 36);

/// Behind the rooftops: fireworks and smoke in the sky. The glass is `w`
/// by `ht` art pixels from (`x`, `y`).
pub(crate) fn sky_layer(c: &Canvas, o: Outside, x: f32, y: f32, w: f32, ht: f32) {
    if o.fireworks {
        let colours = [
            palette().gold,
            palette().ember,
            Color32::from_rgb(244, 120, 170),
        ];
        for (i, (fx, fy)) in [(0.3, 0.18), (0.72, 0.3), (0.45, 0.42)].iter().enumerate() {
            let (cx, cy) = ((x + w * fx).round(), (y + ht * fy).round());
            let col = colours[i % colours.len()];
            c.px(cx, cy, col);
            for (dx, dy) in [
                (0.0, -3.0),
                (2.0, -2.0),
                (3.0, 0.0),
                (2.0, 2.0),
                (0.0, 3.0),
                (-2.0, 2.0),
                (-3.0, 0.0),
                (-2.0, -2.0),
            ] {
                c.px(cx + dx, cy + dy, col);
                // An outer ring of sparks trailing down.
                c.px(cx + dx * 1.7, cy + dy * 1.7 + 1.0, col);
                c.px(
                    cx + dx * 1.7,
                    cy + dy * 1.7 + 2.0,
                    lerp(col, palette().muted, 0.5),
                );
            }
        }
    }
    if o.weather == Weather::Smoke {
        // A plume leaning with the wind, widening as it rises.
        let base = y + ht - 14.0;
        let sx = x + w * 0.75;
        for k in 0..18 {
            let rise = k as f32 * 2.0;
            let span = 2.0 + k as f32 / 3.0;
            let drift = k as f32 * 0.6;
            let col = lerp(SMOKE, palette().muted, k as f32 / 30.0);
            c.rect(
                (sx - drift - span / 2.0).max(x),
                base - rise,
                span,
                2.0,
                col,
            );
        }
    }
}

/// In front of the rooftops: snow on the roofs, the tree, the street,
/// and the weather. `roofs` lists each building's left edge, width and
/// height above the `base` line.
pub(crate) fn street_layer(
    c: &Canvas,
    o: Outside,
    x: f32,
    y: f32,
    w: f32,
    base: f32,
    roofs: &[(f32, f32, f32)],
) {
    if o.season == Season::Winter {
        for &(bx, bw, bh) in roofs {
            c.rect(x + bx, base - bh, bw, 1.0, SNOW);
        }
    }
    if o.poster {
        // A campaign poster pasted on the parliament building.
        let px = (x + w * 0.35).round() + 1.0;
        c.rect(px, base - 13.0, 4.0, 6.0, palette().parchment);
        c.rect(px, base - 12.0, 4.0, 1.0, palette().ember);
        c.rect(px + 1.0, base - 10.0, 2.0, 2.0, palette().outline);
    }
    tree(c, o.season, x + w - 8.0, base);
    if o.protest {
        // A thin crowd along the street, holding banners up.
        for i in 0..(w as u32 / 2) {
            c.px(x + i as f32 * 2.0, base - 1.0, palette().outline);
        }
        for (k, fx) in [0.1, 0.45, 0.62].iter().enumerate() {
            let bx = (x + w * fx).round();
            c.rect(bx + 1.0, base - 6.0, 1.0, 5.0, TRUNK);
            c.rect(bx - 1.0, base - 8.0, 5.0, 3.0, palette().ember);
            c.rect(bx, base - 7.0, 3.0, 1.0, SNOW);
            if k == 1 {
                c.rect(bx + 4.0, base - 6.0, 1.0, 5.0, TRUNK);
            }
        }
    }
    // Falling weather over the whole glass.
    let snow = o.season == Season::Winter;
    let wet = o.weather != Weather::Clear;
    let count = match (snow, wet) {
        (true, true) => 60.0,
        (true, false) | (false, true) => 36.0,
        (false, false) if o.season == Season::Autumn => 6.0,
        _ => 0.0,
    };
    let n = (w * (base - y) / 1000.0 * count) as u32;
    for i in 0..n {
        let r = h2(i, 91);
        let (fx, fy) = (
            (r % w as u32) as f32,
            ((r >> 10) % (base - y) as u32) as f32,
        );
        if snow {
            c.px(x + fx, y + fy, SNOW);
        } else if wet {
            c.px(x + fx, y + fy, RAIN);
            c.px(x + fx - 1.0, y + fy + 1.0, RAIN);
        } else {
            let leaf = if r >> 28 & 1 == 0 {
                palette().ember
            } else {
                palette().gold
            };
            c.px(x + fx, y + fy, leaf);
        }
    }
}

/// A street tree whose crown follows the season, its trunk standing on
/// `base` at `tx`.
fn tree(c: &Canvas, season: Season, tx: f32, base: f32) {
    c.rect(tx, base - 9.0, 2.0, 9.0, TRUNK);
    let crown = |col: Color32, speck: Option<Color32>| {
        for (dy, span) in [
            (-17.0, 4.0),
            (-16.0, 8.0),
            (-15.0, 10.0),
            (-14.0, 10.0),
            (-13.0, 10.0),
            (-12.0, 8.0),
            (-11.0, 6.0),
        ] {
            c.rect(tx + 1.0 - span / 2.0, base + dy, span, 1.0, col);
        }
        if let Some(s) = speck {
            for i in 0..10u32 {
                let r = h2(i, 57);
                c.px(
                    tx - 4.0 + (r % 10) as f32,
                    base - 16.0 + ((r >> 8) % 5) as f32,
                    s,
                );
            }
        }
    };
    match season {
        Season::Winter => {
            // Bare branches with snow along them.
            for (dx, dy) in [(-3.0_f32, -13.0), (-1.0, -15.0), (2.0, -14.0), (4.0, -12.0)] {
                c.rect(
                    tx + dx.min(0.0) + 1.0,
                    base + dy,
                    dx.abs() + 1.0,
                    1.0,
                    TRUNK,
                );
                c.px(tx + 1.0 + dx, base + dy - 1.0, SNOW);
            }
            c.rect(tx, base - 15.0, 2.0, 6.0, TRUNK);
        }
        Season::Spring => crown(
            Color32::from_rgb(96, 168, 84),
            Some(Color32::from_rgb(244, 178, 200)),
        ),
        Season::Summer => crown(Color32::from_rgb(46, 120, 62), None),
        Season::Autumn => crown(Color32::from_rgb(200, 112, 40), Some(palette().gold)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn game(seed: u64) -> Game {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let content = sim::Content::load_dir(&dir).expect("content loads");
        Game::new(Arc::new(content), seed)
    }

    #[test]
    fn every_month_has_its_season() {
        let seasons: Vec<Season> = (0..12).map(Season::of_month).collect();
        assert_eq!(seasons[0], Season::Winter);
        assert_eq!(seasons[3], Season::Spring);
        assert_eq!(seasons[6], Season::Summer);
        assert_eq!(seasons[9], Season::Autumn);
        assert_eq!(Season::of_month(23), Season::Winter);
        for s in [
            Season::Winter,
            Season::Spring,
            Season::Summer,
            Season::Autumn,
        ] {
            assert_eq!(seasons.iter().filter(|&&x| x == s).count(), 3);
        }
    }

    #[test]
    fn a_new_government_looks_out_on_a_calm_winter() {
        let o = Outside::of(&game(3));
        assert_eq!(o.season, Season::Winter);
        assert_eq!(o.weather, Weather::Clear);
        assert!(!o.protest && !o.poster && !o.fireworks);
        assert_eq!(Outside::of(&game(3)), o);
    }

    #[test]
    fn a_grey_sky_keeps_the_hours_brightness() {
        let mut o = Outside::default();
        let blue = Color32::from_rgb(108, 168, 220);
        assert_eq!(o.sky(blue), blue);
        o.weather = Weather::Grey;
        let g = o.sky(blue);
        assert!(g.r().abs_diff(g.g()) < blue.r().abs_diff(blue.g()));
        assert!(!o.clear());
    }
}
