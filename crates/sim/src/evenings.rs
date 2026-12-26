//! Two papers, one evening (#567): on some turns more than one paper reaches
//! your desk, and there is time for only one. You take it, and each of the
//! others is decided by the minister who brought it, by their temperament
//! (as your deputy decides while you are away, see [`Game::deputy_pick`]).
//! What they decide lands in full, the same evening. Content is
//! `[evenings]` in `world.toml`; the whole mechanic is off unless its
//! `enabled = true`.

use crate::content::{Content, Dilemma, Temperament};
use crate::game::{DeputyMemo, Game, GameError, TurnReport};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// `[evenings]` in `world.toml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct EveningsConfig {
    pub enabled: bool,
    /// Chance (0-1) that a paper a minister could decide arrives with
    /// another beside it. Followups and election cards always come alone,
    /// so fewer turns than this have two.
    pub chance: f32,
    /// Chance (0-1) that such an evening brings a third.
    pub third_chance: f32,
    /// Heading of the ministers' notes on what they decided.
    pub title: String,
    /// temperament -> note text, in the minister's voice. `{title}` is the
    /// dilemma they decided and `{choice}` the option they took.
    pub memos: BTreeMap<String, String>,
}

impl EveningsConfig {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Who takes a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decider<'a> {
    You,
    /// Your deputy, while you are away.
    Deputy,
    /// The minister of this name, on an evening you took another paper.
    Minister(&'a str),
}

impl Content {
    /// This content with evenings of two papers switched on or off, whatever
    /// `world.toml` says. It gets its own [`Content::version`], so saves
    /// and replays never cross the switch.
    pub fn with_evenings(mut self, enabled: bool) -> Content {
        self.world.evenings.enabled = enabled;
        self.refresh_version();
        self
    }
}

impl Dilemma {
    /// Whether a minister may decide this in your place: it has a minister,
    /// it isn't an election card, breaking news or a followup, and no option
    /// sends you abroad.
    pub fn delegable(&self) -> bool {
        self.advisor.is_some()
            && !self.campaign
            && !self.speech
            && !self.followup_only
            && self.urgent.is_none()
            && !self.options.iter().any(|c| c.away)
    }
}

impl Game {
    /// Every paper on your desk, in the order they arrived: usually one.
    /// With more, you take the open one ([`Self::current_dilemma`]) and
    /// ministers decide the rest; [`Self::open_paper`] opens another.
    pub fn papers(&self) -> Vec<&Dilemma> {
        if self.state.evening.is_empty() {
            return self.current_dilemma().into_iter().collect();
        }
        self.state
            .evening
            .iter()
            .filter_map(|id| self.content.dilemma(id))
            .collect()
    }

    /// Open another of tonight's papers. Free, and takes no turn: only
    /// deciding one (or sleeping on it) hands the rest to their ministers.
    /// Refused once you have put the open one to a cabinet vote.
    pub fn open_paper(&mut self, dilemma: &str) -> Result<(), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        if self.state.current.as_deref() == Some(dilemma) {
            return Ok(());
        }
        if !self.state.evening.iter().any(|id| id == dilemma) || self.vote().is_some() {
            return Err(GameError::CannotOpen);
        }
        self.state.backing = None;
        self.state.current = Some(dilemma.to_string());
        Ok(())
    }

    /// The seat (advisor id) that decides `d` if you take another paper: the
    /// minister who brought it, or your deputy if that seat is empty.
    pub fn decides(&self, d: &Dilemma) -> Option<&str> {
        self.content
            .world
            .advisors
            .iter()
            .map(|a| a.id.as_str())
            .find(|id| d.advisor.as_deref() == Some(*id) && self.in_cabinet(id))
            .or_else(|| self.deputy(None))
    }

    /// `first` has just been drawn as the turn's dilemma. Perhaps others
    /// come with it, each from a different minister. Never on the first
    /// turn of a game.
    pub(crate) fn fill_evening(&mut self, first: &str) {
        let content = Arc::clone(&self.content);
        let cfg = &content.world.evenings;
        let Some(first) = content.dilemma(first).filter(|d| d.delegable()) else {
            return;
        };
        if !cfg.enabled
            || self.state.turn == 0
            || self.state.rng.unit() as f32 >= cfg.chance
            || !self.has_own_minister(first)
        {
            return;
        }
        let more = 1 + usize::from((self.state.rng.unit() as f32) < cfg.third_chance);
        let mut papers = vec![first];
        for _ in 0..more {
            let pool = content
                .dilemmas
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    d.delegable()
                        && self.has_own_minister(d)
                        && papers.iter().all(|p| p.advisor != d.advisor)
                        && self.eligible(d)
                })
                .map(|(i, d)| (i, d.weight.max(1)))
                .collect();
            let Some(i) = self.draw_weighted(pool) else {
                break;
            };
            let d = &content.dilemmas[i];
            self.state.seen.insert(d.id.clone(), self.state.turn);
            self.plant_clues(&d.id);
            papers.push(d);
        }
        if papers.len() > 1 {
            self.state.evening = papers.iter().map(|d| d.id.clone()).collect();
        }
    }

    fn has_own_minister(&self, d: &Dilemma) -> bool {
        d.advisor.as_deref().is_some_and(|a| self.in_cabinet(a))
    }

    /// You have dealt with one of tonight's papers: each minister decides
    /// theirs, in the order the papers came, and what happened is folded
    /// into `report` with their notes.
    pub(crate) fn delegate_rest(&mut self, report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        for id in std::mem::take(&mut self.state.evening) {
            if id == report.dilemma {
                continue;
            }
            let Some(d) = content.dilemma(&id) else {
                continue;
            };
            let Some(seat) = self.decides(d).map(str::to_string) else {
                continue;
            };
            self.state.current = Some(id);
            let name = self.minister_name(&seat).to_string();
            let cfg = &content.world.evenings;
            if let Some(memo) = self.decide_for_you(
                &seat,
                Decider::Minister(&name),
                &cfg.title,
                &cfg.memos,
                report,
            ) {
                report.delegated.push(memo);
            }
            self.state.current = None;
        }
    }

    /// `seat`'s minister decides the pending dilemma by temperament. What
    /// happened is folded into `report`; returns their note about it.
    pub(crate) fn decide_for_you(
        &mut self,
        seat: &str,
        by: Decider,
        heading: &str,
        memos: &BTreeMap<String, String>,
        report: &mut TurnReport,
    ) -> Option<DeputyMemo> {
        let option = self.deputy_pick(seat)?;
        let d = self.current_dilemma()?;
        let title = d.title.clone();
        let choice = d.options[option].label.clone();
        let temperament = self.temperament(seat);
        let name = self.minister_name(seat).to_string();
        let r = match by {
            // Only this paper: the turn moves on once they are all decided.
            Decider::Minister(_) => self.settle(option, by, None),
            _ => self.decide(option, by, None),
        }
        .ok()?;
        let memo = memos
            .get(temperament.as_str())
            .map(|m| {
                m.trim()
                    .replace("{title}", &title)
                    .replace("{choice}", &choice)
            })
            .unwrap_or_default();
        for (k, v) in &r.changes {
            *report.changes.entry(k.clone()).or_default() += v;
        }
        report.changes.retain(|_, v| *v != 0);
        report.callbacks.extend(r.callbacks);
        report.cabinet.extend(r.cabinet);
        report.appointments.extend(r.appointments);
        report.events.extend(r.events);
        report.delegated.extend(r.delegated);
        if r.election.is_some() {
            report.election = r.election;
        }
        if r.ending.is_some() {
            report.ending = r.ending;
        }
        Some(DeputyMemo {
            advisor: seat.to_string(),
            name,
            temperament,
            heading: heading.to_string(),
            dilemma: title,
            choice,
            memo,
            outcome: r.outcome,
            changes: r.changes,
            consequences: r.consequences,
        })
    }
}

/// What is wrong with the notes ministers leave after deciding for you: a
/// heading, one for every temperament in the cabinet, and no others.
/// `needed` = somebody can decide for you, so they may be read.
pub(crate) fn check_memos(
    c: &Content,
    title: &str,
    memos: &BTreeMap<String, String>,
    needed: bool,
) -> Vec<String> {
    let mut out: Vec<String> = memos
        .keys()
        .filter(|k| !Temperament::ALL.iter().any(|t| t.as_str() == *k))
        .map(|k| format!("memo for unknown temperament '{k}'"))
        .collect();
    if !needed {
        return out;
    }
    if title.trim().is_empty() {
        out.push("ministers can decide for you, so this needs a title".into());
    }
    let used: BTreeSet<Temperament> = c
        .world
        .advisors
        .iter()
        .flat_map(|a| {
            let heirs = a.successors.iter();
            heirs
                .map(|s| s.temperament.unwrap_or(a.temperament))
                .chain([a.temperament])
        })
        .collect();
    for t in used {
        if memos.get(t.as_str()).is_none_or(|m| m.trim().is_empty()) {
            out.push(format!("no memo for temperament '{}'", t.as_str()));
        }
    }
    out
}

/// Everything wrong with `[evenings]`. Checked even while it is switched
/// off, so it doesn't rot.
pub(crate) fn check(c: &Content) -> Vec<String> {
    let cfg = &c.world.evenings;
    if cfg.is_empty() {
        return Vec::new();
    }
    let mut out = check_memos(c, &cfg.title, &cfg.memos, true);
    if !(cfg.chance > 0.0 && cfg.chance <= 1.0) {
        out.push(format!(
            "chance is {}; it must be above 0, up to 1",
            cfg.chance
        ));
    }
    if !(0.0..=1.0).contains(&cfg.third_chance) {
        out.push(format!(
            "third_chance is {}; it must be 0 to 1",
            cfg.third_chance
        ));
    }
    if c.dilemmas.iter().filter(|d| d.delegable()).count() < 2 {
        out.push("needs at least two dilemmas a minister could decide".into());
    }
    out
}
