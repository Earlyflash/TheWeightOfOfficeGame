//! The turn engine. Pure and deterministic: given content + seed + the same
//! sequence of choices, it always produces the same game. No I/O here.

use crate::capital::Spend;
use crate::content::{
    Advice, AdvisorDef, Agenda, Callback, Choice, Content, Delayed, Dilemma, Effects, MeterDef,
    MeterRef, PartyDef, PollBy, PollTier, PromiseDef, Requirements, Stance, SuccessorDef,
    Temperament, UrgentDef,
};
use crate::election::{self, Count, RegionResult, Shift};
use crate::electorate::{RECORD_START, TRAITS};
use crate::evenings::Decider;
use crate::inheritance::{self, Inheritance, inherited};
use crate::newsroom::PressError;
use crate::replay::Action;
use crate::rng::Rng;
use crate::scenario::ScenarioResult;
use crate::unlocks::Unlocks;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Ending {
    /// A meter crossed a fail line.
    Collapse { meter: String, text: String },
    /// Voted out at the end of a term.
    LostElection { term: u32, share: f32 },
    /// Too many ministers resigned.
    CabinetCollapse { resigned: Vec<String> },
    /// Served every term. The "win".
    Retired { terms: u32 },
    /// Lost the election of `term` but kept `seats`, and chose to lead the
    /// opposition (#205). For now the story stops after the first decision
    /// on the opposition benches.
    Opposition { term: u32, seats: u32 },
    /// Still in office when a scenario with a goal ran out of quarters
    /// (see [`crate::scenario`]).
    Scenario {
        quarters: u32,
        result: ScenarioResult,
    },
}

impl Ending {
    pub fn is_win(&self) -> bool {
        match self {
            Ending::Retired { .. } => true,
            Ending::Scenario { result, .. } => *result != ScenarioResult::Failed,
            _ => false,
        }
    }

    /// Short machine-friendly cause, used for balance reports.
    pub fn cause(&self) -> String {
        match self {
            Ending::Collapse { meter, .. } => format!("collapse:{meter}"),
            Ending::LostElection { term, .. } => format!("lost_election:term{term}"),
            Ending::CabinetCollapse { .. } => "cabinet_collapse".into(),
            Ending::Retired { .. } => "retired".into(),
            Ending::Opposition { .. } => "opposition".into(),
            Ending::Scenario { result, .. } => format!("scenario:{}", result.as_str()),
        }
    }
}

/// The word for an average lean (-3 left .. +3 right).
pub fn lean_label(lean: f32) -> &'static str {
    match lean {
        l if l <= -1.5 => "Left",
        l if l <= -0.5 => "Centre-left",
        l if l < 0.5 => "Centrist",
        l if l < 1.5 => "Centre-right",
        _ => "Right",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElectionResult {
    pub term: u32,
    pub share: f32,
    pub won: bool,
    /// faction id -> approval at the time of the vote
    pub breakdown: BTreeMap<String, i32>,
    /// Votes, seats and the government that came of them. Absent in saves
    /// from before parties existed.
    #[serde(default)]
    pub count: Option<Count>,
    /// How each region voted, in content order (empty when the world has no
    /// regions, or in saves from before regions existed).
    #[serde(default)]
    pub regions: Vec<RegionResult>,
    /// Each voter group's vote share for you, 0-100, in
    /// [`Content::groups`](crate::Content::groups) order (empty in saves
    /// from before groups voted).
    #[serde(default)]
    pub groups: Vec<f32>,
    /// No party won a majority alone, so you chose how to govern (see
    /// [`Game::form_government`]).
    #[serde(default)]
    pub hung: bool,
}

/// Every meter and the projected vote at one point in the game, for the
/// end-of-run charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub turn: u32,
    /// meter id -> value
    pub values: BTreeMap<String, i32>,
    /// Your projected share of the vote (no swing), 0-100.
    pub vote: f32,
    /// Ministers who had resigned by then.
    #[serde(default)]
    pub resignations: u32,
    /// How long the log was then, so the entries between two snapshots are
    /// what moved the meters in between. 0 in saves made before it existed.
    #[serde(default)]
    pub log_len: usize,
}

/// How a meter moved over the last quarter (see [`Game::last_quarter`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuarterChange {
    /// The net change since the start of the previous turn.
    pub delta: i32,
    /// The logged events that moved it: (what happened, by how much), oldest
    /// first.
    pub moves: Vec<(String, i32)>,
    /// The part of `delta` no logged event explains: the steady drift, or
    /// clamping at the ends of the scale.
    pub unexplained: i32,
}

/// A past decision, as the player would recognise it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub turn: u32,
    pub dilemma: String,
    pub title: String,
    pub choice: String,
    /// The option's label in English, when `choice` is a translation of it
    /// (see [`crate::translation`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
    /// Not your decision: your deputy took it while you were away, or the
    /// minister in `by` did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deputy: bool,
    /// The minister who took it on an evening you took another paper (see
    /// [`crate::evenings`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

impl Origin {
    /// The decision as the log records it.
    pub fn log_text(&self) -> String {
        match &self.by {
            Some(name) => format!("{}: {} (decided by {name})", self.title, self.choice),
            None => format!("{}: {}", self.title, self.choice),
        }
    }

    /// What a later consequence is "because of": the dilemma's title, and
    /// the minister who decided it if you left it to them.
    pub fn cause(&self) -> String {
        match &self.by {
            Some(name) => format!("{}, decided by {name}", self.title),
            None => self.title.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Scheduled {
    due: u32,
    delayed: Delayed,
    origin: Origin,
    /// Who argued against the decision, as seat ids paired with the
    /// person who held the seat then (see [`Game::holder_key`]), for "proven
    /// right" when the consequence lands and hurts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    warned: Vec<String>,
    /// Who argued for it, the same way: they lose face when a warner is
    /// proven right.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    backed: Vec<String>,
}

/// A minister who argued against a decision whose delayed consequence has
/// now landed badly, and says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenRight {
    /// The seat (advisor id) they hold now.
    pub advisor: String,
    pub name: String,
    pub role: String,
    /// Their line, from the seat's `proven_right` pool.
    pub quote: String,
}

/// A consequence announced for a named month (see [`Game::upcoming`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Upcoming {
    pub turn: u32,
    pub month: u32,
    /// Title of the dilemma whose decision set it in motion.
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub turn: u32,
    pub text: String,
    pub changes: Effects,
    /// Set when this entry is an echo of an earlier decision.
    #[serde(default)]
    pub origin: Option<Origin>,
    /// Ministers who warned against that decision and were proven right
    /// (delayed consequences that hurt only; see [`ProvenRight`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proven_right: Vec<ProvenRight>,
}

/// One explained consequence: what moved and why.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Consequence {
    pub meter: String,
    pub delta: i32,
    pub why: String,
}

/// How a minister took your decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CabinetReaction {
    pub advisor: String,
    pub delta: i32,
    pub resigned: bool,
}

/// A replacement minister taking over a vacated seat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Appointment {
    /// The ministry (advisor id) they take over.
    pub advisor: String,
    pub name: String,
    pub role: String,
    pub bio: String,
    /// Who they replace.
    pub replaces: String,
}

/// Everything that happened as a result of one choice, for the UI to show.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnReport {
    /// The dilemma this turn dealt with (decided or put off), for the
    /// front page's picture. Empty in reports from older saves.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dilemma: String,
    pub outcome: String,
    /// Net change per meter caused directly by the choice (incl. callbacks).
    pub changes: Effects,
    /// The direct consequences of the choice, each with its reason.
    pub consequences: Vec<Consequence>,
    /// Extra consequences triggered because of earlier decisions.
    pub callbacks: Vec<LogEntry>,
    /// Ministers' confidence changes, and resignations.
    pub cabinet: Vec<CabinetReaction>,
    /// Replacement ministers appointed after resignations.
    #[serde(default)]
    pub appointments: Vec<Appointment>,
    /// Things that happened while the clock advanced (delayed effects...).
    pub events: Vec<LogEntry>,
    pub election: Option<ElectionResult>,
    pub ending: Option<Ending>,
    /// True when this turn put the dilemma off ("Sleep on it") instead of
    /// deciding it.
    #[serde(default)]
    pub deferred: bool,
    /// True when the decision was a returning deferred dilemma, whose
    /// losses had grown while it waited.
    #[serde(default)]
    pub escalated: bool,
    /// True when an urgent dilemma's timer ran out and its default option
    /// was taken for you.
    #[serde(default)]
    pub timed_out: bool,
    /// The cabinet vote that made this decision, if you put it to one
    /// (see [`crate::vote`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vote: Option<crate::vote::CabinetVote>,
    /// Political capital you spent on this decision (see
    /// [`crate::capital`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend: Option<Spend>,
    /// How the papers reported the decision (see [`crate::press`]). Empty
    /// when it was put off or there is no `press.toml`.
    #[serde(default)]
    pub papers: Vec<crate::press::FrontPage>,
    /// Who the street quotes on this turn (see [`Game::street_voices`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<crate::voices::Heard>,
    /// Lines in the papers and on the street that point to the facts behind
    /// the next dilemma (see [`crate::clues`]). Show their `text` without
    /// saying what they are, and never `noticed`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clues: Vec<crate::clues::Clue>,
    /// The by-election this decision was about, now counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byelection: Option<crate::byelection::Byelection>,
    /// You were away (an `away` option): your deputy decided the next
    /// dilemma too. Its net effects are already in `changes`, its events,
    /// cabinet moves and any election in the rest of this report; its
    /// direct consequences are in the memo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deputy: Option<DeputyMemo>,
    /// Notes from the ministers who decided the papers you didn't take (see
    /// [`crate::evenings`]). Folded into the rest of the report as the
    /// deputy's is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delegated: Vec<DeputyMemo>,
}

/// What your deputy decided while you were away, or a minister on an evening
/// you took another paper, in their own words.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeputyMemo {
    /// The seat (advisor id) of the deputy.
    pub advisor: String,
    /// The deputy's name.
    pub name: String,
    pub temperament: Temperament,
    /// The memo's heading (`title` of `[deputy]` or `[evenings]`).
    pub heading: String,
    /// The dilemma they decided and the option they took.
    pub dilemma: String,
    pub choice: String,
    /// Their memo, from the `memos` of `[deputy]` or `[evenings]`.
    pub memo: String,
    /// The decision's outcome text.
    pub outcome: String,
    /// What their decision changed, incl. callbacks (also counted in the
    /// report's `changes`).
    pub changes: Effects,
    /// Its direct consequences, each with its reason.
    pub consequences: Vec<Consequence>,
}

/// One number as a poll measured it: a best guess and the range the true
/// value is guaranteed to lie in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PollReading {
    pub estimate: f32,
    pub low: f32,
    pub high: f32,
}

/// The result of a commissioned opinion poll.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Poll {
    /// Turn the poll was taken.
    pub turn: u32,
    /// Id of the [`PollTier`] used.
    pub tier: String,
    pub margin: f32,
    /// faction id -> measured approval
    pub factions: BTreeMap<String, PollReading>,
    /// How the sample was broken down.
    #[serde(default, skip_serializing_if = "PollBy::is_nation")]
    pub by: PollBy,
    /// region or wealth band id -> measured approval there, when broken down.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cells: BTreeMap<String, PollReading>,
    /// Measured vote share if an election were held that day.
    pub vote: PollReading,
    /// Whether you would form a government at the poll's low, central and
    /// high readings.
    #[serde(default)]
    pub governs: [bool; 3],
    /// What the poll actually cost.
    pub cost: Effects,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollError {
    GameOver,
    UnknownTier,
    /// This world's pollsters don't break a sample down that way.
    UnknownBreakdown,
    /// Only one poll per turn.
    AlreadyPolled,
    /// This tier can be used again in this many turns.
    Cooldown(u32),
    /// Paying would push a meter over its fail line.
    CannotAfford,
}

impl std::fmt::Display for PollError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PollError::GameOver => write!(f, "the game is over"),
            PollError::UnknownTier => write!(f, "no such poll"),
            PollError::UnknownBreakdown => write!(f, "the pollsters don't offer that"),
            PollError::AlreadyPolled => write!(f, "already polled this turn"),
            PollError::Cooldown(1) => write!(f, "available next turn"),
            PollError::Cooldown(n) => write!(f, "available in {n} turns"),
            PollError::CannotAfford => write!(f, "can't afford it"),
        }
    }
}

impl std::error::Error for PollError {}

/// Why a reshuffle can't happen right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReshuffleError {
    GameOver,
    /// Reshuffles are switched off (`cabinet.reshuffles_per_term = 0`).
    Off,
    /// Only between decisions, with a dilemma on the desk.
    NotNow,
    /// This term's reshuffles are used up.
    UsedThisTerm,
    UnknownMinister,
    /// The seat is empty.
    Vacant,
    /// Nobody is lined up to take the seat.
    NoReplacement,
    /// Paying would push a meter over its fail line.
    CannotAfford,
    /// The chosen replacement is not (or no longer) in line for the seat.
    NotACandidate,
    /// A swap needs two different seats.
    SameSeat,
    /// The grudge from being moved would make a minister resign.
    WouldResign,
    /// A paper on the desk is about them.
    OnDesk,
}

impl std::fmt::Display for ReshuffleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReshuffleError::GameOver => write!(f, "the game is over"),
            ReshuffleError::Off => write!(f, "reshuffles are switched off"),
            ReshuffleError::NotNow => write!(f, "not while a decision is being made"),
            ReshuffleError::UsedThisTerm => write!(f, "you have already reshuffled this term"),
            ReshuffleError::UnknownMinister => write!(f, "no such minister"),
            ReshuffleError::Vacant => write!(f, "the seat is empty"),
            ReshuffleError::NoReplacement => write!(f, "nobody is lined up to replace them"),
            ReshuffleError::CannotAfford => write!(f, "can't afford the fallout"),
            ReshuffleError::NotACandidate => write!(f, "they are not in line for that seat"),
            ReshuffleError::SameSeat => write!(f, "pick two different ministers"),
            ReshuffleError::WouldResign => write!(f, "being moved would make them resign"),
            ReshuffleError::OnDesk => write!(f, "the paper on your desk is about them"),
        }
    }
}

/// Why [`Game::appoint_instead`] was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppointError {
    GameOver,
    /// The seat wasn't just filled after a resignation, or the next
    /// decision has been taken since.
    NotOpen,
    /// The chosen replacement is not in line for the seat.
    NotACandidate,
}

impl std::fmt::Display for AppointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppointError::GameOver => write!(f, "the game is over"),
            AppointError::NotOpen => write!(f, "that appointment is already settled"),
            AppointError::NotACandidate => write!(f, "they are not in line for that seat"),
        }
    }
}

impl std::error::Error for AppointError {}

impl std::error::Error for ReshuffleError {}

/// A minister sacked in a reshuffle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sacking {
    pub turn: u32,
    /// The seat (advisor id).
    pub advisor: String,
    /// Which holder of the seat went: 0 = the original minister.
    pub holder: u32,
    pub name: String,
}

/// Two ministers swapped departments on Reshuffle night.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Swap {
    pub turn: u32,
    /// The two seats (advisor ids), as asked for.
    pub seats: [String; 2],
}

/// Who sits in a seat after Reshuffle night moved them there: the
/// `holder`th holder of `seat` is the person who was the `nth` holder of
/// `home` (0 = that seat's original minister). Later entries win.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seated {
    pub seat: String,
    pub holder: u32,
    pub home: String,
    pub nth: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameError {
    GameOver,
    NoDilemma,
    InvalidOption(usize),
    /// This dilemma can't be put off (see [`Game::can_defer`]).
    CannotDefer,
    /// This dilemma can't be put to a cabinet vote (see
    /// [`Game::can_put_to_cabinet`]).
    CannotVote,
    /// The pending dilemma has no breaking-news timer.
    NotUrgent,
    /// No hung parliament is waiting for a government.
    NotForming,
    /// That government can't be formed (see [`Game::can_form`]).
    InvalidGovernment,
    /// Leading the opposition isn't on offer (see
    /// [`Game::can_lead_opposition`]).
    NoOpposition,
    /// Political capital can't be spent like that (see
    /// [`Game::can_spend`]).
    CannotSpend,
    /// That minister gave no account of the pending dilemma (see
    /// [`Game::back`]).
    CannotBack,
    /// That minister can't be asked to put it in writing (see
    /// [`Game::can_ask_in_writing`]).
    CannotAskInWriting,
    /// That paper isn't on your desk, or you are committed to the open one
    /// (see [`Game::open_paper`]).
    CannotOpen,
}

impl std::fmt::Display for GameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameError::GameOver => write!(f, "the game is over"),
            GameError::NoDilemma => write!(f, "no dilemma is pending"),
            GameError::InvalidOption(i) => write!(f, "option {i} is not available"),
            GameError::CannotDefer => write!(f, "this decision can't be put off"),
            GameError::CannotVote => write!(f, "this decision can't be put to cabinet"),
            GameError::NotUrgent => write!(f, "this decision has no time limit"),
            GameError::NotForming => write!(f, "no government is being formed"),
            GameError::InvalidGovernment => write!(f, "that government can't be formed"),
            GameError::NoOpposition => write!(f, "leading the opposition is not on offer"),
            GameError::CannotBack => write!(f, "that minister gave no account of this"),
            GameError::CannotAskInWriting => {
                write!(f, "that minister can't be asked to put this in writing")
            }
            GameError::CannotOpen => write!(f, "that paper can't be opened now"),
            GameError::CannotSpend => write!(f, "political capital can't be spent on this"),
        }
    }
}

impl std::error::Error for GameError {}

/// Serializable game state. A save game is this struct plus the content
/// version and a format number; see [`crate::save`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    /// The seed this game was started with (for replays and bug reports).
    #[serde(default)]
    pub seed: u64,
    /// The starting scenario (see [`Content::with_scenario`]); `None` =
    /// `world.toml` as written, as in saves made before scenarios.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    /// The player's leader (see [`crate::leader`]). Cosmetic; `None` in
    /// games started without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader: Option<crate::leader::Leader>,
    /// What the player did before politics (see [`crate::background`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// The subjects this game leaves out (see [`crate::subjects`]).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub skipped: BTreeSet<String>,
    /// The player packs it is played with (see [`crate::packs`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<crate::packs::PackRef>,
    /// The scenario wins this game was started with, which decide what
    /// extra content is in it (see [`crate::unlocks`]). `None` = everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlocks: Option<Unlocks>,
    /// The career this one follows, when it started in the country another
    /// left behind (see [`crate::inheritance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inheritance: Option<Inheritance>,
    /// 0-based turn counter.
    pub turn: u32,
    pub values: BTreeMap<String, i32>,
    /// advisor id -> confidence in you (0-100)
    pub confidence: BTreeMap<String, i32>,
    /// advisors who have resigned, in order
    pub resigned: Vec<String>,
    /// minister (see [`Game::holder_key`]) -> times a warning of theirs
    /// came true: a delayed consequence of a decision they argued against
    /// landed and hurt.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub proven_right: BTreeMap<String, u32>,
    /// Sum of the `lean` of every decision taken.
    pub lean_total: i32,
    pub flags: BTreeSet<String>,
    /// dilemma id -> turn it last fired
    pub seen: BTreeMap<String, u32>,
    pub current: Option<String>,
    /// Every paper on the desk, `current` among them, when there is more
    /// than one (see [`crate::evenings`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evening: Vec<String>,
    pub elections: Vec<ElectionResult>,
    pub ending: Option<Ending>,
    pub log: Vec<LogEntry>,
    /// Every decision taken, in order.
    pub history: Vec<Origin>,
    /// Who spoke on the decisions you took yourself, for your memoirs (see
    /// [`crate::own_memoir`]). Empty in saves made before it existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heard: Vec<crate::own_memoir::Heard>,
    /// Every poll commissioned, oldest first.
    #[serde(default)]
    pub polls: Vec<Poll>,
    /// advisor id -> quarters in a row below `cabinet.disloyal_below`
    #[serde(default)]
    pub low_quarters: BTreeMap<String, u32>,
    /// advisor id -> quarters in a row at or above `cabinet.loyal_above`
    #[serde(default)]
    pub high_quarters: BTreeMap<String, u32>,
    /// advisor id -> hidden personal agenda, drawn at game start. Missing
    /// (e.g. an older save) means loyalist.
    #[serde(default)]
    pub agendas: BTreeMap<String, Agenda>,
    /// advisor id -> successors appointed to that seat so far.
    #[serde(default)]
    pub appointed: BTreeMap<String, u32>,
    /// advisor id -> which of the seat's `successors` (by index) each
    /// appointee was, in order. Missing or short (older saves) means they
    /// came in the order the content lists them.
    #[serde(default)]
    pub picks: BTreeMap<String, Vec<u32>>,
    /// Ministers sacked in reshuffles, oldest first.
    #[serde(default)]
    pub sacked: Vec<Sacking>,
    /// Ministers who left without resigning or being sacked (a delayed
    /// effect's `leaves`), oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub departed: Vec<Sacking>,
    /// Reshuffle night swaps, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<Swap>,
    /// Questions put to a cabinet vote, oldest first (see [`crate::vote`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub votes: Vec<crate::vote::CabinetVote>,
    /// Who sits where after swaps (see [`Seated`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seated: Vec<Seated>,
    /// Every player action, in order, for replays (see [`crate::replay`]).
    /// Empty in saves made before replays existed.
    #[serde(default)]
    pub actions: Vec<Action>,
    /// The meters at the start of each turn (index = turn), the last entry
    /// being the state at the end of the game once it is over. Empty in
    /// saves made before it existed; [`Game::snapshot_turns`] fills on.
    #[serde(default)]
    pub trend: Vec<Snapshot>,
    /// Dilemmas put off with "Sleep on it" and not yet decided. Each comes
    /// back escalated and can't be put off again.
    #[serde(default)]
    pub deferred: BTreeSet<String>,
    /// paper id -> goodwill towards you (see [`crate::newsroom`]); missing
    /// means 0.
    #[serde(default)]
    pub press_goodwill: BTreeMap<String, i32>,
    /// Stories the papers have run, oldest first.
    #[serde(default)]
    pub stories: Vec<crate::newsroom::StoryRun>,
    /// Press moves you have made, oldest first.
    #[serde(default)]
    pub press_moves: Vec<crate::newsroom::MoveTaken>,
    /// A hung parliament is waiting for you to form a government (see
    /// [`Game::form_government`]); no dilemma is pending meanwhile.
    #[serde(default)]
    pub forming: bool,
    /// Seats (advisor ids) filled by a resignation since the last decision,
    /// where you may still appoint someone else in line instead (see
    /// [`Game::appoint_instead`]).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub appointing: BTreeSet<String>,
    /// You lost an election and chose to lead the opposition (see
    /// [`Game::lead_opposition`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opposition: bool,
    /// Headlines, article openings and street lines used so far, so none
    /// comes back before its pool runs out (see [`crate::rotation`]).
    #[serde(default, skip_serializing_if = "crate::rotation::Aired::is_empty")]
    pub aired: crate::rotation::Aired,
    /// Your record when the street last spoke, so the next voices come from
    /// where it has moved people since. Empty: every trait at its start.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub street_records: BTreeMap<String, i32>,
    /// The voice lines heard so far, oldest first, so nobody is quoted again
    /// too soon.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub street_heard: Vec<usize>,
    /// Political capital in hand (see [`crate::capital`]).
    #[serde(default)]
    pub capital: u32,
    /// Every change to it, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capital_log: Vec<crate::capital::CapitalChange>,
    /// policy id -> where it stands, for the policies you have changed (see
    /// [`crate::policies`]); the rest are at their starting level.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub policies: BTreeMap<String, crate::policies::PolicySetting>,
    /// Every question you answered in the chamber, oldest first (see
    /// [`crate::questions`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<crate::questions::Asked>,
    /// The inquiry into one of your decisions, once it has opened (see
    /// [`crate::inquiry`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inquiry: Option<crate::inquiry::InquiryRun>,
    /// The great project you put your name to (see [`crate::projects`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<crate::projects::ProjectRun>,
    /// You looked at the great projects and wanted none of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub project_declined: bool,
    /// The minister whose account of the pending dilemma you back so far
    /// (see [`crate::accounts`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backing: Option<String>,
    /// dilemma id -> the account of it you asked for in writing, until you
    /// decide it (see [`Game::ask_in_writing`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, crate::accounts::Note>,
    /// Decisions taken on conflicting accounts, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<crate::accounts::Conflict>,
    /// Decisions whose reason you kept from the country, oldest first (see
    /// [`crate::classified`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<crate::classified::Kept>,
    /// dilemma id -> which account of it is true, from when it reaches the
    /// desk until you decide it (see [`crate::clues`]). Never show it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub facts: BTreeMap<String, crate::clues::Fact>,
    /// advisor id -> times overruled, less times heeded, since they last
    /// leaked (see [`crate::leaks`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overruled: BTreeMap<String, u32>,
    /// The turn of the latest anonymous leak.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_leak: Option<u32>,
    /// Your hidden record on each trait your decisions have touched (see
    /// [`crate::electorate`]). A trait that isn't here, as in saves from
    /// before records existed, stands at its start.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub records: BTreeMap<String, i32>,
    /// The last two quarters' figures, for the statistics bureau's bulletin
    /// (see [`crate::bureau`]).
    #[serde(default)]
    pub bureau: Vec<crate::bureau::Quarter>,
    /// Every crisis so far, oldest first; only the last can be running
    /// (see [`crate::crisis`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crises: Vec<crate::crisis::CrisisRun>,
    /// Every by-election so far, oldest first (see [`crate::byelection`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub byelections: Vec<crate::byelection::Byelection>,
    scheduled: Vec<Scheduled>,
    /// (due turn, dilemma id)
    queued: Vec<(u32, String)>,
    pub(crate) rng: Rng,
}

pub struct Game {
    pub content: Arc<Content>,
    pub state: GameState,
}

impl Game {
    /// A game with everything unlocked, as bots and `polsim` play.
    pub fn new(content: Arc<Content>, seed: u64) -> Self {
        Self::with_unlocks(content, seed, None)
    }

    /// A game with only the extra content that `unlocks` opens (`None` =
    /// all of it).
    pub fn with_unlocks(content: Arc<Content>, seed: u64, unlocks: Option<Unlocks>) -> Self {
        Self::start(content, seed, unlocks, None)
    }

    /// The start of every game. `inheritance` needs content with an
    /// `[inheritance]` block (see [`Game::inheriting`]).
    pub(crate) fn start(
        content: Arc<Content>,
        seed: u64,
        unlocks: Option<Unlocks>,
        inheritance: Option<Inheritance>,
    ) -> Self {
        let content = Content::for_inheritance(content, inheritance.as_ref());
        let inherits = inheritance.as_ref().zip(content.world.inheritance.as_ref());
        let mut values: BTreeMap<_, _> = match inherits {
            Some((i, cfg)) => i.start_values(cfg, &content),
            None => content.meters().map(|m| (m.id.clone(), m.start)).collect(),
        };
        let mut confidence = content
            .world
            .advisors
            .iter()
            .map(|a| (a.id.clone(), a.confidence))
            .collect();
        let agendas = draw_agendas(&content, seed);
        let mut flags: BTreeSet<String> = content.start_flags().iter().cloned().collect();
        let mut intro = content.active_scenario().map(|s| s.intro.clone());
        if let Some((i, cfg)) = inherits {
            flags.extend(i.standing(cfg).map(|c| inherited(&c.flag)));
            flags.insert(inheritance::COUNTRY.to_string());
            intro = Some(cfg.intro.replace("{years}", &cfg.years.to_string()));
        }
        let past = (content.active_background()).map(|b| {
            crate::background::begin(b, &content, &mut values, &mut confidence, &mut flags)
        });
        // A scenario's opening dilemma is a followup due at once.
        let queued = content
            .active_scenario()
            .and_then(|s| s.opens_with.clone())
            .map(|id| (0, id))
            .into_iter()
            .collect();
        let log = intro
            .filter(|text| !text.trim().is_empty())
            .map(|text| LogEntry {
                turn: 0,
                text,
                changes: Effects::new(),
                origin: None,
                proven_right: Vec::new(),
            })
            .into_iter()
            .chain(past)
            .chain(goal_entry(&content))
            .collect();
        let mut game = Self {
            state: GameState {
                seed,
                scenario: content.scenario.clone(),
                leader: content.leader.clone(),
                background: content.active_background().map(|b| b.id.clone()),
                skipped: content.skipped.clone(),
                packs: content.packs.clone(),
                unlocks,
                inheritance,
                turn: 0,
                values,
                confidence,
                resigned: Vec::new(),
                proven_right: BTreeMap::new(),
                lean_total: 0,
                flags,
                seen: BTreeMap::new(),
                current: None,
                evening: Vec::new(),
                elections: Vec::new(),
                ending: None,
                log,
                history: Vec::new(),
                heard: Vec::new(),
                polls: Vec::new(),
                low_quarters: BTreeMap::new(),
                high_quarters: BTreeMap::new(),
                agendas,
                appointed: BTreeMap::new(),
                picks: BTreeMap::new(),
                sacked: Vec::new(),
                departed: Vec::new(),
                swaps: Vec::new(),
                votes: Vec::new(),
                seated: Vec::new(),
                actions: Vec::new(),
                trend: Vec::new(),
                deferred: BTreeSet::new(),
                press_goodwill: BTreeMap::new(),
                stories: Vec::new(),
                press_moves: Vec::new(),
                forming: false,
                appointing: BTreeSet::new(),
                opposition: false,
                aired: Default::default(),
                street_records: BTreeMap::new(),
                street_heard: Vec::new(),
                capital: content.world.capital.start.min(content.world.capital.max),
                capital_log: Vec::new(),
                policies: BTreeMap::new(),
                asked: Vec::new(),
                inquiry: None,
                project: None,
                project_declined: false,
                backing: None,
                notes: BTreeMap::new(),
                conflicts: Vec::new(),
                kept: Vec::new(),
                facts: BTreeMap::new(),
                overruled: BTreeMap::new(),
                last_leak: None,
                records: BTreeMap::new(),
                bureau: Vec::new(),
                crises: Vec::new(),
                byelections: Vec::new(),
                scheduled: Vec::new(),
                queued,
                rng: Rng::new(seed),
            },
            content,
        };
        game.draw_next(&mut Vec::new());
        game.snapshot_turns();
        game
    }

    /// The meters and projected vote now.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            turn: self.state.turn,
            values: self.meter_values(),
            vote: self.projected_election(0.0).yours().votes,
            resignations: self.state.resigned.len() as u32,
            log_len: self.state.log.len(),
        }
    }

    /// A meter's value at the start of each of the last `n` turns, ending
    /// with its value now (oldest first). Shorter early in the game.
    pub fn recent_values(&self, meter: &str, n: usize) -> Vec<i32> {
        let mut v: Vec<i32> = self
            .state
            .trend
            .iter()
            .filter_map(|s| s.values.get(meter).copied())
            .collect();
        // While a turn is in play its snapshot is the current state; once
        // the game is over the last snapshot is the final state too. On a
        // crisis turn you have already decided the ordinary paper since.
        if v.is_empty() || self.crisis_turn() {
            v.push(self.value(meter));
        }
        let skip = v.len().saturating_sub(n);
        v.split_off(skip)
    }

    /// How `meter` moved between the start of the previous turn and the
    /// start of this one, and which logged events moved it. `None` on the
    /// first turn.
    pub fn last_quarter(&self, meter: &str) -> Option<QuarterChange> {
        let mut trend: Vec<&Snapshot> = self.state.trend.iter().collect();
        // On a crisis turn, count from the start of the turn it is part of.
        let extra = self.crisis_turn().then(|| self.snapshot());
        trend.extend(&extra);
        let n = trend.len();
        if n < 2 {
            return None;
        }
        let now = trend[n - 1];
        // Quiet turns with no dilemma are filled with copies of the state
        // that followed them; look past those to the last real turn start.
        let before = trend[..n - 1]
            .iter()
            .rev()
            .find(|s| s.log_len != now.log_len || s.values != now.values)
            .unwrap_or(&trend[n - 2]);
        let delta = now.values.get(meter)? - before.values.get(meter)?;
        let range = before.log_len.min(now.log_len)..now.log_len.min(self.state.log.len());
        let moves: Vec<(String, i32)> = self.state.log[range]
            .iter()
            .filter_map(|e| {
                let d = e.changes.get(meter).copied().unwrap_or(0);
                (d != 0).then(|| (e.text.clone(), d))
            })
            .collect();
        let explained: i32 = moves.iter().map(|(_, d)| d).sum();
        Some(QuarterChange {
            delta,
            moves,
            unexplained: delta - explained,
        })
    }

    /// Bring `trend` up to the current turn, and once the game is over make
    /// its last entry the final state. Reads state only; no randomness.
    pub(crate) fn snapshot_turns(&mut self) {
        let now = self.snapshot();
        while (self.state.trend.len() as u32) <= self.state.turn {
            let mut s = now.clone();
            s.turn = self.state.trend.len() as u32;
            self.state.trend.push(s);
        }
        if self.is_over()
            && let Some(last) = self.state.trend.last_mut()
        {
            *last = now;
        }
        self.note_figures();
    }

    pub fn is_over(&self) -> bool {
        self.state.ending.is_some()
    }

    /// A stat, a voter type's approval (the mean over its groups, see
    /// [`crate::electorate`]) or a trait record, as it stands.
    pub fn value(&self, id: &str) -> i32 {
        match self.content.meter_ref(id) {
            Some(MeterRef::Faction(i)) if !self.state.records.is_empty() => {
                let def = &self.content.world.factions[i];
                self.approval_of(def, &self.records()).round() as i32
            }
            Some(MeterRef::Record(i)) => self.records()[i],
            Some(_) => self.state.values.get(id).copied().unwrap_or(0),
            None if id == crate::projects::STAGE => self.project_stage(),
            None => self.crisis_value(id),
        }
    }

    pub fn confidence(&self, advisor: &str) -> i32 {
        self.state.confidence.get(advisor).copied().unwrap_or(0)
    }

    pub fn in_cabinet(&self, advisor: &str) -> bool {
        let gone = self.state.resigned.iter().filter(|r| *r == advisor).count()
            + (self.state.sacked.iter())
                .chain(&self.state.departed)
                .filter(|s| s.advisor == advisor)
                .count();
        gone as u32 <= self.state.appointed.get(advisor).copied().unwrap_or(0)
    }

    /// The successor holding `advisor`'s seat, if one has been appointed
    /// (to this seat or, before a swap, to another).
    pub fn successor(&self, advisor: &str) -> Option<&SuccessorDef> {
        let (home, nth) = self.person(advisor);
        self.holder_def(home, nth)
    }

    /// Who holds `advisor`'s seat now, as (home seat, nth holder of it):
    /// themselves unless Reshuffle night moved someone in.
    pub fn person<'a>(&'a self, advisor: &'a str) -> (&'a str, u32) {
        let held = self.state.appointed.get(advisor).copied().unwrap_or(0);
        self.person_at(advisor, held)
    }

    /// Who the `nth` holder of `seat` was, as for [`Self::person`].
    fn person_at<'a>(&'a self, seat: &'a str, nth: u32) -> (&'a str, u32) {
        self.state
            .seated
            .iter()
            .rev()
            .find(|s| s.seat == seat && s.holder == nth)
            .map_or((seat, nth), |s| (s.home.as_str(), s.nth))
    }

    /// Name of the `nth` holder of `seat`.
    pub(crate) fn holder_name(&self, seat: &str, nth: u32) -> String {
        let (home, k) = self.person_at(seat, nth);
        match (self.holder_def(home, k), self.content.advisor(home)) {
            (Some(s), _) => s.name.clone(),
            (None, Some(a)) => a.name.clone(),
            (None, None) => home.to_string(),
        }
    }

    /// The original minister's definition for whoever holds `advisor`'s
    /// seat, if they are one (for their authored lines); `None` for a
    /// successor.
    fn original_def(&self, advisor: &str) -> Option<&AdvisorDef> {
        let (home, nth) = self.person(advisor);
        if nth == 0 {
            self.content.advisor(home)
        } else {
            None
        }
    }

    /// The `nth` holder of a seat after the original (0 = the original).
    fn holder_def(&self, advisor: &str, nth: u32) -> Option<&SuccessorDef> {
        let i = self.holder_index(advisor, nth)?;
        self.content.advisor(advisor)?.successors.get(i)
    }

    /// Index into the seat's `successors` of its `nth` holder (0 = the
    /// original minister, who has none).
    fn holder_index(&self, advisor: &str, nth: u32) -> Option<usize> {
        let n = nth.checked_sub(1)? as usize;
        let picked = self.state.picks.get(advisor).and_then(|p| p.get(n));
        Some(picked.map_or(n, |&i| i as usize))
    }

    /// Successors still in line for `advisor`'s seat, as (index into the
    /// seat's `successors`, definition), in the order the content lists
    /// them. The first is who a resignation brings in.
    pub fn candidates(&self, advisor: &str) -> Vec<(usize, &SuccessorDef)> {
        self.in_line(advisor, "")
    }

    /// Successors still in line for `advisor`'s seat who belong to `party`
    /// (empty = your own party), as for [`Self::candidates`].
    fn in_line(&self, advisor: &str, party: &str) -> Vec<(usize, &SuccessorDef)> {
        let Some(def) = self.content.advisor(advisor) else {
            return Vec::new();
        };
        let held = self.state.appointed.get(advisor).copied().unwrap_or(0);
        let used: Vec<usize> = (1..=held)
            .filter_map(|n| self.holder_index(advisor, n))
            .collect();
        def.successors
            .iter()
            .enumerate()
            .filter(|(i, s)| !used.contains(i) && s.party == party && self.is_open(&s.unlock))
            .collect()
    }

    /// Who `party` would put in `seat` under its deal, as (name, post).
    pub(crate) fn partner_minister(&self, seat: &str, party: &str) -> Option<(String, String)> {
        if seat.is_empty() || !self.in_cabinet(seat) {
            return None;
        }
        let role = self.content.advisor(seat)?.role.clone();
        if self
            .minister_party(seat)
            .is_some_and(|(_, p)| p.id == party)
        {
            return Some((self.minister_name(seat).to_string(), role));
        }
        let (_, s) = self.in_line(seat, party).first().copied()?;
        Some((s.name.clone(), role))
    }

    /// The coalition partner whose minister holds `advisor`'s seat, as
    /// (index into `[election] parties`, party), or `None` for one of your
    /// own party.
    pub fn minister_party(&self, advisor: &str) -> Option<(usize, &PartyDef)> {
        let party = &self.successor(advisor)?.party;
        if party.is_empty() {
            return None;
        }
        self.content
            .world
            .election
            .parties
            .iter()
            .enumerate()
            .find(|(_, p)| &p.id == party)
    }

    /// Art key for the `nth` holder of `advisor`'s seat: the advisor id for
    /// the original minister, `<id>_<k>` for the successor listed (k - 1)th.
    pub fn holder_portrait_id(&self, advisor: &str, nth: u32) -> String {
        let (home, nth) = self.person_at(advisor, nth);
        match self.holder_index(home, nth) {
            None => home.to_string(),
            Some(i) => format!("{home}_{}", i + 2),
        }
    }

    /// Name of whoever holds (or last held) `advisor`'s seat.
    pub fn minister_name<'a>(&'a self, advisor: &'a str) -> &'a str {
        let (home, _) = self.person(advisor);
        match (self.successor(advisor), self.content.advisor(home)) {
            (Some(s), _) => &s.name,
            (None, Some(a)) => &a.name,
            (None, None) => advisor,
        }
    }

    /// Art key for the seat's current holder: the advisor id for the
    /// original minister, `<id>_<n>` for the nth successor.
    pub fn portrait_id(&self, advisor: &str) -> String {
        let nth = self.state.appointed.get(advisor).copied().unwrap_or(0);
        self.holder_portrait_id(advisor, nth)
    }

    /// Names of the ministers who resigned, in order.
    pub fn resigned_names(&self) -> Vec<String> {
        let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
        self.state
            .resigned
            .iter()
            .map(|id| {
                let nth = seen.entry(id).or_default();
                while (self.state.sacked.iter())
                    .chain(&self.state.departed)
                    .any(|s| &s.advisor == id && s.holder == *nth)
                {
                    *nth += 1;
                }
                let name = self.holder_name(id, *nth);
                *nth += 1;
                name
            })
            .collect()
    }

    /// Average political lean so far: negative = left, positive = right.
    pub fn lean(&self) -> f32 {
        let n = self.state.history.len();
        if n == 0 {
            0.0
        } else {
            self.state.lean_total as f32 / n as f32
        }
    }

    /// Human label for the current lean.
    pub fn lean_label(&self) -> &'static str {
        lean_label(self.lean())
    }

    /// 1-based term number.
    /// Months since the game began (0 = January, Year 1) at `turn`; see
    /// [`crate::calendar`].
    pub fn month_at(&self, turn: u32) -> u32 {
        crate::calendar::month_at(&self.content.world.game, self.state.seed, turn)
    }

    /// The month it is now.
    pub fn month(&self) -> u32 {
        self.month_at(self.state.turn)
    }

    /// "March, Year 2" for the month it is now.
    pub fn date_label(&self) -> String {
        crate::calendar::date_label(self.month())
    }

    /// The month of this term's election: the last month of the term, before
    /// the month the next term's first turn falls in.
    pub fn election_month(&self) -> u32 {
        let n = self.content.world.game.turns_per_term.max(1);
        self.month_at((self.state.turn / n + 1) * n)
            .saturating_sub(1)
    }

    /// The first turn after `from` at least `months` months later.
    pub fn turn_after_months(&self, from: u32, months: u32) -> u32 {
        crate::calendar::turn_after_months(&self.content.world.game, self.state.seed, from, months)
    }

    /// Announced events still to come: consequences scheduled for a named
    /// month (`in_months`), soonest first. Chance-based surprises scheduled
    /// in turns stay hidden. Some may not happen if their `requires` fail.
    pub fn upcoming(&self) -> Vec<Upcoming> {
        let mut v: Vec<Upcoming> = self
            .state
            .scheduled
            .iter()
            .filter(|s| s.delayed.in_months > 0 && s.due > self.state.turn)
            .map(|s| Upcoming {
                turn: s.due,
                month: self.month_at(s.due),
                title: s.origin.title.clone(),
            })
            .collect();
        v.sort_by(|a, b| (a.turn, &a.title).cmp(&(b.turn, &b.title)));
        v
    }

    pub fn term(&self) -> u32 {
        self.state.turn / self.content.world.game.turns_per_term + 1
    }

    /// 1-based turn within the current term.
    pub fn turn_in_term(&self) -> u32 {
        self.state.turn % self.content.world.game.turns_per_term + 1
    }

    pub fn current_dilemma(&self) -> Option<&Dilemma> {
        self.state
            .current
            .as_deref()
            .and_then(|id| self.content.dilemma(id))
    }

    /// The current dilemma's briefing: its text plus any paragraphs that
    /// only appear because of earlier decisions.
    pub fn briefing(&self) -> Vec<String> {
        let Some(d) = self.current_dilemma() else {
            return Vec::new();
        };
        let (vacancy, forecasts) = self.byelection_briefing();
        let text = d.text.trim();
        let mut out = vec![match vacancy {
            Some(v) => format!("{v} {text}"),
            None => text.to_string(),
        }];
        if self.is_returning() {
            let own = d.deferred.as_ref().map_or("", |x| x.text.trim());
            let text = if own.is_empty() {
                self.content.world.defer.returning_text.trim()
            } else {
                own
            };
            if !text.is_empty() {
                out.push(text.to_string());
            }
        }
        out.extend(
            d.callbacks
                .iter()
                .filter(|c| self.meets(&c.requires))
                .map(|c| c.text.trim().to_string()),
        );
        out.extend(forecasts);
        out.iter().map(|p| self.name_ministers(p)).collect()
    }

    /// Options the player may pick right now, with their original indices.
    /// If requirements would hide every option, all are shown (never stall).
    pub fn available_options(&self) -> Vec<(usize, &Choice)> {
        let Some(d) = self.current_dilemma() else {
            return Vec::new();
        };
        let avail: Vec<_> = d
            .options
            .iter()
            .enumerate()
            .filter(|(_, c)| self.background_allows(c) && self.meets(&c.requires))
            .filter(|(_, c)| !c.raids_project || self.can_raid_project())
            .filter(|(_, c)| {
                !c.byelection.as_ref().is_some_and(|m| m.stand_aside)
                    || self.standing_partner().is_some()
            })
            .collect();
        if avail.is_empty() {
            d.options.iter().enumerate().collect()
        } else {
            avail
        }
    }

    /// A minister's hidden agenda. Never show this during play.
    pub fn agenda(&self, advisor: &str) -> Agenda {
        self.state
            .agendas
            .get(advisor)
            .copied()
            .unwrap_or(Agenda::Loyalist)
    }

    /// Advice on an option from ministers still in the cabinet, as they
    /// choose to present it: a careerist or plotter keeps quiet when
    /// speaking up would not serve them (see [`Agenda`]).
    pub fn advice<'a>(&'a self, choice: &'a Choice) -> impl Iterator<Item = &'a Advice> + 'a {
        let muted = self.muted_advice(choice);
        choice.advice.iter().filter(move |a| {
            self.in_cabinet(&a.advisor)
                && !muted
                    .iter()
                    .any(|(id, st)| *id == a.advisor && *st == a.stance)
        })
    }

    /// Every in-cabinet minister's real view of an option, said or not.
    /// Confidence follows this: a minister who kept a warning to themselves
    /// still minds being ignored, which is one way to catch them out.
    fn held_advice<'a>(&'a self, choice: &'a Choice) -> impl Iterator<Item = &'a Advice> + 'a {
        choice.advice.iter().filter(|a| self.in_cabinet(&a.advisor))
    }

    /// (advisor, stance) pairs on `choice` that an agenda keeps unsaid. Only
    /// options of the pending dilemma are judged; with fewer than two
    /// available options nobody has a reason to stay quiet.
    fn muted_advice<'a>(&self, choice: &'a Choice) -> Vec<(&'a str, Stance)> {
        let mut out = self.leaning_muted(choice);
        if self.state.agendas.values().all(|a| *a == Agenda::Loyalist) {
            return out;
        }
        let opts = self.available_options();
        if opts.len() < 2 || !opts.iter().any(|(_, c)| std::ptr::eq(*c, choice)) {
            return out;
        }
        for agenda in [Agenda::Careerist, Agenda::Plotter] {
            if !choice
                .advice
                .iter()
                .any(|a| self.agenda(&a.advisor) == agenda)
            {
                continue;
            }
            let metric = |c: &Choice| match agenda {
                Agenda::Careerist => self.popularity(c),
                _ => self.net_effect(c),
            };
            // First index wins ties, so the result is deterministic.
            let (mut best, mut worst) = (0, 0);
            let scores: Vec<f64> = opts.iter().map(|(_, c)| metric(c)).collect();
            for (i, v) in scores.iter().enumerate() {
                if *v > scores[best] {
                    best = i;
                }
                if *v < scores[worst] {
                    worst = i;
                }
            }
            if scores[best] == scores[worst] {
                continue;
            }
            let is = |i: usize| std::ptr::eq(opts[i].1, choice);
            // Careerist: no warnings about the popular option, no support
            // for the unpopular one. Plotter: no warnings about the option
            // that hurts you most, no support for the one that helps most.
            let (no_against, no_for) = match agenda {
                Agenda::Careerist => (is(best), is(worst)),
                _ => (is(worst), is(best)),
            };
            for a in &choice.advice {
                if self.agenda(&a.advisor) != agenda {
                    continue;
                }
                let mute = match a.stance {
                    Stance::Against => no_against,
                    Stance::For => no_for,
                };
                if mute {
                    out.push((a.advisor.as_str(), a.stance));
                }
            }
        }
        out
    }

    /// Leaning of whoever holds `advisor`'s seat: a successor's own, else
    /// 0 (the original ministers argue from their brief alone).
    pub fn seat_leaning(&self, advisor: &str) -> i32 {
        if !self.in_cabinet(advisor) {
            return 0;
        }
        self.successor(advisor).map_or(0, |s| s.leaning)
    }

    /// (advisor, stance) pairs a successor's leaning keeps unsaid: no
    /// warnings about an option that leans their way, no support for one
    /// that leans the other way. Their real view still counts for
    /// confidence (see [`Self::held_advice`]).
    fn leaning_muted<'a>(&self, choice: &'a Choice) -> Vec<(&'a str, Stance)> {
        choice
            .advice
            .iter()
            .filter(|a| {
                let side = self.seat_leaning(&a.advisor).signum() * choice.lean.signum();
                match a.stance {
                    Stance::Against => side > 0,
                    Stance::For => side < 0,
                }
            })
            .map(|a| (a.advisor.as_str(), a.stance))
            .collect()
    }

    /// Effects an option would have now: its own, active callbacks', and
    /// delayed ones scaled by their chance.
    fn projected_effects(&self, c: &Choice) -> Vec<(String, f64)> {
        let mut out = Vec::new();
        let mut add = |fx: &Effects, f: f64| {
            for (k, d) in self.content.landed(fx) {
                out.push((k.to_string(), d * f));
            }
        };
        add(&self.option_effects(c), 1.0);
        for d in &c.delayed {
            add(&d.effects, d.chance as f64);
        }
        if let Some((h, chance)) = self.hindsight(c) {
            add(&h.effects, chance as f64);
        }
        for cb in self.active_callbacks(c) {
            add(&cb.effects, 1.0);
            for d in &cb.delayed {
                add(&d.effects, d.chance as f64);
            }
        }
        for p in self.broken_promises(c) {
            add(&p.effects, 1.0);
        }
        out
    }

    /// Campaign promises still standing (made and not yet broken), oldest
    /// content first.
    pub fn promises(&self) -> Vec<&PromiseDef> {
        self.content
            .dilemmas
            .iter()
            .flat_map(|d| d.options.iter())
            .filter_map(|o| o.promise.as_ref())
            .filter(|p| self.state.flags.contains(&p.flag))
            .collect()
    }

    /// The standing promises `choice` would break if picked now.
    pub fn broken_promises(&self, choice: &Choice) -> Vec<PromiseDef> {
        choice
            .breaks
            .iter()
            .filter(|f| self.state.flags.contains(*f))
            .filter_map(|f| self.content.promise(f).cloned())
            .collect()
    }

    /// True in the last quarter of a term, when campaign cards are drawn.
    pub fn campaign_quarter(&self) -> bool {
        let n = self.content.world.game.turns_per_term.max(1);
        self.state.turn % n == n - 1
    }

    /// True in the first quarter of every term after the first, straight
    /// after an election, when speech cards are drawn.
    pub fn speech_quarter(&self) -> bool {
        let n = self.content.world.game.turns_per_term.max(1);
        self.state.turn > 0 && self.state.turn.is_multiple_of(n)
    }

    /// How an option lands with voters: faction effects by faction weight.
    fn popularity(&self, c: &Choice) -> f64 {
        self.projected_effects(c)
            .iter()
            .filter_map(|(k, d)| match self.content.meter_ref(k) {
                Some(MeterRef::Faction(_)) => {
                    Some(d * self.content.meter(k).map_or(0.0, |m| m.weight as f64))
                }
                _ => None,
            })
            .sum()
    }

    /// How an option leaves you overall: every meter, unweighted.
    fn net_effect(&self, c: &Choice) -> f64 {
        self.projected_effects(c).iter().map(|(_, d)| d).sum()
    }

    /// Callbacks on this option that would trigger if chosen now.
    pub fn active_callbacks<'a>(
        &'a self,
        choice: &'a Choice,
    ) -> impl Iterator<Item = &'a Callback> {
        choice
            .callbacks
            .iter()
            .filter(move |c| self.meets(&c.requires))
    }

    /// Your projected share of the vote if an election were held now (no noise).
    pub fn projected_vote(&self) -> f32 {
        self.projected_election(0.0).yours().votes
    }

    /// The election if it were held now, after a uniform `swing` in approval.
    pub fn projected_election(&self, swing: f32) -> Count {
        election::count(&self.content, &self.group_approvals(), swing)
    }

    /// How each region would vote now, after a uniform `swing` in approval.
    pub fn projected_regions(&self, swing: f32) -> Vec<RegionResult> {
        election::regions(&self.content, &self.group_approvals(), swing)
    }

    /// The voter groups whose vote moved the result of `el` most since the
    /// election before it, or since you took office (see
    /// [`election::moved_most`]). Empty in saves from before groups voted.
    pub fn moved_most(&self, el: &ElectionResult) -> Vec<Shift<'_>> {
        let before = match self.state.elections.iter().rfind(|e| e.term < el.term) {
            Some(last) => last.groups.clone(),
            None => {
                if self.state.trend.is_empty() {
                    return Vec::new();
                }
                election::your_votes(&self.content, &self.opening_approvals(), 0.0)
            }
        };
        election::moved_most(&self.content, &before, &el.groups)
    }

    /// The groups' approval when you took office, before anyone had judged
    /// your record.
    pub(crate) fn opening_approvals(&self) -> Vec<f32> {
        let start = self.state.trend.first();
        let meter = |id: &str| {
            let v = start.and_then(|s| s.values.get(id));
            v.copied().unwrap_or(0)
        };
        let neutral = [RECORD_START; TRAITS.len()];
        self.content.group_approvals(meter, &neutral)
    }

    /// [`Game::moved_most`] in words. `None` when nobody moved.
    pub fn explain_moves(&self, el: &ElectionResult) -> Option<String> {
        let moved: Vec<String> = (self.moved_most(el).iter())
            .map(|s| {
                let way = if s.points < 0.0 { "down" } else { "up" };
                let points = s.points.abs().round() as i32;
                let unit = if points == 1 { "point" } else { "points" };
                format!(
                    "{} ({way} {points} {unit})",
                    s.group.describe(&self.content)
                )
            })
            .collect();
        if moved.is_empty() {
            return None;
        }
        let since = if self.state.elections.iter().any(|e| e.term < el.term) {
            "the last election"
        } else {
            "you took office"
        };
        Some(format!("Moved most since {since}: {}.", moved.join("; ")))
    }

    pub fn poll_tier(&self, id: &str) -> Option<&PollTier> {
        self.content.world.polls.tiers.iter().find(|t| t.id == id)
    }

    /// The most recent poll, if any.
    pub fn latest_poll(&self) -> Option<&Poll> {
        self.state.polls.last()
    }

    /// How current a poll still is: 1.0 when taken this turn, falling to 0.0
    /// once it is `stale_after` turns old.
    pub fn poll_freshness(&self, poll: &Poll) -> f32 {
        let stale = self.content.world.polls.stale_after.max(1) as f32;
        let age = self.state.turn.saturating_sub(poll.turn) as f32;
        (1.0 - age / stale).clamp(0.0, 1.0)
    }

    /// Whether `tier` can be commissioned right now, and if not, why.
    pub fn can_poll(&self, tier: &str) -> Result<(), PollError> {
        self.can_poll_by(tier, PollBy::Nation)
    }

    /// What `tier` costs when broken down `by`. `None` if either isn't on
    /// offer.
    pub fn poll_price(&self, tier: &str, by: PollBy) -> Option<Effects> {
        let mut cost = self.poll_tier(tier)?.cost.clone();
        if by != PollBy::Nation {
            let extra = (self.content.world.polls.breakdowns.iter()).find(|b| b.by == by)?;
            for (k, v) in &extra.cost {
                *cost.entry(k.clone()).or_default() += v;
            }
        }
        Some(cost)
    }

    /// [`Game::can_poll`] for a poll broken down `by`.
    pub fn can_poll_by(&self, tier: &str, by: PollBy) -> Result<(), PollError> {
        if self.is_over() {
            return Err(PollError::GameOver);
        }
        let t = self.poll_tier(tier).ok_or(PollError::UnknownTier)?;
        let turn = self.state.turn;
        if self.state.polls.iter().any(|p| p.turn == turn) {
            return Err(PollError::AlreadyPolled);
        }
        if let Some(last) = self.state.polls.iter().rev().find(|p| p.tier == tier) {
            let ready = last.turn + t.cooldown.max(1);
            if ready > turn {
                return Err(PollError::Cooldown(ready - turn));
            }
        }
        let cost = self
            .poll_price(tier, by)
            .ok_or(PollError::UnknownBreakdown)?;
        if !self.can_afford(&cost) {
            return Err(PollError::CannotAfford);
        }
        Ok(())
    }

    /// Commission a poll: pay its cost and get a noisy reading of every
    /// faction and of the vote. Does not take a turn.
    ///
    /// The noise comes from its own generator seeded by (game seed, turn,
    /// tier), so a poll is reproducible and never shifts the game's main
    /// random stream: polling or not, the same dilemmas follow.
    pub fn commission_poll(&mut self, tier: &str) -> Result<Poll, PollError> {
        self.commission_poll_by(tier, PollBy::Nation)
    }

    /// [`Game::commission_poll`], with a reading for each region or wealth
    /// band too. The breakdown never changes what the same poll says about
    /// the voter types and the vote.
    pub fn commission_poll_by(&mut self, tier: &str, by: PollBy) -> Result<Poll, PollError> {
        self.can_poll_by(tier, by)?;
        let price = self
            .poll_price(tier, by)
            .ok_or(PollError::UnknownBreakdown)?;
        let content = Arc::clone(&self.content);
        let polls = &content.world.polls;
        let (index, t) = polls
            .tiers
            .iter()
            .enumerate()
            .find(|(_, t)| t.id == tier)
            .ok_or(PollError::UnknownTier)?;
        let turn = self.state.turn;
        let mut rng = Rng::new(
            self.state.seed
                ^ u64::from(turn + 1).wrapping_mul(0xA24B_AED4_963E_E407)
                ^ (index as u64 + 1).wrapping_mul(0x9FB2_1C65_1E98_DF25),
        );
        let margin = t.margin.max(0.0);
        let mut measure = |truth: f32, min: f32, max: f32| {
            // Triangular noise: bounded by the margin, usually well inside it.
            let noise = (rng.symmetric(margin) + rng.symmetric(margin)) / 2.0;
            let estimate = truth + noise;
            PollReading {
                estimate: estimate.clamp(min, max),
                low: (estimate - margin).max(min),
                high: (estimate + margin).min(max),
            }
        };
        let mut factions = BTreeMap::new();
        for f in content.world.factions.iter().filter(|f| f.votes()) {
            let truth = self.value(&f.id) as f32;
            factions.insert(f.id.clone(), measure(truth, f.min as f32, f.max as f32));
        }
        // After the types, so a breakdown leaves their readings alone.
        let mut cells = BTreeMap::new();
        for (id, truth) in self.approval_by(by) {
            cells.insert(id, measure(truth, 0.0, 100.0));
        }
        // The pollster asks about types. Within one, its groups stay as far
        // apart as they are.
        let groups = self.group_approvals();
        let vote = |pick: fn(&PollReading) -> f32| {
            let off = |id: &str| factions.get(id).map_or(0.0, pick) - self.value(id) as f32;
            let a: Vec<f32> = (content.groups().iter().zip(&groups))
                .map(|(g, a)| (a + off(&g.faction)).clamp(0.0, 100.0))
                .collect();
            election::count(&content, &a, 0.0)
        };
        let (low, est, high) = (vote(|r| r.low), vote(|r| r.estimate), vote(|r| r.high));
        let poll = Poll {
            turn,
            tier: t.id.clone(),
            margin,
            vote: PollReading {
                estimate: est.yours().votes,
                low: low.yours().votes,
                high: high.yours().votes,
            },
            governs: [low.won, est.won, high.won],
            factions,
            by,
            cells,
            cost: self.apply(&price),
        };
        let split = match by {
            PollBy::Nation => "",
            PollBy::Region => ", region by region",
            PollBy::Wealth => ", split by wealth",
        };
        self.state.log.push(LogEntry {
            turn,
            text: format!("You commission a {}{split}.", t.name.to_lowercase()),
            changes: poll.cost.clone(),
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.polls.push(poll.clone());
        self.state.actions.push(Action::Poll {
            tier: t.id.clone(),
            by,
        });
        Ok(poll)
    }

    /// Whether the pending dilemma came back after being put off.
    pub fn is_returning(&self) -> bool {
        self.state
            .current
            .as_ref()
            .is_some_and(|id| self.state.deferred.contains(id))
    }

    /// The in-tray: dilemmas put off with "Sleep on it" that are still
    /// waiting to come back, with the turn each is due. The one on the desk
    /// now (if it is a returning one) is not in the tray. Soonest first,
    /// ties by id, so the order is stable.
    pub fn in_tray(&self) -> Vec<(&Dilemma, u32)> {
        let mut tray: Vec<(&Dilemma, u32)> = self
            .state
            .queued
            .iter()
            .filter(|(_, id)| {
                self.state.deferred.contains(id) && self.state.current.as_ref() != Some(id)
            })
            .filter_map(|(due, id)| self.content.dilemma(id).map(|d| (d, *due)))
            .collect();
        tray.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.id.cmp(&b.0.id)));
        tray
    }

    /// How much a returning dilemma's losses have grown (1.0 = not at all).
    pub fn escalation(&self) -> f32 {
        let Some(d) = self.current_dilemma() else {
            return 1.0;
        };
        if !self.is_returning() {
            return 1.0;
        }
        d.deferred
            .as_ref()
            .and_then(|x| x.escalate)
            .unwrap_or(self.content.world.defer.escalate)
            .max(1.0)
    }

    /// `effects` with every loss multiplied by `factor` (gains unchanged).
    pub fn escalate(effects: &Effects, factor: f32) -> Effects {
        effects
            .iter()
            .map(|(k, v)| {
                let v = if *v < 0 {
                    (*v as f32 * factor).round() as i32
                } else {
                    *v
                };
                (k.clone(), v)
            })
            .collect()
    }

    /// An option's direct effects as they would land now: escalated if
    /// the dilemma was put off earlier.
    pub fn option_effects(&self, c: &Choice) -> Effects {
        match self.escalation() {
            f if f > 1.0 => Self::escalate(&c.at_once(), f),
            _ => c.at_once(),
        }
    }

    /// Whether meter `id` is one typical bad decision from its fail line:
    /// within [`Content::danger_margin`] of it, but not yet over.
    pub fn in_danger(&self, id: &str) -> bool {
        let Some(m) = self.content.meter(id) else {
            return false;
        };
        let Some(margin) = self.content.danger_margin(m) else {
            return false;
        };
        let v = self.value(id);
        let gap = match (m.fail_below, m.fail_above) {
            (Some(f), _) => v - f,
            (None, Some(f)) => f - v,
            (None, None) => return false,
        };
        // What the policies take off it next turn eats into the gap too.
        let toward = if m.fail_below.is_some() { -1 } else { 1 };
        let policy = self.policy_drift(1, &[]).get(id).copied().unwrap_or(0);
        gap > 0 && gap <= margin + (policy * toward).max(0)
    }

    /// Every meter in danger (see [`Game::in_danger`]), stats then factions.
    pub fn meters_in_danger(&self) -> Vec<&MeterDef> {
        if self.is_over() {
            return Vec::new();
        }
        self.content
            .meters()
            .filter(|m| self.in_danger(&m.id))
            .collect()
    }

    /// Meters whose fail line this option's direct effects (as they would
    /// land now) would cross, ending the game. Callbacks stay hidden.
    pub fn would_sink(&self, c: &Choice) -> Vec<&MeterDef> {
        self.would_sink_with(c, None)
    }

    /// [`Self::would_sink`] with political capital spent on the option.
    pub fn would_sink_with(&self, c: &Choice, spend: Option<Spend>) -> Vec<&MeterDef> {
        self.sunk_by(&self.option_effects_with(c, spend))
    }

    /// Whether "Sleep on it" is open for the pending dilemma: the world
    /// allows deferring, the dilemma is deferrable, it hasn't been put off
    /// already, it would come back before the last quarter, and paying the
    /// cost wouldn't cross a fail line.
    pub fn can_defer(&self) -> bool {
        let cfg = &self.content.world.defer;
        let Some(d) = self.current_dilemma() else {
            return false;
        };
        if self.is_over()
            || cfg.in_turns == 0
            || !d.deferrable
            || self.is_returning()
            || self.vote().is_some()
            || self.crisis_turn()
        {
            return false;
        }
        if self.state.turn + cfg.in_turns >= self.content.last_turn() {
            return false;
        }
        self.can_afford(&cfg.cost)
    }

    /// Whether paying `cost` would keep every meter clear of its fail line.
    pub(crate) fn can_afford(&self, cost: &Effects) -> bool {
        self.sunk_by(cost).is_empty()
    }

    /// "Sleep on it": put the pending dilemma off. You pay the world's
    /// `defer.cost`, the quarter passes without a decision, and the dilemma
    /// comes back `defer.in_turns` later with its losses escalated. It
    /// cannot be put off a second time.
    pub fn defer(&mut self) -> Result<TurnReport, GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let content = Arc::clone(&self.content);
        let id = self.state.current.clone().ok_or(GameError::NoDilemma)?;
        let dilemma = content.dilemma(&id).ok_or(GameError::NoDilemma)?;
        if !self.can_defer() {
            return Err(GameError::CannotDefer);
        }
        let cfg = &content.world.defer;
        self.state.appointing.clear();
        self.state.actions.push(Action::Defer {
            dilemma: dilemma.id.clone(),
        });
        let turn = self.state.turn;
        let changes = self.apply(&cfg.cost);
        let consequences = changes
            .iter()
            .map(|(k, v)| Consequence {
                meter: k.clone(),
                delta: *v,
                why: cfg.why.get(k).cloned().unwrap_or_default(),
            })
            .collect();
        self.state.backing = None;
        self.state.deferred.insert(id.clone());
        self.state.queued.push((turn + cfg.in_turns.max(1), id));
        let outcome = if cfg.text.trim().is_empty() {
            format!("You put \"{}\" off for now.", dilemma.title)
        } else {
            cfg.text.trim().replace("{title}", &dilemma.title)
        };
        self.state.log.push(LogEntry {
            turn,
            text: format!("{}: put off", dilemma.title),
            changes: changes.clone(),
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.current = None;
        let mut report = TurnReport {
            dilemma: dilemma.id.clone(),
            outcome,
            changes,
            consequences,
            deferred: true,
            ..Default::default()
        };
        self.delegate_rest(&mut report);
        if !self.crisis_sits(&mut report) {
            self.advance(&mut report);
        }
        self.hear_street(&mut report);
        self.open_inquiry();
        self.snapshot_turns();
        Ok(report)
    }

    /// Confidence change each minister would feel if `option` were chosen,
    /// from their real views (see [`Self::held_advice`]). After a cabinet
    /// vote on it nobody minds being overruled or passed over: they were all
    /// asked.
    pub fn cabinet_deltas(&self, dilemma: &Dilemma, option: usize) -> BTreeMap<String, i32> {
        let cfg = &self.content.world.cabinet;
        let mut out: BTreeMap<String, i32> = BTreeMap::new();
        let chosen = &dilemma.options[option];
        for a in self.held_advice(chosen) {
            let d = match a.stance {
                Stance::For => cfg.heeded,
                Stance::Against => -cfg.overruled,
            };
            *out.entry(a.advisor.clone()).or_default() += d;
        }
        // Backed something else and got ignored. Nobody minds losing an option
        // your past never put on the desk.
        for (i, o) in dilemma.options.iter().enumerate() {
            if i == option || !self.background_allows(o) {
                continue;
            }
            for a in self.held_advice(o) {
                if a.stance == Stance::For && !out.contains_key(&a.advisor) {
                    out.insert(a.advisor.clone(), -cfg.sidelined);
                }
            }
        }
        if self.vote().is_some() {
            out.retain(|_, v| *v > 0);
        }
        for (adv, d) in &chosen.confidence {
            let adv = match self.leaker() {
                Some(l) if adv == crate::leaks::LEAKER => l,
                _ => adv.as_str(),
            };
            if self.in_cabinet(adv) {
                *out.entry(adv.to_string()).or_default() += d;
            }
        }
        // Taking one minister's word is doubting the other's.
        if let Some(by) = self.backing() {
            let cfg = &self.content.world.briefings.backing;
            for a in self.accounts() {
                let d = if a.advisor == by {
                    cfg.trusted
                } else {
                    -cfg.doubted
                };
                *out.entry(a.advisor.clone()).or_default() += d;
            }
        }
        out.retain(|_, v| *v != 0);
        out
    }

    /// The pending dilemma's breaking-news timer, if it has one.
    pub fn urgent(&self) -> Option<&UrgentDef> {
        self.current_dilemma()?.urgent.as_ref()
    }

    /// Time ran out on an urgent dilemma: events decide for you. Takes the
    /// dilemma's `urgent.default_option` like [`Self::choose`] (so replays
    /// and saves see an ordinary choice) and puts the urgent text before
    /// its outcome. The GUI calls this; bots and `polsim` always choose.
    pub fn time_out(&mut self) -> Result<TurnReport, GameError> {
        let u = self.urgent().ok_or(GameError::NotUrgent)?;
        let text = self.name_ministers(u.text.trim());
        let option = u.default_option.saturating_sub(1);
        let mut report = self.choose(option)?;
        report.outcome = format!("{text}\n\n{}", report.outcome);
        report.timed_out = true;
        Ok(report)
    }

    /// Take option `option` of the pending dilemma. If it sends you away
    /// (`away = true`), your deputy then decides the next dilemma too, and
    /// the report carries their memo (see [`Self::deputy`]). The dilemma's
    /// own `advisor` goes with you.
    pub fn choose(&mut self, option: usize) -> Result<TurnReport, GameError> {
        self.take(option, None)
    }

    /// [`Self::choose`] with political capital spent on it, already checked
    /// by [`Self::choose_spending`].
    pub(crate) fn take(
        &mut self,
        option: usize,
        spend: Option<Spend>,
    ) -> Result<TurnReport, GameError> {
        let away = self
            .current_dilemma()
            .filter(|d| d.options.get(option).is_some_and(|c| c.away))
            .map(|d| d.advisor.clone());
        let mut report = self.decide(option, Decider::You, spend)?;
        if let Some(travelling) = away {
            self.deputy_turn(travelling.as_deref(), &mut report);
        }
        self.hear_street(&mut report);
        Ok(report)
    }

    /// Who stands in for you while you are away: the minister in the
    /// cabinet most confident in you (the first listed, on a tie), other
    /// than `travelling`, the minister who goes with you (the away
    /// dilemma's `advisor`).
    pub fn deputy(&self, travelling: Option<&str>) -> Option<&str> {
        let mut best: Option<(&str, i32)> = None;
        for a in &self.content.world.advisors {
            if !self.in_cabinet(&a.id) || travelling == Some(a.id.as_str()) {
                continue;
            }
            let c = self.confidence(&a.id);
            if best.is_none_or(|(_, b)| c > b) {
                best = Some((&a.id, c));
            }
        }
        best.map(|(id, _)| id)
    }

    /// How the holder of `advisor`'s seat decides as deputy.
    pub fn temperament(&self, advisor: &str) -> Temperament {
        self.successor(advisor)
            .and_then(|s| s.temperament)
            .or_else(|| self.content.advisor(advisor).map(|a| a.temperament))
            .unwrap_or_default()
    }

    /// The option `advisor` would take on the pending dilemma as deputy,
    /// by their temperament. Ties go to the first option listed.
    pub fn deputy_pick(&self, advisor: &str) -> Option<usize> {
        let temperament = self.temperament(advisor);
        let cares: Vec<&String> = self
            .content
            .advisor(advisor)
            .map(|a| a.cares.iter().chain(&a.briefs).collect())
            .unwrap_or_default();
        let n = self.state.history.len() as i32;
        let total = self.state.lean_total;
        let mut best: Option<(usize, (i32, i32))> = None;
        for (i, c) in self.available_options() {
            let fx = self.option_effects(c);
            let key = match temperament {
                Temperament::Cautious => {
                    (fx.values().filter(|v| **v < 0).sum::<i32>(), -c.lean.abs())
                }
                Temperament::Bold => (c.lean.abs(), fx.values().map(|v| v.abs()).sum()),
                Temperament::Loyal => (-(c.lean * n.max(1) - total).abs(), 0),
                Temperament::Ambitious => (
                    cares.iter().filter_map(|m| fx.get(m.as_str())).sum(),
                    c.advice
                        .iter()
                        .filter(|a| a.advisor == advisor && a.stance == Stance::For)
                        .count() as i32,
                ),
            };
            if best.is_none_or(|(_, b)| key > b) {
                best = Some((i, key));
            }
        }
        best.map(|(i, _)| i)
    }

    /// You are away: the deputy decides the pending dilemma, and what
    /// happened is folded into `report` with their memo. Skipped when
    /// there is nothing to decide, or it is an election card or a crisis's
    /// paper, which you must play yourself.
    fn deputy_turn(&mut self, travelling: Option<&str>, report: &mut TurnReport) {
        if self.is_over() || self.state.forming || self.state.opposition {
            return;
        }
        let Some(d) = self.current_dilemma() else {
            return;
        };
        if d.campaign || d.speech || self.crisis_turn() {
            return;
        }
        let Some(advisor) = self.deputy(travelling).map(str::to_string) else {
            return;
        };
        let content = Arc::clone(&self.content);
        let cfg = &content.world.deputy;
        let memo = self.decide_for_you(&advisor, Decider::Deputy, &cfg.title, &cfg.memos, report);
        report.deputy = memo;
    }

    /// Decide the pending dilemma, let ministers decide any others on the
    /// desk, and move on to the next turn.
    pub(crate) fn decide(
        &mut self,
        option: usize,
        by: Decider,
        spend: Option<Spend>,
    ) -> Result<TurnReport, GameError> {
        let on_crisis = self.crisis_turn();
        // While you are abroad a crisis waits for you.
        let away = by == Decider::You
            && self
                .current_dilemma()
                .and_then(|d| d.options.get(option))
                .is_some_and(|c| c.away);
        let mut report = self.settle(option, by, spend)?;
        if self.state.opposition {
            // Opposition play is a stub for now (#205): the story stops
            // after the first decision on the opposition benches.
            let (term, seats) = self.opposition_seats();
            self.end(Ending::Opposition { term, seats }, &mut report);
        } else {
            self.delegate_rest(&mut report);
            if on_crisis || away || !self.crisis_sits(&mut report) {
                self.advance(&mut report);
            }
        }
        self.open_inquiry();
        self.snapshot_turns();
        Ok(report)
    }

    /// Take `option` of the pending dilemma: everything that happens at
    /// once, without moving the clock. Only your own decisions are recorded
    /// as actions, because replaying them brings the others with it.
    pub(crate) fn settle(
        &mut self,
        option: usize,
        by: Decider,
        spend: Option<Spend>,
    ) -> Result<TurnReport, GameError> {
        let by_you = by == Decider::You;
        let minister = match by {
            Decider::Minister(name) => Some(name.to_string()),
            _ => None,
        };
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let content = Arc::clone(&self.content);
        let id = self.state.current.clone().ok_or(GameError::NoDilemma)?;
        let dilemma = content.dilemma(&id).ok_or(GameError::NoDilemma)?;
        if !self.available_options().iter().any(|(i, _)| *i == option) {
            return Err(GameError::InvalidOption(option));
        }
        let vote = self.vote().cloned();
        if vote.as_ref().is_some_and(|v| v.option != option) {
            return Err(GameError::InvalidOption(option));
        }
        let on_crisis = self.crisis_turn();
        let choice = &dilemma.options[option];
        let effects = match minister {
            Some(_) => self.delegated_effects(choice),
            None => self.option_effects_with(choice, spend),
        };
        let shielded = self.worst_hit(choice).map(|f| f.name.clone());
        let escalated = self.state.deferred.remove(&id);
        // A minister's decision is part of your turn, so seats your own
        // decision emptied are still open.
        if minister.is_none() {
            self.state.appointing.clear();
        }
        if by_you {
            self.state.actions.push(Action::Choose {
                dilemma: dilemma.id.clone(),
                option,
                spend,
                back: self.backing().map(str::to_string),
            });
        }
        let turn = self.state.turn;
        let origin = Origin {
            turn,
            dilemma: dilemma.id.clone(),
            title: dilemma.title.clone(),
            choice: choice.label.clone(),
            english: choice.english.clone(),
            deputy: !by_you,
            by: minister.clone(),
        };
        let mut outcome = if choice.outcome.trim().is_empty() {
            choice.label.clone()
        } else {
            // Before the choice changes who is in the cabinet.
            self.name_ministers(choice.outcome.trim())
        };

        // Callbacks and cabinet reactions are judged against the past,
        // before this choice changes anything.
        let triggered: Vec<&Callback> = choice
            .callbacks
            .iter()
            .filter(|c| self.meets(&c.requires))
            .collect();
        let cabinet = match minister {
            Some(_) => self.delegated_cabinet(dilemma, option),
            None => self.cabinet_deltas_with(dilemma, option, spend),
        };
        let warned = self.spoke(choice, Stance::Against);
        let backed = self.spoke(choice, Stance::For);
        let names = |stance| -> Vec<String> {
            (self.advice(choice).filter(|a| a.stance == stance))
                .map(|a| self.minister_name(&a.advisor).to_string())
                .collect()
        };
        let mut heard = crate::own_memoir::Heard {
            decision: 0,
            backed: names(Stance::For),
            warned: names(Stance::Against),
        };
        if by_you && vote.is_none() {
            let who = |stance| -> Vec<String> {
                self.held_advice(choice)
                    .filter(|a| a.stance == stance)
                    .map(|a| a.advisor.clone())
                    .collect()
            };
            let (against, heeded) = (who(Stance::Against), who(Stance::For));
            self.count_overruled(&against, &heeded);
        }
        let broken = self.broken_promises(choice);
        let polling = choice.byelection.as_ref().map(|stance| {
            let told = self.byelection_forecasts();
            (stance, self.standing_partner(), told)
        });
        if let Some(line) = self.note_conflict(dilemma, option, &origin) {
            outcome = format!("{outcome} {line}");
        }
        if let Some(line) = self.keep_secret(dilemma, option, &origin) {
            outcome = format!("{outcome} {line}");
        }

        if let Some(s) = spend {
            let line = self.pay_capital(s, &dilemma.title, shielded.as_deref());
            outcome = format!("{outcome} {line}").trim().to_string();
        }
        if let Some(g) = &choice.capital {
            self.change_capital(g.gain as i32, g.why.trim().to_string());
        }
        let direct = self.apply(&effects);
        let reasons = choice.reasons();
        let mut consequences: Vec<Consequence> = direct
            .iter()
            .map(|(k, v)| Consequence {
                meter: k.clone(),
                delta: *v,
                why: self.name_ministers(&self.content.reason(k, *v, &effects, &reasons)),
            })
            .collect();
        let mut changes = direct;
        if vote.is_some() {
            let (paid, reasons) = self.pay_for_vote();
            for (k, v) in paid {
                *changes.entry(k).or_default() += v;
            }
            consequences.extend(reasons);
        }
        for f in &choice.set_flags {
            self.state.flags.insert(f.clone());
        }
        for f in &choice.clear_flags {
            self.state.flags.remove(f);
        }
        self.tell_secrets(&choice.clear_flags);
        if let Some(p) = &choice.promise {
            self.state.flags.insert(p.flag.clone());
        }
        if choice.raids_project {
            self.raid_project();
        }
        self.schedule(&choice.delayed, &origin, &warned, &backed);

        let mut callbacks = Vec::new();
        for cb in triggered {
            let c = self.apply(&cb.effects);
            for (k, v) in &c {
                *changes.entry(k.clone()).or_default() += v;
            }
            for f in &cb.set_flags {
                self.state.flags.insert(f.clone());
            }
            self.schedule(&cb.delayed, &origin, &warned, &backed);
            callbacks.push(LogEntry {
                turn,
                text: self.name_ministers(cb.text.trim()),
                changes: c,
                origin: None,
                proven_right: Vec::new(),
            });
        }
        for p in broken {
            let flags = [p.flag.clone()];
            let made = self.origin_of(&flags);
            let c = self.apply(&p.effects);
            for (k, v) in &c {
                *changes.entry(k.clone()).or_default() += v;
            }
            self.state.flags.remove(&p.flag);
            callbacks.push(LogEntry {
                turn,
                text: p.text.trim().to_string(),
                changes: c,
                origin: made,
                proven_right: Vec::new(),
            });
        }

        if let Some(next) = &choice.followup {
            let due = if choice.followup_in_months > 0 {
                self.turn_after_months(turn, choice.followup_in_months)
            } else {
                turn + choice.followup_in.max(1)
            };
            self.state.queued.push((due, next.clone()));
        }
        self.state.log.push(LogEntry {
            turn,
            text: origin.log_text(),
            changes: changes.clone(),
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.log.extend(callbacks.iter().cloned());
        if by_you {
            heard.decision = self.state.history.len();
            self.state.heard.push(heard);
        }
        self.state.history.push(origin.clone());
        self.state.lean_total += choice.lean;
        self.state.current = None;

        // The papers lead on your decision; the deputy's gets a memo.
        let papers = if by_you {
            self.front_pages(dilemma, choice)
        } else {
            Vec::new()
        };
        let mut report = TurnReport {
            dilemma: dilemma.id.clone(),
            outcome,
            changes,
            consequences,
            callbacks,
            escalated,
            vote,
            spend,
            papers,
            ..Default::default()
        };
        if !self.state.opposition {
            self.apply_cabinet(cabinet, &mut report);
        }
        if let Some((stance, partner, forecasts)) = polling {
            self.hold_byelection(stance, partner, forecasts, &mut report);
        }
        if on_crisis {
            let changes = report.changes.clone();
            self.sit(choice.crisis.as_ref(), origin, &changes, &mut report);
        }
        Ok(report)
    }

    /// The last election's term and the seats your party kept in it.
    fn opposition_seats(&self) -> (u32, u32) {
        self.state.elections.last().map_or((0, 0), |el| {
            (el.term, el.count.as_ref().map_or(0, |c| c.yours().seats))
        })
    }

    /// Whether the game, just lost at an election, may go on with you as
    /// leader of the opposition: `[election.opposition]` is set and your
    /// party kept at least its `min_seats`.
    pub fn can_lead_opposition(&self) -> bool {
        let Some(cfg) = &self.content.world.election.opposition else {
            return false;
        };
        matches!(self.state.ending, Some(Ending::LostElection { .. }))
            && !self.state.opposition
            // A scenario with a goal is already lost: the run stops here.
            && self.content.goal().is_none()
            && cfg.min_seats > 0
            && self.opposition_seats().1 >= cfg.min_seats
            && self.content.dilemma(&cfg.dilemma).is_some()
    }

    /// Take up the offer to lead the opposition after a lost election: the
    /// game goes on with `[election.opposition]`'s dilemma on the desk.
    /// Takes no turn.
    pub fn lead_opposition(&mut self) -> Result<(), GameError> {
        if !self.can_lead_opposition() {
            return Err(GameError::NoOpposition);
        }
        let content = Arc::clone(&self.content);
        let Some(cfg) = &content.world.election.opposition else {
            return Err(GameError::NoOpposition);
        };
        self.state.ending = None;
        self.state.opposition = true;
        if !cfg.text.trim().is_empty() {
            self.state.log.push(LogEntry {
                turn: self.state.turn,
                text: cfg.text.trim().to_string(),
                changes: Effects::new(),
                origin: None,
                proven_right: Vec::new(),
            });
        }
        self.state.seen.insert(cfg.dilemma.clone(), self.state.turn);
        self.state.current = Some(cfg.dilemma.clone());
        self.state.actions.push(Action::LeadOpposition);
        Ok(())
    }

    /// The papers' headlines on `choice`, judged by the Press meter as the
    /// choice left it (before the quarter's drift).
    fn front_pages(&mut self, dilemma: &Dilemma, choice: &Choice) -> Vec<crate::press::FrontPage> {
        let cfg = &self.content.world.game;
        let press = if self.content.meter("press").is_some() {
            self.value("press")
        } else {
            50
        };
        let mut aired = std::mem::take(&mut self.state.aired);
        let pages = crate::press::front_pages(
            &self.content.press,
            &[("leader", &cfg.leader_title), ("country", &cfg.country)],
            &dilemma.title,
            choice,
            crate::press::Mood {
                press,
                goodwill: &self.state.press_goodwill,
            },
            self.state.seed,
            &mut aired,
            &|r| self.meets(r),
        );
        self.state.aired = aired;
        pages
    }

    fn apply_cabinet(&mut self, deltas: BTreeMap<String, i32>, report: &mut TurnReport) {
        let cfg = self.content.world.cabinet.clone();
        for (advisor, delta) in deltas {
            let Some(c) = self.state.confidence.get_mut(&advisor) else {
                continue;
            };
            *c = (*c + delta).clamp(0, 100);
            let resigned = *c <= cfg.resign_below;
            report.cabinet.push(CabinetReaction {
                advisor: advisor.clone(),
                delta,
                resigned,
            });
            if resigned {
                self.state.resigned.push(advisor.clone());
                self.state.flags.insert(format!("resigned_{advisor}"));
                self.leaker_leaves(&advisor);
                let changes = self.apply(&cfg.resignation_effects);
                let name = self.minister_name(&advisor).to_string();
                let authored = match self.successor(&advisor) {
                    Some(s) => s.resign_text.trim(),
                    None => self
                        .original_def(&advisor)
                        .map_or("", |a| a.resign_text.trim()),
                };
                let text = if authored.is_empty() {
                    format!("{name} resigns from the cabinet and briefs the press against you.")
                } else {
                    authored.to_string()
                };
                let entry = LogEntry {
                    turn: self.state.turn,
                    text,
                    changes,
                    origin: None,
                    proven_right: Vec::new(),
                };
                self.state.log.push(entry.clone());
                report.events.push(entry);
                self.appoint_successor(&advisor, name, report);
            }
        }
    }

    /// A partner's ministers leave with their party: when you take office
    /// without `party` among `partners`, the next of your own in line takes
    /// each seat its minister held (they stay if nobody is left).
    fn dismiss_partner_ministers(&mut self, partners: &[String], report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        for a in &content.world.advisors {
            if !self.in_cabinet(&a.id) {
                continue;
            }
            let Some((_, party)) = self.minister_party(&a.id) else {
                continue;
            };
            if partners.contains(&party.id) {
                continue;
            }
            let party = party.name.clone();
            let gone = self.minister_name(&a.id).to_string();
            let Some(next) = self.install_successor(&a.id, None) else {
                continue;
            };
            self.state.log.push(LogEntry {
                turn: self.state.turn,
                text: format!(
                    "{gone} leaves the cabinet with {party}. New {}: {}. {}",
                    a.role,
                    next.name,
                    next.blurb()
                ),
                changes: Effects::new(),
                origin: None,
                proven_right: Vec::new(),
            });
            report.appointments.push(Appointment {
                advisor: a.id.clone(),
                name: next.name.clone(),
                role: a.role.clone(),
                bio: next.blurb(),
                replaces: gone,
            });
        }
    }

    /// Seat `party`'s own minister in `seat` as part of its coalition deal.
    /// Logs it and announces it on the report; the minister they replace
    /// stands aside. Nothing happens if the party has nobody in line.
    pub(crate) fn seat_partner_minister(
        &mut self,
        seat: &str,
        party: &str,
        report: &mut TurnReport,
    ) {
        let content = Arc::clone(&self.content);
        let (Some(def), Some(p)) = (
            content.advisor(seat),
            content
                .world
                .election
                .parties
                .iter()
                .find(|p| p.id == party),
        ) else {
            return;
        };
        if !self.in_cabinet(seat)
            || self
                .minister_party(seat)
                .is_some_and(|(_, q)| q.id == party)
        {
            return;
        }
        let gone = self.minister_name(seat).to_string();
        let Some(next) = self.install_partner(seat, party) else {
            return;
        };
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!(
                "Coalition: {} of {}, your coalition partner, becomes {}. {gone} stands aside. {}",
                next.name,
                p.name,
                def.role,
                next.blurb()
            ),
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        });
        report.appointments.push(Appointment {
            advisor: seat.to_string(),
            name: next.name.clone(),
            role: def.role.clone(),
            bio: format!("From {}, your coalition partner. {}", p.name, next.blurb()),
            replaces: gone,
        });
    }

    /// Fill a vacated seat from its `successors`, unless the cabinet is
    /// about to collapse anyway. The newcomer starts a fresh relationship:
    /// their own starting confidence, no loyalty or disloyalty streak and
    /// no `loyal_`/`disloyal_` flag. Everything else carries on.
    pub(crate) fn appoint_successor(
        &mut self,
        advisor: &str,
        replaces: String,
        report: &mut TurnReport,
    ) {
        let max = self.content.world.cabinet.max_resignations;
        if max > 0 && self.state.resigned.len() as u32 >= max {
            return;
        }
        let content = Arc::clone(&self.content);
        let Some(def) = content.advisor(advisor) else {
            return;
        };
        let Some(next) = self.install_successor(advisor, None) else {
            return;
        };
        let entry = LogEntry {
            turn: self.state.turn,
            text: format!(
                "New {}: {}, replacing {replaces}. {}",
                def.role,
                next.name,
                next.blurb()
            ),
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry);
        if !self.candidates(advisor).is_empty() {
            self.state.appointing.insert(advisor.to_string());
        }
        report.appointments.push(Appointment {
            advisor: advisor.to_string(),
            name: next.name.clone(),
            role: def.role.clone(),
            bio: next.blurb(),
            replaces,
        });
    }

    /// Seat a successor in `advisor`'s seat with a fresh relationship:
    /// their own starting confidence, no loyalty or disloyalty streak and
    /// no `loyal_`/`disloyal_` flag. `pick` is an index into the seat's
    /// `successors` and must still be in line; `None` takes the first in
    /// line. `None` back if nobody suitable is left.
    fn install_successor(&mut self, advisor: &str, pick: Option<usize>) -> Option<SuccessorDef> {
        let (index, next) = {
            let in_line = self.candidates(advisor);
            let (i, d) = match pick {
                None => in_line.first().copied()?,
                Some(p) => in_line.iter().find(|(i, _)| *i == p).copied()?,
            };
            (i, d.clone())
        };
        self.seat_successor(advisor, index, next)
    }

    /// Seat `party`'s own minister in `advisor`'s seat (a coalition deal),
    /// as for [`Self::install_successor`]. `None` back if they have nobody
    /// in line for it.
    fn install_partner(&mut self, advisor: &str, party: &str) -> Option<SuccessorDef> {
        let (index, next) = {
            let (i, d) = self.in_line(advisor, party).first().copied()?;
            (i, d.clone())
        };
        self.seat_successor(advisor, index, next)
    }

    /// Seat the successor listed `index`th (`next`) in `advisor`'s seat.
    fn seat_successor(
        &mut self,
        advisor: &str,
        index: usize,
        next: SuccessorDef,
    ) -> Option<SuccessorDef> {
        let content = Arc::clone(&self.content);
        let def = content.advisor(advisor)?;
        let n = self.state.appointed.get(advisor).copied().unwrap_or(0);
        // Write down every holder's pick, so the seat's history survives
        // choosing someone out of order.
        let picks: Vec<u32> = (1..=n)
            .filter_map(|k| self.holder_index(advisor, k))
            .map(|i| i as u32)
            .chain([index as u32])
            .collect();
        self.state.picks.insert(advisor.to_string(), picks);
        let confidence = next.confidence.unwrap_or(def.confidence);
        self.state.appointed.insert(advisor.to_string(), n + 1);
        self.state
            .confidence
            .insert(advisor.to_string(), confidence);
        self.state.low_quarters.remove(advisor);
        self.state.high_quarters.remove(advisor);
        self.state.flags.remove(&format!("loyal_{advisor}"));
        self.state.flags.remove(&format!("disloyal_{advisor}"));
        self.leaker_leaves(advisor);
        self.state
            .agendas
            .insert(advisor.to_string(), next.agenda.unwrap_or(Agenda::Loyalist));
        Some(next)
    }

    /// Whether you may still appoint someone else to `advisor`'s seat, which
    /// a resignation has just filled with the first in line. Open until the
    /// next decision; costs nothing and takes no turn.
    pub fn can_appoint(&self, advisor: &str) -> bool {
        !self.is_over() && self.state.appointing.contains(advisor)
    }

    /// Art key for the successor listed `index`th for `advisor`'s seat (as
    /// in [`Game::candidates`]).
    pub fn candidate_portrait_id(&self, advisor: &str, index: usize) -> String {
        format!("{advisor}_{}", index + 2)
    }

    /// After a resignation filled `advisor`'s seat with the first in line,
    /// appoint `candidate` (index into the seat's `successors`, still in
    /// line) instead. The newcomer you turn down goes back in line. Free,
    /// takes no turn, and is open until the next decision.
    pub fn appoint_instead(
        &mut self,
        advisor: &str,
        candidate: usize,
    ) -> Result<Appointment, AppointError> {
        if self.is_over() {
            return Err(AppointError::GameOver);
        }
        if !self.state.appointing.contains(advisor) {
            return Err(AppointError::NotOpen);
        }
        if !self
            .candidates(advisor)
            .iter()
            .any(|(i, _)| *i == candidate)
        {
            return Err(AppointError::NotACandidate);
        }
        let content = Arc::clone(&self.content);
        let def = content.advisor(advisor).ok_or(AppointError::NotOpen)?;
        let turned_down = self.minister_name(advisor).to_string();
        // Who resigned: whoever held the seat before the newcomer.
        let n = self.state.appointed.get(advisor).copied().unwrap_or(0);
        let replaced = self.holder_name(advisor, n.saturating_sub(1));
        // Take the newcomer back out of the seat: they return to the line.
        self.state
            .appointed
            .insert(advisor.to_string(), n.saturating_sub(1));
        if let Some(p) = self.state.picks.get_mut(advisor) {
            p.truncate(n.saturating_sub(1) as usize);
        }
        let next = self
            .install_successor(advisor, Some(candidate))
            .ok_or(AppointError::NotACandidate)?;
        self.state.appointing.remove(advisor);
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!(
                "You appoint {} as {} instead of {turned_down}, who stays in line. {}",
                next.name,
                def.role,
                next.blurb()
            ),
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.actions.push(Action::Appoint {
            advisor: advisor.to_string(),
            candidate: candidate as u32,
        });
        Ok(Appointment {
            advisor: advisor.to_string(),
            name: next.name.clone(),
            role: def.role.clone(),
            bio: next.blurb(),
            replaces: replaced,
        })
    }

    /// Reshuffles you may still make this term.
    pub fn reshuffles_left(&self) -> u32 {
        let per_term = self.content.world.cabinet.reshuffles_per_term;
        let tpt = self.content.world.game.turns_per_term.max(1);
        let term = self.state.turn / tpt;
        let used = self
            .state
            .sacked
            .iter()
            .filter(|s| s.turn / tpt == term)
            .count() as u32
            + self
                .state
                .swaps
                .iter()
                .filter(|s| s.turn / tpt == term)
                .count() as u32;
        per_term.saturating_sub(used)
    }

    /// Whether the minister in `advisor`'s seat can be sacked right now,
    /// and if not, why.
    pub fn can_reshuffle(&self, advisor: &str) -> Result<(), ReshuffleError> {
        let cab = &self.content.world.cabinet;
        if self.is_over() {
            return Err(ReshuffleError::GameOver);
        }
        if cab.reshuffles_per_term == 0 {
            return Err(ReshuffleError::Off);
        }
        if self.state.forming
            || self.state.opposition
            || self.state.current.is_none()
            || self.vote().is_some()
        {
            return Err(ReshuffleError::NotNow);
        }
        if self.reshuffles_left() == 0 {
            return Err(ReshuffleError::UsedThisTerm);
        }
        self.content
            .advisor(advisor)
            .ok_or(ReshuffleError::UnknownMinister)?;
        if !self.in_cabinet(advisor) {
            return Err(ReshuffleError::Vacant);
        }
        if self.on_desk(advisor) {
            return Err(ReshuffleError::OnDesk);
        }
        if self.candidates(advisor).is_empty() {
            return Err(ReshuffleError::NoReplacement);
        }
        if !self.can_afford(&cab.reshuffle_effects) {
            return Err(ReshuffleError::CannotAfford);
        }
        Ok(())
    }

    /// Sack the minister in `advisor`'s seat and bring in the next in line.
    /// Takes no turn. Costs `cabinet.reshuffle_effects`, sets
    /// `sacked_<advisor>` for content to read, and does not count as a
    /// resignation. The newcomer starts a fresh relationship.
    pub fn reshuffle(&mut self, advisor: &str) -> Result<Appointment, ReshuffleError> {
        self.reshuffle_to(advisor, None)
    }

    /// [`Game::reshuffle`], choosing who takes the seat: `candidate` is an
    /// index into the seat's `successors` (see [`Game::candidates`]);
    /// `None` brings in the first in line. Whoever you pass over stays in
    /// line for the seat.
    pub fn reshuffle_to(
        &mut self,
        advisor: &str,
        candidate: Option<usize>,
    ) -> Result<Appointment, ReshuffleError> {
        self.can_reshuffle(advisor)?;
        if let Some(c) = candidate
            && !self.candidates(advisor).iter().any(|(i, _)| *i == c)
        {
            return Err(ReshuffleError::NotACandidate);
        }
        let content = Arc::clone(&self.content);
        let def = content
            .advisor(advisor)
            .ok_or(ReshuffleError::UnknownMinister)?;
        let name = self.minister_name(advisor).to_string();
        let holder = self.state.appointed.get(advisor).copied().unwrap_or(0);
        let changes = self.apply(&content.world.cabinet.reshuffle_effects);
        self.state.sacked.push(Sacking {
            turn: self.state.turn,
            advisor: advisor.to_string(),
            holder,
            name: name.clone(),
        });
        self.state.flags.insert(format!("sacked_{advisor}"));
        self.state.appointing.remove(advisor);
        let next = self
            .install_successor(advisor, candidate)
            .ok_or(ReshuffleError::NoReplacement)?;
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!(
                "Reshuffle: you sack {name} as {}. {} takes the seat. {}",
                def.role,
                next.name,
                next.blurb()
            ),
            changes,
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.actions.push(Action::Reshuffle {
            advisor: advisor.to_string(),
            candidate: candidate.map(|c| c as u32),
        });
        Ok(Appointment {
            advisor: advisor.to_string(),
            name: next.name.clone(),
            role: def.role.clone(),
            bio: next.blurb(),
            replaces: name,
        })
    }

    /// Whether the ministers in seats `a` and `b` can swap departments
    /// right now (Reshuffle night), and if not, why.
    pub fn can_swap(&self, a: &str, b: &str) -> Result<(), ReshuffleError> {
        let cab = &self.content.world.cabinet;
        if self.is_over() {
            return Err(ReshuffleError::GameOver);
        }
        if cab.reshuffles_per_term == 0 {
            return Err(ReshuffleError::Off);
        }
        if self.state.forming
            || self.state.opposition
            || self.state.current.is_none()
            || self.vote().is_some()
        {
            return Err(ReshuffleError::NotNow);
        }
        if self.reshuffles_left() == 0 {
            return Err(ReshuffleError::UsedThisTerm);
        }
        for id in [a, b] {
            self.content
                .advisor(id)
                .ok_or(ReshuffleError::UnknownMinister)?;
            if !self.in_cabinet(id) {
                return Err(ReshuffleError::Vacant);
            }
        }
        if a == b {
            return Err(ReshuffleError::SameSeat);
        }
        if self.on_desk(a) || self.on_desk(b) {
            return Err(ReshuffleError::OnDesk);
        }
        for id in [a, b] {
            if self.confidence(id) + self.move_grudge(id) <= cab.resign_below {
                return Err(ReshuffleError::WouldResign);
            }
        }
        Ok(())
    }

    /// Confidence the minister in `advisor`'s seat would lose by being
    /// moved: `cabinet.move_grudge`, or nothing for a loyal ally.
    pub fn move_grudge(&self, advisor: &str) -> i32 {
        if self.state.flags.contains(&format!("loyal_{advisor}")) {
            0
        } else {
            self.content.world.cabinet.move_grudge
        }
    }

    /// Reshuffle night: the ministers in seats `a` and `b` swap departments.
    /// Uses the term's reshuffle, takes no turn and costs no meters. Each
    /// takes their name, portrait, honesty, slant, leaning, agenda,
    /// confidence and loyalty streak (and `loyal_`/`disloyal_` flag) with
    /// them; the brief and the line of successors stay with the seat. Each
    /// loses [`Self::move_grudge`] confidence.
    pub fn swap(&mut self, a: &str, b: &str) -> Result<LogEntry, ReshuffleError> {
        self.can_swap(a, b)?;
        let content = Arc::clone(&self.content);
        let (Some(da), Some(db)) = (content.advisor(a), content.advisor(b)) else {
            return Err(ReshuffleError::UnknownMinister);
        };
        let (name_a, name_b) = (
            self.minister_name(a).to_string(),
            self.minister_name(b).to_string(),
        );
        let grudge = [self.move_grudge(a), self.move_grudge(b)];
        // Who they are moves with them.
        let (pa, pb) = (self.person(a), self.person(b));
        let (pa, pb) = ((pa.0.to_string(), pa.1), (pb.0.to_string(), pb.1));
        for (seat, (home, nth)) in [(a, pb), (b, pa)] {
            let holder = self.state.appointed.get(seat).copied().unwrap_or(0);
            self.state.seated.push(Seated {
                seat: seat.to_string(),
                holder,
                home,
                nth,
            });
        }
        fn swap_entries<V>(m: &mut BTreeMap<String, V>, a: &str, b: &str) {
            let va = m.remove(a);
            let vb = m.remove(b);
            if let Some(v) = vb {
                m.insert(a.to_string(), v);
            }
            if let Some(v) = va {
                m.insert(b.to_string(), v);
            }
        }
        swap_entries(&mut self.state.confidence, a, b);
        swap_entries(&mut self.state.agendas, a, b);
        swap_entries(&mut self.state.low_quarters, a, b);
        swap_entries(&mut self.state.high_quarters, a, b);
        swap_entries(&mut self.state.overruled, a, b);
        for kind in ["loyal", "disloyal", "leaker", "leaker_caught"] {
            let (fa, fb) = (format!("{kind}_{a}"), format!("{kind}_{b}"));
            let (ha, hb) = (self.state.flags.remove(&fa), self.state.flags.remove(&fb));
            if hb {
                self.state.flags.insert(fa);
            }
            if ha {
                self.state.flags.insert(fb);
            }
        }
        // The grudge each had coming was worked out in their old seat.
        for (seat, g) in [(b, grudge[0]), (a, grudge[1])] {
            if let Some(c) = self.state.confidence.get_mut(seat) {
                *c = (*c + g).clamp(0, 100);
            }
        }
        // A swapped-in newcomer's appointment is settled.
        self.state.appointing.remove(a);
        self.state.appointing.remove(b);
        self.state.swaps.push(Swap {
            turn: self.state.turn,
            seats: [a.to_string(), b.to_string()],
        });
        let sulk = match (grudge[0] < 0, grudge[1] < 0) {
            (true, true) => " Neither of them asked to move.".to_string(),
            (true, false) => format!(" {name_a} did not ask to move."),
            (false, true) => format!(" {name_b} did not ask to move."),
            (false, false) => String::new(),
        };
        let entry = LogEntry {
            turn: self.state.turn,
            text: format!(
                "Reshuffle night: {name_a} moves from {} to {}, and {name_b} takes {}.{sulk}",
                da.role, db.role, da.role
            ),
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        self.state.actions.push(Action::Swap {
            a: a.to_string(),
            b: b.to_string(),
        });
        Ok(entry)
    }

    pub(crate) fn advance(&mut self, report: &mut TurnReport) {
        // Collapse can happen immediately from the choice itself.
        if self.check_collapse(report) {
            return;
        }
        let cfg = self.content.world.game.clone();
        let last_turn = self.content.last_turn();
        // Loop handles "quiet" turns where nothing is eligible.
        loop {
            let policy_drift = self.policy_drift(1, &[]);
            self.state.turn += 1;
            let turn = self.state.turn;

            // Drift.
            let drift: Effects = self
                .content
                .meters()
                .filter(|m| m.per_turn != 0 && turn.is_multiple_of(m.drift_every.max(1)))
                .map(|m| (m.id.clone(), m.per_turn))
                .collect();
            if !drift.is_empty() {
                self.apply(&drift);
            }
            self.budget_lands(&policy_drift);

            self.press_bias(turn, report);
            self.cabinet_loyalty(turn, report);

            // Delayed consequences.
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.state.scheduled)
                .into_iter()
                .partition(|s| s.due <= turn);
            self.state.scheduled = later;
            for s in due {
                // Always roll, so the RNG stream doesn't depend on state.
                let roll = self.state.rng.unit() as f32;
                if roll >= s.delayed.chance || !self.meets(&s.delayed.requires) {
                    continue;
                }
                let leaves = s.delayed.leaves.as_deref();
                if leaves.is_some_and(|seat| self.out_of_post(seat)) {
                    continue;
                }
                let changes = self.apply(&s.delayed.effects);
                for f in &s.delayed.set_flags {
                    self.state.flags.insert(f.clone());
                }
                let proven_right = self.prove_right(&s.warned, &s.backed, &changes, turn);
                let entry = LogEntry {
                    turn,
                    text: s.delayed.text.trim().to_string(),
                    changes,
                    origin: Some(s.origin),
                    proven_right,
                };
                self.state.log.push(entry.clone());
                report.events.push(entry);
                if let Some(seat) = leaves {
                    self.leave_office(seat, report);
                }
            }

            let settled = self.settle_conflicts(turn);
            report.events.extend(settled);
            let out = self.reasons_come_out(turn);
            report.events.extend(out);

            self.newsroom(turn, report);
            self.leaks(turn, report);
            self.crisis_moves(report);
            // Last, so its bill never ends a game: it goes unpaid instead.
            self.project_years(report);
            // Nor does the inquiry's report.
            let found = self.inquiry_reports(turn);
            report.events.extend(found);

            if self.check_collapse(report) {
                return;
            }

            self.earn_capital();

            // Election at the end of each term.
            if turn.is_multiple_of(cfg.turns_per_term) {
                let term = turn / cfg.turns_per_term;
                let noise = self.state.rng.symmetric(cfg.election_noise);
                let mut count = self.projected_election(noise);
                let share = count.yours().votes;
                // A hung parliament: you choose how to govern, unless the
                // game ends with this term anyway.
                let hung = term < cfg.terms
                    && turn < last_turn
                    && count.yours().seats < count.majority
                    && self.can_form_any(&count);
                if hung {
                    count.won = false;
                    count.coalition.clear();
                }
                let won = count.won;
                let partners = count.coalition.clone();
                let result = ElectionResult {
                    term,
                    share,
                    won,
                    hung,
                    breakdown: self
                        .content
                        .world
                        .factions
                        .iter()
                        .map(|f| (f.id.clone(), self.value(&f.id)))
                        .collect(),
                    count: Some(count),
                    regions: self.projected_regions(noise),
                    groups: election::your_votes(&self.content, &self.group_approvals(), noise),
                };
                self.state.elections.push(result.clone());
                report.election = Some(result);
                if hung {
                    self.state.forming = true;
                    return;
                }
                if !won {
                    self.end(Ending::LostElection { term, share }, report);
                    return;
                }
                if term >= cfg.terms && self.content.goal().is_none() {
                    self.end(Ending::Retired { terms: term }, report);
                    return;
                }
                if turn < last_turn {
                    self.take_office(&partners, report);
                }
            }

            // A scenario's clock: judge its goal.
            if turn >= last_turn {
                let result = self.judge();
                let quarters = turn;
                self.end(Ending::Scenario { quarters, result }, report);
                return;
            }

            // A turn with no ordinary paper still has room for a crisis's.
            if self.draw_next(&mut report.events) || self.crisis_sits(report) {
                return;
            }
        }
    }

    /// After a won election that keeps you in office: set the coalition
    /// flags content reads (`coalition` and `partner_<party id>` when you
    /// govern with partners, cleared when you govern alone) and give the
    /// cabinet its honeymoon confidence boost.
    pub(crate) fn take_office(&mut self, partners: &[String], report: &mut TurnReport) {
        let ec = &self.content.world.election;
        self.state.flags.remove("coalition");
        // How you got into office last time no longer holds.
        if let Some(f) = &ec.forming {
            for flag in f.minority.set_flags.iter().chain(&f.court_flags) {
                self.state.flags.remove(flag);
            }
        }
        for p in &ec.parties {
            self.state.flags.remove(&format!("partner_{}", p.id));
        }
        if !partners.is_empty() {
            self.state.flags.insert("coalition".into());
            for p in partners {
                self.state.flags.insert(format!("partner_{p}"));
            }
        }
        self.dismiss_partner_ministers(partners, report);
        let cap = &self.content.world.capital;
        let (won, why) = (cap.election_win, cap.election_why.trim().to_string());
        self.change_capital(won as i32, why);
        let ec = &self.content.world.election;
        if ec.honeymoon == 0 {
            return;
        }
        let text = if ec.honeymoon_text.trim().is_empty() {
            "Re-elected, your cabinet closes ranks behind you.".to_string()
        } else {
            ec.honeymoon_text.trim().to_string()
        };
        let boost = ec.honeymoon;
        let sitting: Vec<String> = self
            .content
            .world
            .advisors
            .iter()
            .map(|a| a.id.clone())
            .filter(|id| self.in_cabinet(id))
            .collect();
        for id in sitting {
            if let Some(c) = self.state.confidence.get_mut(&id) {
                *c = (*c + boost).clamp(0, 100);
            }
        }
        let entry = LogEntry {
            turn: self.state.turn,
            text,
            changes: Effects::new(),
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        report.events.push(entry);
    }

    /// A paper's goodwill towards you (0 = neutral).
    pub fn goodwill(&self, paper: &str) -> i32 {
        self.state.press_goodwill.get(paper).copied().unwrap_or(0)
    }

    /// Whether press move `action` aimed at `paper` can be made now.
    pub fn can_press_move(&self, action: &str, paper: &str) -> Result<(), PressError> {
        if self.is_over() {
            return Err(PressError::GameOver);
        }
        let n = &self.content.world.newsroom;
        if !n.moves.iter().any(|m| m.id == action) {
            return Err(PressError::UnknownMove);
        }
        if !n.paper.iter().any(|p| p.id == paper)
            || !self.content.press.paper.iter().any(|p| p.id == paper)
        {
            return Err(PressError::UnknownPaper);
        }
        if self
            .state
            .press_moves
            .last()
            .is_some_and(|m| m.turn == self.state.turn)
        {
            return Err(PressError::AlreadyThisQuarter);
        }
        Ok(())
    }

    /// Court, trade with or fight a paper. Takes no turn; one a quarter.
    pub fn press_move(&mut self, action: &str, paper: &str) -> Result<LogEntry, PressError> {
        self.can_press_move(action, paper)?;
        let content = Arc::clone(&self.content);
        let n = &content.world.newsroom;
        let mv = n
            .moves
            .iter()
            .find(|m| m.id == action)
            .ok_or(PressError::UnknownMove)?;
        let def = content
            .press
            .paper
            .iter()
            .find(|p| p.id == paper)
            .ok_or(PressError::UnknownPaper)?;
        let limit = n.relation_limit.max(0);
        for desk in &n.paper {
            let delta = if desk.id == paper {
                mv.relation
            } else {
                mv.rivals
            };
            let g = self
                .state
                .press_goodwill
                .entry(desk.id.clone())
                .or_insert(0);
            *g = (*g + delta).clamp(-limit, limit);
        }
        let changes = self.apply(&mv.effects_on(def.side()));
        for f in &mv.set_flags {
            self.state.flags.insert(f.clone());
        }
        let turn = self.state.turn;
        let entry = LogEntry {
            turn,
            text: mv.text.replace("{paper}", &def.name),
            changes,
            origin: None,
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        self.state.press_moves.push(crate::newsroom::MoveTaken {
            turn,
            action: mv.id.clone(),
            paper: paper.to_string(),
        });
        self.state.actions.push(Action::Press {
            press_move: mv.id.clone(),
            paper: paper.to_string(),
        });
        Ok(entry)
    }

    /// The newsroom's quarter: maybe a paper runs a story you hoped stayed
    /// buried. Uses its own seeded RNG so the main stream is untouched.
    fn newsroom(&mut self, turn: u32, report: &mut TurnReport) {
        let content = Arc::clone(&self.content);
        let n = &content.world.newsroom;
        if n.every == 0
            || !turn.is_multiple_of(n.every)
            || (self.state.history.len() as u32) < n.min_decisions
        {
            return;
        }
        let lean = self.lean();
        let mut best: Option<(i32, &crate::newsroom::Story, &crate::press::Paper)> = None;
        for story in &n.story {
            if self.state.stories.iter().any(|r| r.story == story.id)
                || !self.meets(&story.requires)
            {
                continue;
            }
            for desk in &n.paper {
                let Some(paper) = content.press.paper.iter().find(|p| p.id == desk.id) else {
                    continue;
                };
                let c = crate::newsroom::chance(
                    n,
                    desk.appetite,
                    paper.slant,
                    story,
                    lean,
                    self.goodwill(&desk.id),
                );
                if best.is_none_or(|(b, _, _)| c > b) {
                    best = Some((c, story, paper));
                }
            }
        }
        let Some((c, story, paper)) = best else {
            return;
        };
        let mut rng = Rng::new(
            self.state.seed
                ^ u64::from(turn + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93)
                ^ 0x5EED_F7E5_5EED_0F7E,
        );
        if rng.below(100) >= c.max(0) as u64 {
            return;
        }
        let changes = self.apply(&story.effects);
        for f in &story.set_flags {
            self.state.flags.insert(f.clone());
        }
        let headline = n
            .text
            .replace("{paper}", &paper.name)
            .replace("{headline}", story.headline.trim());
        let entry = LogEntry {
            turn,
            text: format!("{headline} {}", story.text.trim()),
            changes,
            origin: self.origin_of(&story.requires.flags),
            proven_right: Vec::new(),
        };
        self.state.log.push(entry.clone());
        report.events.push(entry);
        self.state.stories.push(crate::newsroom::StoryRun {
            turn,
            story: story.id.clone(),
            paper: paper.id.clone(),
        });
        if let Some(d) = &story.dilemma {
            self.state.queued.push((turn, d.clone()));
        }
    }

    /// Put a dilemma on the desk for `turn`, unless it is waiting already.
    pub(crate) fn queue_once(&mut self, turn: u32, dilemma: &str) {
        if !self.state.queued.iter().any(|(_, d)| d == dilemma) {
            self.state.queued.push((turn, dilemma.to_string()));
        }
    }

    /// The latest decision that set one of `flags`, for "because of …".
    fn origin_of(&self, flags: &[String]) -> Option<Origin> {
        self.state.history.iter().rev().find_map(|o| {
            let d = self.content.dilemma(&o.dilemma)?;
            let c = d.taken(o)?;
            (c.set_flags.iter().any(|f| flags.contains(f))
                || c.promise.as_ref().is_some_and(|p| flags.contains(&p.flag)))
            .then(|| o.clone())
        })
    }

    /// The press treats governments differently depending on their lean.
    fn press_bias(&mut self, turn: u32, report: &mut TurnReport) {
        let p = self.content.world.politics.clone();
        if !turn.is_multiple_of(p.bias_every.max(1))
            || (self.state.history.len() as u32) < p.min_decisions
            || self.content.meter("press").is_none()
        {
            return;
        }
        let lean = self.lean();
        let (hit, text) = if lean < 0.0 {
            ((-lean * p.press_bias_left).round() as i32, p.bias_text_left)
        } else {
            (
                (lean * p.press_bias_right).round() as i32,
                p.bias_text_right,
            )
        };
        if hit <= 0 {
            return;
        }
        let mut fx = Effects::new();
        fx.insert("press".into(), -hit);
        let changes = self.apply(&fx);
        if !changes.is_empty() {
            let entry = LogEntry {
                turn,
                text,
                changes,
                origin: None,
                proven_right: Vec::new(),
            };
            self.state.log.push(entry.clone());
            report.events.push(entry);
        }
    }

    /// Ministers who stay unhappy for long enough turn disloyal, and ones who
    /// stay content become loyal allies. Each sets a flag content can read
    /// (`disloyal_<id>` / `loyal_<id>`); turning one way clears the other.
    /// A streak restarts once its flag is set, so content that clears the
    /// flag (a minister brought back in) is not overridden next quarter.
    fn cabinet_loyalty(&mut self, turn: u32, report: &mut TurnReport) {
        let cfg = self.content.world.cabinet.clone();
        if cfg.disloyal_after == 0 && cfg.loyal_after == 0 {
            return;
        }
        let content = Arc::clone(&self.content);
        for a in &content.world.advisors {
            if !self.in_cabinet(&a.id) {
                continue;
            }
            let c = self.confidence(&a.id);
            let low = self.state.low_quarters.entry(a.id.clone()).or_default();
            *low = if c < cfg.disloyal_below { *low + 1 } else { 0 };
            let turned_low = cfg.disloyal_after > 0 && *low >= cfg.disloyal_after;
            if turned_low {
                *low = 0;
            }
            let high = self.state.high_quarters.entry(a.id.clone()).or_default();
            *high = if c >= cfg.loyal_above { *high + 1 } else { 0 };
            let turned_high = cfg.loyal_after > 0 && *high >= cfg.loyal_after;
            if turned_high {
                *high = 0;
            }
            // Authored lines name the original minister; successors get
            // the generic line with their own name.
            let original = self
                .original_def(&a.id)
                .map(|o| o.id.clone())
                .and_then(|id| content.advisor(&id));
            let name = self.minister_name(&a.id).to_string();
            let (set, clear, text, fallback) = if turned_low {
                (
                    "disloyal",
                    "loyal",
                    original.map_or("", |o| o.disloyal_text.as_str()),
                    format!("{name} has stopped defending you in private."),
                )
            } else if turned_high {
                (
                    "loyal",
                    "disloyal",
                    original.map_or("", |o| o.loyal_text.as_str()),
                    format!("{name} has tied their fortunes to yours."),
                )
            } else {
                continue;
            };
            self.state.flags.remove(&format!("{clear}_{}", a.id));
            if !self.state.flags.insert(format!("{set}_{}", a.id)) {
                continue; // already so; no news
            }
            let text = if text.trim().is_empty() {
                fallback
            } else {
                text.trim().to_string()
            };
            let entry = LogEntry {
                turn,
                text,
                changes: Effects::new(),
                origin: None,
                proven_right: Vec::new(),
            };
            self.state.log.push(entry.clone());
            report.events.push(entry);
        }
    }

    fn schedule(
        &mut self,
        delayed: &[Delayed],
        origin: &Origin,
        warned: &[String],
        backed: &[String],
    ) {
        for d in delayed {
            let due = if d.in_months > 0 {
                self.turn_after_months(origin.turn, d.in_months)
            } else {
                origin.turn + d.in_turns.max(1)
            };
            // It names whoever you dealt with, even if they have gone since.
            let mut delayed = d.clone();
            delayed.text = self.name_ministers(&delayed.text);
            self.state.scheduled.push(Scheduled {
                due,
                delayed,
                origin: origin.clone(),
                warned: warned.to_vec(),
                backed: backed.to_vec(),
            });
        }
    }

    /// Who holds `advisor`'s seat now, as a key that stays with the person
    /// through swaps and is new for each successor: the seat's portrait key
    /// (`finance`, `finance_2`, ...).
    pub fn holder_key(&self, advisor: &str) -> String {
        self.portrait_id(advisor)
    }

    /// Times the minister now in `advisor`'s seat warned you against a
    /// decision whose delayed consequence later landed and hurt.
    pub fn proven_right(&self, advisor: &str) -> u32 {
        if !self.in_cabinet(advisor) {
            return 0;
        }
        let key = self.holder_key(advisor);
        self.state.proven_right.get(&key).copied().unwrap_or(0)
    }

    /// Ministers who spoke for or against `choice` (as the player heard
    /// it), as holder keys. Judged before the choice changes anything.
    fn spoke(&self, choice: &Choice, stance: Stance) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for a in self.advice(choice) {
            if a.stance == stance {
                let key = self.holder_key(&a.advisor);
                if !out.contains(&key) {
                    out.push(key);
                }
            }
        }
        out
    }

    /// Net effect of `changes` on the meters in `cares` (all of them when
    /// `cares` is empty), counting a meter with only a `fail_above` line
    /// the other way. Negative means it hurt.
    pub(crate) fn harm(&self, changes: &Effects, cares: &[String]) -> i32 {
        changes
            .iter()
            .filter(|(k, _)| cares.is_empty() || cares.contains(k))
            .map(|(k, v)| {
                let inverted = self
                    .content
                    .meters()
                    .any(|m| m.id == *k && m.fail_above.is_some() && m.fail_below.is_none());
                if inverted { -v } else { *v }
            })
            .sum()
    }

    /// A delayed consequence has landed with `changes`. Each minister in
    /// `warned` still in the cabinet whose own brief (`cares`) it hurt was
    /// proven right: they gain
    /// `cabinet.proven_right_confidence` and a proven-right count, and says
    /// one line from their seat's pool. No RNG: the line is picked by count.
    fn prove_right(
        &mut self,
        warned: &[String],
        backed: &[String],
        changes: &Effects,
        turn: u32,
    ) -> Vec<ProvenRight> {
        let boost = self.content.world.cabinet.proven_right_confidence;
        if warned.is_empty() || boost <= 0 {
            return Vec::new();
        }
        let content = Arc::clone(&self.content);
        let mut out = Vec::new();
        for def in &content.world.advisors {
            let seat = def.id.as_str();
            if !self.in_cabinet(seat) {
                continue;
            }
            let key = self.holder_key(seat);
            if !warned.contains(&key) || self.harm(changes, &def.cares) >= 0 {
                continue;
            }
            if let Some(c) = self.state.confidence.get_mut(seat) {
                *c = (*c + boost).clamp(0, 100);
            }
            let n = self.state.proven_right.entry(key).or_default();
            *n += 1;
            let count = *n;
            let quote = if def.proven_right.is_empty() {
                String::new()
            } else {
                let i = (count as usize + turn as usize) % def.proven_right.len();
                def.proven_right[i].trim().to_string()
            };
            out.push(ProvenRight {
                advisor: seat.to_string(),
                name: self.minister_name(seat).to_string(),
                role: def.role.clone(),
                quote,
            });
        }
        // Whoever talked you into it loses as much face as the warners gain.
        if !out.is_empty() {
            for def in &content.world.advisors {
                let seat = def.id.as_str();
                if self.in_cabinet(seat)
                    && backed.contains(&self.holder_key(seat))
                    && let Some(c) = self.state.confidence.get_mut(seat)
                {
                    *c = (*c - boost).clamp(0, 100);
                }
            }
        }
        out
    }

    pub(crate) fn end(&mut self, ending: Ending, report: &mut TurnReport) {
        self.state.ending = Some(ending.clone());
        self.state.current = None;
        report.ending = Some(ending);
    }

    pub(crate) fn check_collapse(&mut self, report: &mut TurnReport) -> bool {
        let max = self.content.world.cabinet.max_resignations;
        if max > 0 && self.state.resigned.len() as u32 >= max {
            let ending = Ending::CabinetCollapse {
                resigned: self.state.resigned.clone(),
            };
            self.end(ending, report);
            return true;
        }
        let hit = self.content.meters().find(|m| {
            let v = self.value(&m.id);
            m.fail_below.is_some_and(|t| v <= t) || m.fail_above.is_some_and(|t| v >= t)
        });
        if let Some(m) = hit {
            let ending = Ending::Collapse {
                meter: m.id.clone(),
                text: m.fail_text.clone(),
            };
            self.end(ending, report);
            true
        } else {
            false
        }
    }

    /// Apply effects with clamping; returns the actual change per meter. A
    /// change to a hidden record is returned as what it did to approval.
    pub(crate) fn apply(&mut self, effects: &Effects) -> Effects {
        let content = Arc::clone(&self.content);
        let mut out = Effects::new();
        let mut before = BTreeMap::new();
        for (id, delta) in effects {
            let Some(kind) = content.meter_ref(id) else {
                continue; // validator catches unknown ids
            };
            let Some(def) = content.meter(id) else {
                continue;
            };
            match kind {
                MeterRef::Stat(_) => {}
                MeterRef::Faction(_) => {
                    before.entry(id.as_str()).or_insert(self.value(id));
                }
                MeterRef::Record(_) => {
                    for f in &content.world.factions {
                        before.entry(f.id.as_str()).or_insert(self.value(&f.id));
                    }
                }
            }
            let meters = match kind {
                MeterRef::Record(_) => &mut self.state.records,
                _ => &mut self.state.values,
            };
            let v = meters.entry(id.clone()).or_insert(def.start);
            let old = *v;
            *v = (*v + delta).clamp(def.min, def.max);
            if matches!(kind, MeterRef::Stat(_)) && *v != old {
                out.insert(id.clone(), *v - old);
            }
        }
        for (id, was) in before {
            let change = self.value(id) - was;
            if change != 0 {
                out.insert(id.to_string(), change);
            }
        }
        out
    }

    pub fn meets(&self, r: &Requirements) -> bool {
        self.meets_as(r, |k| self.value(k))
    }

    /// Whether `r` would hold if the meters stood where `value` says.
    pub(crate) fn meets_as(&self, r: &Requirements, value: impl Fn(&str) -> i32) -> bool {
        let t = self.state.turn;
        r.min_turn.is_none_or(|m| t >= m)
            && r.max_turn.is_none_or(|m| t <= m)
            && r.flags.iter().all(|f| self.state.flags.contains(f))
            && !r.not_flags.iter().any(|f| self.state.flags.contains(f))
            && (r.any_flags.is_empty() || r.any_flags.iter().any(|f| self.state.flags.contains(f)))
            && r.min.iter().all(|(k, v)| value(k) >= *v)
            && r.max.iter().all(|(k, v)| value(k) <= *v)
            && self.posts_hold(r)
    }

    pub(crate) fn eligible(&self, d: &Dilemma) -> bool {
        if d.followup_only
            || !self.is_open(&d.unlock)
            || self.skips(d)
            || self.state.deferred.contains(&d.id)
            || (d.campaign && !self.campaign_quarter())
            || (d.speech && !self.speech_quarter())
        {
            return false;
        }
        if let Some(&last) = self.state.seen.get(&d.id)
            && (d.once || self.state.turn.saturating_sub(last) < d.cooldown.max(1))
        {
            return false;
        }
        self.meets(&d.requires)
    }

    /// End-of-game reveal: each minister and the agenda they really had.
    pub fn agenda_reveal(&self) -> Vec<String> {
        self.content
            .world
            .advisors
            .iter()
            .map(|a| {
                let ag = self.agenda(&a.id);
                format!(
                    "{} ({}): {}, who {}.",
                    self.minister_name(&a.id),
                    a.role,
                    ag.label(),
                    ag.describe()
                )
            })
            .collect()
    }

    /// Pick the next dilemma. Returns true if one is now pending.
    pub(crate) fn draw_next(&mut self, events: &mut Vec<LogEntry>) -> bool {
        let turn = self.state.turn;

        // A campaign card comes first in the last quarter of a term, and a
        // speech card in the first quarter after an election; any followup
        // due now waits a quarter.
        let first = |d: &Dilemma| d.campaign || d.speech;
        let campaign = self
            .content
            .dilemmas
            .iter()
            .any(|d| first(d) && self.eligible(d));

        // A followup that comes due while its own cooldown still runs (two
        // newspaper stories in a row both queue "The Story Breaks") is
        // dropped: you have just dealt with it. A deferred dilemma always
        // comes back. One about a subject this game leaves out goes too,
        // whenever it is due.
        let skipped = |g: &Self, id: &str| g.content.dilemma(id).is_some_and(|d| g.skips(d));
        let recent = |g: &Self, id: &str| {
            !g.state.deferred.contains(id)
                && g.content.dilemma(id).is_some_and(|d| {
                    g.state.seen.get(id).is_some_and(|&last| {
                        d.once || turn.saturating_sub(last) < d.cooldown.max(1)
                    })
                })
        };
        // Nor does one about a minister who has left the post, even if you
        // slept on it.
        let gone = |g: &Self, id: &str| {
            g.content
                .dilemma(id)
                .is_some_and(|d| !g.posts_hold(&d.requires))
        };
        let stale: Vec<usize> = (0..self.state.queued.len())
            .filter(|&i| {
                let (due, id) = &self.state.queued[i];
                skipped(self, id) || (*due <= turn && (recent(self, id) || gone(self, id)))
            })
            .collect();
        for i in stale.into_iter().rev() {
            self.state.queued.remove(i);
        }

        // Polling day doesn't move for a followup: those wait too.
        if !campaign && let Some(id) = self.byelection_due() {
            self.state.seen.insert(id.clone(), turn);
            self.state.current = Some(id);
            return true;
        }

        // Followups take priority, oldest first.
        self.state.queued.sort();
        if !campaign
            && let Some(pos) = self.state.queued.iter().position(|(due, id)| {
                *due <= turn
                    && self.content.dilemma(id).is_some_and(|d| {
                        // A deferred dilemma always comes back: you only put
                        // it off, it didn't go away.
                        self.state.deferred.contains(id) || self.meets(&d.requires)
                    })
            })
        {
            let (_, id) = self.state.queued.remove(pos);
            self.state.seen.insert(id.clone(), turn);
            self.plant_clues(&id);
            self.state.current = Some(id);
            return true;
        }

        let pool: Vec<(usize, u32)> = self
            .content
            .dilemmas
            .iter()
            .enumerate()
            .filter(|(_, d)| self.eligible(d) && (first(d) || !campaign))
            .map(|(i, d)| (i, d.weight.max(1)))
            .collect();
        let Some(picked) = self.draw_weighted(pool) else {
            let entry = LogEntry {
                turn,
                text: format!(
                    "A quiet {}.",
                    self.content.world.game.turn_label.to_lowercase()
                ),
                changes: Effects::new(),
                origin: None,
                proven_right: Vec::new(),
            };
            self.state.log.push(entry.clone());
            events.push(entry);
            return false;
        };
        let id = self.content.dilemmas[picked].id.clone();
        self.state.seen.insert(id.clone(), turn);
        self.plant_clues(&id);
        self.fill_evening(&id);
        self.state.current = Some(id);
        true
    }

    /// Draw one of `pool` (index, weight). `None`, and no roll, if it is
    /// empty.
    pub(crate) fn draw_weighted(&mut self, pool: Vec<(usize, u32)>) -> Option<usize> {
        let total: u64 = pool.iter().map(|(_, w)| *w as u64).sum();
        let first = pool.first()?.0;
        let mut roll = self.state.rng.below(total);
        for (i, w) in pool {
            if roll < w as u64 {
                return Some(i);
            }
            roll -= w as u64;
        }
        Some(first)
    }

    pub fn meter_kind(&self, id: &str) -> Option<MeterRef> {
        self.content.meter_ref(id)
    }
}

/// The scenario's goal, opening the chronicle after its intro.
fn goal_entry(content: &Content) -> Option<LogEntry> {
    let goal = content.goal()?;
    let mut text = format!(
        "Your goal, after {} quarters: {}",
        content.last_turn(),
        goal.target.summary.trim()
    );
    if let Some(g) = &goal.gold {
        text.push_str(&format!(" For gold: {}", g.summary.trim()));
    }
    Some(LogEntry {
        turn: 0,
        text,
        changes: Effects::new(),
        origin: None,
        proven_right: Vec::new(),
    })
}

/// Draw each minister's hidden agenda from `cabinet.agendas`. Uses its own
/// RNG stream (derived from the seed) so adding agendas doesn't reshuffle
/// the rest of a seeded game.
pub(crate) fn draw_agendas(content: &Content, seed: u64) -> BTreeMap<String, Agenda> {
    let cab = &content.world.cabinet;
    let total: u64 = cab.agendas.values().map(|w| *w as u64).sum();
    let mut rng = Rng::new(seed ^ 0xA6E1_DA5E_ED00_0001);
    let mut plotters = 0;
    let mut out = BTreeMap::new();
    for a in &content.world.advisors {
        let mut agenda = match a.agenda {
            Some(fixed) => fixed,
            None if total == 0 => Agenda::Loyalist,
            None => {
                let mut r = rng.below(total);
                let mut pick = Agenda::Loyalist;
                for (ag, w) in &cab.agendas {
                    if r < *w as u64 {
                        pick = *ag;
                        break;
                    }
                    r -= *w as u64;
                }
                pick
            }
        };
        if agenda == Agenda::Plotter {
            if a.agenda.is_none() && plotters >= cab.max_plotters {
                agenda = Agenda::Loyalist;
            } else {
                plotters += 1;
            }
        }
        out.insert(a.id.clone(), agenda);
    }
    out
}
