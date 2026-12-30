//! The legacy recap on the game-over card: the shape of a finished game,
//! rolled up from what [`GameState`](crate::game::GameState) already holds.
//!
//! - the few decisions that moved the country most, counting the delayed
//!   consequences ("because of …") that traced back to them;
//! - how much the press's slant against your lean cost you;
//! - which ministers resigned, and over which decision;
//! - how many dilemmas you never saw, as a nudge to play again.
//!
//! Pure and deterministic: the same finished game always gives the same
//! recap.

use crate::content::Effects;
use crate::game::{Game, LogEntry, Origin};

/// How many defining decisions the recap shows, at most.
pub const MAX_DEFINING: usize = 5;

/// One decision and everything that traced back to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defining {
    pub origin: Origin,
    /// The net meter changes on the day (incl. callbacks it triggered).
    pub immediate: Effects,
    /// Later consequences that named this decision as their cause, oldest
    /// first: (turn, what happened, changes).
    pub echoes: Vec<(u32, String, Effects)>,
    /// Sum of the size of every change above: how much it moved the country.
    pub weight: i32,
}

/// A minister who walked out, and the decision on the table when they did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resignation {
    pub name: String,
    /// The last decision taken in the quarter they resigned, if known
    /// (saves made before the end-of-run trend have no turn to match).
    pub over: Option<Origin>,
}

/// What the press's lean bias cost you, if it ever fired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressSlant {
    /// Quarters in which the bias hit.
    pub quarters: u32,
    /// Net change to the press meter (negative).
    pub total: i32,
}

/// The whole recap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recap {
    /// Heaviest first, at most [`MAX_DEFINING`].
    pub defining: Vec<Defining>,
    pub press: Option<PressSlant>,
    pub resignations: Vec<Resignation>,
    /// Dilemmas in the content that never came up this game.
    pub unseen: usize,
    pub total: usize,
    /// The title of one storyline never started (a non-followup dilemma),
    /// picked by the game's seed so replays differ.
    pub missed_example: Option<String>,
}

fn size(fx: &Effects) -> i32 {
    fx.values().map(|v| v.abs()).sum()
}

/// A decision and everything that traced back to it.
pub fn outcome(game: &Game, o: &Origin) -> Defining {
    let log = &game.state.log;
    let text = o.log_text();
    let immediate = log
        .iter()
        .find(|e| e.turn == o.turn && e.origin.is_none() && e.text == text)
        .map(|e| e.changes.clone())
        .unwrap_or_default();
    let echoes: Vec<(u32, String, Effects)> = log
        .iter()
        .filter(|e| e.origin.as_ref() == Some(o))
        .map(|e| (e.turn, e.text.clone(), e.changes.clone()))
        .collect();
    let weight = size(&immediate) + echoes.iter().map(|(_, _, c)| size(c)).sum::<i32>();
    Defining {
        origin: o.clone(),
        immediate,
        echoes,
        weight,
    }
}

impl Defining {
    /// Every change above added up, meter by meter.
    pub fn total(&self) -> Effects {
        let mut out = self.immediate.clone();
        for (meter, v) in self.echoes.iter().flat_map(|(_, _, fx)| fx) {
            *out.entry(meter.clone()).or_default() += v;
        }
        out.retain(|_, v| *v != 0);
        out
    }
}

/// Builds the recap of a game (normally a finished one).
pub fn recap(game: &Game) -> Recap {
    let st = &game.state;
    let mut defining: Vec<Defining> = st
        .history
        .iter()
        .map(|o| outcome(game, o))
        .filter(|d| d.weight > 0)
        .collect();
    // Heaviest first; ties go to the earlier decision. Stable sort keeps
    // history order otherwise.
    defining.sort_by(|a, b| {
        b.weight
            .cmp(&a.weight)
            .then(a.origin.turn.cmp(&b.origin.turn))
    });
    defining.truncate(MAX_DEFINING);

    let p = &game.content.world.politics;
    let bias: Vec<&LogEntry> = st
        .log
        .iter()
        .filter(|e| {
            e.origin.is_none()
                && ((!p.bias_text_left.is_empty() && e.text == p.bias_text_left)
                    || (!p.bias_text_right.is_empty() && e.text == p.bias_text_right))
        })
        .collect();
    let press = (!bias.is_empty()).then(|| PressSlant {
        quarters: bias.len() as u32,
        total: bias
            .iter()
            .map(|e| e.changes.get("press").copied().unwrap_or(0))
            .sum(),
    });

    // trend[t].resignations counts walk-outs before turn t, so resignation
    // i happened in the first turn t whose next snapshot counts past i.
    let names = game.resigned_names();
    let resignations = names
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let turn = st
                .trend
                .windows(2)
                .find(|w| w[0].resignations as usize <= i && w[1].resignations as usize > i)
                .map(|w| w[0].turn);
            // On an evening of several papers it could be over any of them.
            let over = turn.and_then(|t| {
                let mut that_turn = st.history.iter().filter(|o| o.turn == t);
                that_turn.next().filter(|_| that_turn.next().is_none())
            });
            let over = over.cloned();
            Resignation { name, over }
        })
        .collect();

    // Papers this game left out were never there to miss.
    let mut dilemmas: Vec<_> = game.content.dilemmas.iter().collect();
    dilemmas.retain(|d| !game.skips(d));
    let unseen: Vec<_> = dilemmas
        .iter()
        .filter(|d| !st.seen.contains_key(&d.id))
        .collect();
    let roots: Vec<_> = unseen.iter().filter(|d| !d.followup_only).collect();
    let missed_example =
        (!roots.is_empty()).then(|| roots[(st.seed % roots.len() as u64) as usize].title.clone());

    Recap {
        defining,
        press,
        resignations,
        unseen: unseen.len(),
        total: dilemmas.len(),
        missed_example,
    }
}
