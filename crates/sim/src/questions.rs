//! Question time (#208): every few turns, before the evening's paper, the
//! leader of the opposition asks you three questions in the chamber and you
//! pick a tone for each: deflect, attack or concede. What a tone does
//! depends on whether the question was fair, which is judged on the true
//! figures; the minister whose brief it is tells you beforehand what they
//! make of it, judged on the figures they report to you.
//!
//! Content is `content/question_time.toml` (`[question_time]` of the world);
//! the whole mechanic is off unless its `enabled = true`. Questions are
//! drawn by an [`Rng`] of their own, seeded from the game seed, the turn and
//! the question's number, so they never move the game's random stream.
//! Answering takes no turn and is up to the front-end: a game that ignores
//! the chamber plays on as if nobody had asked.

use crate::content::{Content, Effects, PartyDef, Reasons, Requirements, Temperament};
use crate::game::{Consequence, Game, LogEntry};
use crate::replay::Action;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// `content/question_time.toml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct QuestionTime {
    pub enabled: bool,
    /// No question time before this turn (0 = the first).
    pub first_turn: u32,
    /// Turns from one question time to the next, at least: it waits for an
    /// evening with one ordinary paper.
    pub every: u32,
    /// Questions each time.
    pub questions: u32,
    /// Turns before the same question may be asked again.
    pub again_after: u32,
    pub title: String,
    /// What to tell the player. `{rival}` is the biggest opposition party.
    pub intro: String,
    /// Told after the truth when the minister's note was wrong. `{minister}`
    /// is their name.
    pub misled: String,
    pub deflect: ToneDef,
    pub attack: ToneDef,
    pub concede: ToneDef,
    /// temperament -> how such a minister warns you a question is fair, and
    /// how they tell you it isn't.
    pub warns: BTreeMap<String, String>,
    pub scoffs: BTreeMap<String, String>,
    /// What the papers make of it once the last question is answered.
    pub sketch: Sketches,
    pub question: Vec<QuestionDef>,
}

impl QuestionTime {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn tone(&self, tone: Tone) -> &ToneDef {
        match tone {
            Tone::Deflect => &self.deflect,
            Tone::Attack => &self.attack,
            Tone::Concede => &self.concede,
        }
    }
}

/// How you answer a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Deflect,
    Attack,
    Concede,
}

impl Tone {
    pub const ALL: [Tone; 3] = [Tone::Deflect, Tone::Attack, Tone::Concede];

    pub fn as_str(self) -> &'static str {
        match self {
            Tone::Deflect => "deflect",
            Tone::Attack => "attack",
            Tone::Concede => "concede",
        }
    }
}

/// `[deflect]`, `[attack]` and `[concede]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ToneDef {
    pub name: String,
    /// What it risks, in one line.
    pub hint: String,
    /// How it lands when the question was fair, and when it wasn't.
    pub fair: Landing,
    pub unfair: Landing,
    /// How it lands instead once you have answered this way already the same
    /// evening.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub again: Option<Landing>,
}

/// What an answer does.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Landing {
    /// How the chamber takes it.
    pub text: String,
    pub effects: Effects,
    /// The reason for each of `effects`.
    pub why: Reasons,
    /// Confidence in you gained or lost by the minister whose brief it is...
    pub minister: i32,
    /// ...by every other minister...
    pub cabinet: i32,
    /// ...and why. `{minister}` is that minister's name.
    pub cabinet_why: String,
}

/// One `[[question]]`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionDef {
    pub id: String,
    /// Two or three words, as a heading.
    pub topic: String,
    /// The minister whose brief it is (advisor id).
    pub minister: String,
    /// When it may be asked.
    #[serde(default)]
    pub requires: Requirements,
    /// How likely it is to be drawn: more for what the player did.
    #[serde(default = "one")]
    pub weight: u32,
    pub text: String,
    /// When it is a fair question. Nothing here = always.
    #[serde(default)]
    pub fair: Requirements,
    /// The truth of it, told once you have answered: when it was fair, and
    /// when it wasn't.
    pub truth: String,
    #[serde(default)]
    pub untruth: String,
    /// What you say, by tone.
    pub deflect: String,
    pub attack: String,
    pub concede: String,
    /// Set when you concede it, for later papers and questions to read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concede_flag: Option<String>,
}

fn one() -> u32 {
    1
}

impl QuestionDef {
    pub fn answer(&self, tone: Tone) -> &str {
        match tone {
            Tone::Deflect => &self.deflect,
            Tone::Attack => &self.attack,
            Tone::Concede => &self.concede,
        }
    }

    /// Whether there is a version of the world in which it isn't fair.
    fn can_be_unfair(&self) -> bool {
        self.fair != Requirements::default()
    }
}

/// `[sketch]`: the papers' line on the whole session, by what stood out.
/// `{topic}` is the topic it stood out on.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sketches {
    /// You attacked a fair question.
    pub misfired: String,
    /// You conceded something that wasn't true.
    pub gave_away: String,
    /// You deflected more than once.
    pub dodged: String,
    /// You conceded a fair question.
    pub candid: String,
    /// None of these: you got through it.
    pub steady: String,
}

/// A question you answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub turn: u32,
    pub question: String,
    pub tone: Tone,
    pub fair: bool,
}

/// The question put to you now.
#[derive(Debug, Clone)]
pub struct Question<'a> {
    pub def: &'a QuestionDef,
    /// 1 for the evening's first, of `of`.
    pub number: u32,
    pub of: u32,
    /// What the minister whose brief it is makes of it (empty with nobody in
    /// that seat).
    pub note: &'a str,
}

/// How an answer landed.
#[derive(Debug, Clone)]
pub struct Answered {
    pub asked: Asked,
    pub text: String,
    /// The truth of the question, and that the minister had told you
    /// otherwise if they had (else empty).
    pub truth: String,
    pub misled: String,
    /// The meters it moved, and why.
    pub consequences: Vec<Consequence>,
    /// The minister whose brief it is, and by how much their confidence
    /// moved; then the rest of the cabinet's.
    pub minister: i32,
    pub cabinet: i32,
    pub cabinet_why: String,
}

/// Why a question can't be answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestionError {
    /// Nobody is asking anything now.
    NoQuestion,
}

impl std::fmt::Display for QuestionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QuestionError::NoQuestion => write!(f, "nobody has asked a question"),
        }
    }
}

impl std::error::Error for QuestionError {}

impl Content {
    /// This content with question time switched on or off, whatever
    /// `question_time.toml` says. It gets its own [`Content::version`], so
    /// saves and replays never cross the switch.
    pub fn with_question_time(mut self, enabled: bool) -> Content {
        self.world.question_time.enabled = enabled;
        self.refresh_version();
        self
    }

    pub fn question(&self, id: &str) -> Option<&QuestionDef> {
        self.world
            .question_time
            .question
            .iter()
            .find(|q| q.id == id)
    }
}

impl Game {
    /// The questions answered this turn, in order.
    pub fn asked_today(&self) -> &[Asked] {
        let all = &self.state.asked;
        let from = all.partition_point(|a| a.turn < self.state.turn);
        &all[from..]
    }

    /// The question waiting for your answer, if the chamber is sitting.
    pub fn question(&self) -> Option<Question<'_>> {
        let cfg = &self.content.world.question_time;
        let done = self.asked_today().len() as u32;
        if done == 0 && !self.chamber_sits() || done >= cfg.questions || !self.at_the_desk() {
            return None;
        }
        let def = self.draw_question(done)?;
        // As their own figures have it, which may not be so.
        let fair = self.meets_as(&def.fair, |m| self.reported(m));
        let lines = if fair { &cfg.warns } else { &cfg.scoffs };
        let note = if self.in_cabinet(&def.minister) {
            lines
                .get(self.temperament(&def.minister).as_str())
                .map_or("", |l| l.trim())
        } else {
            ""
        };
        Some(Question {
            def,
            number: done + 1,
            of: cfg.questions,
            note,
        })
    }

    /// Answer the question put to you. Takes no turn.
    pub fn answer(&mut self, tone: Tone) -> Result<Answered, QuestionError> {
        let q = self.question().ok_or(QuestionError::NoQuestion)?;
        let def = q.def.clone();
        let content = Arc::clone(&self.content);
        let rules = content.world.question_time.tone(tone);
        let fair = self.meets(&def.fair);
        let told = self.meets_as(&def.fair, |m| self.reported(m));
        let misled = if self.in_cabinet(&def.minister) && told != fair {
            content.world.question_time.misled.as_str()
        } else {
            ""
        };
        let truth = if fair { &def.truth } else { &def.untruth };
        let truth = truth.trim().to_string();
        let repeated = self.asked_today().iter().any(|a| a.tone == tone);
        let landing = match &rules.again {
            Some(again) if repeated => again,
            _ if fair => &rules.fair,
            _ => &rules.unfair,
        };
        let changes = self.apply(&landing.effects);
        let mut moved = (0_i32, 0_i32);
        for a in &content.world.advisors {
            if a.id == def.minister {
                moved.0 = self.nudge(&a.id, landing.minister);
            } else {
                let by = self.nudge(&a.id, landing.cabinet);
                if by.abs() > moved.1.abs() {
                    moved.1 = by;
                }
            }
        }
        if tone == Tone::Concede {
            self.state.flags.extend(def.concede_flag.clone());
        }
        let asked = Asked {
            turn: self.state.turn,
            question: def.id.clone(),
            tone,
            fair,
        };
        self.state.asked.push(asked.clone());
        self.state.actions.push(Action::Answer {
            question: def.id,
            tone,
        });
        let consequences = (changes.iter())
            .map(|(meter, delta)| Consequence {
                meter: meter.clone(),
                delta: *delta,
                why: landing.why.get(meter).cloned().unwrap_or_default(),
            })
            .collect();
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!("Question time, {}: {}", def.topic, landing.text.trim()),
            changes,
            origin: None,
            proven_right: Vec::new(),
        });
        let who = self.minister_name(&def.minister);
        Ok(Answered {
            asked,
            text: landing.text.trim().to_string(),
            truth,
            misled: misled.trim().replace("{minister}", who),
            consequences,
            minister: moved.0,
            cabinet: moved.1,
            cabinet_why: landing.cabinet_why.trim().replace("{minister}", who),
        })
    }

    /// What the papers make of today's answers, once every question has been
    /// answered.
    pub fn sketch(&self) -> Option<String> {
        let today = self.asked_today();
        if today.is_empty() || self.question().is_some() {
            return None;
        }
        let s = &self.content.world.question_time.sketch;
        let last = |tone: Tone, fair: Option<bool>| {
            (today.iter().rev()).find(|a| a.tone == tone && fair.is_none_or(|f| f == a.fair))
        };
        let dodges = today.iter().filter(|a| a.tone == Tone::Deflect).count();
        let stood_out = [
            (last(Tone::Attack, Some(true)), &s.misfired),
            (last(Tone::Concede, Some(false)), &s.gave_away),
            (last(Tone::Deflect, None).filter(|_| dodges > 1), &s.dodged),
            (last(Tone::Concede, Some(true)), &s.candid),
            (today.last(), &s.steady),
        ];
        let (about, line) = stood_out
            .into_iter()
            .find_map(|(a, line)| a.map(|a| (a, line)))?;
        let topic = self.content.question(&about.question)?.topic.as_str();
        Some(line.trim().replace("{topic}", topic))
    }

    /// The biggest party facing you across the chamber: not one you govern
    /// with.
    pub fn chief_rival(&self) -> Option<&PartyDef> {
        let count = self.projected_election(0.0);
        let mut best: Option<(&PartyDef, u32)> = None;
        for p in &self.content.world.election.parties {
            let partner = self.state.flags.contains(&format!("partner_{}", p.id));
            let seats = count.parties.iter().find(|r| r.id == p.id)?.seats;
            if !partner && best.is_none_or(|(_, most)| seats > most) {
                best = Some((p, seats));
            }
        }
        best.map(|(p, _)| p)
    }

    /// There is a paper on the desk and you run the country.
    pub(crate) fn at_the_desk(&self) -> bool {
        !self.is_over()
            && !self.state.forming
            && !self.state.opposition
            && self.state.current.is_some()
    }

    /// Whether there is one ordinary paper on the desk and nothing else:
    /// never breaking news, a crisis, an election card or a new year's
    /// budget.
    pub(crate) fn quiet_evening(&self) -> bool {
        let new_year = (self.state.history.last())
            .is_none_or(|h| self.month_at(h.turn) / 12 < self.calendar_year());
        self.at_the_desk()
            && self.state.evening.is_empty()
            && !self.crisis_turn()
            && !new_year
            && !self.campaign_quarter()
            && !self.speech_quarter()
            && self.urgent().is_none()
    }

    /// Whether question time opens this turn. Only on a quiet evening, and
    /// never on the inquiry's (see [`crate::inquiry`]). `first_turn` keeps it
    /// off the turn the great projects are first laid out.
    fn chamber_sits(&self) -> bool {
        let cfg = &self.content.world.question_time;
        let turn = self.state.turn;
        let last = self.state.asked.last().map(|a| a.turn);
        cfg.enabled
            && turn >= cfg.first_turn
            && last.is_none_or(|l| turn - l >= cfg.every)
            && (self.state.inquiry.as_ref()).is_none_or(|i| i.turn != turn)
            && self.quiet_evening()
            && self.may_ask().len() >= cfg.questions as usize
    }

    /// Every question that could be asked now, by place in the content.
    fn may_ask(&self) -> Vec<usize> {
        let cfg = &self.content.world.question_time;
        let turn = self.state.turn;
        let rested = |id: &str| {
            let last = self.state.asked.iter().rev().find(|a| a.question == id);
            last.is_none_or(|a| turn - a.turn >= cfg.again_after.max(1))
        };
        (cfg.question.iter().enumerate())
            .filter(|(_, q)| rested(&q.id) && self.meets(&q.requires))
            .map(|(i, _)| i)
            .collect()
    }

    /// The evening's question number `n` (from 0): another minister's brief
    /// each time, while there is one.
    fn draw_question(&self, n: u32) -> Option<&QuestionDef> {
        let all = &self.content.world.question_time.question;
        let mut pool = self.may_ask();
        let used: BTreeSet<&str> = (self.asked_today().iter())
            .filter_map(|a| self.content.question(&a.question))
            .map(|q| q.minister.as_str())
            .collect();
        let fresh = |i: &usize| !used.contains(all[*i].minister.as_str());
        if pool.iter().any(fresh) {
            pool.retain(fresh);
        }
        let total: u64 = pool.iter().map(|i| u64::from(all[*i].weight)).sum();
        let mut rng = Rng::new(
            self.state.seed
                ^ u64::from(self.state.turn + 1).wrapping_mul(0x9FB2_1C65_1E98_DF25)
                ^ u64::from(n + 1).wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
        );
        let mut roll = rng.below(total);
        for i in pool {
            let w = u64::from(all[i].weight);
            if roll < w {
                return Some(&all[i]);
            }
            roll -= w;
        }
        None
    }

    /// Move a sitting minister's confidence by `by`, never so far that they
    /// would resign over it. Returns the change.
    fn nudge(&mut self, advisor: &str, by: i32) -> i32 {
        let floor = self.content.world.cabinet.resign_below + 1;
        if !self.in_cabinet(advisor) {
            return 0;
        }
        let Some(c) = self.state.confidence.get_mut(advisor) else {
            return 0;
        };
        let old = *c;
        *c = (old + by).clamp(floor.min(old), 100);
        *c - old
    }
}

/// Every flag conceding a question can set.
pub(crate) fn flags(c: &Content) -> impl Iterator<Item = &String> {
    (c.world.question_time.question.iter()).filter_map(|q| q.concede_flag.as_ref())
}

/// Longest a question, an answer or the truth of it may be, in characters,
/// so the card fits in large text.
const LONGEST: usize = 210;

/// Everything wrong with `question_time.toml`, as (where, what), except its
/// requirements, which the validator checks with everybody else's. Checked
/// even while it is switched off, so it doesn't rot.
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let cfg = &c.world.question_time;
    let mut out = Vec::new();
    if cfg.is_empty() {
        return out;
    }
    let mut err = |at: &str, m: String| out.push((format!("question time{at}"), m));
    if cfg.questions == 0 || cfg.every == 0 {
        err("", "`questions` and `every` must be at least 1".into());
    }
    if [&cfg.title, &cfg.intro, &cfg.misled]
        .iter()
        .any(|t| t.trim().is_empty())
    {
        err("", "needs a title, an intro and a `misled` line".into());
    }
    let s = &cfg.sketch;
    let sketches = [&s.misfired, &s.gave_away, &s.dodged, &s.candid, &s.steady];
    if sketches.iter().any(|t| t.trim().is_empty()) {
        err(", sketch", "every line needs text".into());
    }
    for tone in Tone::ALL {
        let at = format!(", {}", tone.as_str());
        let t = cfg.tone(tone);
        if t.name.trim().is_empty() || t.hint.trim().is_empty() {
            err(&at, "needs a name and a hint".into());
        }
        for l in [Some(&t.fair), Some(&t.unfair), t.again.as_ref()]
            .into_iter()
            .flatten()
        {
            if l.text.trim().is_empty() {
                err(&at, "every landing needs a text".into());
            }
            for (meter, d) in &l.effects {
                if !(c.world.stats.iter().chain(&c.world.factions)).any(|m| &m.id == meter) {
                    err(&at, format!("moves unknown meter '{meter}'"));
                }
                if !(1..=5).contains(&d.unsigned_abs()) {
                    err(&at, format!("moves '{meter}' by {d}; it must be 1 to 5"));
                }
                if l.why.get(meter).is_none_or(|w| w.trim().is_empty()) {
                    err(&at, format!("the change to '{meter}' has no why"));
                }
            }
            for meter in l.why.keys().filter(|m| !l.effects.contains_key(*m)) {
                err(&at, format!("why for '{meter}', which it doesn't move"));
            }
            if (l.minister, l.cabinet) != (0, 0) && l.cabinet_why.trim().is_empty() {
                err(
                    &at,
                    "moves the cabinet's confidence without a cabinet_why".into(),
                );
            }
        }
    }
    let known: BTreeSet<&str> = Temperament::ALL.iter().map(|t| t.as_str()).collect();
    for (name, lines) in [("warns", &cfg.warns), ("scoffs", &cfg.scoffs)] {
        for t in crate::evenings::temperaments(c) {
            if (lines.get(t.as_str())).is_none_or(|l| l.trim().is_empty()) {
                err(
                    &format!(", {name}"),
                    format!("no line for '{}'", t.as_str()),
                );
            }
        }
        for k in lines.keys().filter(|k| !known.contains(k.as_str())) {
            err(&format!(", {name}"), format!("unknown temperament '{k}'"));
        }
    }
    let mut ids = BTreeSet::new();
    for q in &cfg.question {
        let at = format!(" '{}'", q.id);
        if q.id.trim().is_empty() || !ids.insert(q.id.as_str()) {
            err(&at, "question ids must be unique and not empty".into());
        }
        if c.advisor(&q.minister).is_none() {
            err(&at, format!("unknown minister '{}'", q.minister));
        }
        if q.weight == 0 {
            err(&at, "weight must be at least 1".into());
        }
        if q.can_be_unfair() == q.untruth.trim().is_empty() {
            err(
                &at,
                "needs an `untruth` exactly when `fair` can fail to hold".into(),
            );
        }
        let texts = [
            ("topic", &q.topic),
            ("text", &q.text),
            ("truth", &q.truth),
            ("deflect", &q.deflect),
            ("attack", &q.attack),
            ("concede", &q.concede),
        ];
        for (name, t) in texts {
            if t.trim().is_empty() {
                err(&at, format!("needs a {name}"));
            }
        }
        for (name, t) in texts.into_iter().chain([("untruth", &q.untruth)]) {
            let n = t.trim().chars().count();
            if n > LONGEST {
                err(&at, format!("{name} is {n} characters, over {LONGEST}"));
            }
        }
    }
    let open = cfg.question.iter();
    let always = open.filter(|q| q.requires == Requirements::default());
    if cfg.enabled && always.count() < 2 * cfg.questions as usize {
        err(
            "",
            "needs at least two evenings' questions that can always be asked".into(),
        );
    }
    out
}
