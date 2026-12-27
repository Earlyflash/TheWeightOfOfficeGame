//! Policy levels: standing choices on tax, welfare, defence and
//! infrastructure that feed the per-turn drift, so policy builds up the
//! pressures the dilemmas then test. Each policy may move to another level
//! once per calendar year. Content is `[[policies]]` in `world.toml`; the
//! whole mechanic is off unless `policies_enabled = true`.

use crate::content::{Content, Effects, Reasons};
use crate::game::{Game, LogEntry};
use crate::replay::Action;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One `[[policies]]` entry.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyDef {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The level you take office with, counted from 1.
    pub start: usize,
    /// Three to five levels, lowest first.
    pub levels: Vec<PolicyLevel>,
}

/// One setting of a policy.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyLevel {
    pub name: String,
    /// meter id -> change, applied every `drift_every` turns.
    #[serde(default)]
    pub drift: Effects,
    #[serde(default = "one")]
    pub drift_every: u32,
    /// meter id -> why it moves, one per `drift` entry.
    #[serde(default)]
    pub why: Reasons,
}

fn one() -> u32 {
    1
}

/// Where a policy you have changed stands. Levels are counted from 0 in
/// code; only `start` in the content counts from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicySetting {
    pub level: usize,
    /// The calendar year (0 = the first) it was last changed in.
    pub year: u32,
}

/// Why a policy can't be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyError {
    GameOver,
    /// Policies are switched off (`policies_enabled = false`).
    Off,
    /// Only between decisions, with a dilemma on the desk.
    NotNow,
    UnknownPolicy,
    UnknownLevel,
    /// It is at that level already.
    SameLevel,
    /// It has already been changed this calendar year.
    ChangedThisYear,
}

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PolicyError::GameOver => write!(f, "the game is over"),
            PolicyError::Off => write!(f, "policies are switched off"),
            PolicyError::NotNow => write!(f, "not while a decision is being made"),
            PolicyError::UnknownPolicy => write!(f, "no such policy"),
            PolicyError::UnknownLevel => write!(f, "no such level"),
            PolicyError::SameLevel => write!(f, "it is at that level already"),
            PolicyError::ChangedThisYear => write!(f, "it has already changed this year"),
        }
    }
}

impl std::error::Error for PolicyError {}

impl Content {
    /// This content with the policies switched on or off, whatever
    /// `world.toml` says. It gets its own [`Content::version`], so saves
    /// and replays never cross the switch.
    pub fn with_policies(mut self, enabled: bool) -> Content {
        self.world.policies_enabled = enabled;
        self.refresh_version();
        self
    }

    /// The policies in play: none while they are switched off.
    pub fn policies(&self) -> &[PolicyDef] {
        if self.world.policies_enabled {
            &self.world.policies
        } else {
            &[]
        }
    }

    pub fn policy(&self, id: &str) -> Option<&PolicyDef> {
        self.policies().iter().find(|p| p.id == id)
    }
}

impl Game {
    /// The calendar year now, 0 = the first.
    pub(crate) fn calendar_year(&self) -> u32 {
        self.month() / 12
    }

    /// The level (counted from 0) policy `id` stands at, or `None` if it
    /// isn't in play.
    pub fn policy_level(&self, id: &str) -> Option<usize> {
        let p = self.content.policy(id)?;
        Some(
            self.state
                .policies
                .get(id)
                .map_or(p.start.saturating_sub(1), |s| s.level),
        )
    }

    /// Whether policy `id` may move to `level` (counted from 0) right now,
    /// and if not, why.
    pub fn can_set_policy(&self, id: &str, level: usize) -> Result<(), PolicyError> {
        if self.is_over() {
            return Err(PolicyError::GameOver);
        }
        if !self.content.world.policies_enabled {
            return Err(PolicyError::Off);
        }
        if self.state.forming || self.state.opposition || self.state.current.is_none() {
            return Err(PolicyError::NotNow);
        }
        let p = self.content.policy(id).ok_or(PolicyError::UnknownPolicy)?;
        if level >= p.levels.len() {
            return Err(PolicyError::UnknownLevel);
        }
        if self.policy_level(id) == Some(level) {
            return Err(PolicyError::SameLevel);
        }
        if let Some(s) = self.state.policies.get(id)
            && s.year == self.calendar_year()
        {
            return Err(PolicyError::ChangedThisYear);
        }
        Ok(())
    }

    /// Move policy `id` to `level` (counted from 0). Takes no turn; the new
    /// drift starts with the next one, and the policy can't change again
    /// until the calendar year turns.
    pub fn set_policy(&mut self, id: &str, level: usize) -> Result<LogEntry, PolicyError> {
        self.can_set_policy(id, level)?;
        let from = self.policy_level(id).unwrap_or(0);
        let p = self.content.policy(id).ok_or(PolicyError::UnknownPolicy)?;
        let name = |l: usize| p.levels.get(l).map_or("", |l| l.name.as_str());
        let entry = LogEntry {
            turn: self.state.turn,
            text: format!(
                "Budget: {}, from {} to {}.",
                p.name,
                name(from),
                name(level)
            ),
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        };
        let year = self.calendar_year();
        self.state
            .policies
            .insert(id.to_string(), PolicySetting { level, year });
        self.state.log.push(entry.clone());
        self.state.actions.push(Action::Policy {
            policy: id.to_string(),
            level,
        });
        Ok(entry)
    }

    /// Whether this year's budget is still to be set: the policies are in
    /// play, nothing has been decided yet this calendar year and no policy
    /// has moved in it. The first turn of a year can pass without a paper on
    /// the desk, so this asks what was decided, not which turn it is.
    pub fn budget_due(&self) -> bool {
        let year = self.calendar_year();
        !self.content.policies().is_empty()
            && !self.is_over()
            && !self.state.forming
            && !self.state.opposition
            && self.state.current.is_some()
            && self
                .state
                .history
                .last()
                .is_none_or(|h| self.month_at(h.turn) / 12 < year)
            && self.state.policies.values().all(|s| s.year < year)
    }

    /// Move the meters by `drift`, what the policies do this turn, and log
    /// it under the levels that did it.
    pub(crate) fn budget_lands(&mut self, drift: &Effects) {
        if drift.is_empty() {
            return;
        }
        let turn = self.state.turn;
        let levels: Vec<String> = self
            .content
            .policies()
            .iter()
            .filter_map(|p| {
                let l = p.levels.get(self.policy_level(&p.id)?)?;
                let lands = !l.drift.is_empty() && turn.is_multiple_of(l.drift_every.max(1));
                lands.then(|| format!("{} ({})", p.name, l.name))
            })
            .collect();
        let text = format!("Your budget at work: {}.", levels.join(", "));
        let changes = self.apply(drift);
        self.state.log.push(LogEntry {
            turn,
            text,
            changes,
            origin: None,
            proven_right: Vec::new(),
        });
    }

    /// What the policies add to the meters' drift over the next `turns`
    /// turns if each policy in `trial` moved to the level beside it and the
    /// rest stayed put. Meters they leave alone are left out.
    pub fn policy_drift(&self, turns: u32, trial: &[(&str, usize)]) -> Effects {
        let mut out = Effects::new();
        for p in self.content.policies() {
            let level = match trial.iter().find(|(id, _)| *id == p.id) {
                Some((_, level)) => Some(*level),
                None => self.policy_level(&p.id),
            };
            let Some(l) = level.and_then(|l| p.levels.get(l)) else {
                continue;
            };
            let now = self.state.turn;
            let every = l.drift_every.max(1);
            let times = ((now + turns) / every - now / every) as i32;
            for (meter, d) in &l.drift {
                *out.entry(meter.clone()).or_default() += d * times;
            }
        }
        out.retain(|_, d| *d != 0);
        out
    }
}

/// Everything wrong with `[[policies]]`, as (where, what). Checked even
/// while they are switched off, so they don't rot.
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if c.world.policies_enabled && c.world.policies.is_empty() {
        out.push((
            "world".to_string(),
            "policies_enabled is true, but there are no [[policies]]".to_string(),
        ));
    }
    for p in &c.world.policies {
        let mut err = |m: String| out.push((format!("policy '{}'", p.id), m));
        if p.name.trim().is_empty() || p.description.trim().is_empty() {
            err("needs a name and a description".into());
        }
        if !(3..=5).contains(&p.levels.len()) {
            err(format!(
                "has {} levels; it must have 3 to 5",
                p.levels.len()
            ));
        }
        if !(1..=p.levels.len()).contains(&p.start) {
            err(format!(
                "start is {}; it must be one of its levels, counted from 1",
                p.start
            ));
        }
        let mut names = BTreeSet::new();
        for (i, l) in p.levels.iter().enumerate() {
            let n = i + 1;
            if l.name.trim().is_empty() {
                err(format!("level {n} has no name"));
            } else if !names.insert(l.name.trim()) {
                err(format!("level {n} repeats the name '{}'", l.name.trim()));
            }
            if l.drift_every == 0 {
                err(format!("level {n}: drift_every must be >= 1"));
            }
            for (meter, d) in &l.drift {
                if c.meter(meter).is_none() {
                    err(format!("level {n} drifts unknown meter '{meter}'"));
                }
                if !(1..=5).contains(&d.unsigned_abs()) {
                    err(format!(
                        "level {n} drifts '{meter}' by {d}; it must be 1 to 5 either way"
                    ));
                }
                if l.why.get(meter).is_none_or(|w| w.trim().is_empty()) {
                    err(format!("level {n}: drift on '{meter}' has no why"));
                }
            }
            for meter in l.why.keys().filter(|m| !l.drift.contains_key(*m)) {
                err(format!(
                    "level {n}: why for '{meter}', which it doesn't move"
                ));
            }
            // Free gains would be the right answer every year.
            if !l.drift.is_empty()
                && (l.drift.values().all(|d| *d > 0) || l.drift.values().all(|d| *d < 0))
            {
                err(format!("level {n} must both help and hurt something"));
            }
        }
    }
    out
}
