//! Scenario goals: a scenario can set its own clock (`quarters`) and a goal
//! judged when the clock runs out. Losing office before then fails it.
//!
//! The judgement reads true values, not briefed ones, and is made once: the
//! result is kept in [`Ending::Scenario`], so saves and replays carry it.
//!
//! Scenarios can form a ladder (`unlocked_by`). The rule for what is open
//! lives here; the player's best results are the front-end's to keep.

use crate::content::{Content, Goal, GoalTarget, Scenario, UnlockAt};
use crate::game::{Ending, Game};
use serde::{Deserialize, Serialize};

/// How a scenario with a goal went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScenarioResult {
    Failed,
    Met,
    Gold,
}

impl ScenarioResult {
    /// Short machine-friendly name.
    pub fn as_str(self) -> &'static str {
        match self {
            ScenarioResult::Failed => "failed",
            ScenarioResult::Met => "met",
            ScenarioResult::Gold => "gold",
        }
    }

    /// "Goal missed", "Goal met" or "Gold".
    pub fn label(self) -> &'static str {
        match self {
            ScenarioResult::Failed => "Goal missed",
            ScenarioResult::Met => "Goal met",
            ScenarioResult::Gold => "Gold",
        }
    }
}

impl UnlockAt {
    /// The result it takes.
    pub fn result(self) -> ScenarioResult {
        match self {
            UnlockAt::Met => ScenarioResult::Met,
            UnlockAt::Gold => ScenarioResult::Gold,
        }
    }
}

impl Scenario {
    /// Whether this scenario can be picked, given the player's `best`
    /// result in each scenario by id.
    pub fn unlocked(&self, best: impl Fn(&str) -> Option<ScenarioResult>) -> bool {
        let needed = self.unlock.result();
        self.unlocked_by
            .as_deref()
            .is_none_or(|id| best(id).is_some_and(|b| b >= needed))
    }
}

/// One condition of a goal, as things stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalCheck {
    /// "Treasury 47, needed at least 50".
    pub text: String,
    pub met: bool,
    /// Part of the gold target rather than the goal itself.
    pub gold: bool,
}

impl Content {
    /// The active scenario's goal, if it has one.
    pub fn goal(&self) -> Option<&Goal> {
        self.active_scenario()?.goal.as_ref()
    }

    /// The most turns a game can last: the active scenario's `quarters`,
    /// or every term in full.
    pub fn last_turn(&self) -> u32 {
        self.active_scenario()
            .and_then(|s| s.quarters)
            .map_or(self.total_turns(), |q| q.min(self.total_turns()))
    }
}

impl Game {
    /// The scenario's result once the game is over; `None` while it is
    /// running or when it has no goal. Losing office early is a failure.
    pub fn scenario_result(&self) -> Option<ScenarioResult> {
        self.content.goal()?;
        Some(match self.state.ending.as_ref()? {
            Ending::Scenario { result, .. } => *result,
            _ => ScenarioResult::Failed,
        })
    }

    /// Every condition of the scenario's goal, then of its gold target,
    /// against the true values. For the end of the game: during play these
    /// would give away what your ministers may be shading.
    pub fn goal_checks(&self) -> Vec<GoalCheck> {
        let Some(goal) = self.content.goal() else {
            return Vec::new();
        };
        let mut out = self.target_checks(&goal.target, false);
        if let Some(g) = &goal.gold {
            out.extend(self.target_checks(g, true));
        }
        out
    }

    /// The goal judged as things stand now.
    pub(crate) fn judge(&self) -> ScenarioResult {
        let checks = self.goal_checks();
        let has_gold = self.content.goal().is_some_and(|g| g.gold.is_some());
        if checks.iter().any(|c| !c.gold && !c.met) {
            ScenarioResult::Failed
        } else if has_gold && checks.iter().all(|c| c.met) {
            ScenarioResult::Gold
        } else {
            ScenarioResult::Met
        }
    }

    fn target_checks(&self, t: &GoalTarget, gold: bool) -> Vec<GoalCheck> {
        let mut out = Vec::new();
        for (id, bound) in &t.meters {
            let v = self.value(id);
            let name = self.content.meter(id).map_or(id.as_str(), |m| &m.name);
            if let Some(n) = bound.at_least {
                out.push(GoalCheck {
                    text: format!("{name} {v}, needed at least {n}"),
                    met: v >= n,
                    gold,
                });
            }
            if let Some(n) = bound.at_most {
                out.push(GoalCheck {
                    text: format!("{name} {v}, needed at most {n}"),
                    met: v <= n,
                    gold,
                });
            }
        }
        if let Some(n) = t.max_resignations {
            let left = self.state.resigned.len() as u32;
            out.push(GoalCheck {
                text: match n {
                    0 => format!("Ministers who resigned: {left}, needed none"),
                    _ => format!("Ministers who resigned: {left}, needed at most {n}"),
                },
                met: left <= n,
                gold,
            });
        }
        if let Some(n) = t.seats {
            let count = self.state.elections.last().and_then(|e| e.count.as_ref());
            let won = count.map_or(0, |c| c.yours().seats);
            out.push(GoalCheck {
                text: format!("Seats your party won: {won}, needed at least {n}"),
                met: won >= n,
                gold,
            });
        }
        if !t.flags_all.is_empty() {
            let set = |f: &String| self.state.flags.contains(f);
            let done = t.flags_all.iter().filter(|f| set(f)).count();
            out.push(GoalCheck {
                text: format!("Decisions called for: {done} of {}", t.flags_all.len()),
                met: done == t.flags_all.len(),
                gold,
            });
        }
        out
    }
}
