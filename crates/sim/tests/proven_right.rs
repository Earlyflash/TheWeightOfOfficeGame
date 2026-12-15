//! Ministers who warned you are proven right (#353): when a delayed
//! consequence of a decision lands and hurts, the ministers who argued
//! against that decision gain confidence and a proven-right count, and say
//! so in the news.

use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 10
terms = 1

[cabinet]
heeded = 0
overruled = 0
sidelined = 0
resign_below = 0
proven_right_confidence = 5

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
proven_right = ["I put the costs in writing.", "The figures were in my memo."]

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
proven_right = ["I said people would feel it.", "They told me, and I told you."]
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "bridge"
title = "The bridge"
text = "Build a bridge?"

[[dilemma.options]]
label = "Build it cheap"
effects = { people = 2 }
why = { people = "A new bridge." }
outcome = "It goes up fast."
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "It will cost us later."
[[dilemma.options.delayed]]
in_turns = 1
text = "The cheap bridge needs repairs."
effects = { treasury = -10 }
chance = 1.0

[[dilemma.options]]
label = "Build it well"
effects = { treasury = -5 }
why = { treasury = "Steel is dear." }
outcome = "It goes up slowly."
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "People need it now."
[[dilemma.options.delayed]]
in_turns = 1
text = "Tolls from the bridge come in."
effects = { treasury = 6 }
chance = 1.0

[[dilemma]]
id = "filler"
title = "Filler"
text = "Nothing much."
once = false
cooldown = 1

[[dilemma.options]]
label = "Shrug"
outcome = "Nothing happens."
effects = { people = -1 }
why = { people = "Seen as idle." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Hm."

[[dilemma.options]]
label = "Nod"
outcome = "Nothing happens."
effects = { treasury = -1 }
why = { treasury = "A small grant." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Hm."
"#;

fn content() -> Arc<Content> {
    Arc::new(Content::from_strs(WORLD, &[DILEMMAS]).unwrap())
}

/// A game whose first dilemma is the bridge.
fn bridge_game() -> Game {
    for seed in 0..200 {
        let g = Game::new(content(), seed);
        if g.state.current.as_deref() == Some("bridge") {
            return g;
        }
    }
    panic!("no seed opens on the bridge");
}

#[test]
fn content_is_valid() {
    let issues = validate(&content());
    assert!(
        issues.iter().all(|i| i.severity != Severity::Error),
        "{issues:#?}"
    );
}

#[test]
fn harmful_delayed_effect_proves_the_warner_right() {
    let mut g = bridge_game();
    let before = g.confidence("hawk");
    let dove = g.confidence("dove");
    let mut events = g.choose(0).unwrap().events; // build it cheap; Hawk argued against
    events.extend(g.choose(0).unwrap().events);
    let e = events
        .iter()
        .find(|e| e.text.contains("repairs"))
        .expect("repairs land");
    assert_eq!(e.proven_right.len(), 1);
    assert_eq!(e.proven_right[0].advisor, "hawk");
    assert!(!e.proven_right[0].quote.is_empty());
    assert_eq!(g.proven_right("hawk"), 1);
    assert_eq!(g.proven_right("dove"), 0);
    assert_eq!(g.confidence("hawk"), before + 5);
    assert_eq!(g.confidence("dove"), dove);
}

#[test]
fn beneficial_delayed_effect_changes_nothing() {
    let mut g = bridge_game();
    let dove = g.confidence("dove");
    let mut events = g.choose(1).unwrap().events; // build it well; Dove argued against
    events.extend(g.choose(0).unwrap().events);
    let e = events
        .iter()
        .find(|e| e.text.contains("Tolls"))
        .expect("tolls land");
    assert!(e.proven_right.is_empty());
    assert_eq!(g.proven_right("dove"), 0);
    assert_eq!(g.confidence("dove"), dove);
    assert!(g.state.proven_right.is_empty());
}

#[test]
fn validator_wants_two_lines_per_seat_when_on() {
    let world = WORLD.replace(
        r#"proven_right = ["I said people would feel it.", "They told me, and I told you."]"#,
        r#"proven_right = ["Just the one."]"#,
    );
    let c = Content::from_strs(&world, &[DILEMMAS]).unwrap();
    let issues = validate(&c);
    assert!(
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("proven_right")),
        "{issues:#?}"
    );
}
