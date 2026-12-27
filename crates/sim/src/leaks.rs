//! Anonymous leaks: a minister you keep overruling may brief the Calder
//! Courier, and you have to work out who (#211).
//!
//! Configured in `[cabinet.leaks]` of `world.toml`. The sim counts how often
//! each minister has argued against what you then did, less the times you
//! took their advice ([`Game::times_overruled`]). Once a quarter, a minister
//! at or over the threshold may leak. Seats come in pairs: a leak is always
//! about something only its two suspects had seen, and brings up that pair's
//! dilemma. The player is never told who it was; the paper's story holds a
//! clue that usually, not always, points the right way.
//!
//! Everything is told to content through flags, the only place the leaker's
//! name is kept:
//!
//! - `leaker_<id>`: the leaker, while they are at large.
//! - `leak_clue_<id>`: whom this leak's clue points to.
//! - `leaker_gone_<id>`: the leaker lost their seat (you sacked the right
//!   one). Cleared when the next leak starts.
//!
//! The rolls use a [`Rng`] of their own seeded from the game seed and the
//! turn, so they never move the game's main random stream.

use crate::content::{Effects, Reasons};
use crate::game::{Game, LogEntry, TurnReport};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// In an option's `confidence`, stands for whoever the leaker is.
pub const LEAKER: &str = "leaker";
/// Content sets this when you let a leak go: the next one comes sooner.
pub const TOLERATED: &str = "leak_tolerated";
/// Content sets this when a trap names the leaker; the sim then queues the
/// `caught` dilemma.
pub const TRAP_SPRUNG: &str = "leak_trap_sprung";

/// `[cabinet.leaks]` in `world.toml`. Off when absent.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Leaks {
    /// Times overruled before a minister may leak; 0 switches leaks off.
    pub overruled: u32,
    /// Percent chance a quarter, once somebody is that fed up.
    pub chance: u32,
    /// The chance instead while a leaker is at large or you let the last
    /// leak go (flag `leak_tolerated`).
    pub again_chance: u32,
    /// Quarters between two leaks.
    pub cooldown: u32,
    /// Percent chance that the clue points at the leaker, not the other
    /// suspect.
    pub clue_accuracy: u32,
    /// What a leak costs when it runs.
    pub effects: Effects,
    /// The reason for each of `effects`.
    pub why: Reasons,
    /// The dilemma that follows when a trap names the leaker.
    pub caught: String,
    /// Which seats are suspected together. A seat is in at most one pair.
    pub pairs: Vec<LeakPair>,
}

/// Two suspects and the leak that could only have come from one of them.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LeakPair {
    pub suspects: [String; 2],
    /// The news line when the leak runs.
    pub text: String,
    /// The hunt, queued for the same quarter.
    pub dilemma: String,
}

impl Game {
    /// Times the minister in `advisor`'s seat argued against what you then
    /// did, less the times you took their advice, since they last leaked.
    pub fn times_overruled(&self, advisor: &str) -> u32 {
        self.state.overruled.get(advisor).copied().unwrap_or(0)
    }

    /// The seat of the minister leaking now, if there is one. Hidden from
    /// the player.
    pub fn leaker(&self) -> Option<&str> {
        self.content
            .world
            .advisors
            .iter()
            .map(|a| a.id.as_str())
            .find(|id| self.state.flags.contains(&format!("leaker_{id}")))
    }

    /// Keep count of who was overruled (`against`) and who was heeded
    /// (`backed`) by a decision.
    pub(crate) fn count_overruled(&mut self, against: &[String], backed: &[String]) {
        if self.content.world.cabinet.leaks.overruled == 0 {
            return;
        }
        for id in against {
            *self.state.overruled.entry(id.clone()).or_default() += 1;
        }
        for id in backed {
            if let Some(n) = self.state.overruled.get_mut(id) {
                *n = n.saturating_sub(1);
            }
        }
    }

    /// `advisor` has lost their seat: whoever comes next starts afresh.
    pub(crate) fn leaker_leaves(&mut self, advisor: &str) {
        self.state.overruled.remove(advisor);
        self.state.flags.remove(&format!("leaker_caught_{advisor}"));
        if self.state.flags.remove(&format!("leaker_{advisor}")) {
            self.state.flags.insert(format!("leaker_gone_{advisor}"));
        }
    }

    /// The quarterly look at who might leak.
    pub(crate) fn leaks(&mut self, turn: u32, report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        let cfg = &content.world.cabinet.leaks;
        if cfg.overruled == 0 {
            return;
        }
        // A sprung trap comes to a head before anything else leaks.
        if self.state.flags.contains(TRAP_SPRUNG) {
            self.queue_once(turn, &cfg.caught);
            return;
        }
        if self
            .state
            .last_leak
            .is_some_and(|last| turn.saturating_sub(last) < cfg.cooldown)
        {
            return;
        }
        let at_large = self.leaker().map(str::to_string);
        // Who could leak: a pair with both seats filled, and which of the
        // two. A leaker at large is always the next to leak.
        let mut fed_up: Vec<(u32, &LeakPair, usize)> = Vec::new();
        for p in &cfg.pairs {
            if !p.suspects.iter().all(|s| self.in_cabinet(s)) {
                continue;
            }
            for (i, s) in p.suspects.iter().enumerate() {
                let n = self.times_overruled(s);
                let may = match &at_large {
                    Some(l) => l == s,
                    None => n >= cfg.overruled && !self.state.flags.contains(&format!("loyal_{s}")),
                };
                if may {
                    fed_up.push((n, p, i));
                }
            }
        }
        // The most overruled; a tie is drawn by lot.
        let Some(most) = fed_up.iter().map(|(n, _, _)| *n).max() else {
            return;
        };
        fed_up.retain(|(n, _, _)| *n == most);
        let chance = if at_large.is_some() || self.state.flags.contains(TOLERATED) {
            cfg.again_chance
        } else {
            cfg.chance
        };
        let mut rng = Rng::new(
            self.state.seed
                ^ u64::from(turn + 1).wrapping_mul(0xA24B_AED4_963E_E407)
                ^ 0x1EAC_ED0C_1EAC_ED0C,
        );
        if rng.below(100) >= u64::from(chance) {
            return;
        }
        let (_, pair, who) = fed_up[rng.below(fed_up.len() as u64) as usize];
        let right = rng.below(100) < u64::from(cfg.clue_accuracy);
        for a in &content.world.advisors {
            self.state.flags.remove(&format!("leak_clue_{}", a.id));
            self.state.flags.remove(&format!("leaker_gone_{}", a.id));
        }
        let pointed = if right { who } else { 1 - who };
        self.state
            .flags
            .insert(format!("leak_clue_{}", pair.suspects[pointed]));
        self.state
            .flags
            .insert(format!("leaker_{}", pair.suspects[who]));
        self.state.overruled.remove(&pair.suspects[who]);
        self.state.last_leak = Some(turn);
        let changes = self.apply(&cfg.effects);
        let entry = LogEntry {
            turn,
            text: pair.text.trim().to_string(),
            changes,
            origin: None, // naming the decision would name the minister
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        report.events.push(entry);
        self.queue_once(turn, &pair.dilemma);
    }
}
