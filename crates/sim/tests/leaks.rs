//! Anonymous leaks: overrule a minister often enough and somebody talks to
//! the Courier. The player isn't told who.

use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 20
terms = 1

[cabinet]
heeded = 0
overruled = 1
sidelined = 0
resign_below = 10
max_resignations = 5
reshuffles_per_term = 2

[cabinet.leaks]
overruled = 2
chance = 100
again_chance = 100
cooldown = 3
clue_accuracy = 100
effects = { press = -2 }
why = { press = "Somebody is talking." }
caught = "caught"
[[cabinet.leaks.pairs]]
suspects = ["hawk", "dove"]
text = "The Courier has it all."
dilemma = "hunt"

[[stats]]
id = "press"
name = "Press"
start = 50

[[factions]]
id = "people"
name = "People"
start = 80
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
[[advisors.successors]]
name = "Kite"
bio = "New."

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
[[advisors.successors]]
name = "Lark"
bio = "New."
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "daily"
title = "Daily"
once = false
cooldown = 1
text = "Again."
[[dilemma.options]]
label = "Overrule them"
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "No."
[[dilemma.options]]
label = "Heed them"
[[dilemma.options.advice]]
advisor = "dove"
stance = "for"
text = "Yes."
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "No."

[[dilemma]]
id = "hunt"
title = "Hunt"
followup_only = true
once = false
cooldown = 1
requires = { any_flags = ["leaker_hawk", "leaker_dove"] }
text = "One of them."
[[dilemma.callbacks]]
requires = { flags = ["leak_clue_hawk"] }
text = "It sounds like {minister:hawk}."
[[dilemma.callbacks]]
requires = { flags = ["leak_clue_dove"] }
text = "It sounds like {minister:dove}."
[[dilemma.options]]
label = "Sack the minister of money"
confidence = { hawk = -100 }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Me?"
[[dilemma.options.delayed]]
in_turns = 1
requires = { flags = ["leaker_gone_hawk"] }
text = "Right."
[[dilemma.options.delayed]]
in_turns = 1
requires = { flags = ["leaker_dove"] }
text = "Wrong."
[[dilemma.options]]
label = "Sack the minister of kindness"
confidence = { dove = -100 }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Me?"
[[dilemma.options.delayed]]
in_turns = 2
requires = { flags = ["leaker_gone_dove"] }
text = "Right."
[[dilemma.options]]
label = "Trap"
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Sly."
[[dilemma.options.delayed]]
in_turns = 1
requires = { flags = ["leaker_dove"] }
text = "Snap."
set_flags = ["leak_trap_sprung"]

[[dilemma]]
id = "caught"
title = "Caught"
followup_only = true
once = false
cooldown = 1
requires = { flags = ["leak_trap_sprung"] }
text = "It was them."
[[dilemma.options]]
label = "Out"
confidence = { leaker = -100 }
clear_flags = ["leaker_hawk", "leaker_dove", "leak_trap_sprung"]
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Harsh."
[[dilemma.options]]
label = "Stay"
clear_flags = ["leaker_hawk", "leaker_dove", "leak_trap_sprung"]
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Soft."
"#;

fn errors(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

fn content(edit: impl Fn(String) -> String) -> Arc<Content> {
    Arc::new(Content::from_strs(&edit(WORLD.to_string()), &[DILEMMAS]).unwrap())
}

fn on_desk(g: &Game) -> &str {
    g.current_dilemma().map_or("", |d| d.id.as_str())
}

/// Overrule Dove twice: the hunt is now on the desk.
fn leaked(c: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.choose(0).unwrap();
    assert_eq!(on_desk(&g), "daily", "once is not enough");
    let r = g.choose(0).unwrap();
    assert_eq!(on_desk(&g), "hunt");
    let leak = r
        .events
        .iter()
        .find(|e| e.text == "The Courier has it all.")
        .expect("the leak is in the news");
    assert_eq!(leak.changes.get("press"), Some(&-2));
    assert!(leak.origin.is_none(), "the decision would name the leaker");
    assert_eq!(g.leaker(), Some("dove"));
    g
}

#[test]
fn overruling_a_minister_twice_brings_a_leak_and_a_hunt() {
    let c = content(|w| w);
    // The bare-bones options here are free lunches; nothing else is wrong.
    let mut wrong = errors(&c);
    wrong.retain(|m| !m.contains("free lunch") && !m.contains("two ministers"));
    assert_eq!(wrong, Vec::<String>::new());
    let g = leaked(&c, 1);
    assert_eq!(g.briefing().last().unwrap(), "It sounds like Dove.");
    assert_eq!(g.times_overruled("dove"), 0, "the grudge is spent");
}

#[test]
fn heeding_a_minister_takes_one_off_the_count() {
    let mut g = Game::new(content(|w| w), 1);
    g.choose(0).unwrap();
    assert_eq!(g.times_overruled("dove"), 1);
    g.choose(1).unwrap();
    assert_eq!(g.times_overruled("dove"), 0);
    assert_eq!(g.times_overruled("hawk"), 1);
    assert_eq!(g.leaker(), None);
}

#[test]
fn the_wrong_sacking_leaves_the_leaker_to_leak_again() {
    let mut g = leaked(&content(|w| w), 1);
    let r = g.choose(0).unwrap();
    assert!(r.events.iter().any(|e| e.text == "Wrong."));
    assert_eq!(g.minister_name("hawk"), "Kite");
    assert_eq!(g.leaker(), Some("dove"));
    // Heeded from now on, Dove still talks once the cooldown is over.
    for _ in 0..2 {
        assert_eq!(on_desk(&g), "daily");
        g.choose(1).unwrap();
    }
    assert_eq!(on_desk(&g), "hunt");
}

#[test]
fn the_right_sacking_stops_it() {
    let mut g = leaked(&content(|w| w), 1);
    g.choose(1).unwrap();
    assert_eq!(g.leaker(), None);
    assert!(g.state.flags.contains("leaker_gone_dove"));
    let r = g.choose(1).unwrap();
    assert!(r.events.iter().any(|e| e.text == "Right."));
}

#[test]
fn a_reshuffle_that_removes_the_leaker_stops_it_too_and_a_swap_moves_it() {
    let c = content(|w| w);
    let mut g = leaked(&c, 1);
    g.reshuffle("dove").unwrap();
    assert_eq!(g.leaker(), None);
    let mut g = leaked(&c, 1);
    g.swap("hawk", "dove").unwrap();
    assert_eq!(g.leaker(), Some("hawk"), "the person leaks, not the seat");
}

#[test]
fn a_sprung_trap_brings_up_the_confrontation() {
    let mut g = leaked(&content(|w| w), 1);
    let r = g.choose(2).unwrap();
    assert!(r.events.iter().any(|e| e.text == "Snap."));
    assert_eq!(on_desk(&g), "caught");
    let r = g.choose(0).unwrap();
    // "leaker" in `confidence` was Dove.
    assert!(r.cabinet.iter().any(|c| c.advisor == "dove" && c.resigned));
    assert_eq!(g.minister_name("dove"), "Lark");
    assert_eq!(g.leaker(), None);
}

#[test]
fn clues_sometimes_point_at_the_innocent_and_the_same_seed_tells_the_same_story() {
    let c = content(|w| w.replace("clue_accuracy = 100", "clue_accuracy = 50"));
    let clue = |seed| leaked(&c, seed).state.flags.contains("leak_clue_dove");
    let runs: Vec<bool> = (0..40).map(clue).collect();
    let right = runs.iter().filter(|r| **r).count();
    assert!((8..=32).contains(&right), "{right} of 40 clues were right");
    assert_eq!(runs, (0..40).map(clue).collect::<Vec<_>>());
}

#[test]
fn a_loyal_ally_never_leaks_and_zero_switches_leaks_off() {
    let mut g = Game::new(content(|w| w), 1);
    g.state.flags.insert("loyal_dove".into());
    for _ in 0..5 {
        g.choose(0).unwrap();
    }
    assert_eq!(g.leaker(), None);
    let off = content(|w| w.replace("overruled = 2\nchance", "overruled = 0\nchance"));
    let mut g = Game::new(off, 1);
    for _ in 0..5 {
        g.choose(0).unwrap();
    }
    assert_eq!(g.leaker(), None);
}

#[test]
fn a_game_with_a_leak_survives_saving() {
    let g = leaked(&content(|w| w), 1);
    let json = serde_json::to_string(&g.state).unwrap();
    let back: sim::game::GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.last_leak, g.state.last_leak);
    assert_eq!(back.overruled, g.state.overruled);
}

#[test]
fn the_validator_checks_the_leaks() {
    let wrong = |from: &str, to: &str| errors(&content(|w| w.replace(from, to)));
    for (from, to, want) in [
        (
            "clue_accuracy = 100",
            "clue_accuracy = 0",
            "clue_accuracy is 0",
        ),
        (
            "again_chance = 100",
            "again_chance = 20",
            "again_chance must",
        ),
        ("cooldown = 3", "cooldown = 0", "cooldown must"),
        (
            "effects = { press = -2 }",
            "effects = { press = 2 }",
            "must not be positive",
        ),
        (
            "why = { press = \"Somebody is talking.\" }",
            "",
            "has no why",
        ),
        ("caught = \"caught\"", "caught = \"daily\"", "followup_only"),
        (
            "dilemma = \"hunt\"",
            "dilemma = \"nope\"",
            "'nope' must exist",
        ),
        (
            "[\"hawk\", \"dove\"]",
            "[\"dove\", \"dove\"]",
            "suspect twice",
        ),
        (
            "[\"hawk\", \"dove\"]",
            "[\"hawk\", \"owl\"]",
            "unknown minister 'owl'",
        ),
    ] {
        let got = wrong(from, to);
        assert!(got.iter().any(|m| m.contains(want)), "{want}: {got:?}");
    }
    let no_clue = DILEMMAS.replace("flags = [\"leak_clue_hawk\"]", "flags = [\"leaker_hawk\"]");
    let c = Content::from_strs(WORLD, &[&no_clue]).unwrap();
    assert!(errors(&c).iter().any(|m| m.contains("half the clues")));
}

/// The shipped hunts come up, each with somebody at large and one clue.
#[test]
fn shipped_leaks_happen_with_a_clue_each() {
    let c = Arc::new(Content::load_dir(sim::find_content_dir().unwrap()).unwrap());
    let mut leaks = 0;
    for seed in 0..60 {
        let mut g = Game::new(Arc::clone(&c), seed);
        while !g.is_over() {
            if g.forming_government().is_some() {
                let government = g.default_government();
                g.form_government(government).unwrap();
                continue;
            }
            let id = on_desk(&g).to_string();
            if id.starts_with("leak_") && id != "leak_caught" {
                leaks += 1;
                assert!(g.leaker().is_some(), "seed {seed}");
                let clues = g.state.flags.iter();
                assert_eq!(clues.filter(|f| f.starts_with("leak_clue_")).count(), 1);
            }
            let opts: Vec<usize> = g.available_options().iter().map(|(i, _)| *i).collect();
            g.choose(opts[seed as usize % opts.len()]).unwrap();
        }
    }
    assert!(leaks >= 10, "only {leaks} leaks in 60 games");
}
