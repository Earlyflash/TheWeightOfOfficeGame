//! Ministers' spoken reactions in the morning paper (#380): every seat in
//! the shipped cabinet has lines for each way it can take a decision, and
//! the validator rejects a seat whose pools are thin or blank.

use sim::Content;
use sim::validate::{Severity, validate};

fn content() -> Content {
    Content::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")).expect("content loads")
}

#[test]
fn every_seat_speaks_for_each_reaction() {
    let c = content();
    for a in &c.world.advisors {
        for (pool, lines) in a.reactions.pools() {
            assert!(
                lines.len() >= 2,
                "{}: reactions.{pool} has {}",
                a.id,
                lines.len()
            );
        }
    }
}

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 10
terms = 1

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[factions]]
id = "people"
name = "People"
start = 50
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
reactions.heard = ["Sound.", "Sensible."]
reactions.overruled = ["Costly.", "Unwise."]
reactions.passed_over = ["POOL"]
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "bridge"
title = "The bridge"
text = "Build a bridge?"

[[dilemma.options]]
label = "Build it"
effects = { treasury = -2 }
why = { treasury = "Steel is dear." }
outcome = "It goes up."
"#;

fn thin_errors(pool: &str) -> bool {
    let c = Content::from_strs(&WORLD.replace("\"POOL\"", pool), &[DILEMMAS]).unwrap();
    validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Error && i.message.contains("two non-empty lines"))
}

#[test]
fn validator_wants_two_non_empty_lines_per_pool() {
    assert!(thin_errors(r#""Only one.""#));
    assert!(thin_errors(r#""One.", "  ""#));
    assert!(!thin_errors(r#""Not asked.", "Not told.""#));
}
