//! Two papers, one evening (#567): on some turns more than one paper reaches
//! your desk, and there is time for only one. You take it, and each of the
//! others is decided by the minister who brought it, by their temperament
//! (as your deputy decides while you are away, see [`Game::deputy_pick`]).
//! What they decide lands the same evening, in full but for the part of the
//! bill their own department pays (`department_pays`). Content is
//! `[evenings]` in `world.toml`; the whole mechanic is off unless its
//! `enabled = true`.

use crate::content::{Choice, Content, Dilemma, Effects, Temperament};
use crate::game::{CabinetReaction, DeputyMemo, Game, GameError, TurnReport};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The meter a department's own budget can spare.
const TREASURY: &str = "treasury";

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
    /// Share (0-1) of what a minister's decision costs the treasury that
    /// their own department's budget pays.
    pub department_pays: f32,
    /// Share (0-1) of the confidence a minister's decision costs you with
    /// the rest of the cabinet that they forgive, as it wasn't your call.
    pub forgiven: f32,
    /// What to tell the player who has to choose between papers.
    pub intro: String,
    /// temperament -> how such a minister decides, as a hint beside the
    /// paper they brought. It never names an option.
    pub hints: BTreeMap<String, String>,
    /// Added to the outcome of a minister's decision when their department
    /// paid part of the bill.
    pub paid: String,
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

/// A loss with `share` of it taken off; gains stay as they are.
fn soften(v: i32, share: f32) -> i32 {
    if v < 0 {
        (v as f32 * (1.0 - share)).round() as i32
    } else {
        v
    }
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
    /// The first sentence of the text: what the paper is about, in one line.
    pub fn gist(&self) -> &str {
        let text = self.text.trim();
        let mut from = 0;
        while let Some(at) = text[from..].find(['.', '!', '?']) {
            let stop = from + at;
            // The closing quote belongs to the sentence.
            let end = stop + 1;
            let end = text[end..]
                .find(|c| !matches!(c, '\'' | '"' | '’' | '”'))
                .map_or(text.len(), |n| end + n);
            let word = text[..stop].rsplit(char::is_whitespace).next();
            let title = matches!(word, Some("Dr" | "Mr" | "Mrs" | "Ms" | "St"));
            if !title && text[end..].chars().next().is_none_or(char::is_whitespace) {
                return &text[..end];
            }
            from = end;
        }
        text
    }

    /// Whether a minister may decide this in your place: it has a minister,
    /// it isn't an election card, breaking news, a followup or a secret
    /// briefing, and no option sends you abroad.
    pub fn delegable(&self) -> bool {
        self.advisor.is_some()
            && !self.campaign
            && !self.speech
            && !self.followup_only
            && self.urgent.is_none()
            && self.classified.is_none()
            && !self.options.iter().any(|c| c.away)
    }
}

impl Game {
    /// Decisions you took yourself, not your deputy or a minister.
    pub fn decisions_taken(&self) -> usize {
        self.state.history.iter().filter(|o| !o.deputy).count()
    }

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

    /// What option `c` of the pending dilemma would do if its minister took
    /// it on an evening like this: in full, except that their department
    /// pays its share of the cost to the treasury.
    pub fn delegated_effects(&self, c: &Choice) -> Effects {
        let mut fx = self.option_effects(c);
        let theirs = self.content.world.evenings.department_pays;
        if let Some(cost) = fx.get_mut(TREASURY) {
            *cost = soften(*cost, theirs);
        }
        fx.retain(|_, v| *v != 0);
        fx
    }

    /// How the cabinet takes option `option` of the pending dilemma when a
    /// minister decided it: as for yours, with part of the anger forgiven.
    pub(crate) fn delegated_cabinet(&self, d: &Dilemma, option: usize) -> BTreeMap<String, i32> {
        let mut deltas = self.cabinet_deltas(d, option);
        for v in deltas.values_mut() {
            *v = soften(*v, self.content.world.evenings.forgiven);
        }
        deltas
    }

    /// What to say about how `d` will be decided if you leave it to its
    /// minister: a hint at their temperament.
    pub fn delegate_hint(&self, d: &Dilemma) -> &str {
        self.decides(d)
            .map(|seat| self.temperament(seat).as_str())
            .and_then(|t| self.content.world.evenings.hints.get(t))
            .map_or("", |h| h.trim())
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
            // Your decision may have removed the minister this one is about.
            if !self.posts_hold(&d.requires) {
                continue;
            }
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
        let picked = &d.options[option];
        let bill = |fx: &Effects| fx.get(TREASURY).copied().unwrap_or(0);
        let paid = matches!(by, Decider::Minister(_))
            && bill(&self.delegated_effects(picked)) > bill(&self.option_effects(picked));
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
        add_reactions(&mut report.cabinet, r.cabinet);
        report.appointments.extend(r.appointments);
        report.events.extend(r.events);
        report.delegated.extend(r.delegated);
        if r.byelection.is_some() {
            report.byelection = r.byelection;
        }
        if r.election.is_some() {
            report.election = r.election;
        }
        if r.ending.is_some() {
            report.ending = r.ending;
        }
        let (mut outcome, mut consequences) = (r.outcome, r.consequences);
        if paid {
            // After what it cost, or after the story if they met all of it.
            let bill = consequences.iter_mut().find(|c| c.meter == TREASURY);
            let last = bill.map_or(&mut outcome, |c| &mut c.why);
            let told = last.trim().trim_end_matches('.');
            let paid = self.content.world.evenings.paid.trim();
            *last = match told {
                "" => paid.to_string(),
                _ => format!("{told}. {paid}"),
            };
        }
        Some(DeputyMemo {
            advisor: seat.to_string(),
            name,
            temperament,
            heading: heading.to_string(),
            dilemma: title,
            choice,
            memo,
            outcome,
            changes: r.changes,
            consequences,
        })
    }
}

/// The cabinet's reactions to one more decision the same evening. A minister
/// who minds both says so once, for the two together.
fn add_reactions(all: &mut Vec<CabinetReaction>, more: Vec<CabinetReaction>) {
    for r in more {
        let earlier = all
            .iter_mut()
            .find(|e| e.advisor == r.advisor && !e.resigned);
        match earlier {
            Some(e) => {
                e.delta += r.delta;
                e.resigned = r.resigned;
            }
            None => all.push(r),
        }
    }
    all.retain(|e| e.resigned || e.delta != 0);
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
    for t in temperaments(c) {
        if memos.get(t.as_str()).is_none_or(|m| m.trim().is_empty()) {
            out.push(format!("no memo for temperament '{}'", t.as_str()));
        }
    }
    out
}

/// Every temperament a minister has, or a successor could bring.
pub(crate) fn temperaments(c: &Content) -> BTreeSet<Temperament> {
    c.world
        .advisors
        .iter()
        .flat_map(|a| {
            let heirs = a.successors.iter();
            heirs
                .map(|s| s.temperament.unwrap_or(a.temperament))
                .chain([a.temperament])
        })
        .collect()
}

/// Everything wrong with `[evenings]`. Checked even while it is switched
/// off, so it doesn't rot.
pub(crate) fn check(c: &Content) -> Vec<String> {
    let cfg = &c.world.evenings;
    if cfg.is_empty() {
        return Vec::new();
    }
    let mut out = check_memos(c, &cfg.title, &cfg.memos, true);
    for t in temperaments(c) {
        if cfg
            .hints
            .get(t.as_str())
            .is_none_or(|h| h.trim().is_empty())
        {
            out.push(format!("no hint for temperament '{}'", t.as_str()));
        }
    }
    for k in cfg.hints.keys() {
        if !Temperament::ALL.iter().any(|t| t.as_str() == k) {
            out.push(format!("hint for unknown temperament '{k}'"));
        }
    }
    if cfg.intro.trim().is_empty() {
        out.push("needs an intro".into());
    }
    if cfg.department_pays > 0.0 && cfg.paid.trim().is_empty() {
        out.push("departments pay part of the bill, so this needs a 'paid' line".into());
    }
    if !(cfg.chance > 0.0 && cfg.chance <= 1.0) {
        out.push(format!(
            "chance is {}; it must be above 0, up to 1",
            cfg.chance
        ));
    }
    for (name, v) in [
        ("third_chance", cfg.third_chance),
        ("department_pays", cfg.department_pays),
        ("forgiven", cfg.forgiven),
    ] {
        if !(0.0..=1.0).contains(&v) {
            out.push(format!("{name} is {v}; it must be 0 to 1"));
        }
    }
    if c.dilemmas.iter().filter(|d| d.delegable()).count() < 2 {
        out.push("needs at least two dilemmas a minister could decide".into());
    }
    out
}
