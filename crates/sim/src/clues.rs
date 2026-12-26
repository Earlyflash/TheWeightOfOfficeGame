//! Clues to a disputed fact (#564): when a dilemma with conflicting accounts
//! (see [`crate::accounts`]) reaches your desk, which account is true is
//! settled there and then, and small things in the papers and on the street
//! already point to it. They never say so: nothing tells the player that a
//! line is a clue until the truth comes out, when the news names one of them.
//!
//! The clues are in the paper you read just before the dilemma, and in the
//! chronicle, so they can be looked up while deciding (and are there for the
//! first dilemma of a game, which has no paper before it).

use crate::accounts::{Account, Briefings};
use crate::content::Effects;
use crate::game::{Game, LogEntry, TurnReport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Longest a clue may be, and the few words that name it later (characters).
pub const MAX_CLUE_CHARS: usize = 150;
pub const MAX_NOTICED_CHARS: usize = 70;

/// Where a clue turns up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClueSource {
    Paper,
    Street,
}

/// `[[dilemma.briefings.accounts.clues]]`: something you could notice before
/// you decide, if this account is the true one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clue {
    pub source: ClueSource,
    pub text: String,
    /// Street clues: who said it ("Ilse, baker, Selm").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// What the news calls it when the truth comes out ("the union's holiday
    /// home, up for sale"). Never show it before then.
    pub noticed: String,
}

impl Clue {
    /// As the chronicle keeps it.
    fn entry(&self) -> String {
        match self.source {
            ClueSource::Paper => format!("In the papers: {}", self.text.trim()),
            ClueSource::Street => {
                format!("Overheard: “{}” ({})", self.text.trim(), self.by.trim())
            }
        }
    }
}

/// Which account of a dilemma on your desk (or put off) is true.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    /// Index into the dilemma's accounts. Never show it.
    pub truth: usize,
    /// The turn it was settled and its clues appeared.
    pub turn: u32,
}

impl Game {
    /// A dilemma has just reached the desk: if its facts are disputed,
    /// settle which account is true, and let its clues be seen. A dilemma
    /// you put off keeps the facts it had.
    pub(crate) fn plant_clues(&mut self) {
        let content = std::sync::Arc::clone(&self.content);
        let Some(d) = self
            .state
            .current
            .as_ref()
            .and_then(|id| content.dilemma(id))
        else {
            return;
        };
        let accounts = self.accounts_of(d);
        if accounts.is_empty() || self.state.facts.contains_key(&d.id) {
            return;
        }
        let truth = self.true_account(d, accounts);
        let turn = self.state.turn;
        self.state.facts.insert(d.id.clone(), Fact { truth, turn });
        for c in &accounts[truth].clues {
            self.state.log.push(LogEntry {
                turn,
                text: c.entry(),
                changes: Effects::new(),
                origin: None,
                proven_right: Vec::new(),
            });
        }
    }

    /// Put the clues to the dilemma now on the desk, if it is new there,
    /// into the finished turn's report.
    pub(crate) fn report_clues(&self, r: &mut TurnReport) {
        r.clues = self
            .current_dilemma()
            .and_then(|d| {
                let f = self.state.facts.get(&d.id)?;
                let account = d.briefings.as_ref()?.accounts.get(f.truth)?;
                (f.turn == self.state.turn).then(|| account.clues.clone())
            })
            .unwrap_or_default();
    }
}

/// The line that names a clue to `account` you could have noticed: one of
/// them, taking turns by the turn you decided in.
pub(crate) fn noticed(account: &Account, turn: u32, text: &str) -> Option<String> {
    let n = account.clues.len();
    let clue = account.clues.get((turn as usize).checked_rem(n)?)?;
    Some(text.trim().replace("{clue}", clue.noticed.trim()))
}

/// Everything wrong with the clues of one dilemma's accounts.
pub(crate) fn check(b: &Briefings, err: &mut dyn FnMut(String)) {
    if b.accounts.iter().all(|a| a.clues.is_empty()) {
        return;
    }
    for a in &b.accounts {
        let who = &a.advisor;
        let sources: BTreeSet<_> = a.clues.iter().map(|c| c.source).collect();
        if sources.len() < 2 {
            err(format!(
                "the account from '{who}' needs at least two clues, from different sources \
                 (every account has clues, or none does)"
            ));
        }
        for c in &a.clues {
            for (name, text, max) in [
                ("text", &c.text, MAX_CLUE_CHARS),
                ("noticed", &c.noticed, MAX_NOTICED_CHARS),
            ] {
                let n = text.trim().chars().count();
                if n == 0 || n > max {
                    err(format!(
                        "clue {name} for '{who}' is {n} characters; it must be 1 to {max}"
                    ));
                }
            }
            if c.noticed.trim().ends_with('.') {
                err(format!(
                    "clue noticed for '{who}' is part of a sentence: no full stop"
                ));
            }
            if (c.source == ClueSource::Street) == c.by.trim().is_empty() {
                err(format!(
                    "a clue for '{who}' needs `by` if it is from the street, and only then"
                ));
            }
        }
    }
}
