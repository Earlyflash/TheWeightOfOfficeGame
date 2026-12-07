//! Briefed values (#240): ministers report the meters on their brief with
//! their own slant; the truth underneath never moves.

use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 4
terms = 2

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[stats]]
id = "press"
name = "Press"
start = 50

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[cabinet]
agendas = { loyalist = 1 }

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
honesty = 0
briefs = ["treasury"]
slant = "gloomy"

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
honesty = 100
briefs = ["press", "people"]
slant = "rosy"
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "bill"
title = "Bill"
text = "Someone has to pay."
once = false

[[dilemma.options]]
label = "Pay"
outcome = "Paid."
effects = { treasury = -2 }
why = { treasury = "Small." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "No."

[[dilemma.options]]
label = "Don't"
outcome = "Not paid."
effects = { people = -2 }
why = { people = "Cross." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "No."
"#;

fn content(world: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(world, &[DILEMMAS]).unwrap())
}

fn errors(world: &str) -> Vec<String> {
    validate(&content(world))
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.message)
        .collect()
}

fn reports(g: &Game) -> Vec<(i32, i32, i32)> {
    ["treasury", "press", "people"]
        .iter()
        .map(|m| (g.value(m), g.reported(m), g.state.turn as i32))
        .collect()
}

#[test]
fn same_seed_and_choices_give_the_same_reports() {
    let c = content(WORLD);
    let play = |seed| {
        let mut g = Game::new(Arc::clone(&c), seed);
        let mut seen = vec![reports(&g)];
        for _ in 0..4 {
            if g.is_over() {
                break;
            }
            g.choose(0).unwrap();
            seen.push(reports(&g));
        }
        seen
    };
    assert_eq!(play(7), play(7));
}

#[test]
fn a_dishonest_gloomy_minister_shades_down_and_an_honest_one_does_not() {
    let g = Game::new(content(WORLD), 3);
    let t = g.briefed("treasury").expect("hawk briefs the treasury");
    // honesty 0, loyalist x0.5, max_skew 12: between 3 and 6 points low.
    assert!((3..=6).contains(&(t.truth - t.reported)), "treasury {t:?}");
    assert_eq!(g.reported("press"), g.value("press"));
    assert_eq!(g.reported("people"), g.value("people"));
    assert!(g.briefing_reveal().iter().any(|l| l.starts_with("Hawk")));
    assert!(!g.briefing_reveal().iter().any(|l| l.starts_with("Dove")));
}

#[test]
fn reports_leave_the_truth_and_the_random_stream_alone() {
    let c = content(WORLD);
    let mut a = Game::new(Arc::clone(&c), 11);
    let mut b = Game::new(Arc::clone(&c), 11);
    for _ in 0..3 {
        let _ = a.reported("treasury");
        let _ = a.briefing_reveal();
        a.choose(1).unwrap();
        b.choose(1).unwrap();
    }
    assert_eq!(a.state.values, b.state.values);
    assert_eq!(a.state.current, b.state.current);
}

#[test]
fn validator_rejects_bad_honesty_and_unbriefed_meters() {
    assert!(errors(WORLD).is_empty(), "{:?}", errors(WORLD));
    let bad = WORLD.replace("honesty = 0", "honesty = 101");
    assert!(errors(&bad).iter().any(|e| e.contains("honesty 101")));
    let bad = WORLD.replace("honesty = 100", "honesty = -1");
    assert!(errors(&bad).iter().any(|e| e.contains("honesty -1")));
    let orphan = WORLD.replace(r#"briefs = ["press", "people"]"#, r#"briefs = ["press"]"#);
    assert!(
        errors(&orphan)
            .iter()
            .any(|e| e.contains("claimed by no minister"))
    );
    let twice = WORLD.replace(
        r#"briefs = ["treasury"]"#,
        r#"briefs = ["treasury", "press"]"#,
    );
    assert!(errors(&twice).iter().any(|e| e.contains("already on")));
    let unknown = WORLD.replace(
        r#"briefs = ["treasury"]"#,
        r#"briefs = ["treasury", "gold"]"#,
    );
    assert!(
        errors(&unknown)
            .iter()
            .any(|e| e.contains("unknown meter 'gold'"))
    );
}

/// #67: a successor briefs with their own honesty and slant, so a new
/// minister changes what you are told about the same department.
#[test]
fn a_successor_briefs_with_their_own_bias() {
    let world = WORLD
        .replace(
            "agendas = { loyalist = 1 }",
            "agendas = { loyalist = 1 }\nreshuffles_per_term = 1",
        )
        .replace(
            "slant = \"gloomy\"\n",
            "slant = \"gloomy\"\n\n[[advisors.successors]]\nname = \"Owl\"\nbio = \"Reads every ledger.\"\nhonesty = 100\nslant = \"rosy\"\n",
        );
    assert!(errors(&world).is_empty(), "{:?}", errors(&world));
    let mut g = Game::new(content(&world), 3);
    assert!(g.reported("treasury") < g.value("treasury"));
    assert_eq!(g.seat_slant("hawk"), sim::content::Slant::Gloomy);
    g.reshuffle("hawk").expect("Owl takes the seat");
    assert_eq!(g.minister_name("hawk"), "Owl");
    assert_eq!(g.seat_honesty("hawk"), 100);
    assert_eq!(g.seat_slant("hawk"), sim::content::Slant::Rosy);
    assert_eq!(g.reported("treasury"), g.value("treasury"));

    let bad = world.replace("honesty = 100\nslant = \"rosy\"\n", "honesty = 140\n");
    assert!(
        errors(&bad)
            .iter()
            .any(|e| e.contains("honesty 140 must be 0-100")),
        "{:?}",
        errors(&bad)
    );
}
