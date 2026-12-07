//! Speech cards: drawn first thing after each election you survive.

use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 4
terms = 3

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
id = "speech"
title = "The Speech"
text = "The count is in and the cameras are waiting."
speech = true
once = false
cooldown = 1
deferrable = false

[[dilemma.options]]
label = "Speak for everyone"
effects = { workers = 1, business = -1 }
why = { workers = "They feel included.", business = "They hear spending." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Promises cost money."

[[dilemma.options]]
label = "Claim the mandate"
effects = { business = 1, workers = -1 }
why = { business = "They like a firm hand.", workers = "They hear a threat." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Half the country voted against you."

[[dilemma]]
id = "budget"
title = "Budget"
text = "Money is short."
once = false
cooldown = 1

[[dilemma.options]]
label = "Raise taxes"
effects = { treasury = 1, business = -1 }
why = { treasury = "Revenue.", business = "Taxed." }
followup = "aftermath"
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Not now."

[[dilemma.options]]
label = "Borrow"
effects = { treasury = -1 }
why = { treasury = "Interest." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Debt."

[[dilemma]]
id = "aftermath"
title = "Aftermath"
text = "The tax bites."
followup_only = true
once = false
cooldown = 1

[[dilemma.options]]
label = "Hold firm"
effects = { press = -1 }
why = { press = "Grumbling." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Ease off."

[[dilemma.options]]
label = "Ease off"
effects = { treasury = -1 }
why = { treasury = "Refunds." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Hold firm."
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

#[test]
fn test_content_is_valid() {
    assert!(errors(DILEMMAS).is_empty(), "{:#?}", errors(DILEMMAS));
}

#[test]
fn speech_cards_come_first_after_each_election() {
    let mut g = Game::new(content_from(DILEMMAS), 7);
    let mut seen = Vec::new();
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let id = g.current_dilemma().unwrap().id.clone();
        seen.push((g.state.turn, id.clone()));
        // Raising taxes queues a followup due next quarter, so the one
        // chosen just before each election has to wait for the speech.
        g.choose(if id == "budget" { 0 } else { 1 }).unwrap();
    }
    for (turn, id) in &seen {
        let first_of_term = *turn > 0 && turn % 4 == 0;
        assert_eq!(id == "speech", first_of_term, "turn {turn}: {id}");
    }
    // Two elections survived before the last one ends the game.
    assert_eq!(seen.iter().filter(|(_, id)| id == "speech").count(), 2);
    // A followup that fell due on election night came a quarter later.
    let waited: Vec<u32> = seen
        .iter()
        .filter(|(t, id)| id == "budget" && (t + 1) % 4 == 0)
        .map(|(t, _)| t + 2)
        .collect();
    assert!(!waited.is_empty(), "{seen:?}");
    for t in waited {
        assert!(seen.contains(&(t, "aftermath".to_string())), "{seen:?}");
    }
}

#[test]
fn the_validator_wants_speech_cards_undeferrable() {
    let deferrable = DILEMMAS.replacen("deferrable = false\n", "", 1);
    assert!(
        errors(&deferrable)
            .iter()
            .any(|e| e.contains("speech cards")),
        "{:#?}",
        errors(&deferrable)
    );
}
