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
//! Every inherited career also has the flag [`COUNTRY`], for text about the
//! last leader in general. [`Content::with_last_leader`] writes their name
//! and party into that text ([`LAST_WORDS`]).
//!
//! Scenarios never start from an inheritance ([`Game::inheriting`] refuses),
//! and neither do shared seeds or the daily challenge, which have to be the
//! same game for everyone.

use crate::content::{Content, MeterDef};
use crate::game::{Ending, Game};
use crate::leader::{Leader, reword};
use crate::own_memoir::Shelved;
use crate::unlocks::Unlocks;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What the flag of an inherited decision starts with.
pub const PREFIX: &str = "inherited_";

/// Set in every inherited career, whatever decisions came with it.
pub const COUNTRY: &str = "inherited_country";

/// Placeholders for the last leader, in text only an inherited career shows:
/// "President Hale" (or "the last President"), the same to open a sentence,
/// and their party's name.
pub const LAST_WORDS: [&str; 3] = ["{last_leader}", "{Last_leader}", "{last_party}"];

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
    /// What the Cabinet Secretary says over the handover file, by how the
    /// last career ended (see [`crate::dossier`]).
    pub handover: Handover,
    /// The decisions that can outlast a career, in the order they are told.
    #[serde(default)]
    pub carry: Vec<CarryDef>,
}

/// Opens the handover file of an inherited career, instead of the
/// `[dossier]`'s own `intro`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Handover {
    /// The last leader served to the end.
    pub served: String,
    /// The voters turned them out.
    pub voted_out: String,
    /// Their government fell.
    pub fell: String,
    /// Under it, when they wrote their memoirs: names the book (`{title}`)
    /// and quotes a review of it (`{line}`).
    #[serde(default)]
    pub memoirs: String,
}

impl Handover {
    fn after(&self, ending: &Ending) -> &str {
        match ending {
            Ending::Retired { .. } | Ending::Scenario { .. } => &self.served,
            Ending::LostElection { .. } | Ending::Opposition { .. } => &self.voted_out,
            Ending::Collapse { .. } | Ending::CabinetCollapse { .. } => &self.fell,
        }
    }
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
    /// The book the last leader wrote about it (see [`crate::own_memoir`]).
    /// Left out of replays with the leader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memoir: Option<Shelved>,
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
            memoir: None,
        })
    }

    /// This inheritance without the player's own words in it, for replays.
    pub(crate) fn anonymous(&self) -> Self {
        Self {
            leader: None,
            memoir: None,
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

impl Content {
    /// This content with `last`, the leader before this one, written into
    /// its dilemmas, papers, street voices and handover file. `None` = nobody
    /// in particular. Call it after [`Content::with_leader`]. The version
    /// stays the same, because nothing a rule reads has changed.
    pub fn with_last_leader(&self, last: Option<&Leader>) -> Content {
        let mut out = self.clone();
        let title = &self.world.game.leader_title;
        // Two Presidents Hale would read as one: the older goes by title.
        let now = self.leader.as_ref().and_then(Leader::surname);
        let (name, opening) = match last.and_then(Leader::surname) {
            Some(s) if Some(s) != now => (format!("{title} {s}"), format!("{title} {s}")),
            _ => (format!("the last {title}"), format!("The last {title}")),
        };
        let party = last.map(|l| l.party.as_str()).filter(|p| !p.is_empty());
        let party = party.unwrap_or("last governing party");
        let change = |s: &str| {
            LAST_WORDS
                .iter()
                .zip([name.as_str(), &opening, party])
                .fold(s.to_string(), |s, (tag, word)| s.replace(tag, word))
        };
        out.reword_stories(&change);
        if let Some(voices) = reword(&out.voices, &change) {
            out.voices = voices;
        }
        if let Some(cfg) = out.world.inheritance.as_ref()
            && let Some(cfg) = reword(cfg, &change)
        {
            out.world.inheritance = Some(cfg);
        }
        out.names_last_leader = true;
        out
    }

    /// `content` ready for a career that starts from, or goes on with,
    /// `inheritance`: with the last leader written in, unless they are.
    pub(crate) fn for_inheritance(
        content: Arc<Content>,
        inheritance: Option<&Inheritance>,
    ) -> Arc<Content> {
        match inheritance {
            Some(i) if !content.names_last_leader => {
                Arc::new(content.with_last_leader(i.leader.as_ref()))
            }
            _ => content,
        }
    }
}

impl Game {
    /// What the Cabinet Secretary says over the handover file: about the
    /// last leader in an inherited career, else the `[dossier]`'s `intro`.
    pub fn handover_intro(&self) -> &str {
        let world = &self.content.world;
        match (&self.state.inheritance, &world.inheritance) {
            (Some(i), Some(cfg)) => cfg.handover.after(&i.ending),
            _ => world.dossier.as_ref().map_or("", |d| &d.intro),
        }
    }

    /// What the handover file says of the last leader's memoirs, if they
    /// wrote any.
    pub fn handover_memoirs(&self) -> Option<String> {
        let book = self.state.inheritance.as_ref()?.memoir.as_ref()?;
        let text = &self.content.world.inheritance.as_ref()?.handover.memoirs;
        let said = text
            .replace("{title}", &book.title)
            .replace("{line}", &book.line);
        (!said.is_empty()).then_some(said)
    }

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
/// The handover file has room for this much over the notes.
const MAX_HANDOVER_CHARS: usize = 240;

/// Text naming the last leader that a normal game could show, and tags that
/// only look like one of [`LAST_WORDS`].
fn check_words(c: &Content, err: &mut impl FnMut(String)) {
    let mut look = |loc: String, text: String, gated: bool| {
        let rest = LAST_WORDS
            .iter()
            .fold(text.clone(), |s, tag| s.replace(tag, ""));
        if rest.contains("{last") || rest.contains("{Last") {
            err(format!("{loc}: unknown placeholder for the last leader"));
        }
        if !gated && rest != text {
            err(format!(
                "{loc}: names the last leader, so it has to require an {PREFIX} flag"
            ));
        }
    };
    let json = |v: serde_json::Result<String>| v.unwrap_or_default();
    for d in &c.dilemmas {
        let all = d.requires.needs_inheritance();
        let mut plain = d.clone();
        let (mine, rest) = std::mem::take(&mut plain.callbacks)
            .into_iter()
            .partition(|cb| cb.requires.needs_inheritance());
        plain.callbacks = rest;
        let mut gated: Vec<_> = mine;
        for o in &mut plain.options {
            let (mine, rest) = std::mem::take(&mut o.callbacks)
                .into_iter()
                .partition(|cb| cb.requires.needs_inheritance());
            o.callbacks = rest;
            gated.extend::<Vec<_>>(mine);
        }
        let loc = format!("dilemma '{}'", d.id);
        look(loc.clone(), json(serde_json::to_string(&plain)), all);
        look(loc, json(serde_json::to_string(&gated)), true);
    }
    let papers = [
        ("template", &c.press.template),
        ("opening", &c.press.opening),
    ];
    for (kind, list) in papers {
        for (i, t) in list.iter().enumerate() {
            let gated = t.requires.needs_inheritance();
            look(format!("press {kind} {}", i + 1), t.text.clone(), gated);
        }
    }
    for (i, l) in c.voices.line.iter().enumerate() {
        let gated = l.requires.needs_inheritance();
        look(format!("voices line {}", i + 1), l.text.clone(), gated);
    }
}

/// The validator's checks. `settable` holds every flag something can set,
/// the inherited ones left out.
pub(crate) fn check(c: &Content, settable: &BTreeSet<String>, err: &mut impl FnMut(String)) {
    for f in settable.iter().filter(|f| f.starts_with(PREFIX)) {
        err(format!(
            "flag '{f}': only an inheritance sets flags starting with {PREFIX}"
        ));
    }
    check_words(c, err);
    let Some(cfg) = &c.world.inheritance else {
        return;
    };
    for (key, text) in [
        ("served", &cfg.handover.served),
        ("voted_out", &cfg.handover.voted_out),
        ("fell", &cfg.handover.fell),
    ] {
        let chars = text.chars().count();
        if text.trim().is_empty() || chars > MAX_HANDOVER_CHARS {
            err(format!(
                "handover {key} needs 1 to {MAX_HANDOVER_CHARS} characters, not {chars}"
            ));
        }
    }
    let memoirs = &cfg.handover.memoirs;
    let chars = memoirs.chars().count();
    let missing = !memoirs.contains("{title}") || !memoirs.contains("{line}");
    if !memoirs.is_empty() && (missing || chars > MAX_TEXT_CHARS) {
        err(format!(
            "handover memoirs needs {{title}}, {{line}} and at most {MAX_TEXT_CHARS} characters, not {chars}"
        ));
    }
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
