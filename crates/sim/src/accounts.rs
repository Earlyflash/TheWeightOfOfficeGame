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
//!
//! You may also ask one of the two to put it in writing (#624). A minister
//! who is right nearly always signs; one who is wrong usually finds caveats,
//! but may sign anyway. It costs a little of their confidence, and a signed
//! note changes the news when the truth comes out.

use crate::briefing::fnv;
use crate::content::{Choice, Dilemma, Effects};
use crate::game::{Game, GameError, LogEntry, Origin};
use crate::replay::Action;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Longest an account, or the line that confirms it, may be (characters).
pub const MAX_ACCOUNT_CHARS: usize = 170;
/// However shifty a minister is, their account keeps this much weight.
const LEAST_WEIGHT: f32 = 0.15;
/// Longest a minister's answer may be when asked for it in writing: it shares
/// their speech bubble with the account itself (characters).
pub const MAX_WRITING_CHARS: usize = 70;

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
    /// Set when it turns out they were right, whatever you chose. With a seat
    /// empty nobody disagrees and no flag is set, so what reads one has to
    /// make sense without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set_flags: Vec<String>,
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

/// `[briefings.writing]`: asking a minister to put their account in writing.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct WritingConfig {
    /// Confidence in you the minister you ask loses, there and then.
    pub cost: i32,
    /// The chance (0 to 1) that a minister whose account is true signs it.
    pub true_signs: f32,
    /// The same for a false account: from a perfectly straight minister, and
    /// what each full step of shading (see [`Game::briefed`]) adds. Never
    /// more than `false_most`.
    pub false_signs: f32,
    pub false_shading: f32,
    pub false_most: f32,
    /// Replaces `wrong_text` when the account you backed was wrong and
    /// signed; `wrong_effects` are then halved. `{minister}` signed it.
    pub signed_wrong_text: String,
    /// Added when you backed the other account and the signed one was right:
    /// the note gets out.
    pub leaked_effects: Effects,
    pub leaked_text: String,
    /// advisor id -> what whoever holds that seat says.
    pub lines: BTreeMap<String, WritingLines>,
}

/// How one department answers "Put it in writing."
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WritingLines {
    pub signs: Vec<String>,
    pub hedges: Vec<String>,
}

/// A minister's answer when you asked for their account in writing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Whose account it is (index into the dilemma's accounts).
    pub account: usize,
    /// Who gave it (see [`Game::holder_key`]), and their name.
    pub holder: String,
    pub minister: String,
    /// They signed it; otherwise it is all caveats.
    pub signed: bool,
    /// What they said as they handed it over.
    pub text: String,
    /// Which account is true (index), settled by now. Never show it.
    pub truth: usize,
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
    /// The account you got in writing before you decided, or tried to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<Note>,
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

    /// The answer to your one request for something in writing on the pending
    /// dilemma, if you made it. `None` again if that minister has gone.
    pub fn note(&self) -> Option<&Note> {
        self.note_on(self.current_dilemma()?)
    }

    fn note_on(&self, d: &Dilemma) -> Option<&Note> {
        let note = self.state.notes.get(&d.id)?;
        let a = self.accounts_of(d).get(note.account)?;
        (self.holder_key(&a.advisor) == note.holder).then_some(note)
    }

    /// Whether you may ask `advisor` to put their account in writing: once
    /// per dilemma, before you decide.
    pub fn can_ask_in_writing(&self, advisor: &str) -> bool {
        let lines = &self.content.world.briefings.writing.lines;
        let Some(d) = self.current_dilemma().filter(|_| !self.is_over()) else {
            return false;
        };
        !self.state.notes.contains_key(&d.id)
            && self.accounts().iter().any(|a| a.advisor == advisor)
            && lines
                .get(advisor)
                .is_some_and(|l| !l.signs.is_empty() && !l.hedges.is_empty())
    }

    /// Ask `advisor` to put their account of the pending dilemma in writing.
    /// They mind being asked. The answer is drawn from its own [`Rng`], so it
    /// never moves the game's random stream.
    pub fn ask_in_writing(&mut self, advisor: &str) -> Result<Note, GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        if self.state.current.is_none() {
            return Err(GameError::NoDilemma);
        }
        if !self.can_ask_in_writing(advisor) {
            return Err(GameError::CannotAskInWriting);
        }
        let content = std::sync::Arc::clone(&self.content);
        let cfg = &content.world.briefings.writing;
        let d = self.current_dilemma().ok_or(GameError::NoDilemma)?;
        let accounts = self.accounts_of(d);
        let account = accounts
            .iter()
            .position(|a| a.advisor == advisor)
            .ok_or(GameError::CannotAskInWriting)?;
        let truth = self.settled_truth(d, accounts);
        let mut rng = Rng::new(
            self.state.seed
                ^ fnv(&d.id)
                ^ fnv(advisor).rotate_left(17)
                ^ self.times_disputed(d).wrapping_mul(0xA24B_AED4_963E_E407),
        );
        let chance = if account == truth {
            cfg.true_signs
        } else {
            (cfg.false_signs + cfg.false_shading * self.shading(advisor)).min(cfg.false_most)
        };
        let signed = (rng.unit() as f32) < chance;
        let lines = &cfg.lines[advisor];
        let lines = if signed { &lines.signs } else { &lines.hedges };
        let text = lines[rng.below(lines.len() as u64) as usize]
            .trim()
            .to_string();
        let note = Note {
            account,
            holder: self.holder_key(advisor),
            minister: self.minister_name(advisor).to_string(),
            signed,
            text,
            truth,
        };
        let dilemma = d.id.clone();
        if let Some(c) = self.state.confidence.get_mut(advisor) {
            *c = (*c - cfg.cost).clamp(0, 100);
        }
        let how = if signed { "signs" } else { "hedges" };
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!(
                "You ask {} to put it in writing. The minister {how}: “{}”",
                note.minister, note.text
            ),
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.notes.insert(dilemma.clone(), note.clone());
        self.state.actions.push(Action::Write {
            dilemma,
            advisor: advisor.to_string(),
        });
        Ok(note)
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

    /// Which of `d`'s accounts is true: as settled when it reached the desk
    /// or when you had one put in writing, or else drawn now.
    pub(crate) fn settled_truth(&self, d: &Dilemma, accounts: &[Account]) -> usize {
        let fact = self.state.facts.get(&d.id).map(|f| f.truth);
        fact.or_else(|| self.state.notes.get(&d.id).map(|n| n.truth))
            .unwrap_or_else(|| self.true_account(d, accounts))
    }

    /// 1 the first time `d`'s facts are disputed, 2 the second...
    fn times_disputed(&self, d: &Dilemma) -> u64 {
        let of = |c: &&Conflict| c.origin.dilemma == d.id;
        self.state.conflicts.iter().filter(of).count() as u64 + 1
    }

    /// Draw which of `d`'s accounts is true. A pure function of the seed, the
    /// dilemma (and how often it has come up before) and the two ministers.
    fn true_account(&self, d: &Dilemma, accounts: &[Account]) -> usize {
        let mut rng = Rng::new(
            self.state.seed
                ^ fnv(&d.id)
                ^ self.times_disputed(d).wrapping_mul(0x8CB9_2BA7_2F3D_8DD7),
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
        let truth = (!accounts.is_empty()).then(|| self.settled_truth(d, accounts));
        let note = self.note_on(d).cloned();
        self.state.backing = None;
        self.state.notes.remove(&d.id);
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
            truth: truth?,
            backed,
            backed_name,
            origin: origin.clone(),
            settled: false,
            clued: fact.is_some(),
            note,
        };
        self.state.conflicts.push(conflict);
        line
    }

    /// The truth comes out for every conflict due by `turn`.
    pub(crate) fn settle_conflicts(&mut self, turn: u32) -> Vec<LogEntry> {
        let content = std::sync::Arc::clone(&self.content);
        let cfg = &content.world.briefings.backing;
        let writing = &content.world.briefings.writing;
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
            self.state.flags.extend(account.set_flags.iter().cloned());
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
                // A signed note only matters if you believed the wrong one.
                let note = c.note.as_ref().filter(|n| n.signed && b != c.truth);
                let theirs = note.is_some_and(|n| n.account == b);
                for (k, v) in extra {
                    // Their name is on it, so part of the blame is too.
                    let v = if theirs {
                        crate::capital::halve(*v)
                    } else {
                        *v
                    };
                    *effects.entry(k.clone()).or_default() += v;
                }
                let line = if theirs {
                    &writing.signed_wrong_text
                } else {
                    line
                };
                let line = line.trim().replace("{minister}", &c.backed_name);
                text = format!("{text} {line}");
                if let Some(n) = note.filter(|_| !theirs) {
                    for (k, v) in &writing.leaked_effects {
                        *effects.entry(k.clone()).or_default() += v;
                    }
                    let line = writing
                        .leaked_text
                        .trim()
                        .replace("{minister}", &n.minister);
                    text = format!("{text} {line}");
                }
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
        let set: Vec<&String> = b.accounts.iter().flat_map(|a| &a.set_flags).collect();
        if set.iter().collect::<BTreeSet<_>>().len() != set.len() {
            err("two accounts set the same flag, so it can't tell who was right".into());
        }
        for a in &b.accounts {
            if a.set_flags.iter().any(|f| f.trim().is_empty()) {
                err(format!(
                    "account from '{}' sets a flag with no name",
                    a.advisor
                ));
            }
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
    if used {
        check_writing(c, &mut |m| {
            out.push(("world.briefings.writing".to_string(), m));
        });
    }
    let mut err = |m: String| out.push(("world.briefings.backing".to_string(), m));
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

/// `[briefings.writing]`: every department needs its own answers.
fn check_writing(c: &crate::Content, err: &mut dyn FnMut(String)) {
    let cfg = &c.world.briefings.writing;
    if !(0..=20).contains(&cfg.cost) {
        err(format!("cost is {}; it must be 0 to 20", cfg.cost));
    }
    for (name, v) in [
        ("true_signs", cfg.true_signs),
        ("false_signs", cfg.false_signs),
        ("false_shading", cfg.false_shading),
        ("false_most", cfg.false_most),
    ] {
        if !(0.0..=1.0).contains(&v) {
            err(format!("{name} is {v}; it must be 0 to 1"));
        }
    }
    if cfg.false_signs > cfg.false_most || cfg.false_most >= cfg.true_signs {
        err("a false account must be signed less often than a true one: false_signs <= false_most < true_signs".into());
    }
    for (name, text) in [
        ("signed_wrong_text", &cfg.signed_wrong_text),
        ("leaked_text", &cfg.leaked_text),
    ] {
        if !text.contains("{minister}") {
            err(format!("{name} must name the {{minister}}"));
        }
    }
    for (k, v) in &cfg.leaked_effects {
        if c.meter(k).is_none() {
            err(format!("leaked_effects on unknown meter '{k}'"));
        }
        if !(-10..0).contains(v) {
            err(format!("leaked_effects on '{k}' must be -10 to -1"));
        }
    }
    for a in &c.world.advisors {
        let Some(l) = cfg.lines.get(&a.id) else {
            err(format!("no lines for '{}'", a.id));
            continue;
        };
        for (name, lines) in [("signs", &l.signs), ("hedges", &l.hedges)] {
            if lines.len() < 2 {
                err(format!("lines.{}.{name} needs at least two lines", a.id));
            }
            for t in lines {
                let n = t.trim().chars().count();
                if n == 0 || n > MAX_WRITING_CHARS {
                    err(format!(
                        "lines.{}.{name} has a line of {n} characters; it must be 1 to {MAX_WRITING_CHARS}",
                        a.id
                    ));
                }
            }
        }
    }
    for id in cfg.lines.keys().filter(|id| c.advisor(id).is_none()) {
        err(format!("lines for unknown advisor '{id}'"));
    }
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
