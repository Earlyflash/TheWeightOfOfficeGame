//! The Ministries overview (#97): each advisor's `remit` and `cares` are
//! read from content and checked by the validator.

use sim::Content;
use sim::validate::{Severity, validate};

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

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
REMIT_HAWK

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
REMIT_DOVE
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "bill"
title = "Bill"
text = "Someone has to pay."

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

fn world(hawk: &str, dove: &str) -> String {
    WORLD
        .replace("REMIT_HAWK", hawk)
        .replace("REMIT_DOVE", dove)
}

fn errors(world: &str) -> Vec<String> {
    let c = Content::from_strs(world, &[DILEMMAS]).unwrap();
    validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

#[test]
fn remit_and_cares_load_and_validate() {
    let w = world(
        "remit = \"Counts the coins.\"\ncares = [\"treasury\", \"people\"]",
        "remit = \"Keeps people happy.\"\ncares = [\"people\"]",
    );
    let c = Content::from_strs(&w, &[DILEMMAS]).unwrap();
    let hawk = c.advisor("hawk").unwrap();
    assert_eq!(hawk.remit, "Counts the coins.");
    assert_eq!(hawk.cares, ["treasury", "people"]);
    // A meter may be on two ministries' cares.
    assert_eq!(errors(&w), Vec::<String>::new());
}

#[test]
fn no_remits_at_all_is_fine() {
    assert_eq!(errors(&world("", "")), Vec::<String>::new());
}

#[test]
fn once_one_ministry_has_a_remit_every_one_needs_one() {
    let errs = errors(&world("remit = \"Counts the coins.\"", ""));
    assert!(
        errs.iter()
            .any(|e| e.contains("dove") && e.contains("no remit")),
        "{errs:?}"
    );
}

#[test]
fn bad_cares_and_long_remits_are_rejected() {
    let long = "x".repeat(sim::validate::REMIT_MAX + 1);
    let errs = errors(&world(
        &format!("remit = \"{long}\"\ncares = [\"treasury\", \"treasury\"]"),
        "remit = \"Kind.\"\ncares = [\"weather\"]",
    ));
    assert!(
        errs.iter()
            .any(|e| e.contains("hawk") && e.contains("keep it under")),
        "{errs:?}"
    );
    assert!(errs.iter().any(|e| e.contains("twice")), "{errs:?}");
    assert!(
        errs.iter().any(|e| e.contains("unknown meter 'weather'")),
        "{errs:?}"
    );
}
