//! Secret briefings (#632): on some dilemmas you can't say *why* you decided
//! what you did. The country sees the decision and takes it at face value,
//! because defending yourself would burn whoever told you.
//!
//! `[dilemma.classified]` marks such a dilemma. Every option either `tells`
//! the country (nothing is held back and nothing is left to come out, but
//! the source is lost: flag [`SOURCE_BURNED`], unless `burns_source = false`
//! because the secret was the government's own) or says how the country takes
//! it `unexplained`, at once, and how it looks if the reason `comes_out`.
//!
//! Whether and when it comes out is settled as you decide, from an [`Rng`]
//! of its own seeded by the game's seed and the dilemma, so nothing here
//! moves the game's random stream. While the reason is a secret the flag
//! `secret_<dilemma id>` is set, for question time and the history books to
//! read; it goes when the reason is out. A later option can give the reason
//! itself by clearing that flag.

use crate::briefing::fnv;
use crate::content::{Choice, Content, Dilemma, Effects, Reasons};
use crate::game::{Game, LogEntry, Origin};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Set when you explain a secret briefing to the country.
pub const SOURCE_BURNED: &str = "source_burned";
/// The flag `secret_<dilemma id>` is set while its reason is a secret.
pub const SECRET_PREFIX: &str = "secret_";
/// Longest `reason` and `public` may be: they share the paper with the
/// briefing (characters).
pub const MAX_LINE_CHARS: usize = 110;
/// Longest `revealed`, `unexplained.text` and `comes_out.text` may be.
pub const MAX_TEXT_CHARS: usize = 170;

/// `[dilemma.classified]`: a briefing whose reason you can't give.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Classified {
    /// Why it can't be told, in one line.
    pub reason: String,
    /// What the country sees instead.
    pub public: String,
    /// Words that would give the reason away, in lower case. Nothing the
    /// public reads before it is out may contain one (part of a word counts).
    pub hush: Vec<String>,
    pub comes_out: ComesOut,
    /// The news line that tells the country the reason, before the option's
    /// own `comes_out` text.
    pub revealed: String,
    /// Whether telling the country gives somebody away, which sets
    /// [`SOURCE_BURNED`]. `false` when the secret is the government's own.
    #[serde(default = "yes")]
    pub burns_source: bool,
}

fn yes() -> bool {
    true
}

/// Whether and when the reason becomes public.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComesOut {
    /// Turns after the decision.
    pub in_turns: u32,
    /// Probability (0-1) that it ever does.
    pub chance: f32,
}

/// `[dilemma.options.unexplained]`: how the country takes the decision with
/// no reason given.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Unexplained {
    pub text: String,
    pub effects: Effects,
    pub why: Reasons,
}

/// `[dilemma.options.comes_out]`: how the decision looks once the reason is
/// known.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Hindsight {
    pub text: String,
    pub effects: Effects,
}

/// A decision whose reason you kept to yourself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The option taken (index into the dilemma's options).
    pub option: usize,
    /// The turn the reason comes out, if it ever does. Never show it.
    pub due: Option<u32>,
    /// It has come out.
    pub out: bool,
    pub origin: Origin,
}

/// The flag set while the reason behind `dilemma` is a secret.
pub fn secret_flag(dilemma: &str) -> String {
    format!("{SECRET_PREFIX}{dilemma}")
}

impl Choice {
    /// Everything this option does the moment it is taken: its own effects,
    /// and how the country takes it when you can't say why.
    pub fn at_once(&self) -> Effects {
        let mut fx = self.effects.clone();
        for (k, v) in self.unexplained.iter().flat_map(|u| &u.effects) {
            *fx.entry(k.clone()).or_default() += v;
        }
        fx
    }

    /// The reasons for [`Choice::at_once`].
    pub(crate) fn reasons(&self) -> Reasons {
        let mut why = self.why.clone();
        why.extend(self.unexplained.iter().flat_map(|u| u.why.clone()));
        why
    }
}

impl Dilemma {
    /// Whether taking `choice` on this dilemma keeps its reason from the
    /// country.
    pub fn keeps_secret(&self, choice: &Choice) -> bool {
        self.classified.is_some() && !choice.tells
    }

    /// Whether taking `choice` tells the country and gives away whoever told
    /// you: it sets [`SOURCE_BURNED`].
    pub fn burns_source(&self, choice: &Choice) -> bool {
        choice.tells && self.classified.as_ref().is_none_or(|s| s.burns_source)
    }
}

impl Game {
    /// The option taken in `o`, if the public doesn't know the whole of it:
    /// it is a `secret` option, or the reason for it hasn't come out.
    pub fn kept_from_public(&self, o: &Origin) -> Option<&Choice> {
        let d = self.content.dilemma(&o.dilemma)?;
        let c = d.options.iter().find(|c| c.label == o.choice)?;
        let kept = |k: &Kept| k.origin.dilemma == o.dilemma && k.origin.turn == o.turn && !k.out;
        (c.secret || self.state.kept.iter().any(kept)).then_some(c)
    }

    /// What `c` on the pending secret briefing leads to if the reason comes
    /// out, and the chance that it does.
    pub(crate) fn hindsight<'a>(&self, c: &'a Choice) -> Option<(&'a Hindsight, f32)> {
        let classified = self.current_dilemma()?.classified.as_ref()?;
        Some((c.comes_out.as_ref()?, classified.comes_out.chance))
    }

    /// You decided `d`: if its reason stays with you, settle whether and
    /// when it comes out. Returns how the country takes it.
    pub(crate) fn keep_secret(
        &mut self,
        d: &Dilemma,
        option: usize,
        origin: &Origin,
    ) -> Option<String> {
        let classified = d.classified.as_ref()?;
        let choice = &d.options[option];
        if choice.tells {
            if classified.burns_source {
                self.state.flags.insert(SOURCE_BURNED.into());
            }
            return None;
        }
        let before = (self.state.kept.iter())
            .filter(|k| k.origin.dilemma == d.id)
            .count() as u64;
        let mut rng = Rng::new(
            self.state.seed ^ fnv(&d.id) ^ (before + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93),
        );
        let out = (rng.unit() as f32) < classified.comes_out.chance;
        self.state.kept.push(Kept {
            option,
            due: out.then(|| origin.turn + classified.comes_out.in_turns.max(1)),
            out: false,
            origin: origin.clone(),
        });
        self.state.flags.insert(secret_flag(&d.id));
        let text = choice.unexplained.as_ref()?.text.trim();
        Some(self.name_ministers(text))
    }

    /// An option that clears a secret briefing's flag tells the country the
    /// reason itself, so nothing is left to come out later.
    pub(crate) fn tell_secrets(&mut self, cleared: &[String]) {
        for k in &mut self.state.kept {
            if cleared.contains(&secret_flag(&k.origin.dilemma)) {
                k.out = true;
            }
        }
    }

    /// Every reason due out by `turn` comes out.
    pub(crate) fn reasons_come_out(&mut self, turn: u32) -> Vec<LogEntry> {
        let content = Arc::clone(&self.content);
        let mut news = Vec::new();
        for n in 0..self.state.kept.len() {
            let k = &mut self.state.kept[n];
            if k.out || k.due.is_none_or(|due| due > turn) {
                continue;
            }
            k.out = true;
            let k = k.clone();
            let id = &k.origin.dilemma;
            let still = |x: &Kept| x.origin.dilemma == *id && !x.out;
            if !self.state.kept.iter().any(still) {
                self.state.flags.remove(&secret_flag(id));
            }
            let Some(d) = content.dilemma(id) else {
                continue;
            };
            let how = d.options.get(k.option).and_then(|c| c.comes_out.as_ref());
            let (Some(classified), Some(how)) = (&d.classified, how) else {
                continue;
            };
            let changes = self.apply(&how.effects);
            let entry = LogEntry {
                turn,
                text: format!("{} {}", classified.revealed.trim(), how.text.trim()),
                changes,
                origin: Some(k.origin),
                proven_right: Vec::new(),
            };
            self.state.log.push(entry.clone());
            news.push(entry);
        }
        news
    }
}

/// The flags secret briefings set: for the validator.
pub(crate) fn flags(c: &Content) -> Vec<String> {
    let mut out: Vec<String> = (c.dilemmas.iter())
        .filter(|d| d.classified.is_some())
        .map(|d| secret_flag(&d.id))
        .collect();
    let burns = |d: &Dilemma| d.options.iter().any(|o| d.burns_source(o));
    if c.dilemmas.iter().any(burns) {
        out.push(SOURCE_BURNED.into());
    }
    out
}

/// Everything wrong with the secret briefings in `c`, as (where, what).
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for d in &c.dilemmas {
        let loc = format!("dilemma '{}' ({})", d.id, d.source.display());
        for (i, o) in d.options.iter().enumerate() {
            let mut err = |m: String| out.push((format!("{loc} option {}", i + 1), m));
            check_option(c, d, o, &mut err);
        }
        let mut err = |m: String| out.push((loc.clone(), m));
        if let Some(classified) = &d.classified {
            check_dilemma(c, d, classified, &mut err);
        }
    }
    out
}

fn length(name: &str, text: &str, most: usize, err: &mut dyn FnMut(String)) {
    let n = text.trim().chars().count();
    if n == 0 || n > most {
        err(format!("{name} is {n} characters; it must be 1 to {most}"));
    }
}

fn check_dilemma(c: &Content, d: &Dilemma, s: &Classified, err: &mut dyn FnMut(String)) {
    length("classified.reason", &s.reason, MAX_LINE_CHARS, err);
    length("classified.public", &s.public, MAX_LINE_CHARS, err);
    length("classified.revealed", &s.revealed, MAX_TEXT_CHARS, err);
    if !(1..=12).contains(&s.comes_out.in_turns) {
        err("classified.comes_out.in_turns must be 1 to 12".into());
    }
    if !(s.comes_out.chance > 0.0 && s.comes_out.chance <= 1.0) {
        err("classified.comes_out.chance must be in (0, 1]".into());
    }
    if d.campaign || d.speech || d.urgent.is_some() {
        err("a campaign, speech or urgent dilemma can't be a secret briefing".into());
    }
    if d.options.iter().all(|o| o.tells) {
        err("every option tells the country, so there is no secret".into());
    }
    if s.hush.is_empty() || s.hush.iter().any(|w| w.trim().is_empty()) {
        err("classified.hush must list the words that would give the reason away".into());
        return;
    }
    // What the public reads while the reason is a secret.
    let mut read: Vec<(String, &str)> = vec![
        ("classified.public".into(), &s.public),
        ("the title".into(), &d.title),
    ];
    for (i, o) in d.options.iter().enumerate().filter(|(_, o)| !o.tells) {
        let lines = [&o.headline, &o.headline_left, &o.headline_right];
        let at = format!("option {}", i + 1);
        read.extend((lines.into_iter().flatten()).map(|h| (format!("{at}'s headline"), &**h)));
        if let Some(u) = &o.unexplained {
            read.push((format!("{at}'s unexplained.text"), &u.text));
            read.extend(u.why.values().map(|w| (format!("{at}'s why"), &**w)));
        }
    }
    let told: BTreeSet<&str> = (d.options.iter())
        .filter(|o| o.tells)
        .map(|o| o.label.as_str())
        .collect();
    for l in c.voices.line.iter().filter(|l| {
        l.dilemma.as_deref() == Some(d.id.as_str())
            && !l.choice.as_deref().is_some_and(|x| told.contains(x))
    }) {
        read.push((format!("{}'s street voice", l.name), &l.text));
    }
    let flag = secret_flag(&d.id);
    for q in &c.world.question_time.question {
        if q.requires.flags.contains(&flag) {
            let lines = [
                &q.topic, &q.text, &q.truth, &q.untruth, &q.deflect, &q.attack, &q.concede,
            ];
            read.extend(lines.map(|t| (format!("question '{}'", q.id), &**t)));
        }
    }
    for (place, text) in read {
        let text = text.to_lowercase();
        for w in s.hush.iter().filter(|w| text.contains(&w.to_lowercase())) {
            err(format!("{place} gives the secret away: '{w}'"));
        }
    }
}

fn check_option(c: &Content, d: &Dilemma, o: &Choice, err: &mut dyn FnMut(String)) {
    if !d.keeps_secret(o) {
        if o.unexplained.is_some() || o.comes_out.is_some() {
            err("`unexplained` and `comes_out` are for an option that keeps a secret briefing's reason".into());
        }
        if o.tells && d.classified.is_none() {
            err("`tells` is for a dilemma with [dilemma.classified]".into());
        }
        if o.tells && o.secret {
            err("an option that `tells` the country can't be `secret`".into());
        }
        return;
    }
    if o.secret {
        err("`secret` is for ordinary dilemmas: here only the reason is hidden".into());
    }
    match &o.unexplained {
        None => err("a secret briefing's option needs `unexplained`, or `tells = true`".into()),
        Some(u) => {
            length("unexplained.text", &u.text, MAX_TEXT_CHARS, err);
            check_effects(c, "unexplained", &u.effects, err);
            for k in u.effects.keys() {
                if u.why.get(k).is_none_or(|w| w.trim().is_empty()) {
                    err(format!("unexplained effect on '{k}' has no `why`"));
                }
                if o.effects.contains_key(k) {
                    err(format!(
                        "'{k}' is in both `effects` and `unexplained`: the player sees one reason for each meter"
                    ));
                }
            }
            for k in u.why.keys().filter(|k| !u.effects.contains_key(*k)) {
                err(format!("unexplained `why` for '{k}' but no effect on it"));
            }
        }
    }
    match &o.comes_out {
        None => err("a secret briefing's option needs `comes_out`, or `tells = true`".into()),
        Some(h) => {
            length("comes_out.text", &h.text, MAX_TEXT_CHARS, err);
            check_effects(c, "comes_out", &h.effects, err);
        }
    }
}

fn check_effects(c: &Content, name: &str, fx: &Effects, err: &mut dyn FnMut(String)) {
    if fx.is_empty() {
        err(format!("{name} has no effects"));
    }
    for (k, v) in fx {
        if c.meter(k).is_none() {
            err(format!("{name} effect on unknown meter '{k}'"));
        }
        if *v == 0 || v.abs() > 10 {
            err(format!(
                "{name} effect on '{k}' must be within -10..=10, not 0"
            ));
        }
    }
}
