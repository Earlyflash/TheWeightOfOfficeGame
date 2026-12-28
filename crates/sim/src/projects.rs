//! Great projects (#577): one national project you put your name to in your
//! first year and feed every year after. Each calendar year that turns
//! settles the one before it: the bill is paid and the next stage is built,
//! or the year is lost because you paused it, raided its money or could not
//! pay. It has more stages than your first term has years, so only a second
//! term finishes it.
//!
//! The yearly decision (go on, pause, cancel) belongs to the budget, beside
//! the policy levels (see [`crate::policies`]). Content is `[[projects]]` in
//! `world.toml`; without any, or with `projects_enabled` off, nothing here
//! does anything.

use crate::content::{Advice, Content, Effects, Reasons, Stance};
use crate::game::{Ending, Game, LogEntry, TurnReport};
use crate::legacy::Voice;
use crate::replay::Action;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Key for `min` and `max` in any requirements: how many stages of your
/// project are built. 0 without one, or once it is cancelled.
pub const STAGE: &str = "project_stage";

/// The projects are laid before you from this turn on, counted from 0: you
/// have met the country by the third paper, and with at most five months
/// between papers the first calendar year is never over yet.
const DUE_FROM: u32 = 2;

/// One `[[projects]]` entry.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDef {
    pub id: String,
    pub name: String,
    pub description: String,
    /// meter id -> what each year of work costs.
    pub cost: Effects,
    pub why: Reasons,
    /// Ministers for and against it, before you choose.
    pub advice: Vec<Advice>,
    /// What each year of work builds, in order.
    pub stage: Vec<ProjectStage>,
    /// A year you paused it.
    pub paused: Setback,
    /// A year its money went elsewhere, or there was none.
    pub starved: Setback,
    /// The day you cancel it.
    pub cancelled: Setback,
    /// Political capital that protects it for a year: work goes on even if
    /// its money is raided or runs out. 0 = it can't be protected.
    #[serde(default)]
    pub protect_cost: u32,
    /// How the history books tell it when you left office before it was
    /// done. `{finisher}` is the party that finished it.
    pub unfinished: Unfinished,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectStage {
    pub name: String,
    /// Tells it in the chronicle.
    pub text: String,
    #[serde(default)]
    pub effects: Effects,
    #[serde(default)]
    pub why: Reasons,
}

/// What it does to the country when the work stops.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Setback {
    pub text: String,
    pub effects: Effects,
    pub why: Reasons,
}

/// One paragraph, in each history book's voice.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Unfinished {
    pub biographer: String,
    pub opposition: String,
    pub textbook: String,
}

impl Unfinished {
    pub fn text(&self, voice: Voice) -> &str {
        match voice {
            Voice::Biographer => &self.biographer,
            Voice::Opposition => &self.opposition,
            Voice::Textbook => &self.textbook,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectOutcome {
    Finished,
    Cancelled,
}

impl ProjectOutcome {
    /// As it is written in saves, flags and balance reports.
    pub fn name(self) -> &'static str {
        match self {
            ProjectOutcome::Finished => "finished",
            ProjectOutcome::Cancelled => "cancelled",
        }
    }
}

impl ProjectDef {
    /// What building all of it adds up to for each meter, bills included.
    pub fn in_all(&self) -> Effects {
        let mut all = Effects::new();
        for stage in &self.stage {
            for (meter, d) in self.cost.iter().chain(&stage.effects) {
                *all.entry(meter.clone()).or_default() += d;
            }
        }
        all.retain(|_, d| *d != 0);
        all
    }
}

/// The project you chose, and how it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRun {
    pub id: String,
    /// Stages built so far.
    pub built: usize,
    /// No work this year, by your choice.
    pub paused: bool,
    /// The calendar year (0 = the first) you last started, paused or
    /// resumed it in.
    pub year: u32,
    /// A decision of this year took its money.
    pub raided: bool,
    /// Political capital covers it this year.
    pub protected: bool,
    /// How it ended; `None` while it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ProjectOutcome>,
}

/// Something you can do about a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum ProjectMove {
    /// Put your name to it: once a game, in the first calendar year.
    Start {
        project: String,
    },
    /// None of them, thank you: they are not laid before you again.
    Decline,
    /// No work, and no bill, until you resume it. Pausing and resuming
    /// share one change a calendar year.
    Pause,
    Resume,
    /// For good.
    Cancel,
    /// Spend political capital on this year's work.
    Protect,
}

/// Why a [`ProjectMove`] can't be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectError {
    GameOver,
    /// Only between decisions, with a dilemma on the desk.
    NotNow,
    UnknownProject,
    /// You have put your name to one already.
    AlreadyChosen,
    /// The first year is over, or too few are left to finish it.
    TooLate,
    /// No project is under way.
    NoProject,
    /// Already paused, under way or protected.
    NoChange,
    /// Already started, paused or resumed this calendar year.
    ChangedThisYear,
    /// Not enough political capital, or nothing it could protect.
    CannotProtect,
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ProjectError::GameOver => "the game is over",
            ProjectError::NotNow => "not while a decision is being made",
            ProjectError::UnknownProject => "no such project",
            ProjectError::AlreadyChosen => "you have chosen a project already",
            ProjectError::TooLate => "it is too late to start one",
            ProjectError::NoProject => "no project is under way",
            ProjectError::NoChange => "that changes nothing",
            ProjectError::ChangedThisYear => "it has already changed this year",
            ProjectError::CannotProtect => "it can't be protected now",
        })
    }
}

impl std::error::Error for ProjectError {}

/// The flag set while project `id` is under way.
pub fn flag(id: &str) -> String {
    format!("project_{id}")
}

/// The flag set once project `id` has ended like that.
pub fn end_flag(id: &str, how: ProjectOutcome) -> String {
    format!("project_{id}_{}", how.name())
}

/// Every flag the sim sets for the content's projects.
pub(crate) fn flags(c: &Content) -> impl Iterator<Item = String> + '_ {
    c.world.projects.iter().flat_map(|p| {
        [
            flag(&p.id),
            end_flag(&p.id, ProjectOutcome::Finished),
            end_flag(&p.id, ProjectOutcome::Cancelled),
        ]
    })
}

impl Content {
    /// This content with the great projects switched on or off, whatever
    /// `world.toml` says. It gets its own [`Content::version`], so saves
    /// and replays never cross the switch.
    pub fn with_projects(mut self, enabled: bool) -> Content {
        self.world.projects_enabled = enabled;
        self.refresh_version();
        self
    }

    /// The projects on offer: none while they are switched off.
    pub fn projects(&self) -> &[ProjectDef] {
        if self.world.projects_enabled {
            &self.world.projects
        } else {
            &[]
        }
    }

    pub fn project(&self, id: &str) -> Option<&ProjectDef> {
        self.projects().iter().find(|p| p.id == id)
    }
}

impl Game {
    /// The project under way, and how it stands.
    pub fn project(&self) -> Option<(&ProjectDef, &ProjectRun)> {
        let run = self.state.project.as_ref();
        let run = run.filter(|r| r.outcome.is_none())?;
        Some((self.content.project(&run.id)?, run))
    }

    /// Whether the projects are laid before you now, waiting for an answer.
    pub fn project_due(&self) -> bool {
        self.state.turn >= DUE_FROM
            && !self.state.project_declined
            && self.can_move_project(&ProjectMove::Decline).is_ok()
    }

    /// The value of [`STAGE`].
    pub(crate) fn project_stage(&self) -> i32 {
        let run = self.state.project.as_ref();
        run.filter(|r| r.outcome != Some(ProjectOutcome::Cancelled))
            .map_or(0, |r| r.built as i32)
    }

    /// Whether this year's work has money a decision could take.
    pub fn can_raid_project(&self) -> bool {
        self.project().is_some_and(|(_, r)| !r.paused && !r.raided)
    }

    /// A decision takes this year's money from the project.
    pub(crate) fn raid_project(&mut self) {
        if self.can_raid_project()
            && let Some(run) = &mut self.state.project
        {
            run.raided = true;
        }
    }

    /// Whether `mv` can be made right now, and if not, why.
    pub fn can_move_project(&self, mv: &ProjectMove) -> Result<(), ProjectError> {
        if self.is_over() {
            return Err(ProjectError::GameOver);
        }
        if self.state.forming || self.state.opposition || self.state.current.is_none() {
            return Err(ProjectError::NotNow);
        }
        let year = self.calendar_year();
        // A scenario may be too short for some of them.
        let years = self.month_at(self.content.last_turn()) / 12;
        let fits = |def: &ProjectDef| year == 0 && def.stage.len() <= years as usize;
        let choice = match mv {
            ProjectMove::Start { project } => {
                let def = self.content.project(project);
                Some(fits(def.ok_or(ProjectError::UnknownProject)?))
            }
            ProjectMove::Decline if self.state.project_declined => {
                return Err(ProjectError::NoChange);
            }
            ProjectMove::Decline => Some(self.content.projects().iter().any(fits)),
            _ => None,
        };
        if let Some(fits) = choice {
            return match (&self.state.project, fits) {
                (Some(_), _) => Err(ProjectError::AlreadyChosen),
                (None, false) => Err(ProjectError::TooLate),
                (None, true) => Ok(()),
            };
        }
        let (def, run) = self.project().ok_or(ProjectError::NoProject)?;
        let toggle = |changes: bool| {
            if !changes {
                Err(ProjectError::NoChange)
            } else if run.year == year {
                Err(ProjectError::ChangedThisYear)
            } else {
                Ok(())
            }
        };
        match mv {
            ProjectMove::Start { .. } | ProjectMove::Decline | ProjectMove::Cancel => Ok(()),
            // Its money for the year is gone: pausing now would only dodge
            // the price of having raided it.
            ProjectMove::Pause => toggle(!run.paused && !run.raided),
            ProjectMove::Resume => toggle(run.paused),
            ProjectMove::Protect if run.protected => Err(ProjectError::NoChange),
            ProjectMove::Protect => {
                let cost = def.protect_cost;
                if cost == 0 || run.paused || self.capital() < cost {
                    return Err(ProjectError::CannotProtect);
                }
                Ok(())
            }
        }
    }

    /// Start, decline, pause, resume, cancel or protect a project. Takes no
    /// turn.
    /// Only cancelling moves any meters there and then; the rest is settled
    /// when the calendar year turns.
    pub fn move_project(&mut self, mv: ProjectMove) -> Result<LogEntry, ProjectError> {
        self.can_move_project(&mv)?;
        let content = Arc::clone(&self.content);
        let year = self.calendar_year();
        if mv == ProjectMove::Decline {
            self.state.project_declined = true;
            let text = "You put your name to no great project.".to_string();
            return Ok(self.log_project(mv, text, Effects::new()));
        }
        let id = match &mv {
            ProjectMove::Start { project } => Some(project),
            _ => self.state.project.as_ref().map(|r| &r.id),
        };
        let def = id
            .and_then(|id| content.project(id))
            .ok_or(ProjectError::UnknownProject)?;
        let name = &def.name;
        let mut changes = Effects::new();
        let text = match &mv {
            ProjectMove::Start { .. } => {
                self.state.project = Some(ProjectRun {
                    id: def.id.clone(),
                    built: 0,
                    paused: false,
                    year,
                    raided: false,
                    protected: false,
                    outcome: None,
                });
                self.state.flags.insert(flag(&def.id));
                format!("You put your name to a great project: {name}.")
            }
            // Answered above.
            ProjectMove::Decline => String::new(),
            ProjectMove::Pause | ProjectMove::Resume => {
                let paused = mv == ProjectMove::Pause;
                if let Some(run) = &mut self.state.project {
                    run.paused = paused;
                    run.year = year;
                }
                let how = if paused { "paused" } else { "under way again" };
                format!("Budget: {name}, {how}.")
            }
            ProjectMove::Cancel => {
                self.end_project(ProjectOutcome::Cancelled);
                changes = self.apply(&def.cancelled.effects);
                def.cancelled.text.trim().to_string()
            }
            ProjectMove::Protect => {
                if let Some(run) = &mut self.state.project {
                    run.protected = true;
                }
                let why = format!("Spent on protecting {name} for a year.");
                self.change_capital(-(def.protect_cost as i32), why);
                format!("You call in favours to protect {name} for the year.")
            }
        };
        Ok(self.log_project(mv, text, changes))
    }

    fn log_project(&mut self, mv: ProjectMove, text: String, changes: Effects) -> LogEntry {
        let entry = LogEntry {
            turn: self.state.turn,
            text,
            changes,
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        self.state.actions.push(Action::Project { change: mv });
        entry
    }

    fn end_project(&mut self, how: ProjectOutcome) {
        if let Some(run) = &mut self.state.project {
            run.outcome = Some(how);
            self.state.flags.remove(&flag(&run.id));
            self.state.flags.insert(end_flag(&run.id, how));
        }
    }

    /// The clock has moved on from the turn before: settle the project's
    /// work for each calendar year that ended.
    pub(crate) fn project_years(&mut self, report: &mut TurnReport) {
        let turn = self.state.turn;
        let ended = self.month_at(turn) / 12 - self.month_at(turn.saturating_sub(1)) / 12;
        for _ in 0..ended {
            self.project_year(report);
        }
    }

    fn project_year(&mut self, report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        let Some((id, run)) = self.project().map(|(d, r)| (d.id.clone(), r.clone())) else {
            return;
        };
        let Some(def) = content.project(&id) else {
            return;
        };
        let Some(stage) = def.stage.get(run.built) else {
            return;
        };
        let broke = self.would_end(&def.cost);
        let (text, effects) = if run.paused {
            (&def.paused.text, def.paused.effects.clone())
        } else if (run.raided || broke) && !run.protected {
            (&def.starved.text, def.starved.effects.clone())
        } else {
            let mut effects = stage.effects.clone();
            // Favours carry a year the treasury can't.
            for (meter, d) in def.cost.iter().filter(|_| !broke) {
                *effects.entry(meter.clone()).or_default() += d;
            }
            effects.retain(|_, d| *d != 0);
            let built = run.built + 1;
            if let Some(r) = &mut self.state.project {
                r.built = built;
            }
            if built == def.stage.len() {
                self.end_project(ProjectOutcome::Finished);
            }
            (&stage.text, effects)
        };
        if let Some(r) = &mut self.state.project {
            r.raided = false;
            r.protected = false;
        }
        let entry = LogEntry {
            turn: self.state.turn,
            text: format!("{}: {}", def.name, text.trim()),
            changes: self.apply(&effects),
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        report.events.push(entry);
    }

    /// Whether `effects` would push a meter over its fail line.
    fn would_end(&self, effects: &Effects) -> bool {
        self.content.landed(effects).iter().any(|(id, d)| {
            let v = self.value(id) + d.round() as i32;
            self.content.meter(id).is_some_and(|m| {
                (*d < 0.0 && m.fail_below.is_some_and(|t| v <= t))
                    || (*d > 0.0 && m.fail_above.is_some_and(|t| v >= t))
            })
        })
    }

    /// The party that finishes the project you left behind: whoever takes
    /// over from you. `None` while you are in office, and when there is
    /// nothing to finish (no project, or no stage of it built).
    pub fn project_finisher(&self) -> Option<String> {
        let ending = self.state.ending.as_ref()?;
        self.project().filter(|(_, run)| run.built > 0)?;
        let count = match ending {
            Ending::LostElection { .. } | Ending::Opposition { .. } => {
                self.state.elections.last().and_then(|e| e.count.clone())
            }
            _ => None,
        };
        let count = count.unwrap_or_else(|| self.projected_election(0.0));
        let yours = count.yours();
        if matches!(ending, Ending::Retired { .. } | Ending::Scenario { .. }) {
            return Some(yours.name.clone());
        }
        let mut next = yours;
        for p in count.parties.iter().skip(1) {
            // The first listed, on a tie.
            if next.id == yours.id || p.seats > next.seats {
                next = p;
            }
        }
        Some(next.name.clone())
    }

    /// What a history book says of the project you left unfinished.
    pub(crate) fn project_epitaph(&self, voice: Voice) -> Option<String> {
        let finisher = self.project_finisher()?;
        let (def, _) = self.project()?;
        let text = def.unfinished.text(voice);
        Some(text.replace("{finisher}", &finisher))
    }
}

/// Everything wrong with `[[projects]]` and the options that raid them, as
/// (where, what).
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let raids = |d: &&crate::content::Dilemma| d.options.iter().any(|o| o.raids_project);
    for d in c.dilemmas.iter().filter(raids) {
        let mut err = |m: &str| out.push((format!("dilemma '{}'", d.id), m.to_string()));
        if c.world.projects.is_empty() {
            err("raids a project, but there are no [[projects]]");
        }
        if d.options.iter().all(|o| o.raids_project) {
            err("every option raids a project, so none is left without one");
        }
        for o in d.options.iter().filter(|o| o.raids_project) {
            if o.effects.values().all(|v| *v <= 0) {
                err("raids a project for nothing; its effects must gain something");
            }
        }
    }
    if c.world.projects.is_empty() {
        if c.world.projects_enabled {
            out.push((
                "projects".into(),
                "projects_enabled is true, but there are no [[projects]]".into(),
            ));
        }
        return out;
    }
    if c.meter(STAGE).is_some() {
        out.push((
            format!("meter '{STAGE}'"),
            "the name is taken by projects".into(),
        ));
    }
    let g = &c.world.game;
    let term = g.turns_per_term * g.months_per_turn;
    for p in &c.world.projects {
        let mut err = |m: String| out.push((format!("project '{}'", p.id), m));
        if p.name.trim().is_empty() || p.description.trim().is_empty() {
            err("needs a name and a description".into());
        }
        let n = p.stage.len() as u32;
        // Scenarios change the length of a term; those too short for a
        // project never offer it.
        if c.scenario.is_none() && (n * 12 <= term || n * 12 >= term * g.terms) {
            err(format!(
                "has {n} stages, one a year; it must take longer than a term and leave a year to spare"
            ));
        }
        for a in &p.advice {
            if !c.world.advisors.iter().any(|m| m.id == a.advisor) {
                err(format!("advice from unknown minister '{}'", a.advisor));
            }
            if a.text.trim().is_empty() {
                err(format!("the advice of '{}' needs a text", a.advisor));
            }
        }
        for (stance, says) in [(Stance::For, "for"), (Stance::Against, "against")] {
            if !p.advice.iter().any(|a| a.stance == stance) {
                err(format!("needs a minister {says} it"));
            }
        }
        // Whoever it is for, somebody has to lose by it.
        let all = p.in_all();
        let voters = c.world.factions.iter().filter(|f| f.weight > 0.0);
        if !voters
            .clone()
            .any(|f| all.get(&f.id).is_some_and(|d| *d < 0))
        {
            err("no voters lose by it in all".into());
        }
        if !voters
            .clone()
            .any(|f| all.get(&f.id).is_some_and(|d| *d > 0))
        {
            err("no voters gain by it in all".into());
        }
        let mut names = BTreeSet::new();
        for (i, s) in p.stage.iter().enumerate() {
            if !names.insert(s.name.trim()) || s.name.trim().is_empty() {
                err(format!("stage {} needs a name of its own", i + 1));
            }
        }
        if p.cost.is_empty() || p.cost.values().any(|d| *d >= 0) {
            err("cost must be there, and only take".into());
        }
        if p.protect_cost > c.world.capital.max {
            err(format!(
                "protect_cost is {}; you can never hold more capital than {}",
                p.protect_cost, c.world.capital.max
            ));
        }
        if p.stage
            .last()
            .is_none_or(|s| s.effects.values().all(|d| *d <= 0))
        {
            err("the last stage must give something".into());
        }
        let setbacks = [
            ("paused", &p.paused),
            ("starved", &p.starved),
            ("cancelled", &p.cancelled),
        ];
        for (name, s) in setbacks {
            if s.effects.values().all(|d| *d >= 0) {
                err(format!("{name} must cost something"));
            }
        }
        let stages = p.stage.iter().enumerate();
        let stages = stages.map(|(i, s)| (format!("stage {}", i + 1), &s.text, &s.effects, &s.why));
        let setbacks = setbacks.map(|(name, s)| (name.to_string(), &s.text, &s.effects, &s.why));
        for (at, text, effects, why) in
            stages
                .chain(setbacks)
                .chain([("cost".to_string(), &p.description, &p.cost, &p.why)])
        {
            if text.trim().is_empty() {
                err(format!("{at} needs a text"));
            }
            for (meter, d) in effects {
                if c.meter(meter).is_none() {
                    err(format!("{at} moves unknown meter '{meter}'"));
                }
                if !(1..=20).contains(&d.unsigned_abs()) {
                    err(format!(
                        "{at} moves '{meter}' by {d}; it must be 1 to 20 either way"
                    ));
                }
                if why.get(meter).is_none_or(|w| w.trim().is_empty()) {
                    err(format!("{at}: effect on '{meter}' has no why"));
                }
            }
            for meter in why.keys().filter(|m| !effects.contains_key(*m)) {
                err(format!("{at}: why for '{meter}', which it doesn't move"));
            }
        }
        let told: BTreeSet<&str> = Voice::ALL
            .iter()
            .map(|v| p.unfinished.text(*v).trim())
            .collect();
        if told.len() < Voice::ALL.len() || told.contains("") {
            err("unfinished needs a different text for each history book".into());
        }
        for t in told {
            let rest = ["{country}", "{quarters}", "{lean}", "{finisher}"]
                .iter()
                .fold(c.leader_text(t, false), |s, tag| s.replace(tag, ""));
            if rest.contains(['{', '}']) {
                err(format!("unknown placeholder in '{t}'"));
            }
            if !t.contains("{finisher}") {
                err("each unfinished text must say who finished it ({finisher})".into());
            }
        }
    }
    out
}
