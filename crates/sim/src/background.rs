//! "Who you were before" (#575): what the player did before politics.
//!
//! A [`Background`] is picked with the leader, but unlike the rest of the
//! leader it changes how a game plays:
//!
//! - it sets the flag `was_<id>`, which content reads like any other;
//! - some meters and ministers start a little warmer and others as much
//!   cooler, so none is the easy pick;
//! - an option can be open only to some backgrounds
//!   ([`Choice::open_to`]) or closed to some ([`Choice::closed_to`]), each
//!   with the reason the player is shown.
//!
//! No background is a normal game, exactly as before they existed. Shared
//! seeds and the daily challenge always play that one, so that everyone
//! gets the same game. The pick is kept in saves and in replays.

use crate::content::{Choice, Content, Effects};
use crate::game::{Game, LogEntry};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What the flag of a background starts with.
pub const PREFIX: &str = "was_";

/// What the ids of the history books' fragments on private aims start with.
pub const AIM_PREFIX: &str = "aim_";

/// The flag a game with background `id` starts with.
pub fn flag(id: &str) -> String {
    format!("{PREFIX}{id}")
}

/// `[[background]]` in `leader.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Background {
    pub id: String,
    /// "Union organiser".
    pub name: String,
    /// What it means, in a sentence or two to the player. Shown in the
    /// picker, and opens the chronicle.
    pub story: String,
    /// What they privately hope to manage, as an instruction to the player.
    /// Shown after the story; the history books judge it (`aim_*` fragments
    /// in `history.toml`).
    pub aim: String,
    /// meter id -> how far from its usual start it begins. Adds up to 0.
    pub start: Effects,
    /// advisor id -> the same for their confidence in you. Adds up to 0.
    pub confidence: Effects,
}

impl Background {
    /// The aim, as the picker and the chronicle put it.
    pub fn private_aim(&self) -> String {
        format!("Your private aim: {}", self.aim.trim())
    }
}

/// The names of what starts warmer and cooler with a background.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leanings<'a> {
    pub warmer: Vec<&'a str>,
    pub cooler: Vec<&'a str>,
}

impl Content {
    pub fn background_def(&self, id: &str) -> Option<&Background> {
        self.leader_choices.background.iter().find(|b| b.id == id)
    }

    /// The background of the leader games on this content start with.
    pub fn active_background(&self) -> Option<&Background> {
        self.background
            .as_deref()
            .and_then(|id| self.background_def(id))
    }

    /// This content for a leader who was `id` before politics. `None` if
    /// there is no such background. The version stays the same: saves and
    /// replays keep the background beside it.
    pub fn with_background(&self, id: &str) -> Option<Content> {
        self.background_def(id)?;
        let mut out = self.clone();
        out.background = Some(id.to_string());
        Some(out)
    }

    /// Who and what starts warmer or cooler with `b`: meters, then
    /// ministers, each in the content's own order.
    pub fn leanings(&self, b: &Background) -> Leanings<'_> {
        let meters = self
            .meters()
            .map(|m| (m.name.as_str(), b.start.get(&m.id).copied()));
        let ministers = (self.world.advisors.iter())
            .map(|a| (a.name.as_str(), b.confidence.get(&a.id).copied()));
        let mut out = Leanings::default();
        for (name, by) in meters.chain(ministers) {
            match by.unwrap_or(0).signum() {
                1 => out.warmer.push(name),
                -1 => out.cooler.push(name),
                _ => {}
            }
        }
        out
    }
}

/// Start `values`, `confidence` and `flags` where `b` puts them, and return
/// the chronicle's line about it.
pub(crate) fn begin(
    b: &Background,
    content: &Content,
    values: &mut BTreeMap<String, i32>,
    confidence: &mut BTreeMap<String, i32>,
    flags: &mut BTreeSet<String>,
) -> LogEntry {
    let mut changes = Effects::new();
    for (id, by) in &b.start {
        if let (Some(v), Some(m)) = (values.get_mut(id), content.meter(id)) {
            let new = (*v + by).clamp(m.min, m.max);
            changes.insert(id.clone(), new - *v);
            *v = new;
        }
    }
    changes.retain(|_, by| *by != 0);
    for (id, by) in &b.confidence {
        if let Some(v) = confidence.get_mut(id) {
            *v = (*v + by).clamp(0, 100);
        }
    }
    flags.insert(flag(&b.id));
    LogEntry {
        turn: 0,
        text: format!("{} {}", b.story.trim(), b.private_aim()),
        changes,
        origin: None,
        proven_right: Vec::new(),
    }
}

impl Choice {
    /// Whether a leader with `background` could ever take this option.
    pub(crate) fn allows(&self, background: Option<&str>) -> bool {
        let named =
            |map: &BTreeMap<String, String>| background.is_some_and(|b| map.contains_key(b));
        (self.open_to.is_empty() || named(&self.open_to)) && !named(&self.closed_to)
    }
}

impl Game {
    /// Whether your background leaves `choice` open to you.
    pub(crate) fn background_allows(&self, choice: &Choice) -> bool {
        choice.allows(self.state.background.as_deref())
    }

    /// Why only someone with your background is offered `choice`. `None`
    /// for an option everyone gets.
    pub fn open_because<'a>(&self, choice: &'a Choice) -> Option<&'a str> {
        let reason = choice.open_to.get(self.state.background.as_deref()?)?;
        Some(reason.trim())
    }

    /// The options of the current dilemma that would be yours to take but
    /// for your background, each with the reason. One meant for other
    /// backgrounds isn't among them: you never hear of it.
    pub fn closed_options(&self) -> Vec<(&Choice, &str)> {
        let (Some(d), Some(b)) = (self.current_dilemma(), self.state.background.as_deref()) else {
            return Vec::new();
        };
        d.options
            .iter()
            .filter(|c| self.meets(&c.requires))
            .filter_map(|c| Some((c, c.closed_to.get(b)?.trim())))
            .collect()
    }
}

/// The furthest a background may move a meter's start, and a minister's.
const MAX_START: i32 = 8;
const MAX_CONFIDENCE: i32 = 12;
const MAX_NAME_CHARS: usize = 20;
const MAX_STORY_CHARS: usize = 150;
const MAX_AIM_CHARS: usize = 110;
/// A reason has one line on the option's slip.
const MAX_REASON_CHARS: usize = 90;

/// The validator's checks on the backgrounds themselves. `settable` holds
/// every flag something else can set.
pub(crate) fn check(
    c: &Content,
    settable: &BTreeSet<String>,
    err: &mut impl FnMut(String, String),
) {
    for f in settable.iter().filter(|f| f.starts_with(PREFIX)) {
        err(
            format!("flag '{f}'"),
            format!("only a background sets flags starting with {PREFIX}"),
        );
    }
    let inherited = c.world.inheritance.as_ref().map_or(0, |i| i.most);
    let mut seen = BTreeSet::new();
    for b in &c.leader_choices.background {
        let mut err = |m: String| err(format!("background '{}'", b.id), m);
        if !crate::validate::is_ident(&b.id) || !seen.insert(&b.id) {
            err("ids must be unique snake_case".into());
        }
        for (what, text, max) in [
            ("name", &b.name, MAX_NAME_CHARS),
            ("story", &b.story, MAX_STORY_CHARS),
            ("aim", &b.aim, MAX_AIM_CHARS),
        ] {
            let n = text.trim().chars().count();
            if n == 0 || n > max {
                err(format!("needs a {what} of 1 to {max} characters, not {n}"));
            }
        }
        for (what, map, most) in [
            ("start", &b.start, MAX_START),
            ("confidence", &b.confidence, MAX_CONFIDENCE),
        ] {
            let sum: i32 = map.values().sum();
            if map.is_empty() || sum != 0 {
                err(format!(
                    "{what} must add up to 0, not {sum}, and not be empty"
                ));
            }
            for (id, by) in map {
                if *by == 0 || by.abs() > most {
                    err(format!("{what} {id} = {by} must be 1 to {most} either way"));
                }
            }
        }
        for id in b.confidence.keys().filter(|id| c.advisor(id).is_none()) {
            err(format!("unknown advisor '{id}'"));
        }
        for (id, by) in &b.start {
            let Some(m) = c.meters().find(|m| m.id == *id) else {
                err(format!("unknown meter '{id}'"));
                continue;
            };
            // Neither the worst inherited country nor a scenario may start
            // one bad decision from its end because of who you were.
            let scenarios = c.scenarios.iter().filter_map(|s| s.start.get(id));
            let lowest = scenarios.copied().chain([m.start - inherited]).min();
            let margin = c.danger_margin(m).unwrap_or(0);
            if let (Some(fail), Some(low)) = (m.fail_below, lowest)
                && *by < 0
                && low + by <= fail + margin
            {
                err(format!("{id} could start in danger of its fail line"));
            }
        }
    }
}

/// The validator's checks on what options do with backgrounds.
pub(crate) fn check_options(
    c: &Content,
    d: &crate::content::Dilemma,
    loc: &str,
    err: &mut impl FnMut(String, String),
) {
    for (i, o) in d.options.iter().enumerate() {
        let mut err = |m: String| err(format!("{loc} option {}", i + 1), m);
        if !o.open_to.is_empty() && !o.closed_to.is_empty() {
            err("use open_to or closed_to, not both".into());
        }
        for (id, reason) in o.open_to.iter().chain(&o.closed_to) {
            if c.background_def(id).is_none() {
                err(format!("unknown background '{id}'"));
            }
            let n = reason.trim().chars().count();
            if n == 0 || n > MAX_REASON_CHARS {
                err(format!(
                    "the reason for '{id}' must be 1 to {MAX_REASON_CHARS} characters, not {n}"
                ));
            }
        }
    }
    if (d.options.iter()).all(|o| o.open_to.is_empty() && o.closed_to.is_empty()) {
        return;
    }
    // Whoever you were, a dilemma has to stay a choice.
    let everyone = c
        .leader_choices
        .background
        .iter()
        .map(|b| Some(b.id.as_str()));
    for who in everyone.chain([None]) {
        let open = |o: &&Choice| o.requires.is_empty() && o.allows(who);
        if d.options.iter().filter(open).count() < 2 {
            err(
                loc.to_string(),
                format!(
                    "leaves fewer than 2 options without requirements to {}",
                    who.unwrap_or("a leader without a background")
                ),
            );
        }
    }
}
