//! Conflicting briefings (#210): two ministers disagree about the facts, you
//! may believe one, and the truth comes out later.

use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{Content, Game, Replay, SaveGame};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 12
terms = 2

[briefings.backing]
trusted = 2
doubted = 3
text = "You believe {minister}."
right_effects = { press = 2 }
right_text = "You were ready, thanks to {minister}."
wrong_effects = { press = -3 }
wrong_text = "You trusted {minister}."

[cabinet]
resign_below = 5
overruled = 0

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
start = 80
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of War"

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Peace"
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "crowd"
title = "The Crowd"
text = "How many are there?"
once = false

[dilemma.briefings]
in_turns = 2
[[dilemma.briefings.accounts]]
advisor = "hawk"
text = "A few hundred."
truth = "It was a few hundred."
[[dilemma.briefings.accounts]]
advisor = "dove"
text = "Thousands."
truth = "It was thousands."

[[dilemma.options]]
label = "Clear them"
outcome = "Cleared."
effects = { treasury = -1 }
why = { treasury = "Overtime." }
advice = [{ advisor = "dove", stance = "against", text = "Cruel." }]
[dilemma.options.if_right]
hawk = { text = "Nobody minds.", effects = { people = -4 } }
dove = { text = "Everybody minds.", effects = { people = -10 } }

[[dilemma.options]]
label = "Leave them"
outcome = "Left."
effects = { treasury = -2 }
why = { treasury = "Mess." }
advice = [{ advisor = "hawk", stance = "against", text = "Weak." }]
[dilemma.options.if_right]
hawk = { text = "They grow.", effects = { treasury = -3 } }
dove = { text = "They go home.", effects = { people = 1 } }
"#;

fn content_with(world: &str, dilemmas: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(world, &[dilemmas]).unwrap())
}

fn content() -> Arc<Content> {
    content_with(WORLD, DILEMMAS)
}

/// Which account (0 or 1) was true in the first conflict of `seed`, with
/// `back` believed; and the game after the truth came out.
fn play(c: &Arc<Content>, seed: u64, back: Option<&str>) -> (usize, Game) {
    let mut g = Game::new(Arc::clone(c), seed);
    g.back(back).unwrap();
    let r = g.choose(0).unwrap();
    assert!(r.events.is_empty(), "too early: {:?}", r.events);
    assert_eq!(g.track_record("hawk"), (0, 0));
    g.choose(1).unwrap();
    let truth = g.state.conflicts[0].truth;
    (truth, g)
}

/// The first seed whose first conflict `truth` is true in.
fn seed_where(c: &Arc<Content>, truth: usize) -> u64 {
    (0..100).find(|s| play(c, *s, None).0 == truth).unwrap()
}

#[test]
fn the_test_content_is_valid() {
    let errors: Vec<_> = validate(&content())
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn the_truth_changes_what_the_decision_leads_to() {
    let c = content();
    for (truth, people, line) in [
        (0, 76, "It was a few hundred. Nobody minds."),
        (1, 70, "It was thousands. Everybody minds."),
    ] {
        let (_, g) = play(&c, seed_where(&c, truth), None);
        let e = g.state.log.iter().find(|e| e.origin.is_some()).unwrap();
        assert_eq!(e.text, line);
        assert_eq!(e.origin.as_ref().unwrap().choice, "Clear them");
        assert_eq!(g.value("people"), people);
        assert_eq!(g.value("press"), 50, "believing nobody costs nothing");
    }
}

#[test]
fn believing_the_right_minister_pays_and_the_wrong_one_costs() {
    let c = content();
    let seed = seed_where(&c, 1);
    let (_, right) = play(&c, seed, Some("dove"));
    assert_eq!(right.value("people"), 75, "the loss is halved");
    assert_eq!(right.value("press"), 52);
    let (truth, wrong) = play(&c, seed, Some("hawk"));
    assert_eq!(truth, 1, "what you believe doesn't change the truth");
    assert_eq!(wrong.value("people"), 70);
    assert_eq!(wrong.value("press"), 47);
    let e = wrong.state.log.iter().find(|e| e.origin.is_some()).unwrap();
    assert!(e.text.ends_with("You trusted Hawk."), "{}", e.text);
}

#[test]
fn the_minister_you_doubt_minds() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 1);
    let d = g.current_dilemma().unwrap().clone();
    let plain = g.cabinet_deltas(&d, 1);
    g.back(Some("dove")).unwrap();
    let backed = g.cabinet_deltas(&d, 1);
    let get = |m: &std::collections::BTreeMap<String, i32>, k: &str| m.get(k).copied().unwrap_or(0);
    assert_eq!(get(&backed, "dove"), get(&plain, "dove") + 2);
    assert_eq!(get(&backed, "hawk"), get(&plain, "hawk") - 3);
    let r = g.choose(1).unwrap();
    assert_eq!(r.outcome, "Left. You believe Dove.");
    assert_eq!(g.backing(), None, "it was about that dilemma only");
}

#[test]
fn track_records_count_every_tested_account() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 5);
    for _ in 0..8 {
        g.choose(1).unwrap();
    }
    let (h, all) = g.track_record("hawk");
    let (d, all2) = g.track_record("dove");
    assert_eq!((all, all2), (7, 7), "the eighth is still open");
    assert_eq!(h + d, 7, "exactly one of them is right each time");
    assert_eq!(g.calls("hawk").iter().filter(|r| **r).count(), h as usize);
}

#[test]
fn a_straighter_minister_is_right_more_often() {
    let shifty = WORLD.replace(
        "id = \"hawk\"",
        "id = \"hawk\"\nhonesty = 10\nagenda = \"careerist\"",
    );
    let c = content_with(&shifty, DILEMMAS);
    let dove = (0..300).filter(|s| play(&c, *s, None).0 == 1).count();
    assert!((230..300).contains(&dove), "dove was right {dove} of 300");
    let even = (0..300)
        .filter(|s| play(&content(), *s, None).0 == 1)
        .count();
    assert!((120..180).contains(&even), "dove was right {even} of 300");
}

#[test]
fn only_someone_who_gave_an_account_can_be_believed() {
    let mut g = Game::new(content(), 1);
    assert_eq!(g.back(Some("owl")), Err(GameError::CannotBack));
    g.back(Some("hawk")).unwrap();
    assert_eq!(g.backing(), Some("hawk"));
    g.back(None).unwrap();
    assert_eq!(g.backing(), None);
}

#[test]
fn an_empty_seat_leaves_nothing_to_disagree_about() {
    let mut g = Game::new(content(), 1);
    g.back(Some("dove")).unwrap();
    g.state.resigned.push("hawk".into());
    assert!(g.accounts().is_empty());
    assert_eq!(g.backing(), None);
    g.choose(0).unwrap();
    assert!(g.state.conflicts.is_empty());
}

#[test]
fn replays_and_saves_keep_whom_you_believed() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 9);
    g.back(Some("dove")).unwrap();
    g.choose(0).unwrap();
    g.back(Some("hawk")).unwrap();
    // Saved with a minister picked but the decision still open.
    let text = g.to_save().to_json();
    let save = SaveGame::from_json(&text).unwrap();
    let mut loaded = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(loaded.backing(), Some("hawk"));
    for game in [&mut g, &mut loaded] {
        game.choose(1).unwrap();
        game.choose(1).unwrap();
    }
    let json = g.to_replay().unwrap().to_json();
    let again = Replay::from_json(&json).unwrap().run(c).unwrap();
    for other in [&again, &loaded] {
        assert_eq!(other.state.conflicts, g.state.conflicts);
        assert_eq!(other.state.values, g.state.values);
        assert_eq!(other.state.confidence, g.state.confidence);
    }
}

#[test]
fn the_validator_catches_broken_briefings() {
    let cases = [
        (
            DILEMMAS.replacen("advisor = \"dove\"\ntext", "advisor = \"hawk\"\ntext", 1),
            "exactly two accounts",
        ),
        (
            DILEMMAS.replacen("in_turns = 2", "in_turns = 0", 1),
            "in_turns must be",
        ),
        (
            DILEMMAS.replacen(
                "dove = { text = \"They go home.\", effects = { people = 1 } }",
                "",
                1,
            ),
            "one entry for each minister",
        ),
        (
            DILEMMAS.replacen("people = -10", "people = -4", 1),
            "same effects whoever is right",
        ),
        (
            DILEMMAS.replacen("people = -10", "nobody = -4", 1),
            "unknown meter 'nobody'",
        ),
        (
            DILEMMAS.replacen("truth = \"It was thousands.\"", "truth = \"\"", 1),
            "account truth from 'dove'",
        ),
    ];
    for (src, want) in cases {
        let issues = validate(&content_with(WORLD, &src));
        assert!(
            issues.iter().any(|i| i.message.contains(want)),
            "{want}: {issues:?}"
        );
    }
    let mute = WORLD.replace("text = \"You believe {minister}.\"", "");
    let issues = validate(&content_with(&mute, DILEMMAS));
    assert!(issues.iter().any(|i| i.message == "text is empty"));
}
