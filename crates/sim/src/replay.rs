//! Replays: the seed, the content version and every player action, in order.
//!
//! "Same seed + same choices = same game", so a replay is enough to rebuild
//! a whole game exactly. Testers attach one to a bug report; agents replay
//! it headlessly (`polsim replay <file>`) or step through it in the GUI
//! (`leader --replay <file> --autoplay N`) to screenshot any turn.
//!
//! Like saves, this is pure conversion to and from JSON text: reading and
//! writing files is the front-end's job.
//!
//! The actions come from [`GameState::actions`](crate::game::GameState),
//! which every [`Game`] records as it is played. A game resumed from a save
//! made before replays existed has an incomplete record;
//! [`Game::to_replay`] returns `None` for it.

use crate::content::Content;
use crate::content::PollBy;
use crate::game::{Game, GameError, PollError};
use crate::inheritance::Inheritance;
use crate::packs::{PackError, PackRef};
use crate::unlocks::Unlocks;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

/// The current replay file format.
pub const REPLAY_FORMAT: u32 = 1;

/// One thing the player did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    /// Took option `option` (index into the dilemma's options) of `dilemma`.
    /// The dilemma id is a check: replaying fails loudly if the game has
    /// drifted to a different dilemma.
    Choose {
        dilemma: String,
        option: usize,
        /// Political capital spent on it (see [`crate::capital`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spend: Option<crate::capital::Spend>,
        /// The minister whose account you backed (see [`crate::accounts`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        back: Option<String>,
    },
    /// Commissioned a poll of this tier.
    Poll {
        tier: String,
        /// Broken down by region or wealth, for a price.
        #[serde(default, skip_serializing_if = "PollBy::is_nation")]
        by: PollBy,
    },
    /// Put `dilemma` off ("Sleep on it").
    Defer { dilemma: String },
    /// Put `dilemma` to a cabinet vote (see [`crate::vote`]). Carrying the
    /// result out is the `Choose` that follows.
    Vote { dilemma: String },
    /// Asked `advisor` to put their account of `dilemma` in writing (see
    /// [`crate::accounts`]).
    Write { dilemma: String, advisor: String },
    /// Made press move `action` towards `paper` (see [`crate::newsroom`]).
    Press { press_move: String, paper: String },
    /// Formed a government after a hung parliament.
    Form {
        government: crate::forming::Government,
    },
    /// Sacked the minister holding `advisor`'s seat in a reshuffle, and
    /// brought in successor `candidate` (index into the seat's
    /// `successors`; missing means the first in line).
    Reshuffle {
        advisor: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        candidate: Option<u32>,
    },
    /// Right after a resignation filled `advisor`'s seat, appointed
    /// successor `candidate` (index into the seat's `successors`) instead.
    Appoint { advisor: String, candidate: u32 },
    /// Reshuffle night: the ministers in seats `a` and `b` swapped
    /// departments.
    Swap { a: String, b: String },
    /// Moved `policy` to `level`, counted from 0 (see [`crate::policies`]).
    Policy { policy: String, level: usize },
    /// Started, paused, resumed, cancelled or protected a great project (see
    /// [`crate::projects`]).
    Project {
        change: crate::projects::ProjectMove,
    },
    /// Answered `question` in the chamber (see [`crate::questions`]). The id
    /// is a check, as for `Choose`.
    Answer {
        question: String,
        tone: crate::questions::Tone,
    },
    /// Answered the inquiry on `topic` (see [`crate::inquiry`]). The topic is
    /// a check, as for `Choose`.
    Testify {
        topic: crate::inquiry::Topic,
        reply: crate::inquiry::Reply,
    },
    /// After losing an election, chose to lead the opposition.
    LeadOpposition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Replay {
    pub format: u32,
    pub content_version: String,
    pub seed: u64,
    /// The starting scenario, if any (see [`Content::with_scenario`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    /// What was unlocked (see [`crate::unlocks`]); `None` = everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlocks: Option<Unlocks>,
    /// The career this one followed, if any (see [`crate::inheritance`]),
    /// without its leader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inheritance: Option<Inheritance>,
    /// What the player did before politics, if they picked anything (see
    /// [`crate::background`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// The subjects the game left out (see [`crate::subjects`]).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub skipped: BTreeSet<String>,
    /// The player packs it was played with (see [`crate::packs`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<PackRef>,
    // The player's leader is left out on purpose: see `crate::leader`.
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    /// The text is not a replay file.
    Corrupt(String),
    /// Written by a newer (or unknown) version of the game.
    UnknownFormat { found: u32 },
    /// The game's content has changed since the replay was recorded.
    ContentChanged { saved: String, current: String },
    /// The player packs it was played with aren't the ones in the content.
    Packs(PackError),
    /// Action `step` (0-based) doesn't fit the game at that point.
    Diverged { step: usize, reason: String },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::Corrupt(e) => write!(f, "the replay file is damaged ({e})"),
            ReplayError::UnknownFormat { found } => write!(
                f,
                "the replay file is format {found}, but this build reads format {REPLAY_FORMAT}"
            ),
            ReplayError::ContentChanged { saved, current } => write!(
                f,
                "the replay was recorded with different game content ({saved}, now {current})"
            ),
            ReplayError::Packs(e) => write!(f, "{e}"),
            ReplayError::Diverged { step, reason } => {
                write!(f, "the replay diverged at action {}: {reason}", step + 1)
            }
        }
    }
}

impl std::error::Error for ReplayError {}

/// What one replayed action produced.
#[derive(Debug, Clone)]
pub enum Step {
    Chose(Box<crate::game::TurnReport>),
    Polled(Box<crate::game::Poll>),
    Pressed(Box<crate::game::LogEntry>),
    Reshuffled(Box<crate::game::Appointment>),
    /// Two ministers swapped departments.
    Swapped(Box<crate::game::LogEntry>),
    /// The cabinet voted on the pending dilemma.
    Voted(Box<crate::vote::CabinetVote>),
    /// A minister answered your request for something in writing.
    Wrote(Box<crate::accounts::Note>),
    /// A policy moved to another level.
    PolicySet(Box<crate::game::LogEntry>),
    /// Something was done about the great project.
    ProjectMoved(Box<crate::game::LogEntry>),
    /// Answered a question in the chamber.
    Answered(Box<crate::questions::Answered>),
    /// Answered a question under oath.
    Testified(Box<crate::inquiry::Testified>),
    /// Took up the offer to lead the opposition.
    Opposition,
}

/// Make sure `dilemma` is the one about to be dealt with. Which of several
/// papers you took (see [`crate::evenings`]) isn't an action of its own: the
/// dilemma named by the action says so.
fn open(game: &mut Game, dilemma: &str) -> Result<(), String> {
    game.open_paper(dilemma).map_err(|_| {
        let current = game.state.current.as_deref().unwrap_or_default();
        format!("expected dilemma `{dilemma}`, the game is on `{current}`")
    })
}

impl Replay {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("replay always serialises")
    }

    pub fn from_json(text: &str) -> Result<Self, ReplayError> {
        #[derive(Deserialize)]
        struct Header {
            format: u32,
        }
        let header: Header =
            serde_json::from_str(text).map_err(|e| ReplayError::Corrupt(e.to_string()))?;
        if header.format != REPLAY_FORMAT {
            return Err(ReplayError::UnknownFormat {
                found: header.format,
            });
        }
        serde_json::from_str(text).map_err(|e| ReplayError::Corrupt(e.to_string()))
    }

    /// A fresh game at the replay's starting point, before any action.
    /// Refuses replays recorded against other content.
    /// `content` may be the plain content: the replay's scenario is applied.
    /// Its player packs have to be in `content` already, as for a save.
    pub fn start(&self, content: Arc<Content>) -> Result<Game, ReplayError> {
        crate::packs::same_packs(&self.packs, &content.packs).map_err(ReplayError::Packs)?;
        let content = crate::save::for_scenario(content, self.scenario.as_deref())
            .ok_or_else(|| ReplayError::Corrupt("unknown scenario".into()))?;
        if self.content_version != content.version() {
            return Err(ReplayError::ContentChanged {
                saved: self.content_version.clone(),
                current: content.version().to_string(),
            });
        }
        let content = crate::save::for_background(content, self.background.as_deref())
            .ok_or_else(|| ReplayError::Corrupt("unknown background".into()))?;
        let content = match content.skipped == self.skipped {
            true => content,
            false => Arc::new(content.skipping(&self.skipped)),
        };
        let unlocks = self.unlocks.clone();
        match &self.inheritance {
            None => Ok(Game::with_unlocks(content, self.seed, unlocks)),
            Some(i) => Game::inheriting(content, self.seed, unlocks, i.clone())
                .ok_or_else(|| ReplayError::Corrupt("a scenario can't inherit".into())),
        }
    }

    /// Apply action `step` to `game`, which must have had actions
    /// `0..step` applied already.
    pub fn apply(&self, game: &mut Game, step: usize) -> Result<Step, ReplayError> {
        let diverged = |reason: String| ReplayError::Diverged { step, reason };
        let action = self
            .actions
            .get(step)
            .ok_or_else(|| diverged("there is no such action".into()))?;
        match action {
            Action::Choose {
                dilemma,
                option,
                spend,
                back,
            } => {
                open(game, dilemma).map_err(diverged)?;
                if let Some(id) = back {
                    game.back(Some(id))
                        .map_err(|e| diverged(format!("back `{id}`: {e}")))?;
                }
                game.choose_spending(*option, *spend)
                    .map(|r| Step::Chose(Box::new(r)))
                    .map_err(|e: GameError| diverged(e.to_string()))
            }
            Action::Defer { dilemma } => {
                open(game, dilemma).map_err(diverged)?;
                game.defer()
                    .map(|r| Step::Chose(Box::new(r)))
                    .map_err(|e: GameError| diverged(e.to_string()))
            }
            Action::Vote { dilemma } => {
                open(game, dilemma).map_err(diverged)?;
                game.put_to_cabinet()
                    .map(|v| Step::Voted(Box::new(v)))
                    .map_err(|e: GameError| diverged(e.to_string()))
            }
            Action::Write { dilemma, advisor } => {
                open(game, dilemma).map_err(diverged)?;
                game.ask_in_writing(advisor)
                    .map(|n| Step::Wrote(Box::new(n)))
                    .map_err(|e| diverged(format!("in writing from `{advisor}`: {e}")))
            }
            Action::Poll { tier, by } => game
                .commission_poll_by(tier, *by)
                .map(|p| Step::Polled(Box::new(p)))
                .map_err(|e: PollError| diverged(format!("poll `{tier}`: {e}"))),
            Action::Press { press_move, paper } => game
                .press_move(press_move, paper)
                .map(|e| Step::Pressed(Box::new(e)))
                .map_err(|e| diverged(format!("press `{press_move}` on `{paper}`: {e}"))),
            Action::Reshuffle { advisor, candidate } => game
                .reshuffle_to(advisor, candidate.map(|c| c as usize))
                .map(|a| Step::Reshuffled(Box::new(a)))
                .map_err(|e| diverged(format!("reshuffle `{advisor}`: {e}"))),
            Action::Appoint { advisor, candidate } => game
                .appoint_instead(advisor, *candidate as usize)
                .map(|a| Step::Reshuffled(Box::new(a)))
                .map_err(|e| diverged(format!("appoint to `{advisor}`: {e}"))),
            Action::Swap { a, b } => game
                .swap(a, b)
                .map(|e| Step::Swapped(Box::new(e)))
                .map_err(|e| diverged(format!("swap `{a}` and `{b}`: {e}"))),
            Action::Policy { policy, level } => game
                .set_policy(policy, *level)
                .map(|e| Step::PolicySet(Box::new(e)))
                .map_err(|e| diverged(format!("policy `{policy}`: {e}"))),
            Action::Project { change } => game
                .move_project(change.clone())
                .map(|e| Step::ProjectMoved(Box::new(e)))
                .map_err(|e| diverged(format!("project: {e}"))),
            Action::Answer { question, tone } => {
                let asked = game.question().map(|q| q.def.id.clone());
                if asked.as_ref() != Some(question) {
                    let now = asked.unwrap_or_default();
                    return Err(diverged(format!(
                        "expected question `{question}`, the chamber is on `{now}`"
                    )));
                }
                game.answer(*tone)
                    .map(|a| Step::Answered(Box::new(a)))
                    .map_err(|e| diverged(format!("question `{question}`: {e}")))
            }
            Action::Testify { topic, reply } => {
                if game.hearing().map(|h| h.topic) != Some(*topic) {
                    return Err(diverged(format!("the inquiry isn't asking `{topic:?}`")));
                }
                game.testify(*reply)
                    .map(|t| Step::Testified(Box::new(t)))
                    .map_err(|e| diverged(format!("under oath: {e}")))
            }
            Action::LeadOpposition => game
                .lead_opposition()
                .map(|()| Step::Opposition)
                .map_err(|e: GameError| diverged(format!("lead the opposition: {e}"))),
            Action::Form { government } => game
                .form_government(government.clone())
                .map(|r| Step::Chose(Box::new(r)))
                .map_err(|e: GameError| diverged(format!("form a government: {e}"))),
        }
    }

    /// Replay every action and return the finished game.
    pub fn run(&self, content: Arc<Content>) -> Result<Game, ReplayError> {
        let mut game = self.start(content)?;
        for step in 0..self.actions.len() {
            self.apply(&mut game, step)?;
        }
        Ok(game)
    }
}

impl Game {
    /// The replay of this game so far, or `None` if the game was resumed
    /// from a save made before actions were recorded.
    pub fn to_replay(&self) -> Option<Replay> {
        let choices = self
            .state
            .actions
            .iter()
            .filter(|a| matches!(a, Action::Choose { .. }))
            .count();
        let polls = self
            .state
            .actions
            .iter()
            .filter(|a| matches!(a, Action::Poll { .. }))
            .count();
        let pressed = self
            .state
            .actions
            .iter()
            .filter(|a| matches!(a, Action::Press { .. }))
            .count();
        let decided = self.state.history.iter().filter(|o| !o.deputy).count();
        if choices != decided
            || polls != self.state.polls.len()
            || pressed != self.state.press_moves.len()
        {
            return None;
        }
        Some(Replay {
            format: REPLAY_FORMAT,
            content_version: self.content.version().to_string(),
            seed: self.state.seed,
            scenario: self.state.scenario.clone(),
            unlocks: self.state.unlocks.clone(),
            inheritance: self.state.inheritance.as_ref().map(Inheritance::anonymous),
            background: self.state.background.clone(),
            skipped: self.state.skipped.clone(),
            packs: self.state.packs.clone(),
            actions: self.state.actions.clone(),
        })
    }
}
