//! Political capital: earned by elections, popular quarters, kept promises
//! and some options; spent to halve one kind of loss on a decision.

use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{Content, Game, Replay, Spend};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 4
terms = 2

[cabinet]
heeded = 5
overruled = 9
sidelined = 3
resign_below = 10

[capital]
max = 10
start = 5
election_win = 4
election_why = "You won."
approval_gain = 1
approval_min = 90.0
approval_why = "Popular."
promise_gain = 2
promise_turn = 2
promise_why = "Kept: {promise}."
cabinet_cost = 2
cabinet_text = "You calm the cabinet."
faction_cost = 3
faction_text = "You face {faction} yourself."

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[factions]]
id = "town"
name = "Town"
start = 80
weight = 1.0

[[factions]]
id = "country"
name = "Country"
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
id = "budget"
title = "Budget"
text = "Money is short."
once = false
cooldown = 0

[[dilemma.options]]
label = "Cut"
outcome = "You cut."
effects = { town = -3, country = -7 }
why = { town = "Cuts.", country = "Deeper cuts." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "No."

[[dilemma.options]]
label = "Own up"
effects = { treasury = -1 }
why = { treasury = "Honesty costs." }
capital = { gain = 1, why = "You owned up." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "No."
"#;

const PLEDGE: &str = r#"
[[dilemma]]
id = "pledge"
title = "The Pledge"
text = "The campaign wants a promise."
campaign = true
once = false
cooldown = 1
deferrable = false

[[dilemma.options]]
label = "Promise"
effects = { town = 1 }
why = { town = "They like it." }
[dilemma.options.promise]
flag = "promise_no_tax"
name = "No new taxes"
text = "You promised."
effects = { town = -8 }
why = { town = "Betrayed." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "It ties my hands."

[[dilemma.options]]
label = "Promise nothing"
breaks = ["promise_no_tax"]
effects = { town = -2 }
why = { town = "Timid." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Say something."
"#;

fn content(world: &str) -> Arc<Content> {
    let dilemmas = format!("{DILEMMAS}{PLEDGE}");
    Arc::new(Content::from_strs(world, &[&dilemmas]).expect("content parses"))
}

fn game() -> Game {
    Game::new(content(WORLD), 1)
}

#[test]
fn calming_the_cabinet_halves_what_ministers_lose() {
    let (mut plain, mut spent) = (game(), game());
    plain.choose(0).unwrap();
    let r = spent.choose_spending(0, Some(Spend::Cabinet)).unwrap();
    assert_eq!(plain.confidence("dove"), 60 - 9);
    assert_eq!(spent.confidence("dove"), 60 - 5, "9 halves to 5");
    assert_eq!(spent.value("country"), plain.value("country"));
    assert_eq!(spent.capital(), 3);
    assert_eq!(r.outcome, "You cut. You calm the cabinet.");
    assert_eq!(r.spend, Some(Spend::Cabinet));
}

#[test]
fn shielding_the_voters_halves_the_worst_hit_only() {
    let mut g = game();
    let c = g.current_dilemma().unwrap().options[0].clone();
    let fx = g.option_effects_with(&c, Some(Spend::Faction));
    assert_eq!((fx["town"], fx["country"]), (-3, -4), "shown beforehand");
    let r = g.choose_spending(0, Some(Spend::Faction)).unwrap();
    assert_eq!((g.value("town"), g.value("country")), (77, 76));
    assert_eq!(g.confidence("dove"), 60 - 9);
    assert_eq!(g.capital(), 2);
    assert!(r.outcome.ends_with("You face Country yourself."));
}

#[test]
fn it_takes_enough_capital_and_something_to_soften() {
    let mut g = game();
    // "Own up" hurts no voter group.
    assert!(!g.can_spend(1, Spend::Faction));
    assert_eq!(
        g.choose_spending(1, Some(Spend::Faction)).unwrap_err(),
        GameError::CannotSpend
    );
    assert_eq!((g.state.turn, g.capital()), (0, 5), "nothing happened");
    g.choose_spending(0, Some(Spend::Faction)).unwrap();
    assert!(!g.can_spend(0, Spend::Faction), "2 left, 3 needed");
    assert!(g.can_spend(0, Spend::Cabinet));
}

#[test]
fn options_and_popular_quarters_earn_it() {
    let mut g = game();
    g.choose(1).unwrap();
    assert_eq!(g.capital(), 6);
    assert_eq!(g.state.capital_log[0].why, "You owned up.");
    let mut g = Game::new(content(&WORLD.replace("90.0", "70.0")), 1);
    g.choose(1).unwrap();
    assert_eq!(g.capital(), 7, "one for owning up, one for approval");
    for _ in 0..2 {
        g.choose(1).unwrap();
    }
    assert_eq!(g.capital(), 10, "never over the maximum");
}

#[test]
fn elections_and_kept_promises_earn_it() {
    let world = WORLD.replacen("start = 5\nel", "start = 0\nel", 1);
    let play = |pledge: usize| {
        let mut g = Game::new(content(&world), 1);
        for _ in 0..3 {
            g.choose(0).unwrap();
        }
        assert_eq!(g.current_dilemma().unwrap().id, "pledge");
        assert_eq!(g.capital(), 0);
        g.choose(pledge).unwrap();
        assert_eq!(g.capital(), 4, "won the election");
        g.choose(0).unwrap();
        g.choose(0).unwrap();
        g
    };
    let kept = play(0);
    assert_eq!(kept.capital(), 6);
    assert_eq!(
        kept.state.capital_log.last().unwrap().why,
        "Kept: No new taxes."
    );
    assert_eq!(play(1).capital(), 4, "no promise, nothing to keep");
}

#[test]
fn replays_and_saves_carry_it() {
    let c = content(WORLD);
    let mut g = Game::new(Arc::clone(&c), 1);
    g.choose_spending(0, Some(Spend::Cabinet)).unwrap();
    g.choose(1).unwrap();
    let json = g.to_replay().unwrap().to_json();
    let again = Replay::from_json(&json)
        .unwrap()
        .run(Arc::clone(&c))
        .unwrap();
    assert_eq!(again.state.capital_log, g.state.capital_log);
    assert_eq!(again.state.confidence, g.state.confidence);
    // An ordinary choice looks as it did before capital existed.
    assert_eq!(json.matches("spend").count(), 1);
}

#[test]
fn without_a_capital_section_nothing_changes() {
    let start = WORLD.find("[capital]").unwrap();
    let end = WORLD.find("[[stats]]").unwrap();
    let world = format!("{}{}", &WORLD[..start], &WORLD[end..]);
    let mut g = Game::new(content(&world), 1);
    assert!(!g.can_spend(0, Spend::Cabinet));
    g.choose(1).unwrap();
    assert_eq!(g.capital(), 0);
    let errors: Vec<_> = validate(&content(&world))
        .into_iter()
        .filter(|i| i.message.contains("world.capital is off"))
        .collect();
    assert_eq!(errors.len(), 1, "an option still earns it");
}

#[test]
fn validator_checks_the_settings() {
    let errors = |world: &str| -> Vec<String> {
        validate(&content(world))
            .into_iter()
            .filter(|i| i.severity == Severity::Error && i.location.contains("capital"))
            .map(|i| i.message)
            .collect()
    };
    assert_eq!(errors(WORLD), Vec::<String>::new());
    for (from, to, want) in [
        ("start = 5", "start = 11", "over max"),
        ("max = 10", "max = 40", "at most 20"),
        ("cabinet_cost = 2", "cabinet_cost = 0", "cabinet_cost"),
        ("faction_cost = 3", "faction_cost = 11", "faction_cost"),
        ("promise_turn = 2", "promise_turn = 4", "inside a term"),
        ("\"You won.\"", "\"\"", "election_why"),
        ("\"You calm the cabinet.\"", "\"\"", "cabinet_text"),
    ] {
        let found = errors(&WORLD.replacen(from, to, 1));
        assert!(found.iter().any(|m| m.contains(want)), "{to}: {found:?}");
    }
}
