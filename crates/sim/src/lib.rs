//! Headless simulation core. No rendering, no I/O beyond content loading.
//! Every front-end (desktop GUI, terminal, balance bots, a future Godot
//! front-end via godot-rust) drives the same [`Game`].

pub mod accounts;
pub mod background;
pub mod balance;
pub mod briefing;
pub mod bureau;
pub mod byelection;
pub mod calendar;
pub mod capital;
pub mod classified;
pub mod clues;
pub mod content;
pub mod crisis;
pub mod dossier;
pub mod election;
pub mod electorate;
pub mod evenings;
pub mod forming;
pub mod game;
pub mod inheritance;
pub mod inquiry;
pub mod leader;
pub mod leaks;
pub mod legacy;
pub mod newsroom;
pub mod own_memoir;
pub mod packs;
pub mod path;
pub mod policies;
pub mod posts;
pub mod press;
pub mod projects;
pub mod questions;
pub mod recap;
pub mod replay;
pub mod rng;
pub mod rotation;
pub mod save;
pub mod scenario;
pub mod subjects;
pub mod translation;
pub mod unlocks;
pub mod validate;
pub mod voices;
pub mod vote;

pub use accounts::{Account, Briefings, Conflict, Note, Reckoning};
pub use background::Background;
pub use bureau::{Bulletin, Figure};
pub use byelection::{Byelection, ByelectionConfig, Forecast};
pub use capital::{CapitalChange, Spend};
pub use clues::{Clue, ClueSource};
pub use content::{
    Choice, Content, ContentError, Difficulty, Dilemma, MeterDef, PollBy, Scenario, Temperament,
    UnlockAt,
};
pub use crisis::{CrisisDef, CrisisOutcome, CrisisRun, Heading, Sitting};
pub use dossier::DossierNote;
pub use forming::{Government, Offer};
pub use game::{
    AppointError, DeputyMemo, Ending, Game, GameError, Poll, PollError, PollReading, QuarterChange,
    ReshuffleError, Sacking, Seated, Snapshot, Swap, TurnReport, Upcoming,
};
pub use inheritance::{CarryDef, CarryKind, Inheritance};
pub use inquiry::{
    Evidence, Finding, Hearing, InquiryError, InquiryRun, Proof, Reply, Testified, Topic,
};
pub use leader::{Leader, LeaderChoices, Pronouns};
pub use own_memoir::Memoir;
pub use packs::{Pack, PackError, PackInfo, PackRef};
pub use policies::{PolicyDef, PolicyError, PolicyLevel, PolicySetting};
pub use projects::{ProjectDef, ProjectError, ProjectMove, ProjectOutcome, ProjectRun};
pub use questions::{Answered, Asked, Question, QuestionDef, QuestionError, Tone};
pub use replay::{Action, REPLAY_FORMAT, Replay, ReplayError, Step};
pub use save::{SAVE_FORMAT, SaveError, SaveGame};
pub use scenario::{GoalCheck, ScenarioResult};
pub use subjects::SubjectDef;
pub use unlocks::{Reward, Unlocks};
pub use vote::CabinetVote;

use std::path::PathBuf;

/// Locate the `content/` directory: `$LEADER_CONTENT`, then next to the
/// executable (shipped builds), then walking up from the cwd (dev).
pub fn find_content_dir() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("LEADER_CONTENT") {
        return Some(PathBuf::from(p));
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("content"));
    }
    if let Ok(mut dir) = std::env::current_dir() {
        loop {
            candidates.push(dir.join("content"));
            if !dir.pop() {
                break;
            }
        }
    }
    candidates
        .into_iter()
        .find(|p| p.join("world.toml").is_file())
}
