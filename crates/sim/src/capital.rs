//! Political capital: goodwill you bank by winning elections, being popular
//! and keeping your word, and spend to push a hard call through on your own
//! authority. Spending it on a decision halves either the confidence your
//! ministers lose or the worst hit to a voter group. `[capital]` in
//! `world.toml` sets the prices; without it the mechanic is off.

use crate::content::{Choice, Dilemma, Effects, MeterDef};
use crate::game::{Game, GameError, TurnReport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `[capital]` in `world.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct CapitalConfig {
    /// The most you can hold; 0 switches political capital off.
    pub max: u32,
    /// What you take office with.
    pub start: u32,
    /// Earned each time you win an election and stay in office.
    pub election_win: u32,
    pub election_why: String,
    /// Earned each turn your approval, averaged over the voter groups by
    /// their weight, is at least `approval_min`.
    pub approval_gain: u32,
    pub approval_min: f32,
    pub approval_why: String,
    /// Earned for each campaign promise still unbroken `promise_turn` turns
    /// into the next term.
    pub promise_gain: u32,
    pub promise_turn: u32,
    /// `{promise}` is the promise's name.
    pub promise_why: String,
    /// Price of halving the confidence a decision costs you.
    pub cabinet_cost: u32,
    /// Added to the outcome when you do.
    pub cabinet_text: String,
    /// Price of halving a decision's worst hit to a voter group.
    pub faction_cost: u32,
    /// Added to the outcome when you do; `{faction}` is the group's name.
    pub faction_text: String,
}

impl Default for CapitalConfig {
    fn default() -> Self {
        Self {
            max: 0,
            start: 0,
            election_win: 0,
            election_why: String::new(),
            approval_gain: 0,
            approval_min: 100.0,
            approval_why: String::new(),
            promise_gain: 0,
            promise_turn: 1,
            promise_why: String::new(),
            cabinet_cost: 2,
            cabinet_text: String::new(),
            faction_cost: 3,
            faction_text: String::new(),
        }
    }
}

/// `capital = { gain = 1, why = "..." }` on an option: taking it earns you
/// political capital.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGain {
    pub gain: u32,
    pub why: String,
}

/// What to spend political capital on when you take an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spend {
    /// Halve the confidence ministers lose.
    Cabinet,
    /// Halve the worst hit to a voter group.
    Faction,
}

impl Spend {
    pub const ALL: [Spend; 2] = [Spend::Cabinet, Spend::Faction];
}

/// One change to your political capital, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalChange {
    pub turn: u32,
    pub delta: i32,
    pub why: String,
}

/// Half a loss, rounded against you (-7 becomes -4).
pub(crate) fn halve(loss: i32) -> i32 {
    -((-loss + 1) / 2)
}

impl Game {
    /// Political capital in hand.
    pub fn capital(&self) -> u32 {
        self.state.capital
    }

    /// What `spend` costs.
    pub fn capital_cost(&self, spend: Spend) -> u32 {
        let cfg = &self.content.world.capital;
        match spend {
            Spend::Cabinet => cfg.cabinet_cost,
            Spend::Faction => cfg.faction_cost,
        }
    }

    /// The voter group an option's direct effects hurt most (the first
    /// listed, on a tie; never an institution, which has no voters), if halving the hit would make a difference.
    pub fn worst_hit(&self, c: &Choice) -> Option<&MeterDef> {
        let fx = self.option_effects(c);
        let mut worst: Option<(&MeterDef, i32)> = None;
        for f in self.content.world.factions.iter().filter(|f| f.votes()) {
            let v = fx.get(&f.id).copied().unwrap_or(0);
            if v < -1 && worst.is_none_or(|(_, w)| v < w) {
                worst = Some((f, v));
            }
        }
        worst.map(|(f, _)| f)
    }

    /// [`Game::option_effects`] with `spend` paid for.
    pub fn option_effects_with(&self, c: &Choice, spend: Option<Spend>) -> Effects {
        let mut fx = self.option_effects(c);
        if spend == Some(Spend::Faction)
            && let Some(v) = self.worst_hit(c).and_then(|f| fx.get_mut(&f.id))
        {
            *v = halve(*v);
        }
        fx
    }

    /// [`Game::cabinet_deltas`] with `spend` paid for.
    pub fn cabinet_deltas_with(
        &self,
        dilemma: &Dilemma,
        option: usize,
        spend: Option<Spend>,
    ) -> BTreeMap<String, i32> {
        let mut deltas = self.cabinet_deltas(dilemma, option);
        if spend == Some(Spend::Cabinet) {
            for v in deltas.values_mut().filter(|v| **v < 0) {
                *v = halve(*v);
            }
        }
        deltas
    }

    /// Whether `spend` can be paid for on `option` of the pending dilemma:
    /// you have the capital, and it would soften something.
    pub fn can_spend(&self, option: usize, spend: Spend) -> bool {
        if self.content.world.capital.max == 0
            || self.is_over()
            || self.state.opposition
            || self.state.capital < self.capital_cost(spend)
        {
            return false;
        }
        let Some(d) = self.current_dilemma() else {
            return false;
        };
        let Some(c) = d.options.get(option) else {
            return false;
        };
        match spend {
            Spend::Cabinet => self.cabinet_deltas(d, option).values().any(|v| *v < -1),
            Spend::Faction => self.worst_hit(c).is_some(),
        }
    }

    /// [`Game::choose`], spending political capital on the decision. The
    /// price is paid whatever follows; delayed effects and echoes of past
    /// decisions land in full.
    pub fn choose_spending(
        &mut self,
        option: usize,
        spend: Option<Spend>,
    ) -> Result<TurnReport, GameError> {
        let Some(spend) = spend else {
            return self.choose(option);
        };
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        if self.state.current.is_none() {
            return Err(GameError::NoDilemma);
        }
        if !self.can_spend(option, spend) {
            return Err(GameError::CannotSpend);
        }
        self.take(option, Some(spend))
    }

    /// Pay for `spend` on the decision titled `title`. Returns the line it
    /// adds to the outcome. `hit` names the voter group it shields.
    pub(crate) fn pay_capital(&mut self, spend: Spend, title: &str, hit: Option<&str>) -> String {
        let cost = self.capital_cost(spend);
        self.change_capital(-(cost as i32), format!("Spent on \"{title}\"."));
        let cfg = &self.content.world.capital;
        match spend {
            Spend::Cabinet => cfg.cabinet_text.trim().to_string(),
            Spend::Faction => cfg
                .faction_text
                .trim()
                .replace("{faction}", hit.unwrap_or("voters")),
        }
    }

    /// Move political capital by `delta` within 0 and the maximum, keeping
    /// the reason if anything changed. Off (max 0) it never moves.
    pub(crate) fn change_capital(&mut self, delta: i32, why: String) {
        let max = self.content.world.capital.max;
        let before = self.state.capital;
        let after = before.saturating_add_signed(delta).min(max);
        if after != before {
            self.state.capital = after;
            self.state.capital_log.push(CapitalChange {
                turn: self.state.turn,
                delta: after as i32 - before as i32,
                why,
            });
        }
    }

    /// Your approval averaged over the voter groups by weight, 0-100.
    pub fn mean_approval(&self) -> f32 {
        let factions = &self.content.world.factions;
        let weight: f32 = factions.iter().map(|f| f.weight).sum();
        let sum: f32 = factions
            .iter()
            .map(|f| f.weight * self.value(&f.id) as f32)
            .sum();
        sum / weight.max(1e-6)
    }

    /// What a new turn earns: a popular quarter, and promises still
    /// standing part-way through the term after they were made.
    pub(crate) fn earn_capital(&mut self) {
        let cfg = self.content.world.capital.clone();
        if cfg.max == 0 {
            return;
        }
        if cfg.approval_gain > 0 && self.mean_approval() >= cfg.approval_min {
            self.change_capital(cfg.approval_gain as i32, cfg.approval_why.trim().into());
        }
        let per_term = self.content.world.game.turns_per_term.max(1);
        if cfg.promise_gain > 0
            && self.state.turn > per_term
            && self.state.turn % per_term == cfg.promise_turn
        {
            let kept: Vec<String> = self.promises().iter().map(|p| p.name.clone()).collect();
            for name in kept {
                let why = cfg.promise_why.trim().replace("{promise}", &name);
                self.change_capital(cfg.promise_gain as i32, why);
            }
        }
    }
}

/// Everything wrong with `[capital]` and the options' `capital` gains, as
/// (where, what).
pub(crate) fn check(c: &crate::Content) -> Vec<(String, String)> {
    let cfg = &c.world.capital;
    let mut out = Vec::new();
    let mut err = |m: String| out.push(("world.capital".to_string(), m));
    if cfg.max > 0 {
        if cfg.max > 20 {
            err(format!("max is {}; it must be at most 20", cfg.max));
        }
        if cfg.start > cfg.max {
            err(format!("start {} is over max {}", cfg.start, cfg.max));
        }
        for (name, cost) in [
            ("cabinet_cost", cfg.cabinet_cost),
            ("faction_cost", cfg.faction_cost),
        ] {
            if !(1..=cfg.max).contains(&cost) {
                err(format!("{name} is {cost}; it must be 1 to max"));
            }
        }
        if !(0.0..=100.0).contains(&cfg.approval_min) {
            err("approval_min must be within 0..=100".into());
        }
        // A scenario with a short term may end before promises pay.
        if c.scenario.is_none()
            && cfg.promise_gain > 0
            && !(1..c.world.game.turns_per_term).contains(&cfg.promise_turn)
        {
            err("promise_turn must fall inside a term".into());
        }
        for (name, text, on) in [
            ("election_why", &cfg.election_why, cfg.election_win > 0),
            ("approval_why", &cfg.approval_why, cfg.approval_gain > 0),
            ("promise_why", &cfg.promise_why, cfg.promise_gain > 0),
            ("cabinet_text", &cfg.cabinet_text, true),
            ("faction_text", &cfg.faction_text, true),
        ] {
            if on && text.trim().is_empty() {
                err(format!("{name} is empty"));
            }
        }
    }
    for d in &c.dilemmas {
        for (i, o) in d.options.iter().enumerate() {
            let Some(g) = &o.capital else {
                continue;
            };
            let at = format!("{} option {}", d.id, i + 1);
            if cfg.max == 0 {
                out.push((at.clone(), "earns capital, but world.capital is off".into()));
            }
            if !(1..=3).contains(&g.gain) {
                out.push((
                    at.clone(),
                    format!("capital gain is {}; it must be 1 to 3", g.gain),
                ));
            }
            if g.why.trim().is_empty() {
                out.push((at, "capital gain has no why".into()));
            }
        }
    }
    out
}
