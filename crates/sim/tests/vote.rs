//! "Put it to cabinet": ministers vote, the result binds you, and nobody
//! holds it against you.

use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{Content, Game, ReshuffleError};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 3
terms = 2

[defer]
in_turns = 1
cost = { press = -1 }
why = { press = "Dithering." }
text = "Off."
returning_text = "Back."

[cabinet]
heeded = 5
overruled = 30
sidelined = 3
resign_below = 20
votes_per_term = 1
vote_effects = { press = -4 }
vote_why = { press = "Can the {leader} decide anything?" }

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
role = "Minister of Money"
confidence = 45
cares = ["treasury"]

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
confidence = 45

[[advisors]]
id = "owl"
name = "Owl"
role = "Minister of Books"
confidence = 45

[[advisors]]
id = "wren"
name = "Wren"
role = "Minister of Nests"
confidence = 45
"#;

/// Hawk backs both Save and Sell and cares about money, so votes Sell. Dove
/// only argues against Save and cares about nothing in particular, so
/// abstains. Owl backs Save and Wren Spend.
const DILEMMAS: &str = r#"
[[dilemma]]
id = "budget"
title = "The Budget"
text = "Something has to give."
once = false
cooldown = 0

[[dilemma.options]]
label = "Spend"
effects = { treasury = -5, people = 2 }
why = { treasury = "Spent.", people = "Pleased." }
advice = [
  { advisor = "hawk", stance = "against", text = "Costly." },
  { advisor = "wren", stance = "for", text = "Nests." },
]

[[dilemma.options]]
label = "Save"
effects = { treasury = 1, people = -1 }
why = { treasury = "Saved.", people = "Pinched." }
advice = [
  { advisor = "hawk", stance = "for", text = "Prudent." },
  { advisor = "owl", stance = "for", text = "Sensible." },
  { advisor = "dove", stance = "against", text = "Cruel." },
]

[[dilemma.options]]
label = "Sell"
effects = { treasury = 6, people = -2 }
why = { treasury = "Sold.", people = "Robbed." }
advice = [
  { advisor = "hawk", stance = "for", text = "Lucrative." },
  { advisor = "wren", stance = "against", text = "Our trees." },
]
"#;

fn content_with(world: &str, dilemmas: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(world, &[dilemmas]).unwrap())
}

fn content() -> Arc<Content> {
    content_with(WORLD, DILEMMAS)
}

fn ballot(v: &sim::CabinetVote, id: &str) -> Option<usize> {
    v.ballots.iter().find(|(a, _)| a == id).unwrap().1
}

fn errors(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.message)
        .collect()
}

#[test]
fn test_content_is_valid() {
    assert_eq!(errors(&content()), Vec::<String>::new());
}

#[test]
fn ministers_vote_for_what_they_argue_for() {
    let mut g = Game::new(content(), 1);
    let v = g.put_to_cabinet().unwrap();
    assert_eq!(ballot(&v, "hawk"), Some(2), "the best for the treasury");
    assert_eq!(ballot(&v, "dove"), None, "against one of three: abstains");
    assert_eq!(ballot(&v, "owl"), Some(1));
    assert_eq!(ballot(&v, "wren"), Some(0));
    assert!(v.tied, "one vote each");
    assert_eq!((v.count(v.option), v.cast()), (1, 3));
}

#[test]
fn a_minister_who_backs_nothing_votes_their_brief() {
    let vote = |cares: &str| {
        let world = WORLD.replace(
            "role = \"Minister of Kindness\"",
            &format!("role = \"Minister of Kindness\"\ncares = [{cares}]"),
        );
        let mut g = Game::new(content_with(&world, DILEMMAS), 1);
        ballot(&g.put_to_cabinet().unwrap(), "dove")
    };
    assert_eq!(vote("\"people\""), Some(0), "Spend pleases the people most");
    assert_eq!(vote("\"treasury\""), Some(2), "Sell pays best");
    assert_eq!(vote("\"press\""), None, "nothing in it for them");
}

#[test]
fn against_the_only_other_option_is_a_vote_for_this_one() {
    let two = DILEMMAS
        .split("[[dilemma.options]]\nlabel = \"Sell\"")
        .next();
    let mut g = Game::new(content_with(WORLD, two.unwrap()), 1);
    let v = g.put_to_cabinet().unwrap();
    // Dove, against Save, votes Spend with Wren: 2 to Hawk and Owl's 2.
    assert_eq!(ballot(&v, "dove"), Some(0));
    assert!(v.tied);
}

#[test]
fn a_shared_lead_is_drawn_the_same_way_for_the_same_seed() {
    let mut won = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let v = Game::new(content(), seed).put_to_cabinet().unwrap();
        assert_eq!(v, Game::new(content(), seed).put_to_cabinet().unwrap());
        won.insert(v.option);
    }
    assert_eq!(won.len(), 3, "every tied option can come out");
}

#[test]
fn the_result_binds_you_and_nobody_minds_being_overruled() {
    // Owl and Hawk both on Save: no tie.
    let dilemmas = DILEMMAS.replace(
        r#"  { advisor = "hawk", stance = "for", text = "Lucrative." },"#,
        "",
    );
    let c = content_with(WORLD, &dilemmas);
    // Decided alone, Dove would lose 30 confidence and resign.
    let mut alone = Game::new(Arc::clone(&c), 1);
    alone.choose(1).unwrap();
    assert_eq!(alone.state.resigned, ["dove"]);

    let mut g = Game::new(c, 1);
    let v = g.put_to_cabinet().unwrap();
    assert_eq!((v.option, v.tied), (1, false));
    assert_eq!(g.vote(), Some(&v));
    assert_eq!(g.state.turn, 0, "a vote takes no turn");
    assert_eq!(g.value("press"), 50, "the price comes with the decision");
    // No way back: not another option, a delay, a second vote or a sacking.
    assert_eq!(g.choose(0).unwrap_err(), GameError::InvalidOption(0));
    assert_eq!(g.defer().unwrap_err(), GameError::CannotDefer);
    assert_eq!(g.put_to_cabinet().unwrap_err(), GameError::CannotVote);
    assert_ne!(g.can_reshuffle("hawk"), Ok(()));
    assert_ne!(g.can_swap("hawk", "dove"), Ok(()));

    let r = g.choose(1).unwrap();
    assert_eq!(r.vote, Some(v));
    assert!(g.state.resigned.is_empty());
    assert_eq!(g.confidence("hawk"), 50, "heard");
    assert_eq!(g.confidence("dove"), 45);
    assert_eq!(g.confidence("wren"), 45, "passed over, and fine with it");
    assert_eq!(g.value("press"), 46);
    assert_eq!(r.changes["press"], -4);
    let press = r.consequences.iter().find(|c| c.meter == "press").unwrap();
    assert_eq!(press.why, "Can the President decide anything?");
    assert_eq!(g.vote(), None);
    // The next decision is an ordinary one again.
    assert!(g.choose(1).unwrap().cabinet.iter().any(|x| x.delta < 0));
}

#[test]
fn votes_are_limited_per_term_and_two_make_a_habit() {
    let mut g = Game::new(content(), 3);
    let mut votes = 0;
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        if g.can_put_to_cabinet() {
            assert_eq!(g.turn_in_term(), 1, "one a term, taken at once");
            votes += 1;
            let v = g.put_to_cabinet().unwrap();
            assert_eq!(g.state.flags.contains("rule_by_cabinet"), votes >= 2);
            g.choose(v.option).unwrap();
        } else {
            assert_eq!(g.put_to_cabinet().unwrap_err(), GameError::CannotVote);
            g.choose(g.available_options()[0].0).unwrap();
        }
    }
    assert_eq!(votes, 2);

    // The whole game replays and saves exactly.
    let replay = g.to_replay().expect("complete record");
    let again = replay.run(content()).unwrap();
    let json = serde_json::to_string(&g.state).unwrap();
    assert_eq!(serde_json::to_string(&again.state).unwrap(), json);
    let back: sim::game::GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.votes, g.state.votes);
}

#[test]
fn not_offered_when_it_makes_no_sense() {
    let off = |world: &str, dilemmas: &str| {
        let g = Game::new(content_with(world, dilemmas), 1);
        !g.can_put_to_cabinet()
    };
    assert!(!off(WORLD, DILEMMAS));
    assert!(off(
        &WORLD.replace("votes_per_term = 1", "votes_per_term = 0"),
        DILEMMAS
    ));
    let one = DILEMMAS
        .split("[[dilemma.options]]\nlabel = \"Save\"")
        .next();
    assert!(off(WORLD, one.unwrap()), "only one option");
    let urgent = DILEMMAS.replace(
        "cooldown = 0",
        "cooldown = 0\ndeferrable = false\nurgent = { seconds = 30, default_option = 1, text = \"Too late.\" }",
    );
    assert!(off(WORLD, &urgent), "breaking news");
    let sunk = WORLD.replace(
        "name = \"Press\"\nstart = 50",
        "name = \"Press\"\nstart = 4\nfail_below = 0\nfail_text = \"Out.\"",
    );
    assert!(off(&sunk, DILEMMAS), "the price would end the game");
}

#[test]
fn a_vote_in_progress_survives_a_save() {
    let mut g = Game::new(content(), 5);
    let v = g.put_to_cabinet().unwrap();
    let json = serde_json::to_string(&g.state).unwrap();
    g.state = serde_json::from_str(&json).unwrap();
    assert_eq!(g.vote(), Some(&v));
}

#[test]
fn validator_checks_the_vote_settings() {
    for (from, to, want) in [
        ("votes_per_term = 1", "votes_per_term = 4", "votes_per_term"),
        ("press = -4", "press = 4", "between -20 and 0"),
        (
            "vote_effects = { press",
            "vote_effects = { fame",
            "unknown meter",
        ),
        ("vote_effects = { press = -4 }", "", "must not be empty"),
        ("vote_why = { press", "vote_why = { people", "no vote_why"),
    ] {
        let c = content_with(&WORLD.replace(from, to), DILEMMAS);
        let e = errors(&c);
        assert!(e.iter().any(|m| m.contains(want)), "{want}: {e:?}");
    }
}

#[test]
fn a_vote_asks_only_ministers_who_are_there() {
    let world = WORLD.replace(
        "resign_below = 20",
        "resign_below = 20\nmax_resignations = 9",
    );
    let mut g = Game::new(content_with(&world, DILEMMAS), 1);
    g.choose(1).unwrap();
    assert_eq!(g.state.resigned, ["dove"]);
    let v = g.put_to_cabinet().unwrap();
    assert!(v.ballots.iter().all(|(a, _)| a != "dove"));
    assert_eq!(g.can_reshuffle("dove"), Err(ReshuffleError::Off));
}

/// With the shipped cabinet a vote should usually be won, not drawn by lot.
#[test]
fn most_real_votes_have_a_winner() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    let c = Arc::new(Content::load_dir(dir).unwrap());
    let (mut votes, mut tied) = (0, 0);
    for seed in 0..60 {
        let mut g = Game::new(Arc::clone(&c), seed);
        while !g.is_over() {
            if g.forming_government().is_some() {
                g.form_government(g.default_government()).unwrap();
                continue;
            }
            let pick = if g.can_put_to_cabinet() {
                let v = g.put_to_cabinet().unwrap();
                votes += 1;
                tied += u32::from(v.tied);
                v.option
            } else {
                let opts = g.available_options();
                opts[seed as usize % opts.len()].0
            };
            g.choose(pick).unwrap();
        }
    }
    assert!(votes >= 60);
    assert!(tied * 2 < votes, "{tied} of {votes} votes were tied");
}
