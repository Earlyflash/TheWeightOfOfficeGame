//! The summit abroad (#209): an `away` option hands the next decision to
//! your deputy, who picks by temperament and leaves a memo.

use sim::validate::{Severity, validate};
use sim::{Content, Game, Replay, Temperament};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 6
terms = 1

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
confidence = 80
temperament = "bold"
cares = ["treasury"]

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
confidence = 60
temperament = "cautious"
"#;

const DEPUTY: &str = r#"
[deputy]
title = "While you were away"
[deputy.memos]
cautious = "Careful on {title}: {choice}."
bold = "Bold on {title}: {choice}."
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "trip"
title = "Trip"
text = "A summit abroad."
deferrable = false
requires = { max_turn = 0 }

[[dilemma.options]]
label = "Go"
away = true
effects = { people = 1, treasury = -1 }
why = { people = "Seen abroad.", treasury = "Flights." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Stay."

[[dilemma.options]]
label = "Stay"
effects = { people = -1 }
why = { people = "A snub." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Go."

[[dilemma]]
id = "vote"
title = "Vote"
text = "Something must be decided."
requires = { min_turn = 1 }

[[dilemma.options]]
label = "Gamble"
lean = 3
effects = { treasury = 9, people = -8 }
why = { treasury = "A windfall.", people = "Furious." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Reckless."

[[dilemma.options]]
label = "Play safe"
lean = 0
effects = { treasury = -1, people = 1 }
why = { treasury = "A little.", people = "Fine." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Timid."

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
fn test_content_is_valid() {
    let world = format!("{WORLD}{DEPUTY}");
    assert!(errors(&world).is_empty(), "{:#?}", errors(&world));
}

#[test]
fn an_away_option_needs_deputy_memos() {
    let e = errors(WORLD);
    assert!(e.iter().any(|m| m.contains("needs a title")), "{e:#?}");
    assert!(e.iter().any(|m| m.contains("'bold'")), "{e:#?}");
    let typo = format!("{WORLD}{DEPUTY}rash = \"Oops.\"\n");
    assert!(
        errors(&typo)
            .iter()
            .any(|m| m.contains("unknown temperament 'rash'"))
    );
}

#[test]
fn going_away_lets_the_deputy_decide_by_temperament() {
    let world = format!("{WORLD}{DEPUTY}");
    let mut g = Game::new(content(&world), 1);
    assert_eq!(g.state.current.as_deref(), Some("trip"));
    assert_eq!(g.deputy(None), Some("hawk"));
    assert_eq!(g.temperament("hawk"), Temperament::Bold);

    let r = g.choose(0).unwrap();
    let memo = r.deputy.expect("the deputy decided the next dilemma");
    assert_eq!(memo.name, "Hawk");
    assert_eq!(memo.dilemma, "Vote");
    assert_eq!(memo.choice, "Gamble", "bold takes the hardest lean");
    assert_eq!(memo.memo, "Bold on Vote: Gamble.");
    assert_eq!(memo.heading, "While you were away");
    // Two turns went by, and the deputy's decision is on the record as theirs.
    assert_eq!(g.state.turn, 2);
    assert_eq!(g.state.history.len(), 2);
    assert!(g.state.history[1].deputy && !g.state.history[0].deputy);
    assert_eq!(g.value("treasury"), 58);
    assert_eq!(r.changes.get("treasury"), Some(&8));
    // Only your own choice is an action: replaying it brings the deputy's.
    assert_eq!(g.state.actions.len(), 1);
    let replay = g.to_replay().expect("replayable");
    let again = Replay::from_json(&replay.to_json())
        .unwrap()
        .run(content(&world))
        .unwrap();
    assert_eq!(
        serde_json::to_string(&again.state).unwrap(),
        serde_json::to_string(&g.state).unwrap()
    );
}

#[test]
fn a_cautious_deputy_plays_safe() {
    let world = format!("{WORLD}{DEPUTY}").replace("confidence = 60", "confidence = 90");
    let mut g = Game::new(content(&world), 1);
    assert_eq!(g.deputy(None), Some("dove"));
    let memo = g.choose(0).unwrap().deputy.unwrap();
    assert_eq!(memo.choice, "Play safe");
    assert_eq!(memo.temperament, Temperament::Cautious);
}

#[test]
fn staying_home_keeps_the_desk_yours() {
    let world = format!("{WORLD}{DEPUTY}");
    let mut g = Game::new(content(&world), 1);
    let r = g.choose(1).unwrap();
    assert!(r.deputy.is_none());
    assert_eq!(g.state.turn, 1);
    assert_eq!(g.state.current.as_deref(), Some("vote"));
}

#[test]
fn the_real_summit_is_deterministic() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    let c = Arc::new(Content::load_dir(dir).unwrap());
    let run = || {
        // A seed where no long crisis starts on the turn you come home.
        let mut g = Game::new(Arc::clone(&c), 7);
        for _ in 0..2 {
            let pick = g.available_options()[0].0;
            g.choose(pick).unwrap();
        }
        g.state.current = Some("strait_summit".into());
        let r = g.choose(0).unwrap();
        let memo = r.deputy.expect("someone deputises");
        assert_ne!(memo.advisor, "foreign", "the Foreign Minister is in Vessa");
        (memo, g.state.turn)
    };
    let (a, turn) = run();
    let (b, _) = run();
    assert_eq!(turn, 4);
    assert_eq!(a.memo, b.memo);
    assert!(a.memo.contains(&a.choice), "{}", a.memo);
    assert!(!a.memo.contains('{'), "{}", a.memo);
}
