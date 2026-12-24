//! The handover file (#446): the outgoing Cabinet Secretary's notes on the
//! ministers you start with, one line each. A first hypothesis to test, not
//! a fact: the notes are right about `accuracy` of the time and otherwise
//! point the wrong way.
//!
//! A pure function of the seed and the content, drawn from its own [`Rng`],
//! so asking for it never moves the game's random stream. Nothing here
//! changes a meter, a rule or a bot.

use crate::content::Agenda;
use crate::game::{Game, draw_agendas};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The words a note may fill in.
pub const PLACEHOLDERS: [&str; 2] = ["{name}", "{department}"];

/// `[dossier]` in `world.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DossierConfig {
    /// The chance that a note is right.
    #[serde(default = "default_accuracy")]
    pub accuracy: f64,
    /// Honesty below this is [`Band::Low`]...
    #[serde(default = "default_low_below")]
    pub low_below: i32,
    /// ...and from this up [`Band::High`]; between them, middling.
    #[serde(default = "default_high_from")]
    pub high_from: i32,
    /// What the Cabinet Secretary says before the notes.
    pub intro: String,
    /// Who signs the file.
    pub signed: String,
    /// Notes by how honest the minister really is.
    pub honesty: BTreeMap<Band, Lines>,
    /// Notes by the minister's real hidden agenda.
    pub agenda: BTreeMap<Agenda, Lines>,
}

fn default_accuracy() -> f64 {
    0.75
}
fn default_low_below() -> i32 {
    60
}
fn default_high_from() -> i32 {
    75
}

/// How straight a minister reports, in three bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    Low,
    Middling,
    High,
}

impl Band {
    pub const ALL: [Band; 3] = [Band::Low, Band::Middling, Band::High];

    /// One word pair for the end-of-game reveal.
    pub fn label(self) -> &'static str {
        match self {
            Band::Low => "Unreliable figures",
            Band::Middling => "Figures lightly shaded",
            Band::High => "Honest figures",
        }
    }
}

/// The notes for one band or agenda.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lines {
    /// Notes that describe such a minister fairly.
    pub right: Vec<String>,
    /// Notes that point the wrong way about them. Each is also a `right`
    /// note for somebody else, so its wording never gives it away.
    pub wrong: Vec<String>,
}

/// The Cabinet Secretary's note on one starting minister.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DossierNote {
    /// The seat the minister held at the start.
    pub advisor: String,
    pub name: String,
    pub department: String,
    pub text: String,
    /// The note is about their agenda rather than their honesty.
    pub about_agenda: bool,
    /// Whether the note is right. Never show this, or the fields below,
    /// before the game is over.
    pub right: bool,
    pub honesty: i32,
    pub band: Band,
    pub agenda: Agenda,
}

impl DossierConfig {
    pub fn band(&self, honesty: i32) -> Band {
        if honesty < self.low_below {
            Band::Low
        } else if honesty < self.high_from {
            Band::Middling
        } else {
            Band::High
        }
    }
}

/// The department in a few words: "Minister of Agriculture and the Regions"
/// becomes "Agriculture", "Foreign Minister" "Foreign Affairs".
pub fn department(role: &str) -> String {
    let short = role
        .strip_prefix("Minister of the ")
        .or_else(|| role.strip_prefix("Minister of "))
        .unwrap_or(role);
    let short = short.split(" and ").next().unwrap_or(short);
    match short.strip_suffix(" Minister") {
        Some(dept) => format!("{dept} Affairs"),
        None => short.to_string(),
    }
}

impl Game {
    /// The handover file: one note per starting minister, in seat order.
    /// Empty without a `[dossier]` in the content.
    pub fn dossier(&self) -> Vec<DossierNote> {
        let world = &self.content.world;
        let Some(cfg) = &world.dossier else {
            return Vec::new();
        };
        let agendas = draw_agendas(&self.content, self.state.seed);
        let mut rng = Rng::new(self.state.seed ^ 0xD055_1E4A_0000_0446);
        let mut used: Vec<&str> = Vec::new();
        let mut out = Vec::new();
        for a in &world.advisors {
            let agenda = agendas.get(&a.id).copied().unwrap_or(Agenda::Loyalist);
            let band = cfg.band(a.honesty);
            let about_agenda = rng.below(2) == 1;
            let right = rng.unit() < cfg.accuracy;
            let lines = if about_agenda {
                cfg.agenda.get(&agenda)
            } else {
                cfg.honesty.get(&band)
            };
            let pool: &[String] = lines.map_or(&[], |l| if right { &l.right } else { &l.wrong });
            // Not the same sentence about two ministers while others are left.
            let fresh: Vec<&str> = pool
                .iter()
                .map(String::as_str)
                .filter(|l| !used.contains(l))
                .collect();
            let from: Vec<&str> = if fresh.is_empty() {
                pool.iter().map(String::as_str).collect()
            } else {
                fresh
            };
            let pick = rng.below(from.len() as u64) as usize;
            let Some(line) = from.get(pick).copied() else {
                continue;
            };
            used.push(line);
            let department = department(&a.role);
            out.push(DossierNote {
                advisor: a.id.clone(),
                name: a.name.clone(),
                text: line
                    .replace("{name}", &a.name)
                    .replace("{department}", &department),
                department,
                about_agenda,
                right,
                honesty: a.honesty,
                band,
                agenda,
            });
        }
        out
    }

    /// The seat the minister `note` is about holds now; `None` once they
    /// have left the cabinet.
    pub fn dossier_seat(&self, note: &DossierNote) -> Option<&str> {
        let seats = self.content.world.advisors.iter().map(|a| a.id.as_str());
        seats.into_iter().find(|s| {
            self.in_cabinet(s) && self.successor(s).is_none() && self.person(s).0 == note.advisor
        })
    }

    /// The note on whoever holds `advisor`'s seat now. It follows a starting
    /// minister to a new department; nobody appointed later has one.
    pub fn dossier_note(&self, advisor: &str) -> Option<DossierNote> {
        if !self.in_cabinet(advisor) || self.successor(advisor).is_some() {
            return None;
        }
        let (home, _) = self.person(advisor);
        self.dossier().into_iter().find(|n| n.advisor == home)
    }
}
