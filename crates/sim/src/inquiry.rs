//! Under oath (#726): once in a career, in the second term, an inquiry asks
//! you about one decision of your own: what you were told, when you knew,
//! and why you said or did otherwise. To each you give the truth, a
//! half-truth or "I don't recall", and two turns later it reports.
//!
//! What the inquiry holds is settled when it opens and never rolled again.
//! A note a minister signed, a secret that has come out and a minister of
//! the time who has left your cabinet each prove a half-truth wrong on two
//! of the questions (see [`Proof::covers`]); on the rest a chance decides,
//! drawn from an [`Rng`] of its own, so nothing here moves the game's random
//! stream. The player is never told what it holds: only what the Justice
//! Minister says they think it has, bent the way they bend any briefing.
//!
//! Content is `content/inquiry.toml` (`[inquiry]` of the world), and the
//! whole mechanic is off unless its `enabled = true`. Only the decisions
//! listed there can be asked about. Like question time it takes no turn and
//! is up to the front-end: an inquiry nobody answers never reports.

use crate::accounts::Conflict;
use crate::briefing::fnv;
use crate::content::{Content, Effects, Reasons, Slant};
use crate::game::{Consequence, Game, LogEntry, Origin};
use crate::replay::Action;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Every finding sets a flag that starts like this: `oath_candid`,
/// `oath_evasive` or `oath_misled`.
pub const FLAG_PREFIX: &str = "oath_";
/// The term it sits in, counted from 1.
const TERM: u32 = 2;
/// Longest any of its texts may be, in characters, so the hearing fits in
/// large text.
pub const MAX_TEXT_CHARS: usize = 210;

/// `content/inquiry.toml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Inquiry {
    pub enabled: bool,
    /// The first turn of the second term it may open on, counted from 1.
    pub from_turn: u32,
    /// Turns from the hearing to the report.
    pub report_in: u32,
    /// The chance (0 to 1) that it can prove a half-truth wrong on a
    /// question nothing you know of gives away.
    pub chance: f32,
    pub title: String,
    /// What the player is told. In every text here `{decision}` is the title
    /// of the paper it is about, and `{choice}` what you decided.
    pub intro: String,
    pub truth: ReplyDef,
    pub half_truth: ReplyDef,
    /// Its effects grow with use: once the first time, twice the second...
    pub dont_recall: ReplyDef,
    /// What a half-truth costs when it is proved wrong, by what proved it.
    /// `{witness}` is the minister who left, or who signed.
    pub proved: Proved,
    pub counsel: Counsel,
    pub findings: Findings,
    /// The decisions it can ask about.
    pub decision: Vec<DecisionDef>,
}

impl Inquiry {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn reply(&self, r: Reply) -> &ReplyDef {
        match r {
            Reply::Truth => &self.truth,
            Reply::HalfTruth => &self.half_truth,
            Reply::DontRecall => &self.dont_recall,
        }
    }

    pub fn finding(&self, f: Finding) -> &FindingDef {
        match f {
            Finding::Candid => &self.findings.candid,
            Finding::Evasive => &self.findings.evasive,
            Finding::Misled => &self.findings.misled,
        }
    }
}

/// What you are asked, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    /// What you were told.
    Told,
    /// When you knew.
    Knew,
    /// Why you said or did otherwise.
    Why,
}

impl Topic {
    pub const ALL: [Topic; 3] = [Topic::Told, Topic::Knew, Topic::Why];
}

/// How you answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Truth,
    HalfTruth,
    DontRecall,
}

impl Reply {
    pub const ALL: [Reply; 3] = [Reply::Truth, Reply::HalfTruth, Reply::DontRecall];

    pub fn as_str(self) -> &'static str {
        match self {
            Reply::Truth => "truth",
            Reply::HalfTruth => "half-truth",
            Reply::DontRecall => "don't recall",
        }
    }
}

/// `[truth]`, `[half_truth]` and `[dont_recall]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ReplyDef {
    pub name: String,
    /// What it risks, in one line.
    pub hint: String,
    /// What the chair makes of it.
    pub chair: String,
    /// What it does at once, and the reason for each.
    pub effects: Effects,
    pub why: Reasons,
}

/// What can prove a half-truth wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    /// A minister's account you had in writing, signed and dated.
    Note,
    /// The secret has come out.
    Out,
    /// A minister whose account you heard has since left your cabinet.
    Witness,
    /// Something nobody thought of: the chance.
    Record,
}

impl Proof {
    /// Whether it says anything about `topic`. A dated note shows what you
    /// were told and when; a secret that is out, when you knew and what you
    /// were hiding; and a minister who was there, what was said and why.
    pub fn covers(self, topic: Topic) -> bool {
        match self {
            Proof::Note => topic != Topic::Why,
            Proof::Out => topic != Topic::Told,
            Proof::Witness => topic != Topic::Knew,
            Proof::Record => true,
        }
    }
}

/// `[proved]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Proved {
    pub note: String,
    pub out: String,
    pub witness: String,
    pub record: String,
    pub effects: Effects,
    pub why: Reasons,
}

impl Proved {
    fn text(&self, p: Proof) -> &str {
        match p {
            Proof::Note => &self.note,
            Proof::Out => &self.out,
            Proof::Witness => &self.witness,
            Proof::Record => &self.record,
        }
    }
}

/// `[counsel]`: the minister who tells you what they think it has.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Counsel {
    /// Whose job it is (advisor id).
    pub minister: String,
    /// What they say when they think it has each of these, or nothing.
    pub note: String,
    pub out: String,
    pub witness: String,
    pub record: String,
    pub nothing: String,
}

impl Counsel {
    fn text(&self, thinks: Option<Proof>) -> &str {
        match thinks {
            Some(Proof::Note) => &self.note,
            Some(Proof::Out) => &self.out,
            Some(Proof::Witness) => &self.witness,
            Some(Proof::Record) => &self.record,
            None => &self.nothing,
        }
    }
}

/// What the report says of you.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    /// You told the truth, twice at least, and nothing else was proved wrong.
    Candid,
    /// You didn't, but nothing was proved wrong.
    Evasive,
    /// A half-truth was proved wrong.
    Misled,
}

impl Finding {
    pub const ALL: [Finding; 3] = [Finding::Candid, Finding::Evasive, Finding::Misled];

    /// The flag it sets.
    pub fn flag(self) -> &'static str {
        match self {
            Finding::Candid => "oath_candid",
            Finding::Evasive => "oath_evasive",
            Finding::Misled => "oath_misled",
        }
    }

    /// What it makes of `given`. A question you never answered counts as one
    /// you didn't recall.
    pub fn of(given: &[Given]) -> Finding {
        if given.iter().any(|g| g.proved.is_some()) {
            return Finding::Misled;
        }
        match given.iter().filter(|g| g.reply == Reply::Truth).count() {
            0 | 1 => Finding::Evasive,
            _ => Finding::Candid,
        }
    }
}

/// `[findings]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Findings {
    pub candid: FindingDef,
    pub evasive: FindingDef,
    pub misled: FindingDef,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct FindingDef {
    pub text: String,
    pub effects: Effects,
    pub why: Reasons,
}

/// What makes a decision worth asking about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Ministers disagreed, and you backed the account that proved wrong.
    Disputed,
    /// You kept its reason from the country.
    Secret,
    /// You had one of the accounts signed, and the truth is out.
    Signed,
}

/// One `[[decision]]` it can ask about.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionDef {
    pub dilemma: String,
    pub kind: Kind,
    /// It asks about the weightiest decision that qualifies; of two as
    /// weighty, the later.
    pub weight: u32,
    /// Only after one of these options, by label. Empty = any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    /// Only when the account you backed (`disputed`) or had signed
    /// (`signed`) was this seat's. None = either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minister: Option<String>,
    pub told: QuestionText,
    pub knew: QuestionText,
    pub why: QuestionText,
}

impl DecisionDef {
    pub fn question(&self, t: Topic) -> &QuestionText {
        match t {
            Topic::Told => &self.told,
            Topic::Knew => &self.knew,
            Topic::Why => &self.why,
        }
    }
}

/// A question and what you can say to it. `{minister}` is whose account it
/// was, in a `disputed` or `signed` decision.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionText {
    pub text: String,
    pub truth: String,
    pub half_truth: String,
    pub dont_recall: String,
}

impl QuestionText {
    fn reply(&self, r: Reply) -> &str {
        match r {
            Reply::Truth => &self.truth,
            Reply::HalfTruth => &self.half_truth,
            Reply::DontRecall => &self.dont_recall,
        }
    }
}

/// An answer you gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    pub topic: Topic,
    pub reply: Reply,
    /// A half-truth, proved wrong there and then by this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proved: Option<Proof>,
}

/// The inquiry of this career.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InquiryRun {
    /// The turn it sits.
    pub turn: u32,
    /// What it asks about (index into the content's `[[decision]]`s), and
    /// the decision itself.
    pub decision: usize,
    pub origin: Origin,
    /// The name of whoever gave the account it is about (else empty).
    pub minister: String,
    /// What would prove a half-truth wrong on each question, in
    /// [`Topic::ALL`] order. Never show it before a half-truth is.
    pub holds: [Option<Proof>; 3],
    /// Who proves it, for [`Proof::Note`] and [`Proof::Witness`].
    pub witness: BTreeMap<Proof, String>,
    /// What the minister of [`Counsel`] says they think it has: their name
    /// and the thing (`None` inside = nothing). `None` with that seat empty.
    pub counsel: Option<(String, Option<Proof>)>,
    pub given: Vec<Given>,
    /// The turn it reports, and what it found once it has.
    pub due: u32,
    pub finding: Option<Finding>,
}

/// The question put to you now.
#[derive(Debug, Clone)]
pub struct Hearing<'a> {
    pub topic: Topic,
    /// 1 for the first, of 3.
    pub number: u32,
    /// The decision it is about.
    pub origin: &'a Origin,
    /// What you are told as it opens.
    pub intro: String,
    pub text: String,
    /// What you can say, in [`Reply::ALL`] order.
    pub replies: [String; 3],
    /// The Justice Minister's name, and what they think the inquiry has.
    pub counsel: Option<(&'a str, String)>,
}

/// How an answer went.
#[derive(Debug, Clone)]
pub struct Testified {
    pub given: Given,
    /// What the chair makes of it, or what proves it wrong.
    pub chair: String,
    /// The meters it moved, and why.
    pub consequences: Vec<Consequence>,
    /// It told the country a secret you were still keeping.
    pub revealed: bool,
}

/// What proved a half-truth wrong, to put in front of the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub proof: Proof,
    /// Who signed the note or gave the statement, and their portrait
    /// (`None` for a secret that is out or a record nobody thought of).
    pub minister: Option<(String, String)>,
    /// The account in the note or the statement, or the line that told the
    /// country the secret. Empty for a record.
    pub text: String,
}

/// Why a question can't be answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InquiryError {
    /// No inquiry is waiting for an answer.
    NoQuestion,
}

impl std::fmt::Display for InquiryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InquiryError::NoQuestion => write!(f, "no inquiry is asking you anything"),
        }
    }
}

impl std::error::Error for InquiryError {}

impl Content {
    /// This content with the inquiry switched on or off, whatever
    /// `inquiry.toml` says. It gets its own [`Content::version`], so saves
    /// and replays never cross the switch.
    pub fn with_inquiry(mut self, enabled: bool) -> Content {
        self.world.inquiry.enabled = enabled;
        self.refresh_version();
        self
    }
}

/// A decision that qualifies.
struct Candidate {
    decision: usize,
    origin: Origin,
    minister: String,
}

impl Game {
    /// The question waiting for your answer, if the inquiry is sitting.
    pub fn hearing(&self) -> Option<Hearing<'_>> {
        let run = self.state.inquiry.as_ref()?;
        let topic = *Topic::ALL.get(run.given.len())?;
        if run.turn != self.state.turn || !self.at_the_desk() {
            return None;
        }
        let cfg = &self.content.world.inquiry;
        let q = cfg.decision.get(run.decision)?.question(topic);
        Some(Hearing {
            topic,
            number: run.given.len() as u32 + 1,
            origin: &run.origin,
            intro: run.fill(&cfg.intro),
            text: run.fill(&q.text),
            replies: Reply::ALL.map(|r| run.fill(q.reply(r))),
            counsel: (run.counsel.as_ref())
                .map(|(name, thinks)| (name.as_str(), run.fill(cfg.counsel.text(*thinks)))),
        })
    }

    /// Answer the question put to you under oath. Takes no turn.
    pub fn testify(&mut self, reply: Reply) -> Result<Testified, InquiryError> {
        let topic = self.hearing().ok_or(InquiryError::NoQuestion)?.topic;
        let mut run = self.state.inquiry.take().ok_or(InquiryError::NoQuestion)?;
        let content = Arc::clone(&self.content);
        let cfg = &content.world.inquiry;
        let proved = run.holds[topic as usize].filter(|_| reply == Reply::HalfTruth);
        let given = Given {
            topic,
            reply,
            proved,
        };
        run.given.push(given);
        let (chair, effects, why) = match proved {
            Some(p) => (cfg.proved.text(p), &cfg.proved.effects, &cfg.proved.why),
            None => {
                let def = cfg.reply(reply);
                (def.chair.as_str(), &def.effects, &def.why)
            }
        };
        let mut chair = run.fill(chair);
        if let Some(name) = proved.and_then(|p| run.witness.get(&p)) {
            chair = chair.replace("{witness}", name);
        }
        let times = match reply {
            Reply::DontRecall => run.given.iter().filter(|g| g.reply == reply).count() as i32,
            _ => 1,
        };
        let changes = self.land(effects, times);
        let revealed = reply == Reply::Truth && self.admit(&run.origin);
        self.state.actions.push(Action::Testify { topic, reply });
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!("{}: {chair}", cfg.title.trim()),
            changes: changes.clone(),
            origin: Some(run.origin.clone()),
            proven_right: Vec::new(),
        });
        self.state.inquiry = Some(run);
        let consequence = |(meter, delta): (String, i32)| Consequence {
            why: why.get(&meter).cloned().unwrap_or_default(),
            meter,
            delta,
        };
        Ok(Testified {
            given,
            chair,
            consequences: changes.into_iter().map(consequence).collect(),
            revealed,
        })
    }

    /// What you said, word for word, when you gave the answer `given`.
    pub fn testimony(&self, given: &Given) -> Option<String> {
        let run = self.state.inquiry.as_ref()?;
        let def = self.content.world.inquiry.decision.get(run.decision)?;
        Some(run.fill(def.question(given.topic).reply(given.reply)))
    }

    /// What proved `given` wrong, or `None` if nothing did.
    pub fn evidence_shown(&self, given: &Given) -> Option<Evidence> {
        let proof = given.proved?;
        let run = self.state.inquiry.as_ref()?;
        let d = self.content.dilemma(&run.origin.dilemma);
        let conflict = (self.state.conflicts.iter())
            .find(|c| c.origin.turn == run.origin.turn && c.origin.dilemma == run.origin.dilemma);
        let account = |i: usize| -> Option<String> {
            let b = d?.briefings.as_ref()?;
            Some(b.accounts.get(i)?.text.trim().to_string())
        };
        // Whose words they are, as the seats stood then.
        let (minister, text) = match proof {
            Proof::Note => {
                let note = conflict.and_then(|c| c.note.as_ref());
                let who = note.map(|n| (n.minister.clone(), n.holder.clone()));
                (who, note.and_then(|n| account(n.account)))
            }
            Proof::Witness => {
                let name = run.witness.get(&proof);
                let nth = conflict.zip(name).and_then(|(c, name)| {
                    let same = |key: &String| self.name_of(key).as_ref() == Some(name);
                    c.holders.iter().position(same).map(|i| (c, i))
                });
                let face = nth.map(|(c, i)| c.holders[i].clone());
                let who = name.map(|n| (n.clone(), face.unwrap_or_default()));
                (who, nth.and_then(|(_, i)| account(i)))
            }
            Proof::Out => {
                let line = d.and_then(|d| d.classified.as_ref());
                (None, line.map(|c| c.revealed.trim().to_string()))
            }
            Proof::Record => (None, None),
        };
        Some(Evidence {
            proof,
            minister,
            text: text.unwrap_or_default(),
        })
    }

    /// The inquiry's report among `events` (a turn report's), and what it
    /// found, if it came out with them.
    pub fn inquiry_found<'a>(&self, events: &'a [LogEntry]) -> Option<(Finding, &'a LogEntry)> {
        let run = self.state.inquiry.as_ref()?;
        let finding = run.finding?;
        let text = run.fill(&self.content.world.inquiry.finding(finding).text);
        (events.iter())
            .find(|e| e.origin.as_ref() == Some(&run.origin) && e.text == text)
            .map(|e| (finding, e))
    }

    /// Open the inquiry if this is the evening for it. Call it once the next
    /// paper is on the desk.
    pub(crate) fn open_inquiry(&mut self) {
        let cfg = &self.content.world.inquiry;
        let turn = self.state.turn;
        if !cfg.enabled
            || self.state.inquiry.is_some()
            || self.term() != TERM
            || self.turn_in_term() < cfg.from_turn
            // It has to report while you are still there to read it.
            || turn + cfg.report_in >= self.content.last_turn()
            || !self.quiet_evening()
            || self.question().is_some()
        {
            return;
        }
        let Some(c) = self.weightiest() else {
            return;
        };
        let (holds, witness) = self.evidence(&c.origin, cfg.chance);
        let counsel = self.counsel(&holds);
        self.state.inquiry = Some(InquiryRun {
            turn,
            decision: c.decision,
            origin: c.origin,
            minister: c.minister,
            holds,
            witness,
            counsel,
            given: Vec::new(),
            due: turn + cfg.report_in,
            finding: None,
        });
    }

    /// The report comes out, if it is due by `turn`.
    pub(crate) fn inquiry_reports(&mut self, turn: u32) -> Option<LogEntry> {
        let run = self.state.inquiry.as_ref()?;
        if run.finding.is_some() || run.given.is_empty() || run.due > turn {
            return None;
        }
        let run = run.clone();
        let finding = Finding::of(&run.given);
        let content = Arc::clone(&self.content);
        let def = content.world.inquiry.finding(finding);
        let changes = self.land(&def.effects, 1);
        self.state.flags.insert(finding.flag().into());
        if let Some(r) = &mut self.state.inquiry {
            r.finding = Some(finding);
        }
        let entry = LogEntry {
            turn,
            text: run.fill(&def.text),
            changes,
            origin: Some(run.origin),
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        Some(entry)
    }

    /// The decision it asks about: the weightiest that qualifies.
    fn weightiest(&self) -> Option<Candidate> {
        let all = &self.content.world.inquiry.decision;
        let mut best: Option<((u32, u32), Candidate)> = None;
        for (decision, def) in all.iter().enumerate() {
            let Some(d) = self.content.dilemma(&def.dilemma) else {
                continue;
            };
            if self.skips(d) {
                continue;
            }
            let account = |i: usize| {
                let seat = &d.briefings.as_ref()?.accounts.get(i)?.advisor;
                (def.minister.as_ref().is_none_or(|m| m == seat)).then_some(())
            };
            let settled = (self.state.conflicts.iter()).filter(|c| c.settled);
            let found: Vec<(&Origin, &str)> = match def.kind {
                Kind::Secret => self.state.kept.iter().map(|k| (&k.origin, "")).collect(),
                Kind::Disputed => settled
                    .filter(|c| {
                        c.backed
                            .is_some_and(|b| b != c.truth && account(b).is_some())
                    })
                    .map(|c| (&c.origin, c.backed_name.as_str()))
                    .collect(),
                Kind::Signed => settled
                    .filter_map(|c| {
                        let n = c.note.as_ref().filter(|n| n.signed)?;
                        account(n.account)?;
                        Some((&c.origin, n.minister.as_str()))
                    })
                    .collect(),
            };
            for (o, minister) in found {
                let asked =
                    def.choices.is_empty() || def.choices.iter().any(|c| c.as_str() == o.key());
                if o.deputy || o.dilemma != d.id || !asked {
                    continue;
                }
                let rank = (def.weight, o.turn);
                if best.as_ref().is_none_or(|(r, _)| rank > *r) {
                    let c = Candidate {
                        decision,
                        origin: o.clone(),
                        minister: minister.to_string(),
                    };
                    best = Some((rank, c));
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// What would prove a half-truth about `o` wrong on each question, and
    /// who by. Always rolls for all three.
    fn evidence(&self, o: &Origin, chance: f32) -> ([Option<Proof>; 3], BTreeMap<Proof, String>) {
        let same = |x: &Origin| x.turn == o.turn && x.dilemma == o.dilemma;
        let conflict = self.state.conflicts.iter().find(|c| same(&c.origin));
        let note = conflict.and_then(|c| c.note.as_ref().filter(|n| n.signed));
        let out = self.state.kept.iter().any(|k| same(&k.origin) && k.out);
        let gone = conflict.and_then(|c| self.witness(c));
        let mut has = Vec::new();
        let mut who = BTreeMap::new();
        if let Some(n) = note {
            has.push(Proof::Note);
            who.insert(Proof::Note, n.minister.clone());
        }
        if out {
            has.push(Proof::Out);
        }
        if let Some(name) = gone {
            has.push(Proof::Witness);
            who.insert(Proof::Witness, name);
        }
        let mut rng = Rng::new(self.state.seed ^ fnv("inquiry"));
        let holds = Topic::ALL.map(|t| {
            let found = (rng.unit() as f32) < chance;
            let known = has.iter().copied().find(|p| p.covers(t));
            known.or(found.then_some(Proof::Record))
        });
        (holds, who)
    }

    /// The name of a minister who gave an account in `c` and has left the
    /// cabinet since.
    fn witness(&self, c: &Conflict) -> Option<String> {
        let seats = || self.content.world.advisors.iter().map(|a| a.id.as_str());
        let sits = |key: &str| seats().any(|s| self.in_cabinet(s) && self.holder_key(s) == key);
        let key = c.holders.iter().find(|key| !sits(key))?;
        self.name_of(key)
    }

    /// The name behind a [`Game::holder_key`], whether or not they still sit.
    fn name_of(&self, key: &str) -> Option<String> {
        self.content.world.advisors.iter().find_map(|a| {
            let last = self.state.appointed.get(&a.id).copied().unwrap_or(0);
            let nth = (0..=last).find(|n| self.holder_portrait_id(&a.id, *n) == key)?;
            Some(self.holder_name(&a.id, nth))
        })
    }

    /// What the minister whose job it is says they think the inquiry has.
    /// The further they shade what they tell you, the likelier it is to be
    /// what suits them: a rosy one says it has nothing, a gloomy one that it
    /// has something.
    fn counsel(&self, holds: &[Option<Proof>; 3]) -> Option<(String, Option<Proof>)> {
        let seat = self.content.world.inquiry.counsel.minister.as_str();
        if !self.in_cabinet(seat) {
            return None;
        }
        let truth = holds.iter().flatten().min().copied();
        let mut rng = Rng::new(self.state.seed ^ fnv("inquiry_counsel"));
        let bends = (rng.unit() as f32) < self.shading(seat);
        let rosy = self.agenda(seat) == crate::content::Agenda::Plotter
            || self.seat_slant(seat) == Slant::Rosy;
        let thinks = match (bends, rosy) {
            (false, _) => truth,
            (true, true) => None,
            (true, false) => truth.or(Some(Proof::Record)),
        };
        Some((self.minister_name(seat).to_string(), thinks))
    }

    /// The truth about `o`, if its reason was still a secret: it is out now,
    /// and whoever gave it to you is given away. Returns whether it was.
    fn admit(&mut self, o: &Origin) -> bool {
        let kept = |k: &crate::classified::Kept| {
            k.origin.turn == o.turn && k.origin.dilemma == o.dilemma && !k.out
        };
        if !self.state.kept.iter().any(kept) {
            return false;
        }
        let flag = crate::classified::secret_flag(&o.dilemma);
        self.state.flags.remove(&flag);
        self.tell_secrets(&[flag]);
        let burns = (self.content.dilemma(&o.dilemma))
            .and_then(|d| d.classified.as_ref())
            .is_some_and(|c| c.burns_source);
        if burns {
            self.state
                .flags
                .insert(crate::classified::SOURCE_BURNED.into());
        }
        true
    }

    /// Apply `effects` `times` over, but never push a meter over the line
    /// that ends the game.
    fn land(&mut self, effects: &Effects, times: i32) -> Effects {
        let mut fx = Effects::new();
        for (id, delta) in effects {
            let Some(m) = self.content.meter(id) else {
                continue;
            };
            let (now, mut by) = (self.value(id), delta * times);
            if let Some(line) = m.fail_below.filter(|_| by < 0) {
                by = by.max((line + 1 - now).min(0));
            }
            if let Some(line) = m.fail_above.filter(|_| by > 0) {
                by = by.min((line - 1 - now).max(0));
            }
            if by != 0 {
                fx.insert(id.clone(), by);
            }
        }
        self.apply(&fx)
    }
}

impl InquiryRun {
    fn fill(&self, text: &str) -> String {
        text.trim()
            .replace("{decision}", &self.origin.title)
            .replace("{choice}", &self.origin.choice)
            .replace("{minister}", &self.minister)
    }
}

/// The flags it can set.
pub(crate) fn flags(c: &Content) -> impl Iterator<Item = String> {
    let some = !c.world.inquiry.is_empty();
    (Finding::ALL.into_iter().filter(move |_| some)).map(|f| f.flag().to_string())
}

/// Everything wrong with `inquiry.toml`, as (where, what). Checked even while
/// it is switched off, so it doesn't rot.
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let cfg = &c.world.inquiry;
    let mut out = Vec::new();
    if cfg.is_empty() {
        return out;
    }
    let mut err = |at: &str, m: String| out.push((format!("inquiry{at}"), m));
    if cfg.from_turn == 0 || !(1..=6).contains(&cfg.report_in) {
        err(
            "",
            "from_turn counts from 1, and report_in is 1 to 6".into(),
        );
    }
    if !(0.0..=1.0).contains(&cfg.chance) {
        err("", format!("chance is {}; it must be 0 to 1", cfg.chance));
    }
    if c.advisor(&cfg.counsel.minister).is_none() {
        let who = &cfg.counsel.minister;
        err(", counsel", format!("unknown minister '{who}'"));
    }
    if cfg.enabled && cfg.decision.is_empty() {
        err(
            "",
            "is switched on with no [[decision]] to ask about".into(),
        );
    }
    let about = ["decision", "choice"];
    check_text("title", &cfg.title, &[], &mut |m| err("", m));
    check_text("intro", &cfg.intro, &about, &mut |m| err("", m));
    for r in Reply::ALL {
        let (def, at) = (cfg.reply(r), format!(", {}", r.as_str()));
        for (name, t) in [("name", &def.name), ("hint", &def.hint)] {
            check_text(name, t, &[], &mut |m| err(&at, m));
        }
        check_text("chair", &def.chair, &about, &mut |m| err(&at, m));
        check_effects(c, &def.effects, &def.why, &mut |m| err(&at, m));
    }
    let p = &cfg.proved;
    for (name, t, who) in [
        ("note", &p.note, true),
        ("out", &p.out, false),
        ("witness", &p.witness, true),
        ("record", &p.record, false),
    ] {
        let known: &[&str] = match who {
            true => &["decision", "choice", "witness"],
            false => &about,
        };
        check_text(name, t, known, &mut |m| err(", proved", m));
    }
    check_effects(c, &p.effects, &p.why, &mut |m| err(", proved", m));
    let says = &cfg.counsel;
    for (name, t) in [
        ("note", &says.note),
        ("out", &says.out),
        ("witness", &says.witness),
        ("record", &says.record),
        ("nothing", &says.nothing),
    ] {
        check_text(name, t, &about, &mut |m| err(", counsel", m));
    }
    for f in Finding::ALL {
        let (def, at) = (cfg.finding(f), format!(", finding {}", f.flag()));
        check_text("text", &def.text, &about, &mut |m| err(&at, m));
        check_effects(c, &def.effects, &def.why, &mut |m| err(&at, m));
    }
    for (i, def) in cfg.decision.iter().enumerate() {
        let at = format!(" decision {} ('{}')", i + 1, def.dilemma);
        check_decision(c, def, &mut |m| err(&at, m));
    }
    out
}

fn check_decision(c: &Content, def: &DecisionDef, err: &mut dyn FnMut(String)) {
    if def.weight == 0 {
        err("weight must be at least 1".into());
    }
    let Some(d) = c.dilemma(&def.dilemma) else {
        err("there is no such dilemma".into());
        return;
    };
    match (def.kind, &d.briefings, &d.classified) {
        (Kind::Secret, _, None) => err("is not a secret briefing".into()),
        (Kind::Disputed | Kind::Signed, None, _) => err("has no conflicting briefings".into()),
        _ => {}
    }
    for l in &def.choices {
        match d.options.iter().find(|o| o.key() == l) {
            None => err(format!("has no option '{l}'")),
            Some(o) if def.kind == Kind::Secret && o.tells => {
                err(format!("'{l}' tells the country, so there is no secret"));
            }
            Some(_) => {}
        }
    }
    if let Some(m) = &def.minister {
        let accounts = d.briefings.iter().flat_map(|b| &b.accounts);
        if def.kind == Kind::Secret || !accounts.into_iter().any(|a| a.advisor == *m) {
            err(format!("'{m}' gives no account it can be about"));
        }
    }
    let known: &[&str] = match def.kind {
        Kind::Secret => &["decision", "choice"],
        _ => &["decision", "choice", "minister"],
    };
    for t in Topic::ALL {
        let q = def.question(t);
        let name = |part: &str| format!("{t:?}'s {part}").to_lowercase();
        for (part, text) in [
            ("text", &q.text),
            ("truth", &q.truth),
            ("half_truth", &q.half_truth),
            ("dont_recall", &q.dont_recall),
        ] {
            check_text(&name(part), text, known, err);
            // It may still be a secret: only the truth gives it away.
            let low = text.to_lowercase();
            let hush = d.classified.iter().flat_map(|s| &s.hush);
            for w in hush.filter(|w| part != "truth" && low.contains(&w.to_lowercase())) {
                err(format!("{} gives the secret away: '{w}'", name(part)));
            }
        }
    }
}

/// `text` is there, fits, and names only what it can.
fn check_text(name: &str, text: &str, known: &[&str], err: &mut dyn FnMut(String)) {
    let n = text.trim().chars().count();
    if n == 0 || n > MAX_TEXT_CHARS {
        err(format!(
            "{name} is {n} characters; it must be 1 to {MAX_TEXT_CHARS}"
        ));
    }
    let named: BTreeSet<&str> = (text.split('{').skip(1))
        .map(|s| s.split('}').next().unwrap_or_default())
        .collect();
    for p in named.iter().filter(|p| !known.contains(p)) {
        err(format!("{name} can't say {{{p}}}"));
    }
}

/// Approval and the press only, in small steps, each with its reason.
fn check_effects(c: &Content, fx: &Effects, why: &Reasons, err: &mut dyn FnMut(String)) {
    for (k, v) in fx {
        if k != "press" && !c.world.factions.iter().any(|f| &f.id == k) {
            err(format!("moves '{k}'; it may only move voters and press"));
        }
        if !(1..=8).contains(&v.unsigned_abs()) {
            err(format!("moves '{k}' by {v}; it must be 1 to 8"));
        }
        if why.get(k).is_none_or(|w| w.trim().is_empty()) {
            err(format!("the change to '{k}' has no why"));
        }
    }
    for k in why.keys().filter(|k| !fx.contains_key(*k)) {
        err(format!("why for '{k}', which it doesn't move"));
    }
}
