//! The statistics bureau (#241): true figures one quarter late, held back
//! or bent by flags, and never a change to the meters themselves.

use sim::validate::{Severity, validate};
use sim::{Content, Game, SaveGame};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 12
terms = 1

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[stats]]
id = "economy"
name = "Economy"
start = 50

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[cabinet]
agendas = { loyalist = 1 }

[briefings]
loyalist = 1.0

[bureau]
name = "The Bureau"
meters = ["treasury", "economy"]
tolerance = 1
captured_skew = 10

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
honesty = 0
briefs = ["treasury"]
slant = "gloomy"

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
honesty = 100
briefs = ["economy", "people"]
"#;

/// Option 0 pays, 1 holds the figures back for two quarters, 2 captures
/// the bureau.
const DILEMMAS: &str = r#"
[[dilemma]]
id = "bill"
title = "Bill"
text = "Someone has to pay."
once = false

[[dilemma.options]]
label = "Pay"
outcome = "Paid."
effects = { treasury = -7 }
why = { treasury = "Bill." }

[[dilemma.options]]
label = "Hold"
outcome = "Held."
set_flags = ["bureau_held"]
[[dilemma.options.delayed]]
in_turns = 2
text = "Out they come."
set_flags = ["bureau_released"]

[[dilemma.options]]
label = "Capture"
outcome = "Captured."
set_flags = ["bureau_captured"]
"#;

fn game(seed: u64) -> Game {
    let c = Content::from_strs(WORLD, &[DILEMMAS]).unwrap();
    Game::new(Arc::new(c), seed)
}

fn figure(g: &Game, meter: &str) -> i32 {
    let b = g.bulletin().expect("a bulletin");
    b.figures.iter().find(|f| f.meter == meter).unwrap().value
}

#[test]
fn the_bulletin_is_last_quarters_truth_and_names_a_wrong_briefing() {
    let mut g = game(1);
    assert!(g.bulletin().is_none(), "nothing to publish yet");
    for _ in 0..4 {
        let (turn, truth) = (g.state.turn, g.value("treasury"));
        let said = g.reported("treasury");
        assert!(truth - said > 1, "the hawk is always gloomy");
        g.choose(0).unwrap();
        assert_ne!(g.value("treasury"), truth);
        let b = g.bulletin().unwrap();
        assert_eq!(b.turn, turn);
        assert_eq!(b.figures[0].value, truth);
        assert_eq!(b.figures[0].contradicts, Some(("hawk".into(), said)));
        // The dove told the truth, so there is nothing to say.
        assert_eq!(b.figures[1].contradicts, None);
    }
}

#[test]
fn held_figures_stop_and_then_come_out() {
    let mut g = game(2);
    g.choose(0).unwrap();
    assert!(g.bulletin().is_some());
    g.choose(1).unwrap();
    assert!(g.figures_held() && g.bulletin().is_none());
    g.choose(0).unwrap();
    assert!(!g.figures_held());
    assert!(g.bulletin().is_some());
}

#[test]
fn a_captured_bureau_is_rosy_but_the_meters_dont_move() {
    let mut g = game(3);
    g.choose(2).unwrap();
    assert_eq!(g.value("treasury"), 50);
    let printed = figure(&g, "treasury");
    assert!((55..=60).contains(&printed), "{printed}");
    assert_eq!(figure(&g, "treasury"), printed, "the same on every look");
    g.state.flags.remove("bureau_captured");
    assert_eq!(figure(&g, "treasury"), 50);
}

#[test]
fn the_bulletin_survives_a_save() {
    let mut g = game(4);
    g.choose(0).unwrap();
    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let back = Game::from_save(Arc::clone(&g.content), save).unwrap();
    assert_eq!(back.bulletin(), g.bulletin());
}

#[test]
fn the_validator_checks_the_bureau() {
    let errors = |world: &str, dilemmas: &str| -> Vec<String> {
        validate(&Content::from_strs(world, &[dilemmas]).unwrap())
            .into_iter()
            .filter(|i| i.severity == Severity::Error && i.location == "world.bureau")
            .map(|i| i.message)
            .collect()
    };
    assert_eq!(errors(WORLD, DILEMMAS), Vec::<String>::new());
    let bad = WORLD
        .replace(
            r#"meters = ["treasury", "economy"]"#,
            r#"meters = ["treasury", "treasury", "luck"]"#,
        )
        .replace("tolerance = 1", "tolerance = -1")
        .replace("captured_skew = 10", "captured_skew = 80");
    let found = errors(&bad, DILEMMAS).join("\n");
    for want in ["'treasury' twice", "'luck'", "tolerance", "captured_skew"] {
        assert!(found.contains(want), "{want} missing from:\n{found}");
    }
    let stuck = DILEMMAS.replace(r#"["bureau_released"]"#, "[]");
    assert!(errors(WORLD, &stuck)[0].contains("never come out"));
}

#[test]
fn the_real_content_publishes_figures() {
    let c = Arc::new(Content::load_dir(sim::find_content_dir().unwrap()).unwrap());
    let mut g = Game::new(c, 3);
    let truth = g.value("treasury");
    let i = g.available_options()[0].0;
    g.choose(i).unwrap();
    assert_eq!(figure(&g, "treasury"), truth);
}
