//! "Sleep on it": deferring a dilemma, and what it costs.

use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 4
terms = 2

[defer]
in_turns = 2
escalate = 1.5
cost = { press = -3 }
why = { press = "Dithering." }
text = "You put {title} off."
returning_text = "It's back, and worse."

[[stats]]
id = "treasury"
name = "Treasury"
start = 50
fail_below = 0
fail_text = "Broke."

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
id = "slow"
title = "Slow Burn"
text = "A problem that can wait, for a price."
requires = { max_turn = 0 }
[dilemma.deferred]
text = "While you waited, it spread."
escalate = 2.0

[[dilemma.options]]
label = "Pay"
effects = { treasury = -10, people = 4 }
why = { treasury = "Paid.", people = "Relieved." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Expensive."

[[dilemma.options]]
label = "Refuse"
effects = { people = -6 }
why = { people = "Abandoned." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Cruel."

[[dilemma]]
id = "crisis"
title = "Crisis"
text = "It cannot wait."
deferrable = false
requires = { min_turn = 1, max_turn = 1 }

[[dilemma.options]]
label = "Act"
effects = { treasury = -1 }
why = { treasury = "Acted." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Costly."

[[dilemma.options]]
label = "Wait"
effects = { people = -1 }
why = { people = "Waited." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Do something."

[[dilemma]]
id = "filler"
title = "Filler"
text = "Routine business."
once = false
cooldown = 1
requires = { min_turn = 2 }

[[dilemma.options]]
label = "Yes"
effects = { treasury = 1, people = -1 }
why = { treasury = "Fine.", people = "Grumbles." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "No."

[[dilemma.options]]
label = "No"
effects = { people = 1, treasury = -1 }
why = { people = "Fine.", treasury = "Costs." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Yes."
"#;

fn content() -> Arc<Content> {
    Arc::new(Content::from_strs(WORLD, &[DILEMMAS]).unwrap())
}

#[test]
fn test_content_is_valid() {
    let issues = validate(&content());
    assert!(
        issues.iter().all(|i| i.severity != Severity::Error),
        "{issues:#?}"
    );
}

#[test]
fn a_deferred_dilemma_returns_once_with_escalated_losses() {
    let mut g = Game::new(content(), 1);
    assert_eq!(g.state.current.as_deref(), Some("slow"));
    assert!(g.can_defer());

    assert!(g.in_tray().is_empty());
    let r = g.defer().unwrap();
    assert!(r.deferred);
    // It waits in the in-tray, due back two quarters after it was put off.
    let tray: Vec<_> = g
        .in_tray()
        .iter()
        .map(|(d, due)| (d.id.clone(), *due))
        .collect();
    assert_eq!(tray, vec![("slow".to_string(), 2)]);
    assert_eq!(r.outcome, "You put Slow Burn off.");
    assert_eq!(r.consequences.len(), 1);
    assert_eq!(r.consequences[0].delta, -3);
    assert_eq!(r.consequences[0].why, "Dithering.");
    assert_eq!(g.value("press"), 47);
    assert_eq!(g.state.turn, 1);

    // A crisis can't be put off.
    assert_eq!(g.state.current.as_deref(), Some("crisis"));
    assert!(!g.can_defer());
    assert_eq!(g.defer().unwrap_err(), GameError::CannotDefer);
    g.choose(0).unwrap();

    // Back two quarters later, although its own requirements have lapsed.
    assert_eq!(g.state.current.as_deref(), Some("slow"));
    assert!(g.is_returning());
    assert!(g.in_tray().is_empty(), "back on the desk, out of the tray");
    assert!(!g.can_defer(), "a dilemma can only be put off once");
    let briefing = g.briefing();
    assert_eq!(briefing.last().unwrap(), "While you waited, it spread.");
    let d = g.current_dilemma().unwrap().clone();
    // Losses double (the dilemma's own escalate), gains don't.
    let fx = g.option_effects(&d.options[0]);
    assert_eq!(fx["treasury"], -20);
    assert_eq!(fx["people"], 4);

    let treasury = g.value("treasury");
    let r = g.choose(0).unwrap();
    assert!(r.escalated);
    assert_eq!(g.value("treasury"), treasury - 20);
    assert!(g.state.deferred.is_empty());
    assert!(!g.is_returning());
}

#[test]
fn deferring_closes_when_the_paper_would_return_after_the_last_quarter() {
    let mut g = Game::new(content(), 1);
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let late = g.state.turn + 2 >= g.content.total_turns();
        if g.state.current.as_deref() == Some("filler") {
            assert_eq!(g.can_defer(), !late, "turn {}", g.state.turn);
        }
        g.choose(g.available_options()[0].0).unwrap();
    }
    assert!(!g.can_defer());
}

#[test]
fn a_game_with_a_deferral_replays_and_saves_exactly() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 9);
    g.defer().unwrap();
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        g.choose(g.available_options()[0].0).unwrap();
    }
    let replay = g.to_replay().expect("complete record");
    let again = replay.run(Arc::clone(&c)).unwrap();
    assert_eq!(
        serde_json::to_string(&again.state).unwrap(),
        serde_json::to_string(&g.state).unwrap()
    );
    let json = serde_json::to_string(&g.state).unwrap();
    let back: sim::game::GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.deferred, g.state.deferred);
}

#[test]
fn a_world_without_defer_never_offers_it() {
    let world = WORLD.replace("in_turns = 2", "in_turns = 0");
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    let mut g = Game::new(c, 1);
    assert!(!g.can_defer());
    assert_eq!(g.defer().unwrap_err(), GameError::CannotDefer);
}

#[test]
fn validator_rejects_a_deferred_block_on_an_undeferrable_dilemma() {
    let bad = DILEMMAS.replace(
        "requires = { max_turn = 0 }",
        "requires = { max_turn = 0 }\ndeferrable = false",
    );
    let c = Content::from_strs(WORLD, &[&bad]).unwrap();
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("deferrable"))
    );
    let free = WORLD.replace("cost = { press = -3 }", "cost = { press = 3 }");
    let c = Content::from_strs(&free, &[DILEMMAS]).unwrap();
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.severity == Severity::Error && i.location == "world.defer")
    );
}
