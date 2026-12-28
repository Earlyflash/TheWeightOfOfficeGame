//! Subjects a player would rather not meet (#625): the death of a child,
//! terror attacks and so on. `[[subjects]]` in `world.toml` names them, and
//! `subjects` on a dilemma or a crisis says what it deals with. A game
//! started with some of them skipped never puts one of those papers on the
//! desk: not drawn, not as a followup, not as a stage of a crisis.
//!
//! Like a background, the choice is made on the content a game starts from
//! (see [`Content::skipping`]) and kept in the game's state. Nothing here
//! rolls, so a game that skips nothing is the game it always was.

use crate::content::{Content, Dilemma};
use crate::crisis::{CrisisDef, Stage};
use crate::game::Game;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The most there can be: the options screen shows them on one page.
pub const MAX_SUBJECTS: usize = 6;
/// A name has one line on that page, and its text the panel beside it.
const MAX_NAME_CHARS: usize = 36;
const MAX_ABOUT_CHARS: usize = 160;

/// `[[subjects]]`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectDef {
    pub id: String,
    /// In plain words, for the player choosing what to skip.
    pub name: String,
    /// What kinds of papers it covers.
    pub about: String,
}

impl Content {
    /// This content for games that leave out the papers about `subjects`.
    /// Ids it doesn't know are ignored. The version stays the same: saves
    /// and replays keep the choice beside it.
    pub fn skipping(&self, subjects: &BTreeSet<String>) -> Content {
        let known = self.world.subjects.iter().map(|s| &s.id);
        let mut out = self.clone();
        out.skipped = known.filter(|id| subjects.contains(*id)).cloned().collect();
        out
    }
}

impl Game {
    /// Whether this game leaves some subjects out, so its seed deals other
    /// papers than it would for everyone else.
    pub fn skips_subjects(&self) -> bool {
        !self.state.skipped.is_empty()
    }

    /// Whether `d` is about something this game leaves out.
    pub(crate) fn skips(&self, d: &Dilemma) -> bool {
        skips(&self.state.skipped, &d.subjects)
    }

    /// The stages of `def` in this game: all of them, less those whose
    /// paper it leaves out.
    pub fn crisis_stages<'a>(&self, def: &'a CrisisDef) -> Vec<&'a Stage> {
        let skips = |s: &&Stage| {
            self.content
                .dilemma(&s.dilemma)
                .is_some_and(|d| self.skips(d))
        };
        def.stage.iter().filter(|s| !skips(s)).collect()
    }
}

/// Whether something about `subjects` is left out when `skipped` are.
pub(crate) fn skips(skipped: &BTreeSet<String>, subjects: &[String]) -> bool {
    subjects.iter().any(|s| skipped.contains(s))
}

/// The subjects no dilemma or crisis is about.
pub(crate) fn unused(c: &Content) -> Vec<&str> {
    let used: BTreeSet<&str> = (c.dilemmas.iter().map(|d| &d.subjects))
        .chain(c.crises().iter().map(|x| &x.subjects))
        .flatten()
        .map(String::as_str)
        .collect();
    let ids = c.world.subjects.iter().map(|s| s.id.as_str());
    ids.filter(|id| !used.contains(id)).collect()
}

/// Everything wrong with the subjects, as (where, what).
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let mut errors = Vec::new();
    let defs = &c.world.subjects;
    if defs.len() > MAX_SUBJECTS {
        let n = defs.len();
        let msg = format!("{n} subjects; the options screen has room for {MAX_SUBJECTS}");
        errors.push(("world.subjects".into(), msg));
    }
    let mut known = BTreeSet::new();
    for s in defs {
        let loc = format!("subject '{}'", s.id);
        if !crate::validate::is_ident(&s.id) || !known.insert(s.id.as_str()) {
            errors.push((loc.clone(), "ids must be unique snake_case".into()));
        }
        for (what, text, max) in [
            ("name", &s.name, MAX_NAME_CHARS),
            ("about", &s.about, MAX_ABOUT_CHARS),
        ] {
            let n = text.trim().chars().count();
            if n == 0 || n > max {
                let msg = format!("{what} must have 1 to {max} characters, not {n}");
                errors.push((loc.clone(), msg));
            }
        }
    }
    let tagged = (c.dilemmas.iter())
        .map(|d| (format!("dilemma '{}'", d.id), &d.subjects))
        .chain((c.crises().iter()).map(|x| (format!("crisis '{}'", x.id), &x.subjects)));
    for (loc, subjects) in tagged {
        for s in subjects.iter().filter(|s| !known.contains(s.as_str())) {
            errors.push((loc.clone(), format!("unknown subject '{s}'")));
        }
    }
    errors
}
