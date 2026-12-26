//! "Put it to cabinet": once a term you may give up the choice and let your
//! ministers vote on the pending dilemma. The result binds you, and nobody
//! holds it against you for being overruled (collective responsibility),
//! but the press asks who is in charge.
//!
//! A vote is two steps, so that it can be watched but not undone:
//! [`Game::put_to_cabinet`] takes and records the vote, and then only the
//! winning option can be taken with [`Game::choose`].

use crate::content::{AdvisorDef, Choice, Effects, Stance};
use crate::game::{Consequence, Game, GameError};
use crate::replay::Action;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Set once you have put two or more questions to cabinet; the history
/// books read it.
pub const RULE_BY_CABINET: &str = "rule_by_cabinet";

/// A question put to cabinet and how it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CabinetVote {
    pub turn: u32,
    pub dilemma: String,
    /// The option that carried (index into the dilemma's options).
    pub option: usize,
    /// Every sitting minister in seat order (advisor id) and the option
    /// they voted for; `None` = abstained.
    pub ballots: Vec<(String, Option<usize>)>,
    /// The lead was shared, so it was settled by drawing lots.
    pub tied: bool,
}

impl CabinetVote {
    /// Votes cast for `option`.
    pub fn count(&self, option: usize) -> usize {
        self.ballots
            .iter()
            .filter(|(_, b)| *b == Some(option))
            .count()
    }

    /// Votes cast, leaving out abstentions.
    pub fn cast(&self) -> usize {
        self.ballots.iter().filter(|(_, b)| b.is_some()).count()
    }

    pub fn unanimous(&self) -> bool {
        self.count(self.option) == self.cast()
    }
}

impl Game {
    /// The vote taken on the pending dilemma, if you put it to cabinet:
    /// only its winning option can be taken now.
    pub fn vote(&self) -> Option<&CabinetVote> {
        self.state.votes.last().filter(|v| {
            v.turn == self.state.turn && self.state.current.as_ref() == Some(&v.dilemma)
        })
    }

    /// Questions you may still put to cabinet this term.
    pub fn votes_left(&self) -> u32 {
        let tpt = self.content.world.game.turns_per_term.max(1);
        let term = self.state.turn / tpt;
        let used = self
            .state
            .votes
            .iter()
            .filter(|v| v.turn / tpt == term)
            .count() as u32;
        self.content
            .world
            .cabinet
            .votes_per_term
            .saturating_sub(used)
    }

    /// Whether the pending dilemma can be put to cabinet: there is a vote
    /// left this term, it is an ordinary dilemma (not breaking news, nor a
    /// campaign card or election speech, which are yours alone) with at
    /// least two options, somebody would vote, and paying the cost wouldn't
    /// cross a fail line.
    pub fn can_put_to_cabinet(&self) -> bool {
        let Some(d) = self.current_dilemma() else {
            return false;
        };
        !self.is_over()
            && !self.state.opposition
            && self.vote().is_none()
            && self.votes_left() > 0
            && d.urgent.is_none()
            && !d.campaign
            && !d.speech
            && self.available_options().len() > 1
            && self.can_afford(&self.content.world.cabinet.vote_effects)
            && self.ballots().iter().any(|(_, b)| b.is_some())
    }

    /// How each sitting minister would vote on the pending dilemma, from
    /// what they have said about it. They vote for the option they argue
    /// for (of several, the one best for the meters they care about, then
    /// the first listed). One who backs nothing votes their brief: of the
    /// options they haven't argued against, the one best for the meters
    /// they care about. If no single option is, they abstain.
    fn ballots(&self) -> Vec<(String, Option<usize>)> {
        let options = self.available_options();
        // How good each option is for the meters a minister cares about.
        let good = |a: &AdvisorDef, c: &Choice| -> i32 {
            let fx = self.option_effects(c);
            a.cares.iter().filter_map(|m| fx.get(m)).sum()
        };
        let said = |advisor: &str, c: &Choice, stance: Stance| {
            self.advice(c)
                .any(|a| a.advisor == advisor && a.stance == stance)
        };
        self.content
            .world
            .advisors
            .iter()
            .filter(|a| self.in_cabinet(&a.id))
            .map(|a| {
                let rank = |keep: &dyn Fn(&Choice) -> bool| {
                    let mut r: Vec<(i32, usize)> = options
                        .iter()
                        .filter(|(_, c)| keep(c))
                        .map(|&(i, c)| (good(a, c), i))
                        .collect();
                    // Best first; the sort is stable, so ties stay as listed.
                    r.sort_by_key(|&(g, _)| std::cmp::Reverse(g));
                    r
                };
                let backed = rank(&|c| said(&a.id, c, Stance::For));
                let pick = match backed.first() {
                    Some(&(_, i)) => Some(i),
                    None => match rank(&|c| !said(&a.id, c, Stance::Against))[..] {
                        [(_, i)] => Some(i),
                        [(first, i), (second, _), ..] if first > second => Some(i),
                        _ => None,
                    },
                };
                (a.id.clone(), pick)
            })
            .collect()
    }

    /// Put the pending dilemma to a cabinet vote. The option with most
    /// votes carries; a shared lead is settled by a seeded draw (its own
    /// stream, so nothing else in the game shifts). Takes no turn: take the
    /// winning option with [`Game::choose`] to carry it out.
    pub fn put_to_cabinet(&mut self) -> Result<CabinetVote, GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let dilemma = self.state.current.clone().ok_or(GameError::NoDilemma)?;
        if !self.can_put_to_cabinet() {
            return Err(GameError::CannotVote);
        }
        let ballots = self.ballots();
        let options = self.available_options();
        let count = |o: usize| ballots.iter().filter(|(_, b)| *b == Some(o)).count();
        let most = options.iter().map(|&(i, _)| count(i)).max().unwrap_or(0);
        let leaders: Vec<usize> = options
            .iter()
            .map(|&(i, _)| i)
            .filter(|&i| count(i) == most)
            .collect();
        let turn = self.state.turn;
        let mut rng = Rng::new(
            self.state.seed
                ^ u64::from(turn + 1).wrapping_mul(0xA24B_AED4_963E_E407)
                ^ 0x0CAB_17E7_0CAB_17E7,
        );
        let option = leaders[rng.below(leaders.len() as u64) as usize];
        let vote = CabinetVote {
            turn,
            dilemma: dilemma.clone(),
            option,
            ballots,
            tied: leaders.len() > 1,
        };
        self.state.actions.push(Action::Vote { dilemma });
        self.state.votes.push(vote.clone());
        if self.state.votes.len() >= 2 {
            self.state.flags.insert(RULE_BY_CABINET.to_string());
        }
        Ok(vote)
    }

    /// Pay `cabinet.vote_effects`: what it did, and each change's reason.
    pub(crate) fn pay_for_vote(&mut self) -> (Effects, Vec<Consequence>) {
        let content = std::sync::Arc::clone(&self.content);
        let cab = &content.world.cabinet;
        let changes = self.apply(&cab.vote_effects);
        let reasons = changes
            .iter()
            .map(|(k, v)| Consequence {
                meter: k.clone(),
                delta: *v,
                why: cab
                    .vote_why
                    .get(k)
                    .map(|w| content.leader_text(w, false))
                    .unwrap_or_default(),
            })
            .collect();
        (changes, reasons)
    }
}
