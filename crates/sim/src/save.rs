//! Save games. Pure conversion to and from JSON text: reading and writing
//! files is the front-end's job, so the sim stays free of I/O.
//!
//! A save is versioned twice:
//! - `format` is the shape of this file. Bump [`SAVE_FORMAT`] whenever
//!   `GameState` changes in a way old saves can't be read into (new fields
//!   with `#[serde(default)]` don't need a bump), and add a migration in
//!   [`SaveGame::from_json`] if old saves should keep working. Each
//!   release's saves are kept in `tests/fixtures/saves/`, and
//!   `tests/fixtures.rs` fails if one of them no longer reads.
//! - `content_version` is [`Content::version`]: a save made against
//!   different content is refused, because dilemma ids, meters and odds
//!   may no longer mean what they did.

use crate::content::Content;
use crate::game::{Game, GameState};
use crate::packs::PackError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::Arc;

/// The current save file format.
pub const SAVE_FORMAT: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGame {
    pub format: u32,
    pub content_version: String,
    /// The seed the game was started with. Also in `state`; kept here so a
    /// save can be identified without reading the whole state.
    pub seed: u64,
    pub state: GameState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The text is not a save file at all.
    Corrupt(String),
    /// Written by a newer (or unknown) version of the game.
    UnknownFormat { found: u32 },
    /// The game's content has changed since this save was made.
    ContentChanged { saved: String, current: String },
    /// The player packs it was played with aren't the ones in `content`.
    Packs(PackError),
    /// The save refers to things the content doesn't have.
    Inconsistent(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Corrupt(e) => write!(f, "the save file is damaged ({e})"),
            SaveError::UnknownFormat { found } => write!(
                f,
                "the save file is format {found}, but this build reads format {SAVE_FORMAT}"
            ),
            SaveError::ContentChanged { saved, current } => write!(
                f,
                "the save was made with different game content ({saved}, now {current})"
            ),
            SaveError::Packs(e) => write!(f, "{e}"),
            SaveError::Inconsistent(e) => write!(f, "the save doesn't match the content ({e})"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Just enough of a save to decide how to read the rest.
#[derive(Deserialize)]
struct Header {
    format: u32,
}

impl SaveGame {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("game state always serialises")
    }

    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let header: Header =
            serde_json::from_str(text).map_err(|e| SaveError::Corrupt(e.to_string()))?;
        if header.format != SAVE_FORMAT {
            return Err(SaveError::UnknownFormat {
                found: header.format,
            });
        }
        serde_json::from_str(text).map_err(|e| SaveError::Corrupt(e.to_string()))
    }
}

impl Game {
    /// Snapshot this game for saving.
    pub fn to_save(&self) -> SaveGame {
        SaveGame {
            format: SAVE_FORMAT,
            content_version: self.content.version().to_string(),
            seed: self.state.seed,
            state: self.state.clone(),
        }
    }

    /// Resume a saved game. Refuses saves made against other content.
    /// `content` may be the plain content: a save from a scenario game
    /// re-applies its scenario, and one with a leader their names and
    /// background. Its player packs have to be in `content` already: see
    /// [`Content::with_packs_of`].
    pub fn from_save(content: Arc<Content>, save: SaveGame) -> Result<Game, SaveError> {
        crate::packs::same_packs(&save.state.packs, &content.packs).map_err(SaveError::Packs)?;
        let content = for_scenario(content, save.state.scenario.as_deref())
            .ok_or_else(|| SaveError::Inconsistent("unknown scenario".into()))?;
        let content = match &save.state.leader {
            Some(l) if content.leader.is_none() => Arc::new(content.with_leader(l)),
            _ => content,
        };
        let content = Content::for_inheritance(content, save.state.inheritance.as_ref());
        let content = for_background(content, save.state.background.as_deref())
            .ok_or_else(|| SaveError::Inconsistent("unknown background".into()))?;
        if save.format != SAVE_FORMAT {
            return Err(SaveError::UnknownFormat { found: save.format });
        }
        if save.content_version != content.version() {
            return Err(SaveError::ContentChanged {
                saved: save.content_version,
                current: content.version().to_string(),
            });
        }
        if let Some(id) = &save.state.current
            && content.dilemma(id).is_none()
        {
            return Err(SaveError::Inconsistent(format!("unknown dilemma `{id}`")));
        }
        if let Some(id) = save
            .state
            .evening
            .iter()
            .find(|id| content.dilemma(id).is_none())
        {
            return Err(SaveError::Inconsistent(format!("unknown dilemma `{id}`")));
        }
        if let Some(r) = save
            .state
            .crises
            .iter()
            .find(|r| content.crisis(&r.id).is_none())
        {
            return Err(SaveError::Inconsistent(format!(
                "unknown crisis `{}`",
                r.id
            )));
        }
        if let Some(p) = &save.state.project
            && content.project(&p.id).is_none()
        {
            return Err(SaveError::Inconsistent(format!(
                "unknown project `{}`",
                p.id
            )));
        }
        Ok(Game {
            content,
            state: save.state,
        })
    }
}

/// `content` with `scenario` applied, unless it already is. `None` if the
/// content has no such scenario.
pub(crate) fn for_scenario(content: Arc<Content>, scenario: Option<&str>) -> Option<Arc<Content>> {
    match scenario {
        Some(id) if content.scenario.as_deref() != Some(id) => {
            content.with_scenario(id).map(Arc::new)
        }
        _ => Some(content),
    }
}

/// `content` for a leader with `background`, or with none. `None` if the
/// content has no such background.
pub(crate) fn for_background(
    content: Arc<Content>,
    background: Option<&str>,
) -> Option<Arc<Content>> {
    if content.background.as_deref() == background {
        return Some(content);
    }
    match background {
        Some(id) => content.with_background(id).map(Arc::new),
        None => {
            let mut plain = Content::clone(&content);
            plain.background = None;
            Some(Arc::new(plain))
        }
    }
}
