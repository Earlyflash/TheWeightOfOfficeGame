//! Saves and replays from earlier releases must still load (#285).
//!
//! `scripts/prepare-release.sh` writes fixtures from each release's content
//! into `tests/fixtures/saves/v<version>/` with the ignored
//! `write_release_fixtures` test below. `old_releases_still_load` then reads
//! every one of them in the current build. A fixture may:
//! - load and play on (the content is unchanged), or
//! - be refused with a clear message: made with different content, or an
//!   older save format that was deliberately retired by bumping
//!   [`SAVE_FORMAT`] / [`REPLAY_FORMAT`];
//!
//! but it must never come back "damaged" (a save field changed without a
//! format bump or migration), diverge, or panic.

use sim::{Content, Game, REPLAY_FORMAT, Replay, ReplayError, SAVE_FORMAT, SaveError, SaveGame};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MID_GAME: &str = "mid-game.save.json";
const HUNG: &str = "hung-parliament.save.json";
const REPLAY: &str = "game.replay.json";
/// What the replay should end with when it runs on its own content.
const REPLAY_RESULT: &str = "game.replay.result.txt";

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/saves")
}

/// A fixed, varied policy so fixtures cover different options.
fn pick(game: &Game) -> usize {
    let opts = game.available_options();
    opts[(game.state.turn as usize * 7 + 3) % opts.len()].0
}

/// One step of the fixed policy. False once the game is over.
fn step(game: &mut Game) -> bool {
    if game.is_over() {
        return false;
    }
    if game.forming_government().is_some() {
        let g = game.default_government();
        game.form_government(g).expect("valid government");
    } else {
        game.choose(pick(game)).expect("valid choice");
    }
    true
}

fn summary(game: &Game) -> String {
    format!(
        "decisions {} term {} over {}\n",
        game.state.history.len(),
        game.term(),
        game.is_over()
    )
}

/// Writes this build's fixtures into `$SAVE_FIXTURE_DIR`. Run by
/// `scripts/prepare-release.sh`; ignored otherwise.
#[test]
#[ignore = "writes release fixtures; run by scripts/prepare-release.sh"]
fn write_release_fixtures() {
    let dir = std::env::var_os("SAVE_FIXTURE_DIR").expect("set SAVE_FIXTURE_DIR");
    write_fixtures(Path::new(&dir));
}

fn write_fixtures(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let content = content();

    // Mid-game: ten decisions into seed 7.
    let mut game = Game::new(Arc::clone(&content), 7);
    for _ in 0..10 {
        step(&mut game);
    }
    assert!(!game.is_over(), "seed 7 should still be running");
    std::fs::write(dir.join(MID_GAME), game.to_save().to_json()).unwrap();

    // Hung parliament: the first seed whose election leaves no majority,
    // saved while the government is being formed.
    let hung = (1..500u64)
        .find_map(|seed| {
            let mut game = Game::new(Arc::clone(&content), seed);
            while game.forming_government().is_none() && !game.is_over() {
                game.choose(pick(&game)).expect("valid choice");
            }
            game.forming_government().is_some().then_some(game)
        })
        .expect("some seed ends in a hung parliament");
    std::fs::write(dir.join(HUNG), hung.to_save().to_json()).unwrap();

    // A whole game as a replay, with how it ended.
    let mut game = Game::new(Arc::clone(&content), 3);
    while step(&mut game) {}
    let replay = game.to_replay().expect("a fresh game records every action");
    std::fs::write(dir.join(REPLAY), replay.to_json()).unwrap();
    std::fs::write(dir.join(REPLAY_RESULT), summary(&game)).unwrap();
}

fn check_save(path: &Path, content: &Arc<Content>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let save = match SaveGame::from_json(&text) {
        Ok(s) => s,
        Err(SaveError::UnknownFormat { found }) if found < SAVE_FORMAT => return Ok(()),
        Err(e) => {
            return Err(format!(
                "{e}. If the save format changed on purpose, bump SAVE_FORMAT \
                 (or add a migration in SaveGame::from_json) and say so in the \
                 changelog fragment"
            ));
        }
    };
    match Game::from_save(Arc::clone(content), save) {
        Ok(mut game) => {
            // It resumes: play on a few turns.
            for _ in 0..5 {
                step(&mut game);
            }
            Ok(())
        }
        Err(SaveError::ContentChanged { .. }) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn check_replay(dir: &Path, content: &Arc<Content>) -> Result<(), String> {
    let text = std::fs::read_to_string(dir.join(REPLAY)).map_err(|e| e.to_string())?;
    let replay = match Replay::from_json(&text) {
        Ok(r) => r,
        Err(ReplayError::UnknownFormat { found }) if found < REPLAY_FORMAT => return Ok(()),
        Err(e) => {
            return Err(format!(
                "{e}. If the replay format changed on purpose, bump REPLAY_FORMAT \
                 and say so in the changelog fragment"
            ));
        }
    };
    match replay.run(Arc::clone(content)) {
        Ok(game) => {
            let want = std::fs::read_to_string(dir.join(REPLAY_RESULT)).unwrap_or_default();
            if summary(&game) == want {
                Ok(())
            } else {
                Err(format!(
                    "replayed to `{}`, expected `{}`",
                    summary(&game).trim(),
                    want.trim()
                ))
            }
        }
        Err(ReplayError::ContentChanged { .. }) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[test]
fn old_releases_still_load() {
    let content = content();
    let mut releases: Vec<PathBuf> = std::fs::read_dir(fixtures_root())
        .expect("tests/fixtures/saves exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    releases.sort();
    assert!(!releases.is_empty(), "no release fixtures");
    let mut failures = Vec::new();
    for dir in &releases {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        for file in [MID_GAME, HUNG] {
            if let Err(e) = check_save(&dir.join(file), &content) {
                failures.push(format!("{name}/{file}: {e}"));
            }
        }
        if let Err(e) = check_replay(dir, &content) {
            failures.push(format!("{name}/{REPLAY}: {e}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The fixtures for the current content load and play exactly: this is
/// what a release's own fixtures look like on the day they are written.
#[test]
fn fresh_fixtures_resume_and_replay() {
    let dir = std::env::temp_dir().join(format!("sim-fixtures-{}", std::process::id()));
    write_fixtures(&dir);
    let content = content();
    for file in [MID_GAME, HUNG] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let save = SaveGame::from_json(&text).unwrap();
        Game::from_save(Arc::clone(&content), save).expect("resumes");
    }
    let hung = SaveGame::from_json(&std::fs::read_to_string(dir.join(HUNG)).unwrap()).unwrap();
    let hung = Game::from_save(Arc::clone(&content), hung).unwrap();
    assert!(hung.forming_government().is_some());
    check_replay(&dir, &content).expect("replays to the same end");
    let _ = std::fs::remove_dir_all(&dir);
}
