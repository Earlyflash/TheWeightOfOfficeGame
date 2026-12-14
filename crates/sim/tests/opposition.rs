//! Leading the opposition after a lost election (#205, `[election.opposition]`).

use sim::content::Content;
use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{Ending, Game, Replay, SaveGame};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Play the first available option until the game ends; refuse any hung
/// parliament. Returns games lost at an election.
fn lost(c: &Arc<Content>, seed: u64) -> Option<Game> {
    let mut g = Game::new(Arc::clone(c), seed);
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(sim::Government::Opposition).unwrap();
            continue;
        }
        let (i, _) = g.available_options()[0];
        g.choose(i).unwrap();
    }
    matches!(g.state.ending, Some(Ending::LostElection { .. })).then_some(g)
}

fn seats(g: &Game) -> u32 {
    g.state
        .elections
        .last()
        .unwrap()
        .count
        .as_ref()
        .unwrap()
        .yours()
        .seats
}

fn min_seats(c: &Content) -> u32 {
    c.world.election.opposition.as_ref().unwrap().min_seats
}

/// The first seed that loses an election keeping enough seats.
fn offered(c: &Arc<Content>) -> (u64, Game) {
    (0..300)
        .find_map(|s| {
            lost(c, s)
                .filter(|g| seats(g) >= min_seats(c))
                .map(|g| (s, g))
        })
        .expect("some seed loses an election with enough seats")
}

#[test]
fn a_loss_with_enough_seats_reaches_the_opposition_deterministically() {
    let c = content();
    let (seed, mut g) = offered(&c);
    assert!(g.can_lead_opposition(), "seed {seed}");
    let turn = g.state.turn;
    g.lead_opposition().unwrap();
    assert!(!g.is_over() && g.state.opposition);
    assert_eq!(g.state.turn, turn, "leading the opposition takes no turn");
    let id = c
        .world
        .election
        .opposition
        .as_ref()
        .unwrap()
        .dilemma
        .clone();
    assert_eq!(g.state.current.as_deref(), Some(id.as_str()));
    assert!(!g.can_defer());
    assert!(g.can_reshuffle("finance").is_err());
    // Twice is refused.
    assert_eq!(g.lead_opposition().unwrap_err(), GameError::NoOpposition);

    let (i, _) = g.available_options()[0];
    let r = g.choose(i).unwrap();
    let ending = Ending::Opposition {
        term: g.state.elections.last().unwrap().term,
        seats: seats(&g),
    };
    assert_eq!(r.ending.as_ref(), Some(&ending));
    assert_eq!(g.state.ending.as_ref(), Some(&ending));
    assert!(!ending.is_win());
    assert_eq!(ending.cause(), "opposition");
    assert!(!g.can_lead_opposition());

    // Same seed, same choices: the same game, through a replay and a save.
    let again = g.to_replay().unwrap().run(Arc::clone(&c)).unwrap();
    assert_eq!(again.state.ending, g.state.ending);
    assert_eq!(again.state.turn, g.state.turn);
    let json = g.to_save().to_json();
    let loaded = Game::from_save(Arc::clone(&c), SaveGame::from_json(&json).unwrap()).unwrap();
    assert!(loaded.state.opposition);
    let replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
    assert_eq!(replay.actions, g.state.actions);
}

#[test]
fn a_loss_with_too_few_seats_ends_the_game() {
    let c = content();
    let mut tight = (*c).clone();
    tight.world.election.opposition.as_mut().unwrap().min_seats = tight.world.election.seats;
    let tight = Arc::new(tight);
    let (_, g) = offered(&c);
    let mut g = Game {
        content: tight,
        state: g.state.clone(),
    };
    assert!(!g.can_lead_opposition());
    assert_eq!(g.lead_opposition().unwrap_err(), GameError::NoOpposition);
    assert!(g.is_over());
}

#[test]
fn the_opposition_card_never_comes_up_in_government() {
    let c = content();
    let id = c
        .world
        .election
        .opposition
        .as_ref()
        .unwrap()
        .dilemma
        .clone();
    for seed in 0..40 {
        let mut g = Game::new(Arc::clone(&c), seed);
        while !g.is_over() {
            assert_ne!(g.state.current.as_deref(), Some(id.as_str()), "seed {seed}");
            if g.forming_government().is_some() {
                let gov = g.default_government();
                g.form_government(gov).unwrap();
                continue;
            }
            let (i, _) = g.available_options()[0];
            g.choose(i).unwrap();
        }
    }
}

#[test]
fn bad_opposition_config_is_rejected() {
    let c = content();
    let errors = |c: &Content| {
        validate(c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error && i.location.contains("opposition"))
            .count()
    };
    assert_eq!(errors(&c), 0);
    let mut bad = (*c).clone();
    let o = bad.world.election.opposition.as_mut().unwrap();
    o.min_seats = 0;
    o.dilemma = "no_such_card".into();
    assert_eq!(errors(&bad), 2);
    let mut bad = (*c).clone();
    bad.world.election.opposition.as_mut().unwrap().dilemma = "sacked_minister_talks".into();
    assert_eq!(errors(&bad), 1, "a card that can come up in government");
}
