//! The game clock in months (#98). Turns stay the unit of play, but each
//! turn moves the calendar on by a random number of months, so decisions
//! come unevenly spaced: two crises a month apart, then a quiet spell.
//!
//! The gaps within a term always add up to `turns_per_term ×
//! months_per_turn`, so every election falls in the same month as before
//! and the number of decisions per term is unchanged. The gaps come from
//! their own generator seeded by (game seed, term), so the main RNG stream
//! is untouched and a month is a pure function of the seed and the turn:
//! nothing extra is saved, and replays land on the same dates.

use crate::content::GameConfig;
use crate::rng::Rng;

/// Months since the game began (0 = January, Year 1) at `turn`.
pub fn month_at(cfg: &GameConfig, seed: u64, turn: u32) -> u32 {
    let n = cfg.turns_per_term.max(1);
    let avg = cfg.months_per_turn;
    if turn == 0 {
        return 0;
    }
    // Turns T*n+1 ..= (T+1)*n lead up to term T's election.
    let term = (turn - 1) / n;
    let into = turn - term * n; // 1..=n
    let gaps = term_gaps(cfg, seed, term);
    term * n * avg + gaps[..into as usize].iter().sum::<u32>()
}

/// The months each turn of `term` (0-based) moves the calendar on.
pub fn term_gaps(cfg: &GameConfig, seed: u64, term: u32) -> Vec<u32> {
    let n = cfg.turns_per_term.max(1) as usize;
    let avg = cfg.months_per_turn;
    let [lo, hi] = cfg.month_gap;
    let mut gaps = vec![avg; n];
    if lo >= hi || n < 2 {
        return gaps;
    }
    let mut rng = Rng::new(
        seed ^ 0x0C41_E4DA_0098_0001 ^ u64::from(term).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    // Move single months between turns; the total never changes.
    for _ in 0..n * 4 {
        let from = rng.below(n as u64) as usize;
        let to = rng.below(n as u64) as usize;
        if from != to && gaps[from] > lo && gaps[to] < hi {
            gaps[from] -= 1;
            gaps[to] += 1;
        }
    }
    gaps
}

/// The first turn after `from` whose month is at least `months` later:
/// when something scheduled "in six months" lands.
pub fn turn_after_months(cfg: &GameConfig, seed: u64, from: u32, months: u32) -> u32 {
    let target = month_at(cfg, seed, from) + months;
    // Every turn moves at least one month on, so this ends in `months` steps.
    (from + 1..=from + months.max(1))
        .find(|&t| month_at(cfg, seed, t) >= target)
        .unwrap_or(from + months.max(1))
}

/// "April, Year 2" for a month counted from the start of the game.
pub fn date_label(month: u32) -> String {
    format!("{}, Year {}", MONTHS[(month % 12) as usize], month / 12 + 1)
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
