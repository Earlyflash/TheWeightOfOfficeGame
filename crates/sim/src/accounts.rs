//! Conflicting briefings (#210): on some dilemmas two ministers tell you
//! different things about the same facts. Only one of them is right. You may
//! back one account before you decide, or neither; what your decision really
//! costs depends on who was right, and that comes out some turns later. How
//! often each minister's account held up is their track record, which the
//! player can see: trust is earned, not given.
//!
//! Who is right is settled when the dilemma reaches your desk, so that clues
//! to it can turn up before you decide (see [`crate::clues`]). It is drawn
//! from its own [`Rng`], seeded by the game's seed and the dilemma and
//! weighted by how straight each of the two briefs, so nothing here moves
//! the game's random stream. After that it is a fact: it stays as it is if
//! you put the dilemma off or a seat changes hands.

use crate::briefing::fnv;
use crate::content::{Choice, Dilemma, Effects};
use crate::game::{Game, GameError, LogEntry, Origin};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Longest an account, or the line that confirms it, may be (characters).
pub const MAX_ACCOUNT_CHARS: usize = 170;
/// However shifty a minister is, their account keeps this much weight.
const LEAST_WEIGHT: f32 = 0.15;

/// `[dilemma.briefings]`: two ministers who disagree about the facts.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Briefings {
    /// Turns after the decision when the truth comes out.
    pub in_turns: u32,
    /// Exactly two, from different ministers.
    pub accounts: Vec<Account>,
}

/// One minister's version of the facts.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub advisor: String,
    /// What they tell you.
    pub text: String,
    /// The news line when it turns out they were right.
    pub truth: String,
    /// What you could notice before deciding, if they are right.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clues: Vec<crate::clues::Clue>,
}

/// What an option leads to if one of the accounts was the true one
/// (`[dilemma.options.if_right]`, by advisor id).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reckoning {
    pub text: String,
    pub effects: Effects,
}

/// `[briefings.backing]`: what taking a side does.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct BackingConfig {
    /// Confidence the minister you back gains, and the other loses, when
    /// you decide.
    pub trusted: i32,
    pub doubted: i32,
    /// Added to the outcome. `{minister}` in these texts is who you backed.
    pub text: String,
    /// Added to the news when the truth comes out: `{clue}` is one you could
    /// have noticed.
    pub clue_text: String,
    /// Meters moved when the truth comes out and you backed the right
    /// account. You were also ready for it: the decision's losses from it
    /// are halved.
    pub right_effects: Effects,
    pub right_text: String,
    /// The same when you backed the wrong one.
    pub wrong_effects: Effects,
    pub wrong_text: String,
}

/// A decision taken on conflicting accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    /// The turn the truth comes out.
    pub due: u32,
    /// The option taken (index into the dilemma's options).
    pub option: usize,
    /// Who gave the accounts, in content order (see [`Game::holder_key`]).
    pub holders: Vec<String>,
    /// Which account is true (index). Never show it before `settled`.
    pub truth: usize,
    /// The account you backed, if any (index).
    pub backed: Option<usize>,
    /// The name of the minister you backed, as it was then.
    pub backed_name: String,
    pub origin: Origin,
    /// The truth has come out.
    pub settled: bool,
    /// Its clues could be seen before you decided.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clued: bool,
}

impl Game {
    /// The two accounts of the pending dilemma, if ministers disagree about
    /// it. Empty when they don't, or when one of the two seats is vacant.
    pub fn accounts(&self) -> &[Account] {
        self.current_dilemma().map_or(&[], |d| self.accounts_of(d))
    }

    pub(crate) fn accounts_of<'a>(&self, d: &'a Dilemma) -> &'a [Account] {
        match &d.briefings {
            Some(b) if b.accounts.iter().all(|a| self.in_cabinet(&a.advisor)) => &b.accounts,
            _ => &[],
        }
    }

    /// The minister whose account of the pending dilemma you back so far.
    pub fn backing(&self) -> Option<&str> {
        self.backed_account()
            .map(|i| self.accounts()[i].advisor.as_str())
    }

    pub(crate) fn backed_account(&self) -> Option<usize> {
        let by = self.state.backing.as_deref()?;
        self.accounts().iter().position(|a| a.advisor == by)
    }

    /// Back `advisor`'s account of the pending dilemma, or nobody's. Free to
    /// change until you decide; the decision records it.
    pub fn back(&mut self, advisor: Option<&str>) -> Result<(), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        if self.state.current.is_none() {
            return Err(GameError::NoDilemma);
        }
        if let Some(id) = advisor
            && !self.accounts().iter().any(|a| a.advisor == id)
        {
            return Err(GameError::CannotBack);
        }
        self.state.backing = advisor.map(str::to_string);
        Ok(())
    }

    /// How the minister in `advisor`'s seat has done when accounts
    /// conflicted: (times theirs was right, times the truth came out). It
    /// follows the person through a swap, and starts afresh with a successor.
    pub fn track_record(&self, advisor: &str) -> (u32, u32) {
        if !self.in_cabinet(advisor) {
            return (0, 0);
        }
        let calls = self.calls(advisor);
        let right = calls.iter().filter(|r| **r).count();
        (right as u32, calls.len() as u32)
    }

    /// Each settled account of the minister in `advisor`'s seat, oldest
    /// first: whether it was right.
    pub fn calls(&self, advisor: &str) -> Vec<bool> {
        let key = self.holder_key(advisor);
        self.state
            .conflicts
            .iter()
            .filter(|c| c.settled)
            .filter_map(|c| {
                let i = c.holders.iter().position(|h| *h == key)?;
                Some(i == c.truth)
            })
            .collect()
    }

    /// Which of `d`'s accounts is true. A pure function of the seed, the
    /// dilemma (and how often it has come up before) and the two ministers.
    pub(crate) fn true_account(&self, d: &Dilemma, accounts: &[Account]) -> usize {
        let before = self
            .state
            .conflicts
            .iter()
            .filter(|c| c.origin.dilemma == d.id)
            .count() as u64;
        let mut rng = Rng::new(
            self.state.seed ^ fnv(&d.id) ^ (before + 1).wrapping_mul(0x8CB9_2BA7_2F3D_8DD7),
        );
        let weights: Vec<f32> = accounts
            .iter()
            .map(|a| (1.0 - self.shading(&a.advisor)).max(LEAST_WEIGHT))
            .collect();
        let mut at = rng.unit() as f32 * weights.iter().sum::<f32>();
        for (i, w) in weights.iter().enumerate() {
            if at < *w {
                return i;
            }
            at -= w;
        }
        weights.len() - 1
    }

    /// A decision has been taken on `d`: if its facts were disputed, settle
    /// who was right and when that comes out. Returns the line backing an
    /// account adds to the outcome. Call it before the decision has changed
    /// anything.
    pub(crate) fn note_conflict(
        &mut self,
        d: &Dilemma,
        option: usize,
        origin: &Origin,
    ) -> Option<String> {
        let accounts = self.accounts_of(d);
        let backed = self.backed_account();
        self.state.backing = None;
        let fact = self.state.facts.remove(&d.id);
        let b = d.briefings.as_ref().filter(|_| !accounts.is_empty())?;
        let backed_name = backed.map_or(String::new(), |i| {
            self.minister_name(&accounts[i].advisor).to_string()
        });
        let line = backed.map(|_| {
            let text = &self.content.world.briefings.backing.text;
            text.trim().replace("{minister}", &backed_name)
        });
        let conflict = Conflict {
            due: origin.turn + b.in_turns.max(1),
            option,
            holders: accounts
                .iter()
                .map(|a| self.holder_key(&a.advisor))
                .collect(),
            // Not settled yet if a seat was empty when it reached the desk.
            truth: fact
                .as_ref()
                .map_or_else(|| self.true_account(d, accounts), |f| f.truth),
            backed,
            backed_name,
            origin: origin.clone(),
            settled: false,
            clued: fact.is_some(),
        };
        self.state.conflicts.push(conflict);
        line
    }

    /// The truth comes out for every conflict due by `turn`.
    pub(crate) fn settle_conflicts(&mut self, turn: u32) -> Vec<LogEntry> {
        let content = std::sync::Arc::clone(&self.content);
        let cfg = &content.world.briefings.backing;
        let mut out = Vec::new();
        for n in 0..self.state.conflicts.len() {
            let c = &mut self.state.conflicts[n];
            if c.settled || c.due > turn {
                continue;
            }
            c.settled = true;
            let c = c.clone();
            let Some(d) = content.dilemma(&c.origin.dilemma) else {
                continue;
            };
            let account = d.briefings.as_ref().and_then(|b| b.accounts.get(c.truth));
            let choice = d.options.get(c.option);
            let Some((account, r)) =
                account.and_then(|a| Some((a, choice?.if_right.get(&a.advisor)?)))
            else {
                continue;
            };
            let mut effects = r.effects.clone();
            let mut text = format!("{} {}", account.truth.trim(), r.text.trim());
            if let Some(b) = c.backed {
                let (extra, line) = if b == c.truth {
                    for v in effects.values_mut().filter(|v| **v < 0) {
                        *v = crate::capital::halve(*v);
                    }
                    (&cfg.right_effects, &cfg.right_text)
                } else {
                    (&cfg.wrong_effects, &cfg.wrong_text)
                };
                for (k, v) in extra {
                    *effects.entry(k.clone()).or_default() += v;
                }
                let line = line.trim().replace("{minister}", &c.backed_name);
                text = format!("{text} {line}");
            }
            if c.clued
                && let Some(line) = crate::clues::noticed(account, c.origin.turn, &cfg.clue_text)
            {
                text = format!("{text} {line}");
            }
            out.push(LogEntry {
                turn,
                text,
                changes: self.apply(&effects),
                origin: Some(c.origin),
                proven_right: Vec::new(),
            });
        }
        self.state.log.extend(out.iter().cloned());
        out
    }
}

/// Everything wrong with the conflicting briefings, as (where, what).
pub(crate) fn check(c: &crate::Content) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (mut used, mut clued) = (false, false);
    for d in &c.dilemmas {
        let at = format!("dilemma '{}'", d.id);
        let mut err = |m: String| out.push((at.clone(), m));
        let Some(b) = &d.briefings else {
            if d.options.iter().any(|o| !o.if_right.is_empty()) {
                err("an option has if_right, but the dilemma has no [briefings]".into());
            }
            continue;
        };
        used = true;
        clued |= b.accounts.iter().any(|a| !a.clues.is_empty());
        crate::clues::check(b, &mut err);
        if d.campaign || d.speech || d.urgent.is_some() {
            err("campaign, speech and urgent dilemmas can't have [briefings]".into());
        }
        if !(1..=6).contains(&b.in_turns) {
            err("briefings in_turns must be 1 to 6".into());
        }
        let who: BTreeSet<&str> = b.accounts.iter().map(|a| a.advisor.as_str()).collect();
        if b.accounts.len() != 2 || who.len() != 2 {
            err("briefings needs exactly two accounts, from different ministers".into());
        }
        for a in &b.accounts {
            if c.advisor(&a.advisor).is_none() {
                err(format!("account from unknown advisor '{}'", a.advisor));
            }
            for (name, text) in [("text", &a.text), ("truth", &a.truth)] {
                let n = text.trim().chars().count();
                if n == 0 || n > MAX_ACCOUNT_CHARS {
                    err(format!(
                        "account {name} from '{}' is {n} characters; it must be 1 to {MAX_ACCOUNT_CHARS}",
                        a.advisor
                    ));
                }
            }
        }
        for (i, o) in d.options.iter().enumerate() {
            check_option(c, o, &who, &mut |m| err(format!("option {}: {m}", i + 1)));
        }
    }
    let cfg = &c.world.briefings.backing;
    let mut err = |m: String| out.push(("world.briefings.backing".to_string(), m));
    if used {
        for (name, text) in [
            ("text", &cfg.text),
            ("right_text", &cfg.right_text),
            ("wrong_text", &cfg.wrong_text),
        ] {
            if text.trim().is_empty() {
                err(format!("{name} is empty"));
            }
        }
    }
    if clued && !cfg.clue_text.contains("{clue}") {
        err("clue_text must contain {clue}".into());
    }
    for (name, v) in [("trusted", cfg.trusted), ("doubted", cfg.doubted)] {
        if !(0..=20).contains(&v) {
            err(format!("{name} is {v}; it must be 0 to 20"));
        }
    }
    let sides = [
        ("right_effects", &cfg.right_effects, 1),
        ("wrong_effects", &cfg.wrong_effects, -1),
    ];
    for (name, fx, sign) in sides {
        for (k, v) in fx {
            if c.meter(k).is_none() {
                err(format!("{name} on unknown meter '{k}'"));
            }
            if v.signum() != sign {
                err(format!("{name} on '{k}' has the wrong sign"));
            }
        }
    }
    out
}

fn check_option(c: &crate::Content, o: &Choice, who: &BTreeSet<&str>, err: &mut dyn FnMut(String)) {
    let have: BTreeSet<&str> = o.if_right.keys().map(String::as_str).collect();
    if have != *who {
        err("if_right needs one entry for each minister giving an account".into());
    }
    let effects: BTreeMap<_, _> = o.if_right.iter().map(|(k, r)| (k, &r.effects)).collect();
    if effects.len() == 2 && effects.values().next() == effects.values().last() {
        err("if_right has the same effects whoever is right".into());
    }
    for (k, r) in &o.if_right {
        if r.text.trim().is_empty() || r.text.trim().chars().count() > MAX_ACCOUNT_CHARS {
            err(format!(
                "if_right.{k} text must be 1 to {MAX_ACCOUNT_CHARS} characters"
            ));
        }
        if r.effects.is_empty() {
            err(format!("if_right.{k} has no effects"));
        }
        for (m, v) in &r.effects {
            if c.meter(m).is_none() {
                err(format!("if_right.{k} effect on unknown meter '{m}'"));
            }
            if *v == 0 || v.abs() > 10 {
                err(format!(
                    "if_right.{k} effect on '{m}' must be within -10..=10, not 0"
                ));
            }
        }
    }
}
