//! Your own memoirs (#627): once the history books have judged you, you may
//! tell your side of the same decisions, and three reviewers answer it.
//!
//! A book has up to [`MAX_CHAPTERS`] chapters, one for each of the heaviest
//! decisions the history books tell ([`crate::legacy`]) that you took
//! yourself. Each is told one way ([`Telling`]), and what the reviewers say
//! depends on whether the *true* record backs it ([`Finding`]): did the
//! decision do harm on balance, and which side did the minister you blame
//! take that day?
//!
//! Story only: writing one changes nothing in the game. Pure and
//! deterministic, with no draw from the game's RNG: the same finished game,
//! told the same way, always gets the same reviews.

use crate::content::{Content, Effects, MeterRef};
use crate::game::{Game, Origin};
use crate::inquiry::Finding as Oath;
use crate::legacy::{self, Part, Voice};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many chapters a book has, at most.
pub const MAX_CHAPTERS: usize = 3;

/// Who spoke on one of your decisions, by name, as you heard them. Kept in
/// [`crate::game::GameState::heard`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    /// The decision's place in `GameState::history`.
    pub decision: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warned: Vec<String>,
}

/// How you tell a chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Telling {
    /// You would do it again.
    Stand,
    /// You got it wrong.
    Own,
    /// You blame a minister, by name.
    Blame(String),
}

/// A minister who spoke on the decision a chapter is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    pub name: String,
    /// They argued against it. Otherwise they argued for it.
    pub warned: bool,
}

/// One decision to write about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub origin: Origin,
    /// The history books' fragment it comes from.
    pub fragment: String,
    /// Everything that came of it, on the day and later.
    pub changes: Effects,
    /// On balance, the country was worse for it.
    pub harmed: bool,
    /// Who can be blamed: those who argued for it first. Empty when nobody
    /// spoke, or in a game saved before it was written down.
    pub table: Vec<Witness>,
    /// An inquiry asked you about this decision under oath, and found this.
    pub oath: Option<Oath>,
}

/// How a chapter was told, and whether the record backs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    // The worst first: the order the reviewers take them in.
    BlamedWarner,
    StoodWrongly,
    OwnedWrongly,
    BlamedBacker,
    StoodRightly,
    OwnedRightly,
}

impl Finding {
    pub const ALL: [Finding; 6] = [
        Finding::BlamedWarner,
        Finding::StoodWrongly,
        Finding::OwnedWrongly,
        Finding::BlamedBacker,
        Finding::StoodRightly,
        Finding::OwnedRightly,
    ];

    /// Whether the record backs the chapter.
    pub fn backed(self) -> bool {
        self >= Finding::BlamedBacker
    }

    fn blames(self) -> bool {
        matches!(self, Finding::BlamedWarner | Finding::BlamedBacker)
    }
}

/// How much of the book the record backs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backed {
    All,
    Some,
    None,
}

/// A text in each reviewer's voice.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bylines {
    pub biographer: String,
    pub opposition: String,
    pub textbook: String,
}

/// What you write in a chapter, by how you tell it.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Passages {
    pub stand: String,
    pub own: String,
    pub blame: String,
}

/// What you add to the chapter an inquiry asked about ([`crate::inquiry`]),
/// by what it found.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OathLines {
    pub candid: String,
    pub evasive: String,
    pub misled: String,
}

impl OathLines {
    fn after(&self, found: Oath) -> &str {
        match found {
            Oath::Candid => &self.candid,
            Oath::Evasive => &self.evasive,
            Oath::Misled => &self.misled,
        }
    }
}

/// The book's titles, by how most of it is told.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Titles {
    pub stand: Vec<String>,
    pub own: Vec<String>,
    pub blame: Vec<String>,
    pub mixed: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDef {
    pub finding: Finding,
    pub biographer: String,
    pub opposition: String,
    pub textbook: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClosingDef {
    pub record: Backed,
    pub biographer: String,
    pub opposition: String,
    pub textbook: String,
}

/// `content/own_memoir.toml`. Without the file nobody writes a book.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnMemoir {
    #[serde(default)]
    pub by: Bylines,
    #[serde(default)]
    pub passages: Passages,
    #[serde(default)]
    pub oath: OathLines,
    #[serde(default)]
    pub titles: Titles,
    #[serde(default)]
    pub review: Vec<ReviewDef>,
    #[serde(default)]
    pub closing: Vec<ClosingDef>,
}

/// The text for `voice` out of its three.
macro_rules! voiced {
    ($of:expr, $voice:expr) => {
        match $voice {
            Voice::Biographer => $of.biographer.as_str(),
            Voice::Opposition => $of.opposition.as_str(),
            Voice::Textbook => $of.textbook.as_str(),
        }
    };
}

/// One review of the finished book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub by: String,
    pub text: String,
}

/// The finished book, as the player's record keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memoir {
    pub title: String,
    /// The line of a review that is remembered.
    pub line: String,
    /// Biographer, opposition paper, textbook.
    pub reviews: Vec<Review>,
}

/// What a later leader finds of it on the shelf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shelved {
    pub title: String,
    pub line: String,
}

/// Whether a choice, or anything that came of it, sets `flag`.
fn sets(c: &crate::content::Choice, flag: &String) -> bool {
    let later = |list: &[crate::content::Delayed]| list.iter().any(|d| d.set_flags.contains(flag));
    c.set_flags.contains(flag)
        || c.promise.as_ref().is_some_and(|p| p.flag == *flag)
        || later(&c.delayed)
        || (c.callbacks.iter()).any(|cb| cb.set_flags.contains(flag) || later(&cb.delayed))
}

/// The decision an inquiry reported on, and what it found.
fn sworn(game: &Game) -> Option<(&Origin, Oath)> {
    let run = game.state.inquiry.as_ref()?;
    Some((&run.origin, run.finding?))
}

/// The decision of yours that a history fragment is about: the latest that
/// set one of the flags it reads, your last on a crisis whose end did, or
/// the one an inquiry asked about if it reads what that found.
fn decision(game: &Game, f: &legacy::Fragment) -> Option<usize> {
    let st = &game.state;
    let r = &f.requires;
    let flags: Vec<&String> = (r.flags.iter().chain(&r.any_flags))
        .filter(|f| st.flags.contains(*f))
        .collect();
    let settled = |o: &Origin| {
        st.crises.iter().any(|run| {
            let end = || Some(game.content.crisis(&run.id)?.end(run.outcome?));
            run.sittings.last().is_some_and(|s| s.decision == *o)
                && end().is_some_and(|e| flags.iter().any(|f| e.set_flags.contains(f)))
        })
    };
    let asked = sworn(game).filter(|(_, found)| flags.iter().any(|f| *f == found.flag()));
    st.history.iter().rposition(|o| {
        if asked.is_some_and(|(about, _)| about == o) {
            return true;
        }
        let made = || {
            let d = game.content.dilemma(&o.dilemma)?;
            d.taken(o)
        };
        let chosen = || made().is_some_and(|c| flags.iter().any(|f| sets(c, f)));
        !o.deputy && (chosen() || settled(o))
    })
}

/// The chapters a finished game can be written up in, in the order the
/// history books tell them. Empty while it is still running, without
/// `own_memoir.toml`, or when none of it was your own doing.
pub fn chapters(game: &Game) -> Vec<Chapter> {
    if game.content.own_memoir.review.is_empty() {
        return Vec::new();
    }
    let mut told = BTreeSet::new();
    (legacy::fragments(game).into_iter())
        .filter(|f| f.part == Part::Decision)
        .filter_map(|f| Some((f, decision(game, f)?)))
        // Two fragments can be about the same decision.
        .filter(|(_, n)| told.insert(*n))
        .take(MAX_CHAPTERS)
        .map(|(f, n)| {
            let origin = game.state.history[n].clone();
            let mut changes = crate::recap::outcome(game, &origin).total();
            // What you are known for is neither good nor bad.
            let record = |id: &str| matches!(game.content.meter_ref(id), Some(MeterRef::Record(_)));
            changes.retain(|id, _| !record(id));
            let heard = game.state.heard.iter().find(|h| h.decision == n);
            let witness = |warned: bool| {
                move |name: &String| Witness {
                    name: name.clone(),
                    warned,
                }
            };
            Chapter {
                oath: sworn(game)
                    .filter(|(about, _)| **about == origin)
                    .map(|(_, found)| found),
                origin,
                fragment: f.id.clone(),
                harmed: game.harm(&changes, &[]) < 0,
                changes,
                table: heard.map_or_else(Vec::new, |h| {
                    let warned = h.warned.iter().map(witness(true));
                    h.backed.iter().map(witness(false)).chain(warned).collect()
                }),
            }
        })
        .collect()
}

impl Chapter {
    /// What the record makes of telling it like this. `None` when it blames
    /// somebody who never spoke.
    pub fn finding(&self, telling: &Telling) -> Option<Finding> {
        Some(match telling {
            Telling::Stand if self.harmed => Finding::StoodWrongly,
            Telling::Stand => Finding::StoodRightly,
            Telling::Own if self.harmed => Finding::OwnedRightly,
            Telling::Own => Finding::OwnedWrongly,
            Telling::Blame(name) => match self.table.iter().find(|w| w.name == *name)?.warned {
                true => Finding::BlamedWarner,
                false => Finding::BlamedBacker,
            },
        })
    }

    /// The chapter itself, in your own words.
    pub fn passage(&self, content: &Content, telling: &Telling) -> String {
        let p = &content.own_memoir.passages;
        let told = match telling {
            Telling::Stand => p.stand.clone(),
            Telling::Own => p.own.clone(),
            Telling::Blame(name) => p.blame.replace("{minister}", name),
        };
        match self.oath.map(|found| content.own_memoir.oath.after(found)) {
            Some(line) if !line.is_empty() => format!("{told} {line}"),
            _ => told,
        }
    }
}

/// Publish the book: one telling for each of [`chapters`], in order. `None`
/// when they don't match up, or there is nothing to write about.
pub fn publish(game: &Game, tellings: &[Telling]) -> Option<Memoir> {
    let chapters = chapters(game);
    if chapters.is_empty() || tellings.len() != chapters.len() {
        return None;
    }
    let cfg = &game.content.own_memoir;
    let mut found: Vec<(Finding, &Chapter, &Telling)> = (chapters.iter().zip(tellings))
        .map(|(c, t)| Some((c.finding(t)?, c, t)))
        .collect::<Option<_>>()?;
    let backed = match found.iter().filter(|f| f.0.backed()).count() {
        0 => Backed::None,
        n if n == found.len() => Backed::All,
        _ => Backed::Some,
    };
    // Texts take turns by seed, so another game reads differently.
    let turn = game.state.seed as usize;
    let title = pick(titles(&cfg.titles, tellings), turn)?.clone();
    // The worst chapter goes to the paper, the next to the textbook. In a
    // shorter book several of them take the same chapter.
    found.sort_by_key(|f| f.0);
    let review = |voice: Voice| {
        let n = match voice {
            Voice::Opposition => 0,
            Voice::Textbook => 1,
            Voice::Biographer => 2,
        };
        let (finding, chapter, telling) = found[n % found.len()];
        let lines: Vec<_> = (cfg.review.iter())
            .filter(|r| r.finding == finding)
            .collect();
        let line = voiced!(pick(&lines, turn)?, voice);
        let minister = match telling {
            Telling::Blame(name) => name.as_str(),
            _ => "",
        };
        // Names go in last, so nothing in them is taken for a placeholder.
        let line = fill(game, line)
            .replace("{paper}", &chapter.origin.title)
            .replace("{minister}", minister);
        Some(line)
    };
    let closings: Vec<_> = (cfg.closing.iter())
        .filter(|c| c.record == backed)
        .collect();
    let closing = pick(&closings, turn)?;
    let reviews = (Voice::ALL.iter())
        .map(|&v| {
            Some(Review {
                by: fill(game, voiced!(cfg.by, v)),
                text: format!("{} {}", review(v)?, fill(game, voiced!(closing, v))),
            })
        })
        .collect::<Option<_>>()?;
    Some(Memoir {
        title,
        line: fill(game, &closing.textbook),
        reviews,
    })
}

fn pick<T>(list: &[T], turn: usize) -> Option<&T> {
    list.get(turn.checked_rem(list.len())?)
}

fn fill(game: &Game, text: &str) -> String {
    game.content
        .leader_text(text, true)
        .replace("{country}", &game.content.world.game.country)
}

/// The titles for a book told mostly one way, or no one way.
fn titles<'a>(all: &'a Titles, tellings: &[Telling]) -> &'a [String] {
    let most =
        |is: fn(&Telling) -> bool| 2 * tellings.iter().filter(|t| is(t)).count() > tellings.len();
    if most(|t| *t == Telling::Stand) {
        &all.stand
    } else if most(|t| *t == Telling::Own) {
        &all.own
    } else if most(|t| matches!(t, Telling::Blame(_))) {
        &all.blame
    } else {
        &all.mixed
    }
}

/// The longest a review line, a passage and a closing line may be, so the
/// page fits at the largest text.
const MAX_LINE: usize = 135;
const MAX_OATH: usize = 60;
const MAX_CLOSING: usize = 80;
const MAX_TITLE: usize = 28;

/// The validator's checks on `own_memoir.toml`.
pub(crate) fn check(c: &Content, err: &mut impl FnMut(String)) {
    let m = &c.own_memoir;
    if m.review.is_empty() && m.closing.is_empty() {
        return;
    }
    let mut look = |loc: &str, text: &str, max: usize, tags: &[&str], wants: &[&str]| {
        let chars = text.chars().count();
        if text.trim().is_empty() || chars > max {
            err(format!("{loc}: needs 1 to {max} characters, not {chars}"));
        }
        for tag in wants.iter().filter(|t| !text.contains(**t)) {
            err(format!("{loc}: has to say {tag}"));
        }
        let left = (tags.iter()).fold(c.leader_text(text, true), |s, tag| s.replace(tag, ""));
        if left.contains(['{', '}']) {
            err(format!("{loc}: unknown placeholder in '{text}'"));
        }
    };
    let p = &m.passages;
    look("passage stand", &p.stand, MAX_LINE, &[], &[]);
    look("passage own", &p.own, MAX_LINE, &[], &[]);
    let who = ["{minister}"];
    look("passage blame", &p.blame, MAX_LINE, &who, &who);
    // Only a game with an inquiry needs them.
    if !c.world.inquiry.is_empty() {
        for found in Oath::ALL {
            let loc = format!("oath {found:?}").to_lowercase();
            look(&loc, m.oath.after(found), MAX_OATH, &[], &[]);
        }
    }
    let t = &m.titles;
    for (kind, list) in [
        ("stand", &t.stand),
        ("own", &t.own),
        ("blame", &t.blame),
        ("mixed", &t.mixed),
    ] {
        // An empty list is a missing title.
        let list = if list.is_empty() {
            &vec![String::new()]
        } else {
            list
        };
        for title in list {
            look(&format!("titles {kind}"), title, MAX_TITLE, &[], &[]);
        }
    }
    for v in Voice::ALL {
        look(&format!("by {v:?}"), voiced!(m.by, v), 40, &[], &[]);
        for (i, r) in m.review.iter().enumerate() {
            let loc = format!("review {} ({:?}, {v:?})", i + 1, r.finding);
            let tags: &[&str] = match r.finding.blames() {
                true => &["{paper}", "{minister}"],
                false => &["{paper}"],
            };
            look(&loc, voiced!(r, v), MAX_LINE, tags, tags);
        }
        for (i, r) in m.closing.iter().enumerate() {
            let loc = format!("closing {} ({:?}, {v:?})", i + 1, r.record);
            look(&loc, voiced!(r, v), MAX_CLOSING, &["{country}"], &[]);
        }
    }
    for f in Finding::ALL {
        if !m.review.iter().any(|r| r.finding == f) {
            err(format!("no review for {f:?}"));
        }
    }
    for b in [Backed::All, Backed::Some, Backed::None] {
        if !m.closing.iter().any(|r| r.record == b) {
            err(format!("no closing for {b:?}"));
        }
    }
}
