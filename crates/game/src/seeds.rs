//! Shareable seeds and the daily challenge (#83). A seed is the number a
//! game's events are drawn from, so two players on one seed face the same
//! country. The day's seed comes from the date here, never in the sim.

use crate::profile::Profile;
use crate::telemetry::today;
use sim::rng::Rng;
use sim::{Content, Ending, Game};

/// Fresh seeds stay below this, so they are short enough to read out.
const LIMIT: u64 = 1_000_000_000;

/// The seed to play next, picked on "Play a seed".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pick {
    pub(crate) seed: u64,
    /// The day (`YYYY-MM-DD`) this is the challenge for, if it is one.
    pub(crate) daily: Option<String>,
}

impl Pick {
    /// Today's challenge.
    pub(crate) fn today() -> Pick {
        let date = today();
        Pick {
            seed: daily_seed(&date),
            daily: Some(date),
        }
    }
}

/// A seed under [`LIMIT`] made from any number.
pub(crate) fn short(from: u64) -> u64 {
    Rng::new(from).below(LIMIT)
}

/// The challenge seed for a day, `YYYY-MM-DD`: the same for everyone.
pub(crate) fn daily_seed(date: &str) -> u64 {
    let digits = date.bytes().filter(u8::is_ascii_digit);
    short(digits.fold(0, |n, d| n * 10 + u64::from(d - b'0')))
}

/// Where the challenge starts (an index into `Content::scenarios`): the
/// first start on offer that nobody has to unlock.
pub(crate) fn daily_start(c: &Content) -> usize {
    let open = |s: &sim::Scenario| s.unlocked_by.is_none();
    c.scenarios.iter().position(open).unwrap_or(0)
}

/// How long you lasted times how you were liked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Score {
    /// Terms served: 1.5 is a term and a half.
    pub(crate) terms: f32,
    /// Your share at your last election, or in the polls if you never
    /// reached one, 0 to 100.
    pub(crate) share: f32,
}

impl Score {
    /// The score of a finished game. Going on into opposition doesn't
    /// change it.
    pub(crate) fn of(game: &Game) -> Option<Score> {
        let st = &game.state;
        let ending = st.ending.as_ref()?;
        let last = st.elections.last();
        let terms = match (ending, last) {
            (Ending::Retired { terms }, _) => *terms as f32,
            (Ending::LostElection { term, .. }, _) => *term as f32,
            (Ending::Opposition { .. }, Some(el)) => el.term as f32,
            _ => st.turn as f32 / game.content.world.game.turns_per_term.max(1) as f32,
        };
        let share = last.map_or_else(|| game.projected_vote(), |el| el.share);
        Some(Score { terms, share })
    }

    /// The one number: two terms and 52.3% come to 1046.
    pub(crate) fn points(self) -> u32 {
        (self.terms * self.share * 10.0).round().max(0.0) as u32
    }
}

/// The day a game was the challenge for, going by the ones this player has
/// started.
pub(crate) fn daily_of<'a>(profile: &'a Profile, game: &Game) -> Option<&'a str> {
    // With player packs in it, it isn't the game everyone else got (#628).
    if game.uses_packs() {
        return None;
    }
    let c = &game.content;
    let start = c.scenarios.get(daily_start(c));
    if c.active_scenario().map(|s| &s.id) != start.map(|s| &s.id) {
        return None;
    }
    let days = profile.daily.keys().rev();
    days.map(String::as_str)
        .find(|date| daily_seed(date) == game.state.seed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn content() -> Content {
        Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap()
    }

    #[test]
    fn a_day_has_one_seed_and_days_differ() {
        // Changing this changes the challenge people are playing today.
        assert_eq!(daily_seed("2026-12-25"), 119_222_976);
        let days: std::collections::BTreeSet<u64> = (1..=28)
            .map(|d| daily_seed(&format!("2026-12-{d:02}")))
            .collect();
        assert_eq!(days.len(), 28);
        assert!(days.iter().all(|s| *s < LIMIT));
    }

    #[test]
    fn the_same_seed_opens_with_the_same_dilemma() {
        let c = Arc::new(content());
        let mut l = c.leader_choices.default_leader();
        l.name = "Ada Quill".into();
        let named = Arc::new(c.with_leader(&l));
        let first = |c: &Arc<Content>, seed| {
            let g = Game::new(Arc::clone(c), seed);
            g.current_dilemma().map(|d| d.id.clone())
        };
        for date in ["2026-12-25", "2026-12-26", "2027-01-01"] {
            let seed = daily_seed(date);
            assert!(first(&c, seed).is_some());
            assert_eq!(first(&c, seed), first(&c, seed));
            // Another player's leader makes no difference.
            assert_eq!(first(&c, seed), first(&named, seed));
        }
    }

    #[test]
    fn a_score_is_terms_times_share() {
        let points = |terms, share| Score { terms, share }.points();
        assert_eq!(points(2.0, 52.3), 1046);
        assert_eq!(points(0.5, 40.0), 200);
        assert_eq!(points(0.0, 50.0), 0);
    }

    #[test]
    fn opposition_keeps_the_score_you_lost_with() {
        let c = Arc::new(content());
        let (mut g, before) = (0..200)
            .find_map(|seed| {
                let g = crate::profile::tests::finished(&c, seed);
                g.can_lead_opposition().then(|| {
                    let score = Score::of(&g);
                    (g, score)
                })
            })
            .expect("a loss that leaves enough seats");
        g.lead_opposition().unwrap();
        assert_eq!(Score::of(&g), None);
        g.choose(g.available_options()[0].0).unwrap();
        assert!(before.is_some());
        assert_eq!(Score::of(&g), before);
    }

    #[test]
    fn only_a_challenge_you_started_counts_as_one() {
        let c = content();
        let start = &c.scenarios[daily_start(&c)].id;
        let other = c.scenarios.iter().find(|s| s.id != *start).unwrap();
        let seed = daily_seed("2026-12-25");
        let on = |id: &str| Game::new(Arc::new(c.with_scenario(id).unwrap()), seed);
        let mut p = Profile::default();
        assert_eq!(daily_of(&p, &on(start)), None);
        p.daily.insert("2026-12-25".into(), None);
        assert_eq!(daily_of(&p, &on(start)), Some("2026-12-25"));
        assert_eq!(daily_of(&p, &on(&other.id)), None);
    }
}
