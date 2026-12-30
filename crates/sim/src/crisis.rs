//! Long crises (#569): a situation that stays on the desk for a year or
//! more. A crisis is an ordered set of stages, each a paper (a dilemma no
//! ordinary draw brings up), and a severity from 0 to 100 that moves with
//! your decisions and with every turn.
//!
//! Its papers come on **extra** turns: you decide the turn's ordinary paper,
//! then the crisis paper, and only then does the clock move. A crisis turn
//! shares the turn number and month of the paper before it, so elections,
//! drift and everything scheduled keep their dates.
//!
//! Content is `[[crisis]]` in `world.toml` or beside its papers in a
//! `dilemmas/*.toml` file. Without any, nothing here rolls or changes
//! anything.

use crate::content::{Content, Effects, Requirements};
use crate::game::{Game, LogEntry, Origin, TurnReport};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Its severity can't settle a crisis before you have decided this many of
/// its papers. Backing out can.
pub const MIN_STAGES: usize = 4;
pub const MAX_STAGES: usize = 6;
/// Severity at which it is won, and lost.
pub const CALM: i32 = 0;
pub const DISASTER: i32 = 100;

/// Keys for `min` and `max` in the requirements of a crisis's own papers
/// and pushes: how bad it is, and what your decisions on it have cost the
/// meter it `counts`.
pub(crate) const SEVERITY: &str = "crisis_severity";
pub const SPENT: &str = "crisis_spent";
pub(crate) const KEYS: [&str; 2] = [SEVERITY, SPENT];

/// `[[crisis]]`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrisisDef {
    pub id: String,
    pub title: String,
    /// The minister in charge of it.
    pub advisor: String,
    /// The painful subjects it deals with as a whole, by id (see
    /// [`crate::subjects`]): a game that leaves one out never starts it. A
    /// single paper's go on its dilemma, and only that stage is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<String>,
    /// What must hold for it to start.
    #[serde(default)]
    pub requires: Requirements,
    /// Chance (0-1) each turn that it starts, once it could. It happens at
    /// most once a game, never beside another, and only with room for all
    /// its stages before the game ends.
    pub chance: f32,
    /// Severity when it starts.
    pub severity: i32,
    /// Added to the severity every turn.
    #[serde(default)]
    pub drift: i32,
    /// What else moves it.
    #[serde(default)]
    pub push: Vec<Push>,
    /// Turns from one of its papers to the next.
    #[serde(default = "one")]
    pub every: u32,
    /// The meter whose losses count as what you have spent on it.
    #[serde(default = "treasury")]
    pub counts: String,
    /// After the last stage it is won if the severity is below this, and
    /// lost otherwise.
    #[serde(default = "fifty")]
    pub settles_below: i32,
    /// Opens it in the chronicle.
    pub intro: String,
    pub stage: Vec<Stage>,
    pub won: CrisisEnd,
    pub lost: CrisisEnd,
    pub backed_out: CrisisEnd,
}

fn one() -> u32 {
    1
}
fn treasury() -> String {
    "treasury".into()
}
fn fifty() -> i32 {
    50
}

/// Moves the severity by `severity` every turn its `requires` hold.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Push {
    pub requires: Requirements,
    pub severity: i32,
    /// The reason, as the minister in charge would give it.
    pub why: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub name: String,
    /// The dilemma that is its paper.
    pub dilemma: String,
}

/// How a crisis ends one way.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrisisEnd {
    pub text: String,
    #[serde(default)]
    pub effects: Effects,
    #[serde(default)]
    pub set_flags: Vec<String>,
}

/// `crisis = { ... }` on an option of a crisis paper.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct CrisisMove {
    /// Added to the severity.
    pub severity: i32,
    /// Ends the crisis here. The price is the option's own `effects`, so
    /// the player sees it before choosing.
    pub back_out: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrisisOutcome {
    Won,
    Lost,
    BackedOut,
}

impl CrisisOutcome {
    /// As it is written in content, saves and balance reports.
    pub fn name(self) -> &'static str {
        match self {
            CrisisOutcome::Won => "won",
            CrisisOutcome::Lost => "lost",
            CrisisOutcome::BackedOut => "backed_out",
        }
    }
}

/// A crisis in this game, running or over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrisisRun {
    pub id: String,
    pub severity: i32,
    /// The first turn its next paper can come.
    pub due: u32,
    /// What you decided, one per stage so far.
    pub sittings: Vec<Sitting>,
    /// How it ended; `None` while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<CrisisOutcome>,
}

/// Your decision on one crisis paper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sitting {
    pub decision: Origin,
    /// The severity it left.
    pub severity: i32,
    /// meter id -> what it cost there and then, as positive numbers.
    pub costs: BTreeMap<String, i32>,
}

impl CrisisRun {
    /// What your decisions on it have cost `meter` so far.
    pub fn spent(&self, meter: &str) -> i32 {
        self.sittings
            .iter()
            .filter_map(|s| s.costs.get(meter))
            .sum()
    }

    fn shift(&mut self, by: i32) {
        self.severity = (self.severity + by).clamp(CALM, DISASTER);
    }
}

/// Which way a crisis is going, as its minister would put it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// Nothing decided on it yet.
    Begun,
    Better,
    Steady,
    Worse,
}

/// A change in severity smaller than this is no change worth telling.
const TELLING: i32 = 5;

impl CrisisDef {
    /// Where `run` is heading since the decision before last (or its start),
    /// so your latest decision counts along with what time has done since.
    pub fn heading(&self, run: &CrisisRun) -> Heading {
        let n = run.sittings.len();
        if n == 0 {
            return Heading::Begun;
        }
        let before = n
            .checked_sub(2)
            .and_then(|i| run.sittings.get(i))
            .map_or(self.severity, |s| s.severity);
        match run.severity - before {
            d if d >= TELLING => Heading::Worse,
            d if d <= -TELLING => Heading::Better,
            _ => Heading::Steady,
        }
    }

    pub fn end(&self, how: CrisisOutcome) -> &CrisisEnd {
        match how {
            CrisisOutcome::Won => &self.won,
            CrisisOutcome::Lost => &self.lost,
            CrisisOutcome::BackedOut => &self.backed_out,
        }
    }

    /// How a crisis at `severity` after `decided` of its `papers` is
    /// settled, if it is.
    fn settled(&self, severity: i32, decided: usize, papers: usize) -> Option<CrisisOutcome> {
        if decided < MIN_STAGES.min(papers) {
            None
        } else if severity <= CALM {
            Some(CrisisOutcome::Won)
        } else if severity >= DISASTER {
            Some(CrisisOutcome::Lost)
        } else if decided < papers {
            None
        } else if severity < self.settles_below {
            Some(CrisisOutcome::Won)
        } else {
            Some(CrisisOutcome::Lost)
        }
    }
}

impl Content {
    pub fn crises(&self) -> &[CrisisDef] {
        &self.world.crisis
    }

    pub fn crisis(&self, id: &str) -> Option<&CrisisDef> {
        self.crises().iter().find(|c| c.id == id)
    }
}

impl Game {
    /// The crisis now running, and how it stands.
    pub fn crisis(&self) -> Option<(&CrisisDef, &CrisisRun)> {
        // Only the latest can be running: they come one at a time.
        let run = self.state.crises.last().filter(|r| r.outcome.is_none())?;
        Some((self.content.crisis(&run.id)?, run))
    }

    /// What is moving the running crisis every turn, besides its drift.
    pub fn crisis_pushes(&self) -> Vec<&Push> {
        self.crisis()
            .map(|(def, _)| def.push.iter().filter(|p| self.meets(&p.requires)))
            .into_iter()
            .flatten()
            .collect()
    }

    /// Whether this is an extra turn: the paper on the desk is the running
    /// crisis's.
    pub fn crisis_turn(&self) -> bool {
        self.crisis().is_some_and(|(def, run)| {
            let stages = self.crisis_stages(def);
            let stage = stages.get(run.sittings.len());
            self.state.current.is_some() && stage.map(|s| &s.dilemma) == self.state.current.as_ref()
        })
    }

    /// The value of one of [`KEYS`]; 0 when no crisis runs.
    pub(crate) fn crisis_value(&self, key: &str) -> i32 {
        self.crisis().map_or(0, |(def, run)| match key {
            SEVERITY => run.severity,
            SPENT => run.spent(&def.counts),
            _ => 0,
        })
    }

    /// The turn's ordinary paper is dealt with. If a crisis starts now, or
    /// the running one is due, put its paper on the desk before the clock
    /// moves. Returns true if the turn isn't over, or the game is.
    pub(crate) fn crisis_sits(&mut self, report: &mut TurnReport) -> bool {
        if self.content.crises().is_empty() {
            return false;
        }
        // Your decision may already have ended the game.
        if self.check_collapse(report) {
            return true;
        }
        if self.crisis().is_none() {
            self.start_crisis(report);
        }
        let turn = self.state.turn;
        let Some(paper) =
            self.crisis()
                .filter(|(_, run)| run.due <= turn)
                .and_then(|(def, run)| {
                    let stages = self.crisis_stages(def);
                    stages.get(run.sittings.len()).map(|s| s.dilemma.clone())
                })
        else {
            return false;
        };
        self.state.seen.insert(paper.clone(), turn);
        self.plant_clues(&paper);
        self.state.current = Some(paper);
        true
    }

    /// Roll for each crisis that could start now, and start one of those
    /// that come up.
    fn start_crisis(&mut self, report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        let mut pool = Vec::new();
        for (i, def) in content.crises().iter().enumerate() {
            if self.could_start(def) && (self.state.rng.unit() as f32) < def.chance {
                pool.push((i, 1));
            }
        }
        let Some(i) = self.draw_weighted(pool) else {
            return;
        };
        let def = &content.crises()[i];
        self.state.crises.push(CrisisRun {
            id: def.id.clone(),
            severity: def.severity,
            due: self.state.turn,
            sittings: Vec::new(),
            outcome: None,
        });
        self.crisis_news(def.intro.trim(), Effects::new(), report);
    }

    fn could_start(&self, def: &CrisisDef) -> bool {
        let stages = self.crisis_stages(def);
        let gaps = stages.len().saturating_sub(1) as u32;
        self.state.turn > 0
            && !stages.is_empty()
            && !crate::subjects::skips(&self.state.skipped, &def.subjects)
            && self.state.turn + gaps * def.every.max(1) < self.content.last_turn()
            && self.state.crises.iter().all(|r| r.id != def.id)
            && self.meets(&def.requires)
            && stages.iter().all(|s| {
                self.content
                    .dilemma(&s.dilemma)
                    .is_some_and(|d| self.is_open(&d.unlock))
            })
    }

    /// You decided the running crisis's paper: record it, move the severity
    /// and see whether that ends it.
    pub(crate) fn sit(
        &mut self,
        by_option: Option<&CrisisMove>,
        decision: Origin,
        changes: &Effects,
        report: &mut TurnReport,
    ) {
        let content = Arc::clone(&self.content);
        let turn = self.state.turn;
        let last = self.state.crises.last();
        let Some(def) = last.and_then(|run| content.crisis(&run.id)) else {
            return;
        };
        let papers = self.crisis_stages(def).len();
        let Some(run) = self.state.crises.last_mut() else {
            return;
        };
        run.shift(by_option.map_or(0, |m| m.severity));
        run.due = turn + def.every.max(1);
        run.sittings.push(Sitting {
            decision,
            severity: run.severity,
            costs: changes
                .iter()
                .filter(|(_, v)| **v < 0)
                .map(|(k, v)| (k.clone(), -v))
                .collect(),
        });
        let how = if by_option.is_some_and(|m| m.back_out) {
            Some(CrisisOutcome::BackedOut)
        } else {
            def.settled(run.severity, run.sittings.len(), papers)
        };
        if let Some(how) = how {
            self.end_crisis(def, how, report);
        }
    }

    /// A turn passes: the running crisis gets better or worse by itself.
    pub(crate) fn crisis_moves(&mut self, report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        let Some((id, by)) = self.crisis().map(|(def, run)| {
            let pushed = def.push.iter().filter(|p| self.meets(&p.requires));
            let pushed: i32 = pushed.map(|p| p.severity).sum();
            (run.id.clone(), def.drift + pushed)
        }) else {
            return;
        };
        let papers = content
            .crisis(&id)
            .map_or(0, |d| self.crisis_stages(d).len());
        let (Some(def), Some(run)) = (content.crisis(&id), self.state.crises.last_mut()) else {
            return;
        };
        run.shift(by);
        if let Some(how) = def.settled(run.severity, run.sittings.len(), papers) {
            self.end_crisis(def, how, report);
        }
    }

    fn end_crisis(&mut self, def: &CrisisDef, how: CrisisOutcome, report: &mut TurnReport) {
        if let Some(run) = self.state.crises.last_mut() {
            run.outcome = Some(how);
        }
        let end = def.end(how);
        let changes = self.apply(&end.effects);
        self.state.flags.extend(end.set_flags.iter().cloned());
        self.crisis_news(end.text.trim(), changes, report);
    }

    fn crisis_news(&mut self, text: &str, changes: Effects, report: &mut TurnReport) {
        let entry = LogEntry {
            turn: self.state.turn,
            text: text.to_string(),
            changes,
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        report.events.push(entry);
    }
}

/// The dilemmas that are crisis papers.
pub(crate) fn papers(c: &Content) -> BTreeSet<&str> {
    c.crises()
        .iter()
        .flat_map(|x| &x.stage)
        .map(|s| s.dilemma.as_str())
        .collect()
}

/// Everything wrong with the crises, as (where, what). Requirements are
/// checked with the rest of the content's.
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for key in KEYS {
        if c.meter(key).is_some() {
            out.push((
                format!("meter '{key}'"),
                "the name is taken by crises".into(),
            ));
        }
    }
    let mut ids = BTreeSet::new();
    let mut used = BTreeSet::new();
    for x in c.crises() {
        let loc = format!("crisis '{}'", x.id);
        let mut err = |msg: String| out.push((loc.clone(), msg));
        if !crate::validate::is_ident(&x.id) || !ids.insert(x.id.as_str()) {
            err("ids must be unique and snake_case".into());
        }
        if x.title.trim().is_empty() || x.intro.trim().is_empty() {
            err("title and intro are required".into());
        }
        if c.advisor(&x.advisor).is_none() {
            err(format!("unknown advisor '{}'", x.advisor));
        }
        if c.meter(&x.counts).is_none() {
            err(format!("counts unknown meter '{}'", x.counts));
        }
        if !(x.chance > 0.0 && x.chance <= 1.0) {
            err(format!(
                "chance is {}; it must be above 0, up to 1",
                x.chance
            ));
        }
        for (name, v) in [("severity", x.severity), ("settles_below", x.settles_below)] {
            if v <= CALM || v >= DISASTER {
                err(format!("{name} is {v}; it must be 1 to 99"));
            }
        }
        for p in &x.push {
            if p.severity == 0 || p.why.trim().is_empty() {
                err("a push needs a severity and a why".into());
            }
            if p.requires.is_empty() {
                err("push without requires; use drift".into());
            }
        }
        let n = x.stage.len();
        if !(MIN_STAGES..=MAX_STAGES).contains(&n) {
            err(format!(
                "has {n} stages; it must have {MIN_STAGES} to {MAX_STAGES}"
            ));
        }
        if x.every == 0 {
            err("every must be at least 1".into());
        }
        // It never starts on the first turn.
        if n as u32 * x.every >= c.total_turns() + x.every - 1 {
            err("is too long to fit in a game".into());
        }
        for (name, end) in [
            ("won", &x.won),
            ("lost", &x.lost),
            ("backed_out", &x.backed_out),
        ] {
            if end.text.trim().is_empty() {
                err(format!("{name} needs text"));
            }
            for k in end.effects.keys().filter(|k| c.meter(k).is_none()) {
                err(format!("{name} has an effect on unknown meter '{k}'"));
            }
        }
        if !x.backed_out.effects.is_empty() {
            err(
                "backed_out can't have effects: put the price on the options that back out, where the player sees it"
                    .into(),
            );
        }
        let mut exits = 0;
        for s in &x.stage {
            if s.name.trim().is_empty() {
                err("every stage needs a name".into());
            }
            let id = &s.dilemma;
            if !used.insert(id.as_str()) {
                err(format!("dilemma '{id}' is the paper of two stages"));
            }
            let Some(d) = c.dilemma(id) else {
                err(format!("unknown dilemma '{id}'"));
                continue;
            };
            if !d.followup_only || d.deferrable || d.campaign || d.speech {
                err(format!(
                    "dilemma '{id}' must be followup_only and not deferrable, so it only comes up in the crisis"
                ));
            }
            if !d.requires.is_empty() {
                err(format!(
                    "dilemma '{id}' can't have requires: its stage decides when it comes"
                ));
            }
            for o in &d.options {
                if o.crisis.as_ref().is_some_and(|m| m.back_out) {
                    exits += 1;
                    if o.effects.values().all(|v| *v >= 0) {
                        err(format!(
                            "dilemma '{id}': '{}' backs out for nothing; its effects must show a price",
                            o.label
                        ));
                    }
                }
            }
        }
        if exits == 0 {
            err("no option backs out of it (crisis = { back_out = true })".into());
        }
    }
    for d in &c.dilemmas {
        let loc = || format!("dilemma '{}'", d.id);
        if !used.contains(d.id.as_str()) && d.options.iter().any(|o| o.crisis.is_some()) {
            out.push((loc(), "moves a crisis, but is no crisis's paper".into()));
        }
        for f in d.options.iter().filter_map(|o| o.followup.as_deref()) {
            if used.contains(f) {
                out.push((loc(), format!("followup '{f}' is a crisis paper")));
            }
        }
    }
    out
}
