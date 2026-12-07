//! Campaign promises: cards drawn before each election, and what breaking
//! a promise costs.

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
id = "business"
name = "Business"
start = 80
weight = 1.0

[[factions]]
id = "workers"
name = "Workers"
start = 80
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
id = "pledge"
title = "The Pledge"
text = "The campaign wants a promise."
campaign = true
once = false
cooldown = 1
deferrable = false

[[dilemma.options]]
label = "Promise no new taxes"
effects = { business = 5, press = -1 }
why = { business = "They like it.", press = "Sceptics." }
[dilemma.options.promise]
flag = "promise_no_tax"
name = "No new taxes"
text = "You promised no new taxes."
effects = { business = -8, press = -4 }
why = { business = "Betrayed.", press = "Read my lips." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "It ties my hands."

[[dilemma.options]]
label = "Promise nothing"
effects = { press = -2 }
why = { press = "Timid." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Say something."

[[dilemma]]
id = "budget"
title = "Budget"
text = "Money is short."
once = false
cooldown = 1

[[dilemma.options]]
label = "Raise taxes"
breaks = ["promise_no_tax"]
effects = { treasury = 5, business = -2 }
why = { treasury = "Revenue.", business = "Taxed." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Not now."

[[dilemma.options]]
label = "Borrow"
effects = { treasury = -2 }
why = { treasury = "Interest." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Debt."
"#;

fn content_from(dilemmas: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(WORLD, &[dilemmas]).unwrap())
}

fn errors(dilemmas: &str) -> Vec<String> {
    validate(&content_from(dilemmas))
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.message)
        .collect()
}

fn current(g: &Game) -> &str {
    &g.current_dilemma().unwrap().id
}

#[test]
fn test_content_is_valid() {
    assert!(errors(DILEMMAS).is_empty(), "{:#?}", errors(DILEMMAS));
}

#[test]
fn campaign_cards_come_in_the_last_quarter_of_each_term() {
    let mut g = Game::new(content_from(DILEMMAS), 7);
    let mut seen = Vec::new();
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        seen.push((g.state.turn, current(&g).to_string()));
        g.choose(1).unwrap();
    }
    for (turn, id) in &seen {
        assert_eq!(id == "pledge", turn % 4 == 3, "turn {turn}: {id}");
    }
    assert_eq!(seen.iter().filter(|(_, id)| id == "pledge").count(), 2);
}

#[test]
fn a_broken_promise_costs_the_factions_it_courted() {
    let mut g = Game::new(content_from(DILEMMAS), 7);
    while current(&g) != "pledge" {
        g.choose(1).unwrap();
    }
    g.choose(0).unwrap(); // promise no new taxes
    assert_eq!(g.promises()[0].name, "No new taxes");
    // The election passed; the promise stands until a budget breaks it.
    assert_eq!(current(&g), "budget");
    let business = g.value("business");
    let press = g.value("press");
    let r = g.choose(0).unwrap(); // raise taxes
    assert_eq!(g.value("business"), business - 2 - 8);
    assert_eq!(g.value("press"), press - 4);
    let broke = r
        .callbacks
        .iter()
        .find(|e| e.text == "You promised no new taxes.")
        .expect("the broken promise is logged");
    assert_eq!(broke.origin.as_ref().unwrap().dilemma, "pledge");
    assert!(g.promises().is_empty());

    // A promise is only broken once.
    while current(&g) != "budget" {
        g.choose(1).unwrap();
    }
    let business = g.value("business");
    g.choose(0).unwrap();
    assert_eq!(g.value("business"), business - 2);
}

#[test]
fn keeping_a_promise_costs_nothing_more() {
    let mut g = Game::new(content_from(DILEMMAS), 7);
    while current(&g) != "pledge" {
        g.choose(1).unwrap();
    }
    g.choose(0).unwrap();
    let business = g.value("business");
    g.choose(1).unwrap(); // borrow
    assert_eq!(g.value("business"), business);
    assert_eq!(g.promises().len(), 1);
}

#[test]
fn the_validator_checks_promises() {
    let unknown = DILEMMAS.replace("breaks = [\"promise_no_tax\"]", "breaks = [\"promise_x\"]");
    assert!(
        errors(&unknown)
            .iter()
            .any(|e| e.contains("no campaign option promises")),
        "{:#?}",
        errors(&unknown)
    );
    let deferrable = DILEMMAS.replacen("deferrable = false\n", "", 1);
    assert!(
        errors(&deferrable)
            .iter()
            .any(|e| e.contains("campaign cards must set deferrable = false"))
    );
    let free = DILEMMAS.replace(
        "effects = { business = -8, press = -4 }",
        "effects = { business = 8, press = -4 }",
    );
    assert!(
        errors(&free)
            .iter()
            .any(|e| e.contains("must not be positive"))
    );
    let no_why = DILEMMAS.replace(
        "why = { business = \"Betrayed.\", press = \"Read my lips.\" }",
        "why = { business = \"Betrayed.\" }",
    );
    assert!(errors(&no_why).iter().any(|e| e.contains("has no why")));
    let not_campaign = DILEMMAS.replacen("campaign = true\n", "", 1);
    assert!(
        errors(&not_campaign)
            .iter()
            .any(|e| e.contains("campaign cards only"))
    );
}
