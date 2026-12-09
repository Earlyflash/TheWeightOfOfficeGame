//! Day and night in the office (#213): each turn gets a time of day, and
//! the office and cabinet room are lit to match. A crisis lands at night
//! under the lamps; good news and the quarterly report arrive at dawn;
//! anything else falls by day or at dusk, varied by the game's seed.
//!
//! Presentation only: the time is worked out from the game state each frame
//! (so it is the same every time for a seed and turn) and never feeds back
//! into the simulation. The tint is light and only goes over the scenery
//! behind the cards, so text contrast is the same at every hour.

use crate::style::{Colours, colours};
use eframe::egui::Color32;
use sim::{Game, TurnReport};
use std::sync::atomic::{AtomicU8, Ordering};

/// The time of day a turn is played at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Light {
    Dawn,
    #[default]
    Day,
    Dusk,
    Night,
}

/// Dilemma tags that mean a crisis, played out at night. Urgent dilemmas
/// (the ones on a timer) count too, whatever their tags.
const CRISIS_TAGS: [&str; 4] = ["crisis", "scandal", "security", "military"];

impl Light {
    const ALL: [Light; 4] = [Light::Dawn, Light::Day, Light::Dusk, Light::Night];

    /// The time of day for what is on the desk now: the current dilemma
    /// or, when `report` is given, the report on the turn just played.
    pub(crate) fn of(game: &Game, report: Option<&TurnReport>) -> Light {
        let bad_news = !game.meters_in_danger().is_empty();
        if let Some(r) = report {
            let lost = r.ending.as_ref().is_some_and(|e| !e.is_win());
            let resigned = r.cabinet.iter().any(|c| c.resigned);
            return if lost || bad_news || r.timed_out || resigned {
                Light::Night
            } else {
                Light::Dawn
            };
        }
        let crisis = game.urgent().is_some()
            || game
                .current_dilemma()
                .is_some_and(|d| d.tags.iter().any(|t| CRISIS_TAGS.contains(&t.as_str())));
        if crisis || bad_news {
            Light::Night
        } else if mix(game.state.seed, game.state.turn).is_multiple_of(3) {
            Light::Dusk
        } else {
            Light::Day
        }
    }

    /// A wash of colour laid over the scenery, if any, at this hour. Half
    /// strength in the high-contrast palette, so it never dims the room
    /// much.
    pub(crate) fn tint(self) -> Option<Color32> {
        let (r, g, b, a) = match self {
            Light::Day => return None,
            Light::Dawn => (255, 170, 140, 26),
            Light::Dusk => (150, 70, 110, 40),
            Light::Night => (10, 14, 48, 96),
        };
        let a = if colours() == Colours::HighContrast {
            a / 2
        } else {
            a
        };
        Some(Color32::from_rgba_unmultiplied(r, g, b, a))
    }

    /// The warm pool of lamplight, stronger after dark.
    pub(crate) fn lamplight(self) -> Color32 {
        let a = match self {
            Light::Night => 46,
            Light::Dusk => 30,
            Light::Dawn | Light::Day => 18,
        };
        crate::style::veil(crate::style::palette().gold, a)
    }

    fn index(self) -> u8 {
        self as u8
    }
}

/// A small, fixed integer hash (splitmix64's finaliser) of the seed and
/// turn, so day and dusk fall the same way every time for a game.
fn mix(seed: u64, turn: u32) -> u64 {
    let mut z = seed ^ (u64::from(turn).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The light the office is painted in this frame. A process-wide switch
/// like the palette, because the desk and the cabinet room both read it.
static LIGHT: AtomicU8 = AtomicU8::new(1);

/// Set the time of day for this frame's painting.
pub(crate) fn set(light: Light) {
    LIGHT.store(light.index(), Ordering::Relaxed);
}

/// The time of day the scenery is being painted in.
pub(crate) fn light() -> Light {
    Light::ALL[LIGHT.load(Ordering::Relaxed) as usize % Light::ALL.len()]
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
    fn the_same_turn_is_lit_the_same_way() {
        for seed in 0..20 {
            assert_eq!(Light::of(&game(seed), None), Light::of(&game(seed), None));
        }
    }

    #[test]
    fn crises_are_at_night_and_quiet_turns_are_not() {
        let mut seen = Vec::new();
        for seed in 0..60 {
            let g = game(seed);
            let d = g.current_dilemma().expect("a first dilemma");
            let crisis = g.urgent().is_some()
                || d.tags.iter().any(|t| CRISIS_TAGS.contains(&t.as_str()))
                || !g.meters_in_danger().is_empty();
            let light = Light::of(&g, None);
            assert_eq!(crisis, light == Light::Night, "seed {seed}: {}", d.id);
            seen.push(light);
        }
        // Seeds vary the quiet turns between day and dusk.
        assert!(seen.contains(&Light::Day));
        assert!(seen.contains(&Light::Dusk));
    }

    #[test]
    fn a_calm_report_comes_at_dawn() {
        let mut g = game(3);
        let report = g.choose(0).expect("a first choice");
        let expect = if g.meters_in_danger().is_empty()
            && !report.timed_out
            && !report.cabinet.iter().any(|c| c.resigned)
        {
            Light::Dawn
        } else {
            Light::Night
        };
        assert_eq!(Light::of(&g, Some(&report)), expect);
    }

    #[test]
    fn daylight_needs_no_tint_and_night_is_darkest() {
        assert_eq!(Light::Day.tint(), None);
        let alpha = |l: Light| l.tint().map_or(0, |c| c.a());
        assert!(alpha(Light::Night) > alpha(Light::Dusk));
        assert!(alpha(Light::Dusk) > alpha(Light::Dawn));
    }
}
