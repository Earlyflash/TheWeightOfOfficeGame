//! Save games: a saved and resumed game must play out exactly like one that
//! was never interrupted (determinism, rule 3).

use sim::{Content, Game, SAVE_FORMAT, SaveError, SaveGame};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// A fixed, varied policy so runs exercise different options.
fn pick(game: &Game) -> usize {
    let opts = game.available_options();
    opts[(game.state.turn as usize * 7 + 3) % opts.len()].0
}

/// Play to the end (or `limit` choices), returning a transcript.
fn play(game: &mut Game, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..limit {
        if game.is_over() {
            break;
        }
        if game.forming_government().is_some() {
            let report = game
                .form_government(game.default_government())
                .expect("valid government");
            out.push(report.outcome);
            continue;
        }
        let report = game.choose(pick(game)).expect("valid choice");
        out.push(serde_json::to_string(&report).unwrap());
    }
    out
}

fn state_json(game: &Game) -> String {
    serde_json::to_string(&game.state).unwrap()
}

#[test]
fn resumed_game_matches_uninterrupted_game() {
    let c = content();
    for seed in [1, 7, 42, 1234] {
        for split in [0, 1, 5, 12] {
            let mut straight = Game::new(Arc::clone(&c), seed);
            let mut transcript = play(&mut straight, split);
            transcript.extend(play(&mut straight, 1000));

            let mut first = Game::new(Arc::clone(&c), seed);
            let mut resumed_transcript = play(&mut first, split);
            let text = first.to_save().to_json();
            let mut resumed =
                Game::from_save(Arc::clone(&c), SaveGame::from_json(&text).unwrap()).unwrap();
            assert_eq!(state_json(&first), state_json(&resumed));
            resumed_transcript.extend(play(&mut resumed, 1000));

            assert_eq!(transcript, resumed_transcript, "seed {seed}, split {split}");
            assert_eq!(state_json(&straight), state_json(&resumed));
            assert!(resumed.is_over());
        }
    }
}

#[test]
fn save_records_seed_format_and_content_version() {
    let c = content();
    let save = Game::new(Arc::clone(&c), 99).to_save();
    assert_eq!(save.format, SAVE_FORMAT);
    assert_eq!(save.seed, 99);
    assert_eq!(save.content_version, c.version());
    assert_eq!(c.version().len(), 16);
    // Loading the same content twice gives the same version.
    assert_eq!(content().version(), c.version());
}

#[test]
fn refuses_save_from_other_content() {
    let c = content();
    let mut save = Game::new(Arc::clone(&c), 3).to_save();
    save.content_version = "0000000000000000".into();
    let err = Game::from_save(c, save).err().expect("refused");
    assert!(matches!(err, SaveError::ContentChanged { .. }));
    assert!(err.to_string().contains("different game content"));
}

#[test]
fn refuses_unknown_format_and_garbage() {
    let c = content();
    let mut save = Game::new(Arc::clone(&c), 3).to_save();
    save.format = SAVE_FORMAT + 1;
    let text = save.to_json();
    assert_eq!(
        SaveGame::from_json(&text).err(),
        Some(SaveError::UnknownFormat {
            found: SAVE_FORMAT + 1
        })
    );
    assert!(matches!(
        SaveGame::from_json("not a save"),
        Err(SaveError::Corrupt(_))
    ));
    assert!(matches!(
        SaveGame::from_json("{\"format\": 1}"),
        Err(SaveError::Corrupt(_))
    ));
}
