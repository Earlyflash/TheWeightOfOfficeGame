//! "The Calder you left" (#572): starting a new career in the country a
//! finished one left behind, a few years later.
//!
//! An [`Inheritance`] is what a finished game hands on: where its meters
//! ended, which of its decisions still stand, who led it and how it ended.
//! The last leader is history, never an opponent.
//!
//! - Each meter starts part of the way (`keep`) from its normal start to
//!   where it was left, and never more than `most` from normal, so no
//!   inherited country is lost, or won, before it starts.
//! - A decision that still stands sets `inherited_<flag>`, not the flag
//!   itself: nothing that speaks of what *you* did can mistake it for
//!   yours, and nothing about it turns up in a normal game. Flags the
//!   content doesn't list are dropped, so no arc starts half-finished.
//!
//! Scenarios never start from an inheritance ([`Game::inheriting`] refuses),
//! and neither do shared seeds or the daily challenge, which have to be the
//! same game for everyone.

use crate::content::{Content, MeterDef};
use crate::game::{Ending, Game};
use crate::leader::Leader;
use crate::unlocks::Unlocks;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What the flag of an inherited decision starts with.
pub const PREFIX: &str = "inherited_";

/// The flag a new game starts with when it inherits `flag`.
pub fn inherited(flag: &str) -> String {
    format!("{PREFIX}{flag}")
}

/// `[inheritance]` in `world.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InheritanceConfig {
    /// Years between the two careers.
    pub years: u32,
    /// How much of the way from a meter's normal start to where it was left
    /// a new career starts, in percent.
    pub keep: i32,
    /// The furthest from its normal start any meter can begin.
    pub most: i32,
    /// Opens the chronicle. `{years}` is the number above.
    pub intro: String,
    /// The decisions that can outlast a career, in the order they are told.
    #[serde(default)]
    pub carry: Vec<CarryDef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CarryKind {
    /// Still in force, or still standing.
    Law,
    /// Something the last government started and never finished.
    Unfinished,
}

/// A decision that outlasts the career it was taken in.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CarryDef {
    /// The flag the decision set.
    pub flag: String,
    pub kind: CarryKind,
    /// How things stand years later, for the next leader.
    pub text: String,
    /// Flags that mean it was undone or settled after all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unless: Vec<String>,
}

/// What a finished career leaves to the next one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inheritance {
    /// Who led it, and their party. `None` = nobody in particular; always
    /// left out of replays (see [`crate::leader`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader: Option<Leader>,
    /// How it ended.
    pub ending: Ending,
    /// Every meter as it was left.
    pub values: BTreeMap<String, i32>,
    /// The decisions that still stand, by the flag they set.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub carried: BTreeSet<String>,
}

impl InheritanceConfig {
    /// Where a meter left at `left` starts the next career.
    pub fn start(&self, meter: &MeterDef, left: i32) -> i32 {
        let gap = left.clamp(meter.min, meter.max) - meter.start;
        let kept = (gap * self.keep / 100).clamp(-self.most, self.most);
        (meter.start + kept).clamp(meter.min, meter.max)
    }
}

impl Inheritance {
    /// What `game` leaves behind. `None` while it is still being played.
    /// Any finished career counts, a scenario's included.
    pub fn of(game: &Game) -> Option<Self> {
        let ending = game.state.ending.clone()?;
        let set = |f: &str| game.state.flags.contains(f);
        // What this career itself inherited, and never undid, goes on too.
        let stands = |c: &&CarryDef| {
            (set(&c.flag) || set(&inherited(&c.flag))) && !c.unless.iter().any(|f| set(f))
        };
        Some(Self {
            leader: game.state.leader.clone(),
            ending,
            values: game.meter_values(),
            carried: game
                .content
                .world
                .inheritance
                .iter()
                .flat_map(|cfg| &cfg.carry)
                .filter(stands)
                .map(|c| c.flag.clone())
                .collect(),
        })
    }

    /// This inheritance without the player's own words in it, for replays.
    pub(crate) fn anonymous(&self) -> Self {
        Self {
            leader: None,
            ..self.clone()
        }
    }

    /// The meters a new career starts with. One this career didn't know
    /// (it was played in an older version) starts as normal.
    pub(crate) fn start_values(
        &self,
        cfg: &InheritanceConfig,
        content: &Content,
    ) -> BTreeMap<String, i32> {
        content
            .meters()
            .map(|m| {
                let left = self.values.get(&m.id).copied().unwrap_or(m.start);
                (m.id.clone(), cfg.start(m, left))
            })
            .collect()
    }

    /// The carried decisions the content still knows, in its order.
    pub fn standing<'a>(
        &'a self,
        cfg: &'a InheritanceConfig,
    ) -> impl Iterator<Item = &'a CarryDef> + 'a {
        cfg.carry.iter().filter(|c| self.carried.contains(&c.flag))
    }
}

impl Game {
    /// A new career in the country `inheritance` left behind. `None` when
    /// `content` has a scenario applied or no `[inheritance]`.
    pub fn inheriting(
        content: Arc<Content>,
        seed: u64,
        unlocks: Option<Unlocks>,
        inheritance: Inheritance,
    ) -> Option<Self> {
        if content.scenario.is_some() || content.world.inheritance.is_none() {
            return None;
        }
        Some(Self::start(content, seed, unlocks, Some(inheritance)))
    }

    /// The decisions of the last government that still stood when this
    /// career began. Empty in a normal game.
    pub fn inherited_decisions(&self) -> Vec<&CarryDef> {
        match (&self.state.inheritance, &self.content.world.inheritance) {
            (Some(i), Some(cfg)) => i.standing(cfg).collect(),
            _ => Vec::new(),
        }
    }
}

const MAX_TEXT_CHARS: usize = 120;

/// The validator's checks. `settable` holds every flag something can set,
/// the inherited ones left out.
pub(crate) fn check(c: &Content, settable: &BTreeSet<String>, err: &mut impl FnMut(String)) {
    for f in settable.iter().filter(|f| f.starts_with(PREFIX)) {
        err(format!(
            "flag '{f}': only an inheritance sets flags starting with {PREFIX}"
        ));
    }
    let Some(cfg) = &c.world.inheritance else {
        return;
    };
    if cfg.years == 0 {
        err("years must be at least 1".into());
    }
    if !(0..=100).contains(&cfg.keep) {
        err(format!("keep {} must be 0 to 100", cfg.keep));
    }
    if cfg.most < 0 {
        err(format!("most {} can't be negative", cfg.most));
    }
    if cfg.intro.trim().is_empty() {
        err("needs an intro".into());
    }
    for m in c.meters() {
        // One bad decision must not be able to end an inherited career.
        let margin = c.danger_margin(m).unwrap_or(0);
        let low = m
            .fail_below
            .is_some_and(|f| m.start - cfg.most <= f + margin);
        let high = m
            .fail_above
            .is_some_and(|f| m.start + cfg.most >= f - margin);
        if low || high {
            err(format!(
                "most {} lets {} start in danger of its fail line",
                cfg.most, m.id
            ));
        }
    }
    let mut seen = BTreeSet::new();
    for d in &cfg.carry {
        if !seen.insert(&d.flag) {
            err(format!("carries '{}' twice", d.flag));
        }
        for f in std::iter::once(&d.flag).chain(&d.unless) {
            if !settable.contains(f) {
                err(format!("carry '{}': nothing sets flag '{f}'", d.flag));
            }
        }
        if d.unless.contains(&d.flag) {
            err(format!("carry '{}' can never carry over", d.flag));
        }
        let chars = d.text.chars().count();
        if d.text.trim().is_empty() || chars > MAX_TEXT_CHARS {
            err(format!(
                "carry '{}' needs a text of 1 to {MAX_TEXT_CHARS} characters, not {chars}",
                d.flag
            ));
        }
    }
}
