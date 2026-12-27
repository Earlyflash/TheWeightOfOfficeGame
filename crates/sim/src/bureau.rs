//! The statistics bureau (#241): an independent office that publishes the
//! true figures for a few meters, one quarter late. It costs nothing but
//! time, and it shows afterwards how far off a minister's briefing was.
//!
//! Configured in `[bureau]` of `world.toml`. At the start of every quarter
//! the sim notes the true value of each of its meters beside what the
//! minister on that brief said; the bulletin on your desk is the note from
//! the last quarter you played. The bureau only reads the state, so no true
//! value ever moves because of it.
//!
//! Content bends it through three flags:
//!
//! - [`HELD`]: nothing is published, until [`RELEASED`] is set as well.
//! - [`CAPTURED`]: the figures come out rosier than the truth.

use crate::briefing::fnv;
use crate::game::Game;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Content sets this when you have the figures held back...
pub const HELD: &str = "bureau_held";
/// ...and this when they come out after all.
pub const RELEASED: &str = "bureau_released";
/// Content sets this when the bureau answers to you, and clears it when it
/// is independent again.
pub const CAPTURED: &str = "bureau_captured";

/// `[bureau]` in `world.toml`. Off when absent.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BureauConfig {
    pub name: String,
    /// The meters it publishes, in the bulletin's order.
    pub meters: Vec<String>,
    /// A briefing this many points off the published figure or fewer is
    /// rounding, not worth a line.
    pub tolerance: i32,
    /// The most a captured bureau adds to a figure, in meter points.
    pub captured_skew: i32,
}

/// What the bureau knows about one quarter, noted as it began.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quarter {
    pub turn: u32,
    pub notes: Vec<Note>,
}

/// One meter as it stood, and as its minister briefed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub meter: String,
    pub truth: i32,
    /// The seat that briefed it and what they said, if anybody did.
    pub told: Option<(String, i32)>,
}

/// The bulletin on your desk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulletin {
    /// The quarter the figures are for.
    pub turn: u32,
    pub figures: Vec<Figure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure {
    pub meter: String,
    /// The figure as published: the truth, unless the bureau is captured.
    pub value: i32,
    /// The seat whose briefing that quarter was off, and what they said.
    pub contradicts: Option<(String, i32)>,
}

impl Game {
    /// Note this quarter's figures as it begins. Called again within a
    /// quarter (a government formed after an election), the later note
    /// stands: it is what is on the desk when you decide.
    pub(crate) fn note_figures(&mut self) {
        let Some(cfg) = &self.content.world.bureau else {
            return;
        };
        if self.is_over() {
            return;
        }
        let turn = self.state.turn;
        let notes = cfg
            .meters
            .iter()
            .map(|m| Note {
                meter: m.clone(),
                truth: self.value(m),
                told: self.briefed(m).map(|b| (b.advisor, b.reported)),
            })
            .collect();
        let kept = &mut self.state.bureau;
        kept.retain(|q| q.turn != turn);
        kept.push(Quarter { turn, notes });
        // Only the last quarter is ever published.
        let old = kept.len().saturating_sub(2);
        kept.drain(..old);
    }

    /// Whether the bureau's figures are being held back.
    pub fn figures_held(&self) -> bool {
        let f = &self.state.flags;
        self.content.world.bureau.is_some() && f.contains(HELD) && !f.contains(RELEASED)
    }

    /// The bureau's latest bulletin: the figures for the last quarter you
    /// played. `None` in the first quarter, while they are held back, and
    /// once the game is over.
    pub fn bulletin(&self) -> Option<Bulletin> {
        let cfg = self.content.world.bureau.as_ref()?;
        if self.is_over() || self.figures_held() {
            return None;
        }
        let q = self
            .state
            .bureau
            .iter()
            .rev()
            .find(|q| q.turn < self.state.turn)?;
        let figures = q
            .notes
            .iter()
            .map(|n| {
                let value = self.published(n, q.turn);
                let contradicts = n
                    .told
                    .clone()
                    .filter(|(_, said)| (said - value).abs() > cfg.tolerance);
                Figure {
                    meter: n.meter.clone(),
                    value,
                    contradicts,
                }
            })
            .collect();
        Some(Bulletin {
            turn: q.turn,
            figures,
        })
    }

    /// `note` as the bureau prints it. A captured bureau adds between half
    /// and all of its skew, drawn from an [`Rng`] of its own.
    fn published(&self, note: &Note, turn: u32) -> i32 {
        let Some(cfg) = &self.content.world.bureau else {
            return note.truth;
        };
        if !self.state.flags.contains(CAPTURED) {
            return note.truth;
        }
        let mut rng = Rng::new(
            self.state.seed
                ^ fnv(&note.meter)
                ^ u64::from(turn + 1).wrapping_mul(0xB0EA_0241_9E37_79B9),
        );
        let skew = (cfg.captured_skew as f64 * (0.5 + 0.5 * rng.unit())).round() as i32;
        let max = self.content.meter(&note.meter).map_or(100, |m| m.max);
        (note.truth + skew).min(max)
    }
}
