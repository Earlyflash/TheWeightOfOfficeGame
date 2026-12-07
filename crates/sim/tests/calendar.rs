//! The month clock (#98): seeded uneven gaps between turns, elections on
//! fixed months, and consequences scheduled for a named month.

use sim::calendar::{month_at, term_gaps};
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 6
terms = 2

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "bridge"
title = "The Bridge"
text = "Build it or not."
requires = { max_turn = 0 }

[[dilemma.options]]
label = "Build"
outcome = "Work starts; it opens in seven months."
effects = { treasury = -5 }
why = { treasury = "Concrete." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Expensive."
[[dilemma.options.delayed]]
in_months = 7
text = "The bridge opens."
effects = { people = 3 }
set_flags = ["bridge_open"]

[[dilemma.options]]
label = "Don't"
outcome = "No bridge."
effects = { people = -2 }
why = { people = "Stuck." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "People need it."

[[dilemma]]
id = "filler"
title = "Filler"
text = "Routine business."
once = false
cooldown = 1
requires = { min_turn = 1 }

[[dilemma.options]]
label = "Yes"
outcome = "Fine."
effects = { treasury = 1, people = -1 }
why = { treasury = "Fine.", people = "Grumbles." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "No."

[[dilemma.options]]
label = "No"
outcome = "Fine."
effects = { treasury = -1 }
why = { treasury = "Costs." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Yes."
[[dilemma.options.callbacks]]
requires = { flags = ["bridge_open"] }
text = "The bridge helps."
"#;

fn content() -> Arc<Content> {
    Arc::new(Content::from_strs(WORLD, &[DILEMMAS]).unwrap())
}

fn shipped() -> Arc<Content> {
    let dir = sim::find_content_dir().expect("content");
    Arc::new(Content::load_dir(dir).expect("loads"))
}

#[test]
fn terms_keep_their_length_and_gaps_vary() {
    let c = shipped();
    let cfg = &c.world.game;
    let n = cfg.turns_per_term;
    let [lo, hi] = cfg.month_gap;
    let mut uneven = false;
    for seed in 0..50 {
        for term in 0..cfg.terms {
            let gaps = term_gaps(cfg, seed, term);
            assert_eq!(gaps.len() as u32, n);
            assert_eq!(gaps.iter().sum::<u32>(), n * cfg.months_per_turn);
            assert!(gaps.iter().all(|g| (lo..=hi).contains(g)), "{gaps:?}");
            uneven |= gaps.iter().any(|&g| g != cfg.months_per_turn);
            // The election lands on the same month whatever the seed.
            let end = (term + 1) * n;
            assert_eq!(month_at(cfg, seed, end), end * cfg.months_per_turn);
        }
        // Time only moves forward.
        for t in 1..=n * cfg.terms {
            assert!(month_at(cfg, seed, t) > month_at(cfg, seed, t - 1));
        }
    }
    assert!(uneven, "gaps never varied");
    // Same seed, same calendar; another seed, another one.
    assert_eq!(term_gaps(cfg, 7, 0), term_gaps(cfg, 7, 0));
    assert!((0..20).any(|s| term_gaps(cfg, s, 0) != term_gaps(cfg, 7, 0)));
}

#[test]
fn test_content_is_valid() {
    let issues = validate(&content());
    assert!(
        issues.iter().all(|i| i.severity != Severity::Error),
        "{issues:?}"
    );
}

#[test]
fn in_months_lands_on_the_first_turn_that_late() {
    for seed in 0..20 {
        let mut g = Game::new(content(), seed);
        assert_eq!(g.state.current.as_deref(), Some("bridge"));
        g.choose(0).unwrap();
        let up = g.upcoming();
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].title, "The Bridge");
        let due = up[0].turn;
        assert!(g.month_at(due) >= 7 && g.month_at(due - 1) < 7);
        assert_eq!(up[0].month, g.month_at(due));
        while g.state.turn < due {
            assert!(!g.state.flags.contains("bridge_open"));
            g.choose(0).unwrap();
        }
        assert!(g.state.flags.contains("bridge_open"), "seed {seed}");
        assert!(g.upcoming().is_empty());
    }
}

#[test]
fn delayed_needs_exactly_one_timing() {
    for timing in ["in_turns = 2\nin_months = 7", ""] {
        let bad = DILEMMAS.replace("in_months = 7", timing);
        let c = Content::from_strs(WORLD, &[&bad]).unwrap();
        assert!(
            validate(&c)
                .iter()
                .any(|i| i.severity == Severity::Error && i.message.contains("in_months")),
            "{timing:?} passed"
        );
    }
}

#[test]
fn month_gap_must_straddle_the_average() {
    let bad = WORLD.replace("terms = 2", "terms = 2\nmonth_gap = [4, 6]");
    let c = Content::from_strs(&bad, &[DILEMMAS]).unwrap();
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("month_gap"))
    );
}
