//! Briefed values (#240, the first step of docs/DESIGN_PILLAR.md): each
//! quarter, the minister whose brief covers a meter reports it to you with
//! their own slant. The true values are never touched; bots, balance runs
//! and every rule keep reading them. Only the view can be filtered.
//!
//! A reported value is a pure function of the seed, the turn, the meter,
//! the true value and the briefing minister's honesty, agenda and
//! confidence in you. It draws from its own [`Rng`], seeded from those, so
//! asking for it never moves the game's random stream.

use crate::content::{AdvisorDef, Agenda, Slant};
use crate::game::Game;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Tuning for how far ministers shade their figures (`[briefings]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct BriefingConfig {
    /// The most a fully dishonest minister skews a figure, in meter points,
    /// before agenda and confidence widen it.
    pub max_skew: f32,
    /// Below this confidence in you, a minister's slant widens...
    pub low_confidence_below: i32,
    /// ...by this factor.
    pub low_confidence_widen: f32,
    /// Skew multipliers by hidden agenda. A plotter always paints things
    /// rosier than they are, so you walk into trouble.
    pub loyalist: f32,
    pub careerist: f32,
    pub plotter: f32,
    /// Taking a side when two ministers disagree about the facts (see
    /// [`crate::accounts`]).
    pub backing: crate::accounts::BackingConfig,
    /// Asking one of them to put it in writing.
    pub writing: crate::accounts::WritingConfig,
}

impl Default for BriefingConfig {
    fn default() -> Self {
        Self {
            max_skew: 12.0,
            low_confidence_below: 40,
            low_confidence_widen: 1.5,
            loyalist: 0.5,
            careerist: 1.0,
            plotter: 1.5,
            backing: Default::default(),
            writing: Default::default(),
        }
    }
}

/// One meter as a minister reported it this quarter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Briefed {
    pub meter: String,
    pub advisor: String,
    pub reported: i32,
    pub truth: i32,
}

/// A stable hash of a meter id (FNV-1a), so seeds don't depend on
/// anything but the id's bytes.
pub(crate) fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

impl Game {
    /// The minister whose brief covers `meter`, if any.
    pub fn briefer_of(&self, meter: &str) -> Option<&AdvisorDef> {
        self.content
            .world
            .advisors
            .iter()
            .find(|a| a.briefs.iter().any(|m| m == meter))
    }

    /// `meter` as you were told it this quarter. Without a sitting minister
    /// on that brief, the civil service reports the plain truth.
    pub fn reported(&self, meter: &str) -> i32 {
        self.briefed(meter)
            .map_or(self.value(meter), |b| b.reported)
    }

    /// This quarter's briefing on `meter`, if a sitting minister gives one.
    pub fn briefed(&self, meter: &str) -> Option<Briefed> {
        let a = self.briefer_of(meter)?;
        if !self.in_cabinet(&a.id) {
            return None;
        }
        let truth = self.value(meter);
        let cfg = &self.content.world.briefings;
        let agenda = self.agenda(&a.id);
        let slant = match agenda {
            Agenda::Plotter => Slant::Rosy,
            _ => self.seat_slant(&a.id),
        };
        let mut rng = Rng::new(
            self.state.seed
                ^ fnv(meter)
                ^ (self.state.turn as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93),
        );
        // Between half and all of the full slant, so it isn't a fixed offset
        // a player can subtract once and forget.
        let size = cfg.max_skew * self.shading(&a.id) * (0.5 + 0.5 * rng.unit() as f32);
        let sign = match slant {
            Slant::Gloomy => -1.0,
            Slant::Rosy => 1.0,
        };
        let (lo, hi) = self.meter_def(meter).map_or((0, 100), |m| (m.min, m.max));
        let reported = (truth + (sign * size).round() as i32).clamp(lo, hi);
        Some(Briefed {
            meter: meter.to_string(),
            advisor: a.id.clone(),
            reported,
            truth,
        })
    }

    /// How far whoever holds `advisor`'s seat bends what they tell you: 0 is
    /// the plain truth. Their dishonesty, scaled by their hidden agenda and
    /// widened by low confidence in you.
    pub(crate) fn shading(&self, advisor: &str) -> f32 {
        let cfg = &self.content.world.briefings;
        let mult = match self.agenda(advisor) {
            Agenda::Loyalist => cfg.loyalist,
            Agenda::Careerist => cfg.careerist,
            Agenda::Plotter => cfg.plotter,
        };
        let widen = if self.confidence(advisor) < cfg.low_confidence_below {
            cfg.low_confidence_widen
        } else {
            1.0
        };
        let dishonesty = (100 - self.seat_honesty(advisor).clamp(0, 100)) as f32 / 100.0;
        dishonesty * mult * widen
    }

    /// Honesty of whoever holds `advisor`'s seat: a successor's own, if
    /// they have one, else the seat's.
    pub fn seat_honesty(&self, advisor: &str) -> i32 {
        let (home, _) = self.person(advisor);
        let seat = self.content.advisor(home).map_or(100, |a| a.honesty);
        self.successor(advisor)
            .and_then(|s| s.honesty)
            .unwrap_or(seat)
    }

    /// Slant of whoever holds `advisor`'s seat, as for [`Self::seat_honesty`].
    pub fn seat_slant(&self, advisor: &str) -> Slant {
        let (home, _) = self.person(advisor);
        let seat = self.content.advisor(home).map(|a| a.slant);
        self.successor(advisor)
            .and_then(|s| s.slant)
            .or(seat)
            .unwrap_or_default()
    }

    /// Everything `advisor` reported this quarter, in meter order.
    pub fn briefings_by(&self, advisor: &str) -> Vec<Briefed> {
        self.all_meters()
            .filter_map(|m| self.briefed(&m.id))
            .filter(|b| b.advisor == advisor)
            .collect()
    }

    /// The truth coming out: "Ines Moravec (Minister of Finance) told you
    /// the Treasury was 48; it was 39." One line per meter whose briefing
    /// was off, for the end of the game.
    pub fn briefing_reveal(&self) -> Vec<String> {
        self.all_meters()
            .filter_map(|m| {
                let b = self.briefed(&m.id)?;
                (b.reported != b.truth).then(|| {
                    let role = self
                        .briefer_of(&m.id)
                        .map(|a| a.role.as_str())
                        .unwrap_or_default();
                    format!(
                        "{} ({role}) told you {} was {}; it was {}.",
                        self.minister_name(&b.advisor),
                        m.name,
                        b.reported,
                        b.truth
                    )
                })
            })
            .collect()
    }

    fn all_meters(&self) -> impl Iterator<Item = &crate::content::MeterDef> {
        let w = &self.content.world;
        w.stats.iter().chain(&w.factions)
    }

    fn meter_def(&self, id: &str) -> Option<&crate::content::MeterDef> {
        self.all_meters().find(|m| m.id == id)
    }
}
