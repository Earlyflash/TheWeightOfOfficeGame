//! Warnings when a meter is one typical bad decision from its fail line.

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
per_turn = -1
fail_below = 0
fail_text = "Broke."
danger_advisor = "hawk"
danger_text = "Not one more hit."

[[stats]]
id = "press"
name = "Press"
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
id = "bill"
title = "Bill"
text = "Someone has to pay."
once = false

[[dilemma.options]]
label = "Pay a little"
outcome = "Paid."
effects = { treasury = -2 }
why = { treasury = "Small." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Costs."

[[dilemma.options]]
label = "Pay a lot"
outcome = "Paid dearly."
effects = { treasury = -60 }
why = { treasury = "Large." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Ruinous."

[[dilemma.options]]
label = "Refuse"
outcome = "Refused."
effects = { people = -4, treasury = -6 }
why = { people = "Angry.", treasury = "Penalties." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Cruel."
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

#[test]
fn margin_is_the_upper_quartile_hit_plus_drift() {
    let c = content(WORLD);
    // Hits on the treasury, sorted: [2, 6, 60]; the upper quartile is
    // index 3 * 3 / 4 = 2, so 60, plus 1 for the quarterly drift.
    let t = c.meter("treasury").unwrap();
    assert_eq!(c.danger_margin(t), Some(60 + 1));
    // No fail line, no margin.
    assert_eq!(c.danger_margin(c.meter("press").unwrap()), None);
}

#[test]
fn margin_ignores_gains_and_falls_back_without_hits() {
    let world = WORLD.replace(
        "start = 60\n",
        "start = 60\nfail_below = 10\nfail_text = \"Riots.\"\n",
    );
    let c = content(&world);
    // The people only ever take one hit of 4, and don't drift.
    assert_eq!(c.danger_margin(c.meter("people").unwrap()), Some(4));
    let none = Content::from_strs(&world, &[]).unwrap();
    assert_eq!(
        none.danger_margin(none.meter("people").unwrap()),
        Some(sim::content::DEFAULT_DANGER_MARGIN)
    );
}

#[test]
fn danger_starts_inside_the_margin_and_options_that_sink_are_named() {
    // Few, small hits so the margin is small: 2 and 6 -> quartile 6, +1 drift.
    let dilemmas = DILEMMAS.replace("treasury = -60", "treasury = -3");
    let c = Arc::new(Content::from_strs(WORLD, &[&dilemmas]).unwrap());
    assert_eq!(c.danger_margin(c.meter("treasury").unwrap()), Some(7));

    let safe = Game::new(Arc::clone(&c), 1);
    assert!(!safe.in_danger("treasury"));
    assert!(safe.meters_in_danger().is_empty());

    let low = WORLD.replace("start = 50\nper_turn", "start = 7\nper_turn");
    let c = Arc::new(Content::from_strs(&low, &[&dilemmas]).unwrap());
    let g = Game::new(c, 1);
    assert!(g.in_danger("treasury"));
    assert_eq!(g.meters_in_danger()[0].id, "treasury");
    assert!(!g.in_danger("press"));

    let d = g.current_dilemma().expect("a bill is due");
    let sinks: Vec<_> = d
        .options
        .iter()
        .map(|o| {
            g.would_sink(o)
                .iter()
                .map(|m| m.id.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    // 7 - 2 = 5 survives; 7 - 3 = 4 survives; 7 - 6 = 1 survives.
    assert!(sinks.iter().all(|s| s.is_empty()), "{sinks:?}");

    let lower = WORLD.replace("start = 50\nper_turn", "start = 3\nper_turn");
    let c = Arc::new(Content::from_strs(&lower, &[&dilemmas]).unwrap());
    let g = Game::new(c, 1);
    let d = g.current_dilemma().unwrap();
    let sinks: Vec<bool> = d
        .options
        .iter()
        .map(|o| !g.would_sink(o).is_empty())
        .collect();
    assert_eq!(sinks, vec![false, true, true]);
}

#[test]
fn validator_checks_the_warning() {
    assert!(errors(WORLD).is_empty(), "{:#?}", errors(WORLD));
    let unknown = WORLD.replace("danger_advisor = \"hawk\"", "danger_advisor = \"owl\"");
    assert!(
        errors(&unknown)
            .iter()
            .any(|e| e.contains("not an advisor"))
    );
    let silent = WORLD.replace("danger_text = \"Not one more hit.\"\n", "");
    assert!(
        errors(&silent)
            .iter()
            .any(|e| e.contains("danger_text is empty"))
    );
    let no_line = WORLD.replace("fail_below = 0\nfail_text = \"Broke.\"\n", "");
    assert!(
        errors(&no_line)
            .iter()
            .any(|e| e.contains("need a fail line"))
    );
}
