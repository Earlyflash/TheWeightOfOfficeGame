//! "The history books judge you": once a game is over, three rival accounts
//! of your time in office, built from `content/history.toml`.
//!
//! Each account is the same set of fragments told in a different voice: a
//! sympathetic biographer, a hostile opposition paper and a neutral school
//! textbook written a generation later. Fragments are picked by the ending,
//! the flags your decisions set and the *true* final meters (the ones your
//! ministers may have hidden from you). Pure and deterministic: the same
//! finished game always gives the same text.

use crate::content::Requirements;
use crate::game::{Ending, Game};
use serde::{Deserialize, Serialize};

/// How many decision fragments an account tells, at most.
pub const MAX_DECISIONS: usize = 4;

/// Who is writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    Biographer,
    Opposition,
    Textbook,
}

impl Voice {
    pub const ALL: [Voice; 3] = [Voice::Biographer, Voice::Opposition, Voice::Textbook];
}

/// Where a fragment sits in an account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// How it ended. One per account: the heaviest that matches.
    Opening,
    /// A decision that defined you. Up to [`MAX_DECISIONS`], heaviest first.
    #[default]
    Decision,
    /// The state you left the country in. One per account.
    Verdict,
}

/// The title and byline of one voice's account.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceDef {
    pub title: String,
    pub byline: String,
}

/// One piece of the story, written three ways.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    pub id: String,
    #[serde(default)]
    pub part: Part,
    /// Higher is more consequential: picked and told first.
    #[serde(default)]
    pub weight: i32,
    /// Ending kinds (`retired`, `lost_election`, `collapse`,
    /// `cabinet_collapse`) or exact causes (`collapse:treasury`). Empty = any.
    #[serde(default)]
    pub endings: Vec<String>,
    /// Flags and final meter ranges this fragment needs.
    #[serde(default)]
    pub requires: Requirements,
    pub biographer: String,
    pub opposition: String,
    pub textbook: String,
}

impl Fragment {
    pub fn text(&self, voice: Voice) -> &str {
        match voice {
            Voice::Biographer => &self.biographer,
            Voice::Opposition => &self.opposition,
            Voice::Textbook => &self.textbook,
        }
    }
}

/// `content/history.toml`. Empty when the file is missing.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    #[serde(default)]
    pub biographer: VoiceDef,
    #[serde(default)]
    pub opposition: VoiceDef,
    #[serde(default)]
    pub textbook: VoiceDef,
    #[serde(default)]
    pub fragment: Vec<Fragment>,
}

impl History {
    pub fn voice(&self, voice: Voice) -> &VoiceDef {
        match voice {
            Voice::Biographer => &self.biographer,
            Voice::Opposition => &self.opposition,
            Voice::Textbook => &self.textbook,
        }
    }
}

/// One voice's finished account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub voice: Voice,
    pub title: String,
    pub byline: String,
    pub paragraphs: Vec<String>,
}

/// The ending kinds a fragment may name.
pub const ENDING_KINDS: [&str; 6] = [
    "retired",
    "lost_election",
    "collapse",
    "cabinet_collapse",
    "opposition",
    "scenario",
];

fn kind(e: &Ending) -> &'static str {
    match e {
        Ending::Retired { .. } => "retired",
        Ending::LostElection { .. } => "lost_election",
        Ending::Collapse { .. } => "collapse",
        Ending::CabinetCollapse { .. } => "cabinet_collapse",
        Ending::Opposition { .. } => "opposition",
        Ending::Scenario { .. } => "scenario",
    }
}

fn matches(game: &Game, ending: &Ending, f: &Fragment) -> bool {
    let fits = f.endings.is_empty()
        || f.endings
            .iter()
            .any(|e| e == kind(ending) || *e == ending.cause());
    fits && game.meets(&f.requires)
}

/// The fragments the history books tell for this game, in order: an
/// opening, the defining decisions (heaviest first, ties by id) and a
/// verdict. Empty while the game is still running.
pub fn fragments(game: &Game) -> Vec<&Fragment> {
    let Some(ending) = &game.state.ending else {
        return Vec::new();
    };
    let mut pool: Vec<&Fragment> = game
        .content
        .history
        .fragment
        .iter()
        .filter(|f| matches(game, ending, f))
        .collect();
    pool.sort_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.id.cmp(&b.id)));
    let of = |p: Part| pool.iter().copied().filter(move |f| f.part == p);
    let mut out: Vec<&Fragment> = of(Part::Opening).take(1).collect();
    out.extend(of(Part::Decision).take(MAX_DECISIONS));
    out.extend(of(Part::Verdict).take(1));
    out
}

/// The three accounts of a finished game (biographer, opposition paper,
/// textbook). Empty while the game is running or with no history content.
pub fn legacy(game: &Game) -> Vec<Account> {
    let picked = fragments(game);
    if picked.is_empty() {
        return Vec::new();
    }
    let cfg = &game.content.world.game;
    let fill = |s: &str, again: bool| {
        game.content
            .leader_text(s, again)
            .replace("{country}", &cfg.country)
            .replace("{quarters}", &game.state.turn.to_string())
            .replace("{lean}", &game.lean_label().to_lowercase())
    };
    Voice::ALL
        .iter()
        .map(|&voice| {
            let def = game.content.history.voice(voice);
            // Named the first time an account mentions them.
            let first = picked
                .iter()
                .position(|f| f.text(voice).contains("{leader}"));
            let mut paragraphs: Vec<String> = picked
                .iter()
                .enumerate()
                .map(|(i, f)| fill(f.text(voice), Some(i) != first))
                .collect();
            if let Some(told) = game.project_epitaph(voice) {
                // Before the verdict, which has the last word.
                let verdict = picked.last().is_some_and(|f| f.part == Part::Verdict);
                let at = paragraphs.len() - usize::from(verdict);
                paragraphs.insert(at, fill(&told, true));
            }
            Account {
                voice,
                title: fill(&def.title, false),
                byline: fill(&def.byline, false),
                paragraphs,
            }
        })
        .collect()
}
