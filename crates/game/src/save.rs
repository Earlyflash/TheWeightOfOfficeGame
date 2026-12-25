//! Autosave: one save slot in the platform's data folder.
//!
//! - Linux: `$XDG_DATA_HOME/the-weight-of-office/` (default `~/.local/share/...`)
//! - Windows: `%APPDATA%\the-weight-of-office\`
//!
//! `LEADER_SAVE_DIR` overrides the folder (tests, screenshots). The sim does
//! the (de)serialising; this module only moves text to and from disk.

use crate::LeaderApp;
use sim::{Content, Game, SaveGame};
use std::path::PathBuf;
use std::sync::Arc;

const APP_DIR: &str = "the-weight-of-office";
const FILE: &str = "autosave.json";

/// What the title screen should offer.
pub(crate) enum SaveSlot {
    Empty,
    /// A save that can be resumed, with a one-line summary.
    Ready(String),
    /// A save exists but can't be used; the reason is shown on the title.
    Unusable(String),
}

pub(crate) fn save_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("LEADER_SAVE_DIR") {
        return Some(PathBuf::from(d));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.map(|b| b.join(APP_DIR))
}

fn save_path() -> Option<PathBuf> {
    save_dir().map(|d| d.join(FILE))
}

fn read(content: &Arc<Content>) -> Option<Result<Game, String>> {
    let text = std::fs::read_to_string(save_path()?).ok()?;
    Some(
        SaveGame::from_json(&text)
            .and_then(|s| Game::from_save(Arc::clone(content), s))
            .map_err(|e| e.to_string()),
    )
}

impl LeaderApp {
    /// Saving is off for automated runs (`--autoplay` / `--screenshot`)
    /// unless `LEADER_SAVE_DIR` points them somewhere harmless.
    pub(crate) fn saving_enabled(&self) -> bool {
        !self.args.automated() || std::env::var_os("LEADER_SAVE_DIR").is_some()
    }

    /// Look at the save slot (for the title screen).
    pub(crate) fn refresh_save_slot(&mut self) {
        let Some(content) = &self.content else {
            self.save_slot = SaveSlot::Empty;
            return;
        };
        self.save_slot = match read(content) {
            None => SaveSlot::Empty,
            Some(Ok(g)) if g.is_over() => SaveSlot::Empty,
            Some(Ok(g)) => SaveSlot::Ready(format!(
                "{}Term {}, {} {} · {} decisions taken",
                match g.content.leader.as_ref().and_then(|l| l.surname()) {
                    Some(_) => format!("{} · ", g.content.leader_address()),
                    None => String::new(),
                },
                g.term(),
                g.content.world.game.turn_label,
                g.turn_in_term(),
                g.state.history.len()
            )),
            Some(Err(e)) => SaveSlot::Unusable(format!("Your saved game can't be continued: {e}.")),
        };
    }

    /// Resume the saved game, if it can be.
    pub(crate) fn continue_game(&mut self) -> bool {
        let Some(content) = &self.content else {
            return false;
        };
        match read(content) {
            Some(Ok(g)) if !g.is_over() => {
                self.telemetry.game_resumed(&g);
                self.game = Some(g);
                self.news = None;
                self.recorded = None;
                self.screen = crate::Screen::Playing;
                self.start_guide();
                self.open_handover();
                true
            }
            _ => {
                self.refresh_save_slot();
                false
            }
        }
    }

    /// Write the current game to the slot, or clear the slot if it's over.
    /// Failures are reported on stderr but never interrupt play.
    pub(crate) fn autosave(&mut self) {
        if !self.saving_enabled() {
            return;
        }
        let (Some(game), Some(path)) = (&self.game, save_path()) else {
            return;
        };
        if game.is_over() {
            if let Some(dir) = path.parent() {
                crate::replay::write_last_game(game, dir);
            }
            let _ = std::fs::remove_file(&path);
            self.record_result();
            return;
        }
        let result = (|| {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            // Write then rename, so a crash mid-write never leaves a
            // half-written save behind.
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, game.to_save().to_json())?;
            std::fs::rename(&tmp, &path)
        })();
        if let Err(e) = result {
            eprintln!("autosave to {} failed: {e}", path.display());
        }
    }
}
