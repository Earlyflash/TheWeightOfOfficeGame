//! Replays in the GUI: `--replay <file>` steps through a recorded game (with
//! `--autoplay N`, stopping after N decisions) so a screenshot can be taken
//! at any turn, and every finished game leaves a replay next to the save for
//! bug reports. The sim does the (de)serialising and replaying.

use crate::{LeaderApp, Screen};
use sim::{Replay, Step};
use std::path::Path;
use std::sync::Arc;

/// Written to the save folder when a game ends.
pub(crate) const LAST_GAME: &str = "last-game.replay.json";

impl LeaderApp {
    /// Load `path` and replay it, stopping after `--autoplay` decisions if
    /// that is set. Problems go to stderr and leave the title screen up.
    pub(crate) fn play_replay(&mut self, path: &Path) {
        let Some(content) = &self.content else {
            return;
        };
        let replay = match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| Replay::from_json(&t).map_err(|e| e.to_string()))
        {
            Ok(r) => r,
            Err(e) => {
                eprintln!("--replay {}: {e}", path.display());
                return;
            }
        };
        let started = content
            .with_packs_of(&replay.packs, &self.packs.packs)
            .map_err(|e| e.to_string())
            .and_then(|c| replay.start(Arc::new(c)).map_err(|e| e.to_string()));
        let mut game = match started {
            Ok(g) => g,
            Err(e) => {
                eprintln!("--replay {}: {e}", path.display());
                return;
            }
        };
        let limit = (self.args.autoplay > 0).then_some(self.args.autoplay as usize);
        let mut decisions = 0;
        self.screen = Screen::Playing;
        for step in 0..replay.actions.len() {
            if limit.is_some_and(|n| decisions >= n) {
                break;
            }
            match replay.apply(&mut game, step) {
                Ok(Step::Chose(report)) => {
                    decisions += 1;
                    self.screen = Screen::Report(report);
                }
                Ok(
                    Step::Polled(_)
                    | Step::Pressed(_)
                    | Step::Reshuffled(_)
                    | Step::Swapped(_)
                    | Step::Voted(_)
                    | Step::Wrote(_)
                    | Step::PolicySet(_)
                    | Step::ProjectMoved(_)
                    | Step::Answered(_)
                    | Step::Testified(_)
                    | Step::Opposition,
                ) => {}
                Err(e) => {
                    eprintln!("--replay {}: {e}", path.display());
                    break;
                }
            }
        }
        if !self.args.stop_on_report || game.is_over() {
            self.screen = if game.is_over() {
                Screen::Over
            } else {
                Screen::Playing
            };
        }
        self.put_in_play(game);
    }
}

/// Write the finished game's replay into `dir`. Failures go to stderr.
pub(crate) fn write_last_game(game: &sim::Game, dir: &Path) {
    let Some(replay) = game.to_replay() else {
        return;
    };
    let path = dir.join(LAST_GAME);
    let result =
        std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, replay.to_json()));
    if let Err(e) = result {
        eprintln!("writing {} failed: {e}", path.display());
    }
}
