//! Replays: seed + content version + actions must rebuild a game exactly.

use sim::{Action, Content, Game, REPLAY_FORMAT, Replay, ReplayError};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Play to the end with a varied policy, polling now and then.
fn play(content: &Arc<Content>, seed: u64) -> Game {
    let mut game = Game::new(Arc::clone(content), seed);
    let tiers: Vec<String> = content
        .world
        .polls
        .tiers
        .iter()
        .map(|t| t.id.clone())
        .collect();
    while !game.is_over() {
        if game.forming_government().is_some() {
            game.form_government(game.default_government()).unwrap();
            continue;
        }
        let turn = game.state.turn as usize;
        if turn % 3 == 1
            && let Some(tier) = tiers.get(turn % tiers.len().max(1))
        {
            let _ = game.commission_poll(tier);
        }
        let opts = game.available_options();
        let pick = opts[(turn * 7 + 3) % opts.len()].0;
        game.choose(pick).expect("valid choice");
    }
    game
}

fn state_json(game: &Game) -> String {
    serde_json::to_string(&game.state).unwrap()
}

#[test]
fn replay_reproduces_the_final_state() {
    let c = content();
    let mut polled = 0;
    for seed in [1, 7, 42] {
        let game = play(&c, seed);
        polled += game.state.polls.len();
        let replay = game.to_replay().expect("a fresh game records every action");
        assert_eq!(replay.format, REPLAY_FORMAT);
        assert_eq!(
            replay.actions.len(),
            game.state.history.iter().filter(|o| !o.deputy).count()
                + game.state.polls.len()
                + game
                    .state
                    .actions
                    .iter()
                    .filter(|a| matches!(a, sim::Action::Form { .. }))
                    .count()
        );
        // Through JSON, as a tester's file would go.
        let replay = Replay::from_json(&replay.to_json()).expect("round-trips");
        let again = replay.run(Arc::clone(&c)).expect("replays");
        assert_eq!(state_json(&again), state_json(&game), "seed {seed}");
    }
    assert!(polled > 0, "the test games should include polls");
}

#[test]
fn replay_steps_one_action_at_a_time() {
    let c = content();
    let game = play(&c, 3);
    let replay = game.to_replay().unwrap();
    let mut step = replay.start(Arc::clone(&c)).unwrap();
    for i in 0..replay.actions.len() {
        replay.apply(&mut step, i).expect("step applies");
    }
    assert_eq!(state_json(&step), state_json(&game));
}

#[test]
fn replay_refuses_other_content_and_divergence() {
    let c = content();
    let game = play(&c, 5);
    let mut replay = game.to_replay().unwrap();

    let mut other = replay.clone();
    other.content_version = "something-else".into();
    assert!(matches!(
        other.run(Arc::clone(&c)),
        Err(ReplayError::ContentChanged { .. })
    ));

    replay.actions.insert(
        0,
        Action::Choose {
            dilemma: "no_such_dilemma".into(),
            option: 0,
            spend: None,
            back: None,
        },
    );
    assert!(matches!(
        replay.run(Arc::clone(&c)),
        Err(ReplayError::Diverged { step: 0, .. })
    ));

    assert!(matches!(
        Replay::from_json(r#"{"format": 99}"#),
        Err(ReplayError::UnknownFormat { found: 99 })
    ));
}

#[test]
fn save_round_trip_keeps_the_replay() {
    let c = content();
    let mut game = Game::new(Arc::clone(&c), 11);
    for _ in 0..5 {
        let pick = game.available_options()[0].0;
        game.choose(pick).unwrap();
    }
    let resumed = Game::from_save(Arc::clone(&c), game.to_save()).unwrap();
    assert_eq!(resumed.to_replay(), game.to_replay());
    assert!(resumed.to_replay().is_some());
}
