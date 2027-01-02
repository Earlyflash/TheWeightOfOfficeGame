//! Content model: everything the game knows about the world is loaded from
//! TOML files under `content/`. Adding a dilemma should never require a code
//! change — that is what lets the automated pipeline grow the game safely.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

/// A map of meter id -> change. Meter ids are stat or faction ids, or one of
/// the [`crate::electorate::TRAITS`] your hidden record is kept on.
pub type Effects = BTreeMap<String, i32>;
/// A map of meter id -> the in-world reason that meter moved.
pub type Reasons = BTreeMap<String, String>;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameConfig {
    pub title: String,
    pub country: String,
    #[serde(default = "default_leader_title")]
    pub leader_title: String,
    #[serde(default = "default_turn_label")]
    pub turn_label: String,
    pub turns_per_term: u32,
    pub terms: u32,
    /// Max random swing (+/-) applied to the vote on election day.
    #[serde(default = "default_election_noise")]
    pub election_noise: f32,
    /// Months a turn moves the clock on, on average (see
    /// [`crate::calendar`]). A term lasts `turns_per_term` times this.
    #[serde(default = "default_months_per_turn")]
    pub months_per_turn: u32,
    /// Fewest and most months one turn can move the clock on. Equal
    /// values give evenly spaced turns.
    #[serde(default = "default_month_gap")]
    pub month_gap: [u32; 2],
}

fn default_months_per_turn() -> u32 {
    3
}
fn default_month_gap() -> [u32; 2] {
    [1, 5]
}

fn default_leader_title() -> String {
    "President".into()
}
fn default_turn_label() -> String {
    "Turn".into()
}
fn default_election_noise() -> f32 {
    3.0
}

/// A bounded value the player manages. Used for both national stats
/// (treasury, stability...) and faction approval (unions, military...).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MeterDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub start: i32,
    #[serde(default)]
    pub min: i32,
    #[serde(default = "default_max")]
    pub max: i32,
    /// Drift applied every `drift_every` turns.
    #[serde(default)]
    pub per_turn: i32,
    #[serde(default = "one")]
    pub drift_every: u32,
    /// Game over when the value is at or below this.
    #[serde(default)]
    pub fail_below: Option<i32>,
    /// Game over when the value is at or above this.
    #[serde(default)]
    pub fail_above: Option<i32>,
    #[serde(default)]
    pub fail_text: String,
    /// Factions only: share of the electorate this faction sways. 0 = an
    /// institution (the military): it has a meter, but no votes.
    #[serde(default)]
    pub weight: f32,
    /// Factions only: trait -> how much these voters want it, -1 to 1 (see
    /// [`crate::electorate`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stances: BTreeMap<String, f32>,
    /// Factions only: wealth band -> the part of these voters in it, adding
    /// up to 1.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wealth: BTreeMap<String, f32>,
    /// Words for the "hidden stats" view, worst first (e.g. `["collapsing",
    /// "strained", "steady", "healthy"]`). Empty = the default words for the
    /// meter's kind ([`STAT_BANDS`] or [`FACTION_BANDS`]).
    #[serde(default)]
    pub bands: Vec<String>,
    /// The minister (advisor id) who warns you when this meter is one hit
    /// from its fail line (see [`Content::danger_margin`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub danger_advisor: Option<String>,
    /// What they say. Empty: the desk shows a plain warning.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub danger_text: String,
}

impl MeterDef {
    /// Factions only: whether it votes. One without votes is an institution.
    pub fn votes(&self) -> bool {
        self.weight > 0.0
    }
}

/// The danger margin for a meter with a fail line that no option ever
/// pushes toward it (see [`Content::danger_margin`]).
pub const DEFAULT_DANGER_MARGIN: i32 = 5;

/// Default band words for national stats, worst first.
pub const STAT_BANDS: [&str; 4] = ["collapsing", "strained", "steady", "healthy"];
/// Default band words for faction approval, worst first.
pub const FACTION_BANDS: [&str; 4] = ["hostile", "restless", "content", "loyal"];
/// Band words for cabinet confidence, worst first.
pub const CABINET_BANDS: [&str; 4] = ["on the brink", "uneasy", "onside", "loyal"];

/// Which of `n` equal bands `value` falls in, counting from 0 (worst).
///
/// The bands split `floor..=max`, where `floor` is the fail line (or the
/// meter's minimum): at or below it is always band 0, the top of the range
/// is always band `n - 1`. Pure arithmetic, so the hidden-stats view and any
/// later noisy estimate (polls) read the same thresholds.
pub fn band_index(value: i32, floor: i32, max: i32, n: usize) -> usize {
    if n == 0 || value <= floor {
        return 0;
    }
    let span = (max - floor).max(1) as i64;
    let i = (value - floor) as i64 * n as i64 / span;
    (i as usize).min(n - 1)
}

impl MeterDef {
    /// The line bands are measured from: the fail line if there is one,
    /// otherwise the meter's minimum.
    pub fn band_floor(&self) -> i32 {
        self.fail_below.unwrap_or(self.min).max(self.min)
    }

    /// The word for `value`, from this meter's `bands` or else `defaults`.
    pub fn band<'a>(&'a self, value: i32, defaults: &'a [&'a str]) -> &'a str {
        let floor = self.band_floor();
        if self.bands.is_empty() {
            defaults[band_index(value, floor, self.max, defaults.len())]
        } else {
            &self.bands[band_index(value, floor, self.max, self.bands.len())]
        }
    }
}

fn default_max() -> i32 {
    100
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdvisorDef {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub faction: Option<String>,
    /// Starting confidence in your leadership (0-100).
    #[serde(default = "default_confidence")]
    pub confidence: i32,
    /// Shown when this minister resigns.
    #[serde(default)]
    pub resign_text: String,
    /// Shown when this minister turns disloyal (sets `disloyal_<id>`).
    #[serde(default)]
    pub disloyal_text: String,
    /// What whoever holds this seat says when a warning of theirs comes
    /// true (see `cabinet.proven_right_confidence`), in the department's
    /// voice. At least two when that setting is on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proven_right: Vec<String>,
    /// Shown when this minister becomes a loyal ally (sets `loyal_<id>`).
    #[serde(default)]
    pub loyal_text: String,
    /// Fixes this minister's hidden agenda instead of drawing it at game
    /// start from `cabinet.agendas`.
    #[serde(default)]
    pub agenda: Option<Agenda>,
    /// How straight this minister reports their figures (0-100; 100 never
    /// shades a number). See [`crate::briefing`].
    #[serde(default = "default_honesty")]
    pub honesty: i32,
    /// The meters on this minister's brief, which they report to you each
    /// quarter. Each meter is on at most one brief.
    #[serde(default)]
    pub briefs: Vec<String>,
    /// Which way their department shades the figures it reports.
    #[serde(default)]
    pub slant: Slant,
    /// What this ministry is responsible for, in one sentence, for the
    /// Ministries overview (#97). Presentation only.
    #[serde(default)]
    pub remit: String,
    /// The meters this ministry cares about most, shown in the Ministries
    /// overview. Unlike `briefs` a meter may be on several ministries' lists.
    #[serde(default)]
    pub cares: Vec<String>,
    /// Who takes over this ministry after a resignation, in order. Each
    /// starts with a fresh relationship (their own starting confidence, no
    /// grudge); flags, meters and scheduled effects carry on. Empty: the
    /// seat stays vacant.
    #[serde(default)]
    pub successors: Vec<SuccessorDef>,
    /// How they decide when they stand in for you as deputy while you are
    /// away (see [`crate::Game::deputy`]).
    #[serde(default, skip_serializing_if = "Temperament::is_default")]
    pub temperament: Temperament,
    /// What whoever holds this seat says to you in the morning paper after
    /// a decision (#380), in the department's voice. Presentation only.
    #[serde(default, skip_serializing_if = "Reactions::is_empty")]
    pub reactions: Reactions,
}

/// A seat's spoken reactions to a decision, one pool per way it can take
/// it (see [`AdvisorDef::reactions`]). Either all empty, or each pool has
/// at least two lines (checked by the validator).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reactions {
    /// Their advice was taken (confidence rose).
    #[serde(default)]
    pub heard: Vec<String>,
    /// They argued against what you chose (confidence fell).
    #[serde(default)]
    pub overruled: Vec<String>,
    /// The decision touched their brief but they weren't asked
    /// (`cabinet.sidelined`).
    #[serde(default)]
    pub passed_over: Vec<String>,
}

impl Reactions {
    pub fn is_empty(&self) -> bool {
        self.heard.is_empty() && self.overruled.is_empty() && self.passed_over.is_empty()
    }

    /// The three pools with their names, for checks.
    pub fn pools(&self) -> [(&'static str, &[String]); 3] {
        [
            ("heard", &self.heard),
            ("overruled", &self.overruled),
            ("passed_over", &self.passed_over),
        ]
    }
}

/// How a minister decides as your deputy while you are away at a summit
/// (an option with `away = true`). Deterministic: the same game state
/// always gives the same pick.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Temperament {
    /// Takes the option whose worst losses are smallest.
    Cautious,
    /// Takes the option that leans hardest either way.
    Bold,
    /// Takes the option closest to your own record (your average lean).
    #[default]
    Loyal,
    /// Takes the option that does most for their own department.
    Ambitious,
}

impl Temperament {
    pub const ALL: [Temperament; 4] = [
        Temperament::Cautious,
        Temperament::Bold,
        Temperament::Loyal,
        Temperament::Ambitious,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Temperament::Cautious => "cautious",
            Temperament::Bold => "bold",
            Temperament::Loyal => "loyal",
            Temperament::Ambitious => "ambitious",
        }
    }

    fn is_default(&self) -> bool {
        *self == Temperament::default()
    }
}

/// `[deputy]` in `world.toml`: the memo your deputy leaves after deciding
/// a turn while you were away.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct DeputyConfig {
    /// Heading of the memo, e.g. "While you were away".
    pub title: String,
    /// temperament -> memo text, in the deputy's voice. `{title}` is the
    /// dilemma they decided and `{choice}` the option they took.
    pub memos: BTreeMap<String, String>,
}

/// A replacement minister, appointed when the seat's holder resigns.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorDef {
    pub name: String,
    /// One line for the "New Minister for …" announcement.
    pub bio: String,
    /// Starting confidence in you; defaults to the seat's starting value.
    #[serde(default)]
    pub confidence: Option<i32>,
    /// Shown if this minister resigns too.
    #[serde(default)]
    pub resign_text: String,
    /// Hidden agenda. Defaults to loyalist: they owe you the job.
    #[serde(default)]
    pub agenda: Option<Agenda>,
    /// Their own honesty when briefing you (0-100); defaults to the seat's.
    #[serde(default)]
    pub honesty: Option<i32>,
    /// Which way they shade their figures; defaults to the seat's. A new
    /// minister can brief the same department quite differently.
    #[serde(default)]
    pub slant: Option<Slant>,
    /// Political leaning, -3 (left) .. +3 (right); 0 for none. In the seat
    /// they keep quiet on warnings about options that lean their way, and
    /// on support for options that lean the other way.
    #[serde(default)]
    pub leaning: i32,
    /// How Westminster-watchers sum them up (e.g. "union-friendly"); shown
    /// when you choose them and when they take the seat. Needed when
    /// `leaning` isn't 0.
    #[serde(default)]
    pub bias: String,
    /// How they decide as your deputy; defaults to the seat's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament: Option<Temperament>,
    /// Party id of a coalition partner whose minister this is. They take
    /// the seat only through that party's deal (`seat`), never as an
    /// ordinary replacement, and leave when you govern without them.
    /// Empty = one of your own party.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub party: String,
    /// The scenario win that puts them in line (see [`crate::unlocks`]);
    /// `None` = always. The player's own party only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock: Option<crate::unlocks::Key>,
}

impl SuccessorDef {
    /// Their bio, with their bias when they have one.
    pub fn blurb(&self) -> String {
        let bio = self.bio.trim();
        match self.bias.trim() {
            "" => bio.to_string(),
            b => format!("{bio} Seen as {b}."),
        }
    }
}

/// A minister's hidden personal agenda: how honestly they brief you. Drawn
/// at game start and never shown during play; the player learns it from how
/// a minister's advice turns out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Agenda {
    /// Their fortunes are tied to yours: they brief you honestly.
    Loyalist,
    /// Backs whatever polls well: goes quiet on warnings about the most
    /// popular option and on support for the least popular one.
    Careerist,
    /// Wants your job: goes quiet on warnings about the option that hurts
    /// you most and on support for the one that helps you most.
    Plotter,
}

impl Agenda {
    pub fn label(self) -> &'static str {
        match self {
            Agenda::Loyalist => "Loyalist",
            Agenda::Careerist => "Careerist",
            Agenda::Plotter => "Plotter",
        }
    }

    /// One line for the end-of-game reveal.
    pub fn describe(self) -> &'static str {
        match self {
            Agenda::Loyalist => "tied their fortunes to yours and told you the truth",
            Agenda::Careerist => "backed whatever polled well, and kept quiet when it didn't",
            Agenda::Plotter => "wanted your job, and let you walk into trouble",
        }
    }
}

/// Which way a minister shades the figures on their brief: gloomy to win
/// money or powers ("Finance overstates the deficit to win cuts"), rosy to
/// look good. A plotter is always rosy, whatever their department.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Slant {
    #[default]
    Gloomy,
    Rosy,
}

fn default_honesty() -> i32 {
    100
}

fn default_confidence() -> i32 {
    60
}

/// How ministers react to being heeded or overruled.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct CabinetConfig {
    /// Confidence gained when you pick an option a minister argued for.
    pub heeded: i32,
    /// Confidence lost when you pick an option a minister argued against.
    pub overruled: i32,
    /// Lost when a minister backed a different option and you ignored them.
    pub sidelined: i32,
    /// A minister resigns when confidence falls to or below this.
    pub resign_below: i32,
    /// Applied to meters each time a minister resigns.
    pub resignation_effects: Effects,
    /// This many resignations and the government falls.
    pub max_resignations: u32,
    pub collapse_text: String,
    /// A minister whose confidence stays below this for `disloyal_after`
    /// quarters in a row turns disloyal: the sim sets `disloyal_<id>`.
    pub disloyal_below: i32,
    /// Quarters in a row below `disloyal_below`; 0 switches disloyalty off.
    pub disloyal_after: u32,
    /// A minister whose confidence stays at or above this for `loyal_after`
    /// quarters in a row becomes a loyal ally: the sim sets `loyal_<id>`.
    pub loyal_above: i32,
    /// Quarters in a row at or above `loyal_above`; 0 switches it off.
    pub loyal_after: u32,
    /// Weights for drawing each minister's hidden agenda at game start.
    /// Empty: every minister is a loyalist (honest advice).
    pub agendas: BTreeMap<Agenda, u32>,
    /// At most this many plotters are drawn; extra draws become loyalists.
    pub max_plotters: u32,
    /// Reshuffles allowed per term: sack a sitting minister and hand the
    /// seat to its next successor. 0 switches reshuffles off. Sacking sets
    /// `sacked_<id>` and does not count towards `max_resignations`.
    pub reshuffles_per_term: u32,
    /// Applied to meters each time you reshuffle (never positive).
    pub reshuffle_effects: Effects,
    /// Confidence each minister loses when Reshuffle night swaps them into
    /// another department (never positive). A loyal ally (`loyal_<id>`)
    /// loses nothing. See [`crate::Game::swap`].
    pub move_grudge: i32,
    /// Confidence a minister gains when a delayed consequence of a decision
    /// they argued against lands and hurts: they were proven right. 0
    /// switches it off. Each seat's lines are its `proven_right` pool.
    pub proven_right_confidence: i32,
    /// Dilemmas per term you may put to a cabinet vote. 0 switches it off.
    /// See [`crate::Game::put_to_cabinet`].
    pub votes_per_term: u32,
    /// Applied to meters when a cabinet vote is carried out (never
    /// positive).
    pub vote_effects: Effects,
    /// The reason for each of `vote_effects`; takes the leader's name and
    /// pronouns like the history books.
    pub vote_why: BTreeMap<String, String>,
    /// Anonymous leaks by ministers you keep overruling (see
    /// [`crate::leaks`]). Off when absent.
    pub leaks: crate::leaks::Leaks,
}

impl Default for CabinetConfig {
    fn default() -> Self {
        Self {
            heeded: 4,
            overruled: 7,
            sidelined: 2,
            resign_below: 15,
            resignation_effects: Effects::new(),
            max_resignations: 3,
            collapse_text: "Your cabinet has walked out. You no longer command a government."
                .into(),
            disloyal_below: 0,
            disloyal_after: 0,
            loyal_above: 101,
            loyal_after: 0,
            agendas: BTreeMap::new(),
            max_plotters: 1,
            reshuffles_per_term: 0,
            reshuffle_effects: Effects::new(),
            move_grudge: 0,
            proven_right_confidence: 0,
            votes_per_term: 0,
            vote_effects: Effects::new(),
            vote_why: BTreeMap::new(),
            leaks: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stance {
    For,
    Against,
}

/// A minister's position on one option, in their own words.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Advice {
    pub advisor: String,
    pub stance: Stance,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    /// Whether the policy levels are in play (see [`crate::policies`]).
    #[serde(default)]
    pub policies_enabled: bool,
    /// Whether a great project is on offer (see [`crate::projects`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub projects_enabled: bool,
    pub game: GameConfig,
    #[serde(default)]
    pub stats: Vec<MeterDef>,
    #[serde(default)]
    pub factions: Vec<MeterDef>,
    #[serde(default)]
    pub advisors: Vec<AdvisorDef>,
    #[serde(default)]
    pub cabinet: CabinetConfig,
    #[serde(default)]
    pub politics: PoliticsConfig,
    #[serde(default)]
    pub polls: PollConfig,
    #[serde(default)]
    pub election: ElectionConfig,
    /// Wealth bands, and how much your record moves approval (see
    /// [`crate::electorate`]).
    #[serde(default)]
    pub electorate: crate::electorate::ElectorateConfig,
    #[serde(default)]
    pub defer: DeferConfig,
    /// The press as a second player (see [`crate::newsroom`]).
    #[serde(default)]
    pub newsroom: crate::newsroom::Newsroom,
    /// How ministers shade the figures they brief (see [`crate::briefing`]).
    #[serde(default)]
    pub briefings: crate::briefing::BriefingConfig,
    /// The office that publishes the true figures a quarter late (see
    /// [`crate::bureau`]). None = no bulletins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bureau: Option<crate::bureau::BureauConfig>,
    /// The outgoing Cabinet Secretary's notes on the ministers you start
    /// with (see [`crate::dossier`]). None = no handover file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dossier: Option<crate::dossier::DossierConfig>,
    /// What a finished career hands on to the next (see
    /// [`crate::inheritance`]). None = every career starts afresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inheritance: Option<crate::inheritance::InheritanceConfig>,
    /// Memos from your deputy after a summit (see [`Choice::away`]).
    #[serde(default, skip_serializing_if = "DeputyConfig::is_empty")]
    pub deputy: DeputyConfig,
    /// Evenings with more than one paper (see [`crate::evenings`]).
    #[serde(
        default,
        skip_serializing_if = "crate::evenings::EveningsConfig::is_empty"
    )]
    pub evenings: crate::evenings::EveningsConfig,
    /// The opposition's questions (see [`crate::questions`]), from
    /// `question_time.toml`.
    #[serde(
        default,
        skip_serializing_if = "crate::questions::QuestionTime::is_empty"
    )]
    pub question_time: crate::questions::QuestionTime,
    /// The inquiry into one of your decisions (see [`crate::inquiry`]), from
    /// `inquiry.toml`.
    #[serde(default, skip_serializing_if = "crate::inquiry::Inquiry::is_empty")]
    pub inquiry: crate::inquiry::Inquiry,
    /// Political capital to spend on hard calls (see [`crate::capital`]).
    #[serde(default)]
    pub capital: crate::capital::CapitalConfig,
    /// Yearly policy levels and their drift (see [`crate::policies`]).
    #[serde(default)]
    pub policies: Vec<crate::policies::PolicyDef>,
    /// Great projects to choose one of (see [`crate::projects`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<crate::projects::ProjectDef>,
    /// Situations that last several turns, from here and from the dilemma
    /// files (see [`crate::crisis`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crisis: Vec<crate::crisis::CrisisDef>,
    /// What a player can choose never to meet (see [`crate::subjects`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<crate::subjects::SubjectDef>,
}

impl DeputyConfig {
    fn is_empty(&self) -> bool {
        self.title.is_empty() && self.memos.is_empty()
    }
}

/// "Sleep on it": putting a decision off for a while, at a price. See
/// [`crate::game::Game::defer`].
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct DeferConfig {
    /// Quarters until a deferred dilemma lands on the desk again
    /// (0 = no deferring in this world).
    pub in_turns: u32,
    /// Paid the moment you defer: the cost of being seen to dither.
    pub cost: Effects,
    /// meter id -> why it moved, one per `cost` entry.
    pub why: BTreeMap<String, String>,
    /// When a deferred dilemma returns, every loss its options cause is
    /// multiplied by this (gains are not): waiting raised the stakes.
    pub escalate: f32,
    /// Outcome line when you defer. `{title}` is the dilemma's title.
    pub text: String,
    /// Briefing paragraph on a returning dilemma that has no
    /// `[dilemma.deferred]` text of its own.
    pub returning_text: String,
}

impl Default for DeferConfig {
    fn default() -> Self {
        Self {
            in_turns: 0,
            cost: Effects::new(),
            why: BTreeMap::new(),
            escalate: 1.0,
            text: String::new(),
            returning_text: String::new(),
        }
    }
}

/// `[dilemma.deferred]`: how a dilemma reads when it comes back after you
/// slept on it.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeferredDef {
    /// Extra briefing paragraph: what got worse while you waited.
    pub text: String,
    /// Overrides `defer.escalate` for this dilemma.
    #[serde(default)]
    pub escalate: Option<f32>,
}

/// A dilemma that breaks as news and needs a fast call.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UrgentDef {
    /// How long the player has, in seconds of real time (GUI only).
    pub seconds: u32,
    /// The option taken when time runs out, counted from 1.
    pub default_option: usize,
    /// "Events overtake you": put before the default option's outcome when
    /// time runs out.
    pub text: String,
}

/// How approval becomes votes, seats and a government. See [`crate::election`].
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ElectionConfig {
    /// Display name of the player's party.
    pub party: String,
    /// Seats in parliament.
    pub seats: u32,
    /// Share of approving voters who actually vote for you (0-1).
    pub conversion: f32,
    /// Vote share (0-100) a party needs to win any seats.
    pub threshold: f32,
    /// The opposition. Empty = one generic opposition party.
    pub parties: Vec<PartyDef>,
    /// Confidence every sitting minister gains when you win an election and
    /// stay in office (0 = no honeymoon).
    pub honeymoon: i32,
    /// Log line for the honeymoon. Empty = a generic line.
    pub honeymoon_text: String,
    /// Where the voters live, for election night's results map. Empty = no
    /// map. Each faction's voters across all regions add up to its weight,
    /// so the regions always add up to the national vote.
    pub regions: Vec<RegionDef>,
    /// The results map as rows of characters: each region's `key` marks its
    /// cells and `.` is sea or abroad. Every row is the same length.
    pub map: Vec<String>,
    /// Forming a government after a hung parliament: the player picks the
    /// deal. None = the sim picks the biggest willing partners, as before.
    pub forming: Option<FormingConfig>,
    /// Leading the opposition after a lost election (#205). None = a lost
    /// election simply ends the game.
    pub opposition: Option<OppositionConfig>,
    /// A mid-term vote in one region (see [`crate::byelection`]). None =
    /// no by-elections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byelection: Option<crate::byelection::ByelectionConfig>,
}

/// `[election.opposition]`: after an election loss that leaves your party
/// with at least `min_seats`, the result screen offers to lead the
/// opposition (see [`crate::game::Game::lead_opposition`]).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct OppositionConfig {
    /// Seats your party must keep for the offer to appear (1 or more).
    pub min_seats: u32,
    /// The one-line offer shown beside "Lead the opposition".
    pub offer: String,
    /// Log line when you take up the offer.
    pub text: String,
    /// The first dilemma in opposition: a `followup_only`, not deferrable
    /// card for the leader of the opposition.
    pub dilemma: String,
    /// The ending's paragraph once that dilemma is decided ("to be
    /// continued" until opposition play is built).
    pub ending_text: String,
}

/// `[election.forming]`: what a hung parliament offers the player (see
/// [`crate::game::Game::form_government`]).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct FormingConfig {
    /// A party whose voters approve of you up to this many points below its
    /// `partner_min` can still be courted, at a higher price.
    pub court_margin: f32,
    /// A courted party's deal costs this many times its usual price.
    pub court_factor: f32,
    /// Set when you court a party whose voters never wanted the deal.
    pub court_flags: Vec<String>,
    /// Governing alone without a majority; offered when you are the
    /// largest party.
    pub minority: Deal,
    /// Log line when you refuse every deal and go into opposition.
    pub refuse_text: String,
}

impl Default for FormingConfig {
    fn default() -> Self {
        Self {
            court_margin: 0.0,
            court_factor: 2.0,
            court_flags: Vec::new(),
            minority: Deal::default(),
            refuse_text: String::new(),
        }
    }
}

/// The price of a way into government: what you give up and why.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Deal {
    /// What they want, in a line, shown before you agree.
    pub ask: String,
    /// What happens when you agree, shown after.
    pub text: String,
    /// Paid the moment you agree.
    pub effects: Effects,
    /// meter id -> why it moved, one per effect.
    pub why: Reasons,
    pub set_flags: Vec<String>,
    /// Cabinet seat (advisor id) the partner's own minister takes when you
    /// sign: the seat's successor whose `party` is this party steps in.
    /// Empty = no cabinet seat. Partner deals only.
    pub seat: String,
}

impl Default for ElectionConfig {
    fn default() -> Self {
        Self {
            party: "Your party".into(),
            seats: 100,
            conversion: 1.0,
            threshold: 0.0,
            parties: Vec::new(),
            honeymoon: 0,
            honeymoon_text: String::new(),
            regions: Vec::new(),
            map: Vec::new(),
            forming: None,
            opposition: None,
            byelection: None,
        }
    }
}

/// A region of the country, as election night sees it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegionDef {
    pub id: String,
    pub name: String,
    /// The character that marks this region's cells in `map`.
    pub key: char,
    /// faction id -> how many of that faction's voters live here, in the
    /// same units as the factions' `weight`.
    pub voters: BTreeMap<String, f32>,
    /// trait -> what living here adds to a voter's stance, -1 to 1.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stances: BTreeMap<String, f32>,
    /// faction id -> its wealth split here, where that differs from the
    /// faction's own `wealth`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wealth: BTreeMap<String, BTreeMap<String, f32>>,
}

/// An opposition party.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PartyDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// faction id -> how strongly this party draws that faction's voters
    /// who don't vote for you.
    pub appeal: BTreeMap<String, f32>,
    /// trait -> extra appeal to a group of voters per point of its stance on
    /// that trait, so voters who hate the trait are drawn less (never below
    /// nothing). See [`crate::electorate::TRAITS`].
    #[serde(default)]
    pub appeal_traits: BTreeMap<String, f32>,
    /// Joins your government when its voters' approval of you (weighted by
    /// how strongly it draws them) is at least this. None = never.
    #[serde(default)]
    pub partner_min: Option<f32>,
    /// Its price for joining your government (see `[election.forming]`).
    #[serde(default)]
    pub deal: Option<Deal>,
}

/// Opinion polls: a noisy, paid-for look at faction approval and the vote.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct PollConfig {
    /// A poll is fully stale this many turns after it was taken.
    pub stale_after: u32,
    /// Cheapest first. Empty = no polls in this world.
    pub tiers: Vec<PollTier>,
    /// Ways to have a poll broken down further, each for a price on top of
    /// the tier's own.
    pub breakdowns: Vec<PollBreakdown>,
}

/// How a poll's sample is broken down. Every poll asks each voter type and
/// about the vote; a breakdown adds a reading for each region or wealth band.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PollBy {
    /// The national sample, by voter type only.
    #[default]
    Nation,
    Region,
    Wealth,
}

impl PollBy {
    /// For leaving the ordinary case out of saves and replays.
    pub fn is_nation(&self) -> bool {
        *self == PollBy::Nation
    }
}

/// `[[polls.breakdowns]]`: a finer sample you can ask any tier for.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PollBreakdown {
    pub by: PollBy,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Applied on top of the tier's cost. Must cost something.
    pub cost: Effects,
}

/// One kind of poll you can commission.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PollTier {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Each reading is off by at most this many points either way.
    pub margin: f32,
    /// Applied to meters when commissioned (e.g. `{ treasury = -3 }`).
    #[serde(default)]
    pub cost: Effects,
    /// Turns before this tier can be commissioned again.
    #[serde(default = "one")]
    pub cooldown: u32,
}

/// Left/right lean tracking and the press's reaction to it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct PoliticsConfig {
    /// Press points lost per point of average left lean, each time it is
    /// applied. 0 disables the bias entirely. (Design experiment: the press
    /// is harsher on left-leaning governments.)
    pub press_bias_left: f32,
    /// Same for right-leaning governments (normally 0).
    pub press_bias_right: f32,
    /// Apply the bias every N turns.
    pub bias_every: u32,
    /// Ignore the bias until this many decisions have been made.
    pub min_decisions: u32,
    pub bias_text_left: String,
    pub bias_text_right: String,
}

impl Default for PoliticsConfig {
    fn default() -> Self {
        Self {
            press_bias_left: 0.0,
            press_bias_right: 0.0,
            bias_every: 2,
            min_decisions: 4,
            bias_text_left:
                "The editorials grow sharper. Your government is 'naive', 'spendthrift', 'soft'."
                    .into(),
            bias_text_right:
                "The editorials grow sharper. Your government is 'heartless', 'reckless'.".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Requirements {
    #[serde(default)]
    pub min_turn: Option<u32>,
    #[serde(default)]
    pub max_turn: Option<u32>,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub not_flags: Vec<String>,
    /// At least one of these flags must be set (empty = no condition).
    #[serde(default)]
    pub any_flags: Vec<String>,
    /// meter id -> value must be >= this
    #[serde(default)]
    pub min: BTreeMap<String, i32>,
    /// meter id -> value must be <= this
    #[serde(default)]
    pub max: BTreeMap<String, i32>,
    /// Seats still held by the minister `world.toml` puts in them: for texts
    /// that name that person (see [`crate::posts`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_post: Vec<String>,
    /// Seats whose minister in `world.toml` has left the cabinet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub out_of_post: Vec<String>,
}

impl Requirements {
    pub fn is_empty(&self) -> bool {
        self.min_turn.is_none()
            && self.max_turn.is_none()
            && self.flags.is_empty()
            && self.not_flags.is_empty()
            && self.any_flags.is_empty()
            && self.min.is_empty()
            && self.max.is_empty()
            && self.in_post.is_empty()
            && self.out_of_post.is_empty()
    }

    /// Whether only a career in an inherited country can meet this (see
    /// [`crate::inheritance`]).
    pub fn needs_inheritance(&self) -> bool {
        let inherited = |f: &String| f.starts_with(crate::inheritance::PREFIX);
        self.flags.iter().any(inherited)
            || (!self.any_flags.is_empty() && self.any_flags.iter().all(inherited))
    }

    /// Whether only a career with a great project can meet this (see
    /// [`crate::projects`]). `flags` are those a project sets.
    pub(crate) fn needs_project(&self, flags: &BTreeSet<String>) -> bool {
        let set = |f: &String| flags.contains(f);
        self.flags.iter().any(set)
            || (!self.any_flags.is_empty() && self.any_flags.iter().all(set))
            || self.min.get(crate::projects::STAGE).is_some_and(|v| *v > 0)
    }
}

/// A consequence that lands later. It may not happen at all (`chance`), and
/// may depend on the state of the country when it comes due (`requires`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Delayed {
    /// Turns until it lands. Give this or `in_months`, not both.
    #[serde(default)]
    pub in_turns: u32,
    /// Months until it lands, on the first turn on or after that month
    /// ("the bridge opens in six months"). The game shows it coming.
    #[serde(default)]
    pub in_months: u32,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub effects: Effects,
    /// Probability (0-1] that this happens at all.
    #[serde(default = "one_f")]
    pub chance: f32,
    /// Checked when due, not when scheduled.
    #[serde(default)]
    pub requires: Requirements,
    #[serde(default)]
    pub set_flags: Vec<String>,
    /// The minister `world.toml` puts in this seat leaves the cabinet as it
    /// lands, whichever seat they hold by then, without resigning or being
    /// sacked (see [`crate::posts`]). Nothing here lands if they have gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<String>,
}

fn one_f() -> f32 {
    1.0
}

/// Something that only happens because of an earlier decision.
/// On a dilemma: extra briefing text. On an option: extra consequences.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Callback {
    #[serde(default)]
    pub requires: Requirements,
    pub text: String,
    #[serde(default)]
    pub effects: Effects,
    #[serde(default)]
    pub set_flags: Vec<String>,
    #[serde(default)]
    pub delayed: Vec<Delayed>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub label: String,
    /// Its label in English, when it has been translated (see
    /// [`crate::translation`]). Filled in by the loader, not authored.
    #[serde(skip)]
    pub english: Option<String>,
    #[serde(default)]
    pub description: String,
    /// Shown to the player after choosing.
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub effects: Effects,
    /// Why each effect happened, shown to the player after choosing.
    #[serde(default)]
    pub why: Reasons,
    /// What the cabinet says about this option before you choose.
    #[serde(default)]
    pub advice: Vec<Advice>,
    /// Direct hits to ministers' confidence (e.g. blaming one publicly).
    #[serde(default)]
    pub confidence: Effects,
    /// Hidden political lean of this choice: -3 (left) .. +3 (right).
    #[serde(default)]
    pub lean: i32,
    #[serde(default)]
    pub set_flags: Vec<String>,
    #[serde(default)]
    pub clear_flags: Vec<String>,
    #[serde(default)]
    pub delayed: Vec<Delayed>,
    /// Extra consequences that apply only if earlier decisions match.
    #[serde(default)]
    pub callbacks: Vec<Callback>,
    /// Dilemma id to queue up after this choice.
    #[serde(default)]
    pub followup: Option<String>,
    #[serde(default = "one")]
    pub followup_in: u32,
    /// Months until the followup lands, instead of `followup_in` turns
    /// (0 = use `followup_in`).
    #[serde(default)]
    pub followup_in_months: u32,
    /// Option is hidden unless these hold.
    #[serde(default)]
    pub requires: Requirements,
    /// Only for these backgrounds: background id -> the reason shown on the
    /// option (see [`crate::background`]). Empty = open to everyone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub open_to: BTreeMap<String, String>,
    /// Shown, but not open, to these backgrounds: id -> the reason shown.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub closed_to: BTreeMap<String, String>,
    /// The left-leaning paper's headline on this option, instead of a
    /// `press.toml` template (see [`crate::press`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline_left: Option<String>,
    /// The right-leaning paper's headline on this option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline_right: Option<String>,
    /// Nobody outside the room knows you chose this: the papers and the
    /// street never name it. The papers lead on what the public can see
    /// instead, so a secret option writes `headline`, `headline_left` and
    /// `headline_right` (see [`crate::press`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// The Courier's headline the morning after a `secret` option, or one
    /// that keeps a secret briefing's reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    /// An election promise this option makes (campaign cards only): the sim
    /// sets its flag, and an option that `breaks` it later pays its cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promise: Option<PromiseDef>,
    /// Promise flags this option breaks, if they were made: each broken
    /// promise costs what its [`PromiseDef`] says, once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breaks: Vec<String>,
    /// Taking this option sends you abroad for a turn: your deputy (the
    /// minister most confident in you) decides the next dilemma by their
    /// `temperament` and leaves a `[deputy]` memo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub away: bool,
    /// Political capital this option earns you (see [`crate::capital`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital: Option<crate::capital::CapitalGain>,
    /// Takes this year's money from the great project under way (see
    /// [`crate::projects`]). Only offered while there is some to take.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub raids_project: bool,
    /// On the by-election's paper: how you fight it (see
    /// [`crate::byelection`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byelection: Option<crate::byelection::ByelectionMove>,
    /// On a dilemma with `briefings`: what this leads to, by the minister
    /// whose account turns out to be true.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub if_right: BTreeMap<String, crate::accounts::Reckoning>,
    /// On a secret briefing: how the country takes this with no reason
    /// given (see [`crate::classified`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unexplained: Option<crate::classified::Unexplained>,
    /// On a secret briefing: how this looks once the reason is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comes_out: Option<crate::classified::Hindsight>,
    /// On a secret briefing: you tell the country why, and lose the source.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tells: bool,
    /// On a crisis's paper: what this does to it (see [`crate::crisis`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crisis: Option<crate::crisis::CrisisMove>,
}

/// A campaign promise (`[dilemma.options.promise]`). Making it sets `flag`;
/// picking any option with `breaks = [flag]` while it is set applies
/// `effects` (each with a `why`), logs `text` "because of" the campaign
/// choice and clears the flag.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromiseDef {
    pub flag: String,
    /// The promise in a few words, listed by the vote projection.
    pub name: String,
    /// Shown when the promise is broken.
    pub text: String,
    /// The cost of breaking it; never positive.
    pub effects: Effects,
    #[serde(default)]
    pub why: Reasons,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dilemma {
    pub id: String,
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub advisor: Option<String>,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default)]
    pub tags: Vec<String>,
    /// The painful subjects its text, news or callbacks deal with, by id
    /// (see [`crate::subjects`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<String>,
    /// If true (default) the dilemma fires at most once per game.
    #[serde(default = "yes")]
    pub once: bool,
    /// Minimum turns between repeats when `once = false`.
    #[serde(default)]
    pub cooldown: u32,
    /// Only reachable via another choice's `followup`.
    #[serde(default)]
    pub followup_only: bool,
    #[serde(default)]
    pub requires: Requirements,
    /// Briefing paragraphs that appear only if earlier decisions match.
    #[serde(default)]
    pub callbacks: Vec<Callback>,
    /// Whether "Sleep on it" is offered (default true). Set false for
    /// crises that can't wait.
    #[serde(default = "yes")]
    pub deferrable: bool,
    /// How the dilemma returns if deferred. Optional: without it the world's
    /// `defer.returning_text` and `defer.escalate` apply.
    #[serde(default)]
    pub deferred: Option<DeferredDef>,
    /// Breaking news: the GUI gives the player `seconds` to decide, then
    /// takes the default option. The sim has no clock; see
    /// [`crate::Game::time_out`]. Urgent dilemmas can't be slept on.
    #[serde(default)]
    pub urgent: Option<UrgentDef>,
    /// A campaign card: drawn only in the last quarter of a term, ahead of
    /// everything else (followups wait a quarter). Must not be deferrable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub campaign: bool,
    /// A speech card: drawn only in the first quarter of a new term, right
    /// after an election you survived, ahead of everything else (followups
    /// wait a quarter). Must not be deferrable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub speech: bool,
    /// The scenario win that adds this to the deck (see
    /// [`crate::unlocks`]); `None` = always there. Set once at the top of a
    /// file, it covers every dilemma in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock: Option<crate::unlocks::Key>,
    /// Optional picture shown on the dilemma card, as a path under the
    /// content folder (`events/<name>.png`, 48x32 pixel art). Without one
    /// the GUI falls back to the first tag with art, then
    /// `events/default.png`. Presentation only: not serialized, so it is
    /// not part of [`Content::version`] and new art never breaks a save.
    #[serde(default, skip_serializing)]
    pub image: Option<String>,
    /// Two ministers who disagree about the facts (see
    /// [`crate::accounts`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub briefings: Option<crate::accounts::Briefings>,
    /// A secret briefing: you can't tell the country why you decided what
    /// you did (see [`crate::classified`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classified: Option<crate::classified::Classified>,
    pub options: Vec<Choice>,
    /// Filled in by the loader, not authored.
    #[serde(skip)]
    pub source: PathBuf,
}

fn default_weight() -> u32 {
    10
}
fn yes() -> bool {
    true
}

/// A starting scenario (`content/scenarios/*.toml`): a different Calder to
/// begin in. Each field overrides `world.toml` for games started with it;
/// values are absolute, so applying a scenario twice changes nothing.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    /// One line for the scenario picker.
    pub description: String,
    /// Opens the chronicle when the game starts.
    #[serde(default)]
    pub intro: String,
    /// Position in the picker, lowest first (ties by id).
    #[serde(default)]
    pub order: i32,
    /// How hard the start is, shown on the "choose your start" screen.
    #[serde(default)]
    pub difficulty: Difficulty,
    /// meter id -> starting value.
    #[serde(default)]
    pub start: BTreeMap<String, i32>,
    /// meter id -> drift (`per_turn`).
    #[serde(default)]
    pub per_turn: BTreeMap<String, i32>,
    /// meter id -> fail line (`fail_below`).
    #[serde(default)]
    pub fail_below: BTreeMap<String, i32>,
    /// minister id -> starting confidence.
    #[serde(default)]
    pub confidence: BTreeMap<String, i32>,
    /// Flags already set when the game starts.
    #[serde(default)]
    pub flags: Vec<String>,
    /// The game ends after this many quarters instead of every term.
    /// Needs a `goal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarters: Option<u32>,
    /// Quarters in a term, so an election can come early. Overrides
    /// `turns_per_term`, with enough `terms` to keep the game as long.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<u32>,
    /// The dilemma on your desk in the first quarter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens_with: Option<String>,
    /// What to achieve by the end (see [`crate::scenario`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
    /// The scenario to beat before this one can be picked; `None` = always
    /// open. Left out of the content version, like `unlock`: the ladder
    /// decides what can be started, not how it plays, so re-ordering it
    /// must not turn away anyone's save.
    #[serde(default, skip_serializing)]
    pub unlocked_by: Option<String>,
    /// How well `unlocked_by` must be beaten.
    #[serde(default, skip_serializing)]
    pub unlock: UnlockAt,
}

/// The result that opens the next scenario on the ladder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnlockAt {
    #[default]
    Met,
    Gold,
}

/// A scenario's goal, and an optional harder target worth a gold result.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Goal {
    /// Judged on top of the goal itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gold: Option<GoalTarget>,
    #[serde(flatten)]
    pub target: GoalTarget,
}

/// Conditions that must all hold when the scenario ends, on true values.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct GoalTarget {
    /// The target in a sentence, for the player.
    pub summary: String,
    /// Flags that must be set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags_all: Vec<String>,
    /// At most this many ministers may have resigned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_resignations: Option<u32>,
    /// Your own party must have won at least this many seats at the last
    /// election.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seats: Option<u32>,
    /// meter id -> where it must end up. Any other key lands here, so the
    /// validator reports a misspelt field as an unknown meter.
    #[serde(flatten)]
    pub meters: BTreeMap<String, GoalBound>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoalBound {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_least: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_most: Option<i32>,
}

/// How hard a starting scenario is, for the player choosing one. A label
/// only: the scenario's overrides are what make it hard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    /// "Easy", "Normal" or "Hard".
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DilemmaFile {
    /// For every dilemma in the file that doesn't name its own.
    #[serde(default)]
    unlock: Option<crate::unlocks::Key>,
    #[serde(default)]
    dilemma: Vec<Dilemma>,
    #[serde(default)]
    crisis: Vec<crate::crisis::CrisisDef>,
}

impl DilemmaFile {
    pub(crate) fn into_dilemmas(self) -> impl Iterator<Item = Dilemma> {
        let unlock = self.unlock;
        self.dilemma.into_iter().map(move |mut d| {
            d.unlock = d.unlock.or_else(|| unlock.clone());
            d
        })
    }
}

#[derive(Debug)]
pub struct ContentError {
    pub file: PathBuf,
    pub message: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file.display(), self.message)
    }
}

impl std::error::Error for ContentError {}

/// All loaded game content. Immutable once loaded.
#[derive(Debug, Clone)]
pub struct Content {
    pub world: World,
    pub dilemmas: Vec<Dilemma>,
    /// Every starting scenario, in picker order.
    pub scenarios: Vec<Scenario>,
    /// The scenario applied to `world` (see [`Content::with_scenario`]).
    /// `None` = `world.toml` as written.
    pub scenario: Option<String>,
    /// `history.toml`: how the history books remember a finished game
    /// (see [`crate::legacy`]). Text only, so not part of the version.
    pub history: crate::legacy::History,
    /// `own_memoir.toml`: what you can write about it yourself (see
    /// [`crate::own_memoir`]). Text only, so not part of the version.
    pub own_memoir: crate::own_memoir::OwnMemoir,
    /// `press.toml`: the papers that report each decision (see
    /// [`crate::press`]). Text only, so not part of the version.
    pub press: crate::press::Press,

    /// `voices.toml`: what people in the street say after a decision
    /// (see [`crate::voices`]). Text only, so not part of the version.
    pub voices: crate::voices::Voices,
    /// `leader.toml`: names, parties and portraits offered to the player
    /// (see [`crate::leader`]). Text only, so not part of the version,
    /// except for what the backgrounds change.
    pub leader_choices: crate::leader::LeaderChoices,
    /// The player's leader, once [`Content::with_leader`] has written them
    /// in. `None` = an unnamed one.
    pub leader: Option<crate::leader::Leader>,
    /// Whether the last leader has been written in, for a career that
    /// inherits their country (see [`Content::with_last_leader`]).
    pub names_last_leader: bool,
    /// What the player did before politics, by id (see
    /// [`Content::with_background`]). `None` = nothing that matters.
    pub background: Option<String>,
    /// The subjects games on this content leave out, by id (see
    /// [`Content::skipping`]).
    pub skipped: BTreeSet<String>,
    /// The player packs added to it (see [`Content::with_packs`]).
    pub packs: Vec<crate::packs::PackRef>,
    /// Pictures from those packs: a dilemma's `image`, and the file it is.
    pub art: BTreeMap<String, PathBuf>,
    /// The folder this content was loaded from (`None` for in-memory
    /// content). The validator checks referenced art exists under it.
    pub root: Option<PathBuf>,
    dilemma_index: HashMap<String, usize>,
    meter_index: HashMap<String, MeterRef>,
    /// The hidden trait records, in [`crate::electorate::TRAITS`] order.
    records: Vec<MeterDef>,
    /// The voters by type, region and wealth band.
    groups: Vec<crate::electorate::Group>,
    version: String,
    /// What a translation replaced (see [`crate::translation`]).
    pub(crate) english: std::sync::Arc<crate::translation::English>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterRef {
    Stat(usize),
    Faction(usize),
    /// A hidden trait record (see [`crate::electorate`]): never shown to
    /// the player as a number.
    Record(usize),
}

impl Content {
    /// Load `world.toml` and every `*.toml` under `dilemmas/` (recursively,
    /// in sorted order so loading is deterministic).
    pub fn load_dir(dir: impl AsRef<Path>) -> Result<Self, ContentError> {
        let dir = dir.as_ref();
        let world_path = dir.join("world.toml");
        let mut world: World = parse_file(&world_path)?;
        let questions_path = dir.join("question_time.toml");
        if questions_path.is_file() {
            world.question_time = parse_file(&questions_path)?;
        }
        let inquiry_path = dir.join("inquiry.toml");
        if inquiry_path.is_file() {
            world.inquiry = parse_file(&inquiry_path)?;
        }

        let mut files = Vec::new();
        collect_toml(&dir.join("dilemmas"), &mut files).map_err(|e| ContentError {
            file: dir.join("dilemmas"),
            message: e.to_string(),
        })?;
        files.sort();

        let mut dilemmas = Vec::new();
        for f in files {
            let mut parsed: DilemmaFile = parse_file(&f)?;
            world.crisis.append(&mut parsed.crisis);
            for mut d in parsed.into_dilemmas() {
                d.source = f.clone();
                dilemmas.push(d);
            }
        }

        let mut files = Vec::new();
        collect_toml(&dir.join("scenarios"), &mut files).map_err(|e| ContentError {
            file: dir.join("scenarios"),
            message: e.to_string(),
        })?;
        files.sort();
        let mut scenarios = Vec::new();
        for f in files {
            scenarios.push(parse_file::<Scenario>(&f)?);
        }
        let mut content = Self::from_parts(world, dilemmas);
        content.root = Some(dir.to_path_buf());
        content.set_scenarios(scenarios);
        let history_path = dir.join("history.toml");
        if history_path.is_file() {
            content.history = parse_file(&history_path)?;
        }
        let memoir_path = dir.join("own_memoir.toml");
        if memoir_path.is_file() {
            content.own_memoir = parse_file(&memoir_path)?;
        }
        let press_path = dir.join("press.toml");
        if press_path.is_file() {
            content.press = parse_file(&press_path)?;
            content.refresh_version();
        }
        let voices_path = dir.join("voices.toml");
        if voices_path.is_file() {
            content.voices = parse_file(&voices_path)?;
        }
        let leader_path = dir.join("leader.toml");
        if leader_path.is_file() {
            content.leader_choices = parse_file(&leader_path)?;
            content.refresh_version();
        }
        Ok(content)
    }

    /// Replace the scenario list (sorted into picker order). For tests and
    /// loaders; the version fingerprint follows.
    pub fn set_scenarios(&mut self, mut scenarios: Vec<Scenario>) {
        scenarios.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
        self.scenarios = scenarios;
        self.refresh_version();
    }

    pub fn scenario_def(&self, id: &str) -> Option<&Scenario> {
        self.scenarios.iter().find(|s| s.id == id)
    }

    /// The scenario in effect, if any.
    pub fn active_scenario(&self) -> Option<&Scenario> {
        self.scenario
            .as_deref()
            .and_then(|id| self.scenario_def(id))
    }

    /// This content with scenario `id` applied: its starting values, drift,
    /// fail lines, term and minister confidence written into `world`. The result
    /// has its own [`Content::version`], so saves and replays of a scenario
    /// game only load into the same scenario. Overrides naming unknown
    /// meters or ministers are ignored here; the validator reports them.
    pub fn with_scenario(&self, id: &str) -> Option<Content> {
        let sc = self.scenario_def(id)?.clone();
        let mut world = self.world.clone();
        if let Some(t) = sc.term.filter(|t| *t > 0) {
            // More terms, not a shorter game.
            world.game.terms = self.total_turns().div_ceil(t);
            world.game.turns_per_term = t;
        }
        for m in world.stats.iter_mut().chain(world.factions.iter_mut()) {
            if let Some(&v) = sc.start.get(&m.id) {
                m.start = v;
            }
            if let Some(&v) = sc.per_turn.get(&m.id) {
                m.per_turn = v;
            }
            if let Some(&v) = sc.fail_below.get(&m.id) {
                m.fail_below = Some(v);
            }
        }
        for a in &mut world.advisors {
            if let Some(&v) = sc.confidence.get(&a.id) {
                a.confidence = v;
            }
        }
        let mut out = Self::from_parts(world, self.dilemmas.clone());
        out.scenarios = self.scenarios.clone();
        out.history = self.history.clone();
        out.own_memoir = self.own_memoir.clone();
        out.press = self.press.clone();
        out.voices = self.voices.clone();
        out.leader_choices = self.leader_choices.clone();
        out.leader = self.leader.clone();
        out.names_last_leader = self.names_last_leader;
        out.background = self.background.clone();
        out.skipped = self.skipped.clone();
        out.packs = self.packs.clone();
        out.art = self.art.clone();
        out.english = self.english.clone();
        out.root = self.root.clone();
        out.scenario = Some(sc.id);
        out.refresh_version();
        Some(out)
    }

    /// Flags the active scenario sets at game start.
    pub fn start_flags(&self) -> &[String] {
        self.active_scenario()
            .map(|s| s.flags.as_slice())
            .unwrap_or(&[])
    }

    pub(crate) fn refresh_version(&mut self) {
        let active = self.scenario.as_deref();
        let english = &self.english;
        self.version = if english.dilemmas.is_empty() && english.crises.is_empty() {
            fingerprint(&self.world, &self.dilemmas, &self.scenarios, active)
        } else {
            // The language you play in changes no rule.
            let mut world = self.world.clone();
            for c in &mut world.crisis {
                if let Some(e) = english.crises.get(&c.id) {
                    c.clone_from(e);
                }
            }
            let plain = |d: &Dilemma| english.dilemmas.get(&d.id).unwrap_or(d).clone();
            let dilemmas: Vec<_> = self.dilemmas.iter().map(plain).collect();
            fingerprint(&world, &dilemmas, &self.scenarios, active)
        };
        // The papers' slants steer the newsroom, so they count too.
        if !self.press.paper.is_empty() {
            self.add_to_version(&serde_json::to_string(&self.press.paper).unwrap_or_default());
        }
        // So does what each background changes, but not its words.
        if !self.leader_choices.background.is_empty() {
            let backgrounds = &self.leader_choices.background;
            let rules: Vec<_> = (backgrounds.iter())
                .map(|b| (&b.id, &b.start, &b.confidence))
                .collect();
            self.add_to_version(&serde_json::to_string(&rules).unwrap_or_default());
        }
    }

    /// Fold `text` into the version.
    fn add_to_version(&mut self, text: &str) {
        let mut hash = u64::from_str_radix(&self.version, 16).unwrap_or(0);
        for b in text.bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.version = format!("{hash:016x}");
    }

    /// This content with one more `dilemmas/*.toml` file's worth, for trying
    /// out papers and crises that aren't in the game.
    pub fn with_file(mut self, src: &str) -> Result<Self, ContentError> {
        let mut parsed: DilemmaFile = toml::from_str(src).map_err(|e| ContentError {
            file: "extra.toml".into(),
            message: e.to_string(),
        })?;
        self.world.crisis.append(&mut parsed.crisis);
        for d in parsed.into_dilemmas() {
            self.add_dilemma(d);
        }
        self.refresh_version();
        Ok(self)
    }

    /// Add `d` to the deck. The caller refreshes the version.
    pub(crate) fn add_dilemma(&mut self, d: Dilemma) {
        let i = self.dilemmas.len();
        self.dilemma_index.entry(d.id.clone()).or_insert(i);
        self.dilemmas.push(d);
    }

    /// Build content from in-memory TOML strings (used by tests).
    pub fn from_strs(world: &str, dilemma_files: &[&str]) -> Result<Self, ContentError> {
        let mut world: World = toml::from_str(world).map_err(|e| ContentError {
            file: "world.toml".into(),
            message: e.to_string(),
        })?;
        let mut dilemmas = Vec::new();
        for (i, src) in dilemma_files.iter().enumerate() {
            let mut parsed: DilemmaFile = toml::from_str(src).map_err(|e| ContentError {
                file: format!("inline-{i}.toml").into(),
                message: e.to_string(),
            })?;
            world.crisis.append(&mut parsed.crisis);
            dilemmas.extend(parsed.into_dilemmas());
        }
        Ok(Self::from_parts(world, dilemmas))
    }

    fn from_parts(world: World, dilemmas: Vec<Dilemma>) -> Self {
        // First definition wins on duplicates; the validator reports them.
        let mut dilemma_index = HashMap::new();
        for (i, d) in dilemmas.iter().enumerate() {
            dilemma_index.entry(d.id.clone()).or_insert(i);
        }
        let mut meter_index = HashMap::new();
        for (i, m) in world.stats.iter().enumerate() {
            meter_index.entry(m.id.clone()).or_insert(MeterRef::Stat(i));
        }
        for (i, m) in world.factions.iter().enumerate() {
            meter_index
                .entry(m.id.clone())
                .or_insert(MeterRef::Faction(i));
        }
        let records = crate::electorate::record_defs();
        for (i, m) in records.iter().enumerate() {
            meter_index
                .entry(m.id.clone())
                .or_insert(MeterRef::Record(i));
        }
        let groups = crate::electorate::build_groups(&world);
        let version = fingerprint(&world, &dilemmas, &[], None);
        Self {
            world,
            dilemmas,
            scenarios: Vec::new(),
            scenario: None,
            history: Default::default(),
            own_memoir: Default::default(),
            press: Default::default(),
            voices: Default::default(),
            leader_choices: Default::default(),
            leader: None,
            names_last_leader: false,
            background: None,
            skipped: BTreeSet::new(),
            packs: Vec::new(),
            art: BTreeMap::new(),
            root: None,
            dilemma_index,
            meter_index,
            records,
            groups,
            version,
            english: Default::default(),
        }
    }

    /// A short, stable fingerprint of everything that affects play. Saves
    /// record it so a save made against different content is refused
    /// instead of silently misbehaving.
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn dilemma(&self, id: &str) -> Option<&Dilemma> {
        self.dilemma_index.get(id).map(|&i| &self.dilemmas[i])
    }

    /// The campaign promise that sets `flag`, if any.
    pub fn promise(&self, flag: &str) -> Option<&PromiseDef> {
        self.dilemmas
            .iter()
            .flat_map(|d| d.options.iter())
            .filter_map(|o| o.promise.as_ref())
            .find(|p| p.flag == flag)
    }

    pub fn meter(&self, id: &str) -> Option<&MeterDef> {
        match self.meter_index.get(id)? {
            MeterRef::Stat(i) => Some(&self.world.stats[*i]),
            MeterRef::Faction(i) => Some(&self.world.factions[*i]),
            MeterRef::Record(i) => Some(&self.records[*i]),
        }
    }

    /// The electorate, one entry per group with voters in it (see
    /// [`crate::electorate`]).
    pub fn groups(&self) -> &[crate::electorate::Group] {
        &self.groups
    }

    pub fn meter_ref(&self, id: &str) -> Option<MeterRef> {
        self.meter_index.get(id).copied()
    }

    /// Every meter the player knows about: stats, then factions. The hidden
    /// trait records are left out.
    pub fn meters(&self) -> impl Iterator<Item = &MeterDef> {
        self.world.stats.iter().chain(self.world.factions.iter())
    }

    /// How close to its fail line a meter has to be before one typical
    /// bad decision could cross it: the upper quartile of the hits the
    /// content's options deal it (immediate effects and callbacks), plus a
    /// quarter's drift when that drift runs toward the line. `None` for a
    /// meter without a fail line. Pure arithmetic over the content, so the
    /// warning is the same on every machine.
    pub fn danger_margin(&self, m: &MeterDef) -> Option<i32> {
        let toward = match (m.fail_below, m.fail_above) {
            (Some(_), _) => -1,
            (None, Some(_)) => 1,
            (None, None) => return None,
        };
        let mut hits: Vec<i32> = self
            .dilemmas
            .iter()
            .flat_map(|d| &d.options)
            .flat_map(|c| {
                (std::iter::once(&c.effects))
                    .chain(c.unexplained.iter().map(|u| &u.effects))
                    .chain(c.callbacks.iter().map(|cb| &cb.effects))
            })
            .filter_map(|e| e.get(&m.id))
            .filter(|v| v.signum() == toward)
            .map(|v| v.abs())
            .collect();
        hits.sort_unstable();
        let typical = match hits.len() {
            0 => DEFAULT_DANGER_MARGIN,
            n => hits[(n * 3 / 4).min(n - 1)],
        };
        let drift = if m.per_turn.signum() == toward && m.drift_every <= 1 {
            m.per_turn.abs()
        } else {
            0
        };
        Some(typical.max(1) + drift)
    }

    pub fn advisor(&self, id: &str) -> Option<&AdvisorDef> {
        self.world.advisors.iter().find(|a| a.id == id)
    }

    pub fn total_turns(&self) -> u32 {
        self.world.game.turns_per_term * self.world.game.terms
    }
}

fn parse_file<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, ContentError> {
    let text = std::fs::read_to_string(path).map_err(|e| ContentError {
        file: path.to_path_buf(),
        message: e.to_string(),
    })?;
    toml::from_str(&text).map_err(|e| ContentError {
        file: path.to_path_buf(),
        message: e.to_string(),
    })
}

pub(crate) fn collect_toml(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_toml(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
    Ok(())
}

/// FNV-1a (64-bit) over the canonical JSON of the world and every dilemma,
/// sorted by id, then the scenarios and the active one. Struct fields
/// serialise in declaration order and all maps are `BTreeMap`s, so this is
/// deterministic across runs and platforms. With no scenarios it hashes
/// exactly what it did before scenarios existed.
fn fingerprint(
    world: &World,
    dilemmas: &[Dilemma],
    scenarios: &[Scenario],
    active: Option<&str>,
) -> String {
    let mut sorted: Vec<&Dilemma> = dilemmas.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(serde_json::to_string(world).unwrap_or_default().as_bytes());
    for d in sorted {
        feed(&[0]);
        feed(serde_json::to_string(d).unwrap_or_default().as_bytes());
    }
    for s in scenarios {
        feed(&[1]);
        feed(serde_json::to_string(s).unwrap_or_default().as_bytes());
    }
    if let Some(id) = active {
        feed(&[2]);
        feed(id.as_bytes());
    }
    format!("{hash:016x}")
}
