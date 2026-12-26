//! Extra content that scenario wins unlock (#444). A successor, a dilemma or
//! a whole dilemma file can name a [`Key`]: `unlock = "the_border"`, or
//! `"the_border:gold"` when it takes gold there. Until the player has that
//! win, it is left out of the game.
//!
//! The sim never sees the player's record. The front-end works out which
//! wins they have ([`Content::unlocks`]) and starts the game with them; the
//! set is kept in [`GameState::unlocks`](crate::game::GameState::unlocks)
//! and in replays, so a game always plays out the same way.

use crate::content::{Content, UnlockAt};
use crate::game::Game;
use crate::scenario::ScenarioResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The win something waits for: `"<scenario id>"` or `"<scenario id>:gold"`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Key {
    pub scenario: String,
    pub at: UnlockAt,
}

impl From<String> for Key {
    fn from(s: String) -> Key {
        match s.strip_suffix(":gold") {
            Some(id) => Key {
                scenario: id.to_string(),
                at: UnlockAt::Gold,
            },
            None => Key {
                scenario: s,
                at: UnlockAt::Met,
            },
        }
    }
}

impl From<Key> for String {
    fn from(k: Key) -> String {
        match k.at {
            UnlockAt::Met => k.scenario,
            UnlockAt::Gold => format!("{}:gold", k.scenario),
        }
    }
}

/// The wins a game was started with.
pub type Unlocks = BTreeSet<Key>;

/// Whether content waiting for `key` is in a game started with `unlocks`
/// (`None` = everything is).
pub fn is_open(unlocks: Option<&Unlocks>, key: &Option<Key>) -> bool {
    match (unlocks, key) {
        (Some(have), Some(key)) => have.contains(key),
        _ => true,
    }
}

/// Something a scenario win adds to every later game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reward {
    /// A new candidate for a seat in cabinet, by name.
    Minister { name: String },
    /// This many new dilemmas.
    Dilemmas(usize),
}

impl Reward {
    /// What it is without giving away who: "a new minister".
    pub fn teaser(&self) -> String {
        match self {
            Reward::Minister { .. } => "a new minister".into(),
            Reward::Dilemmas(1) => "a new dilemma".into(),
            Reward::Dilemmas(n) => format!("{n} new dilemmas"),
        }
    }

    /// What it is, once it's yours: "minister Nadia Orlen".
    pub fn label(&self) -> String {
        match self {
            Reward::Minister { name, .. } => format!("minister {name}"),
            other => other.teaser(),
        }
    }
}

impl Content {
    /// The rewards for exactly `key`, ministers first. A gold win also earns
    /// what meeting the goal does; ask for both.
    pub fn rewards(&self, key: &Key) -> Vec<Reward> {
        let is = |k: &Option<Key>| k.as_ref() == Some(key);
        let mut out: Vec<Reward> = Vec::new();
        for a in &self.world.advisors {
            for s in a.successors.iter().filter(|s| is(&s.unlock)) {
                out.push(Reward::Minister {
                    name: s.name.clone(),
                });
            }
        }
        let dilemmas = self.dilemmas.iter().filter(|d| is(&d.unlock)).count();
        if dilemmas > 0 {
            out.push(Reward::Dilemmas(dilemmas));
        }
        out
    }

    /// What a player whose `best` result in each scenario is given by id has
    /// unlocked. Only keys some content waits for are in it.
    pub fn unlocks(&self, best: impl Fn(&str) -> Option<ScenarioResult>) -> Unlocks {
        let successors = self.world.advisors.iter().flat_map(|a| &a.successors);
        successors
            .map(|s| &s.unlock)
            .chain(self.dilemmas.iter().map(|d| &d.unlock))
            .flatten()
            .filter(|k| best(&k.scenario).is_some_and(|b| b >= k.at.result()))
            .cloned()
            .collect()
    }
}

impl Game {
    /// Whether this game has content in it that a new player's wouldn't.
    pub fn has_extras(&self) -> bool {
        self.state.unlocks.as_ref().is_none_or(|u| !u.is_empty())
    }

    /// Whether content waiting for `key` is in this game.
    pub(crate) fn is_open(&self, key: &Option<Key>) -> bool {
        is_open(self.state.unlocks.as_ref(), key)
    }
}
