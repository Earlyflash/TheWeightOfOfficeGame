//! Lines that take turns. The papers and the street draw from small pools of
//! written lines, and a plain random pick soon says the same thing twice.
//! [`Aired`] remembers how often each line has been used in this game, and
//! always picks one of the least used, in an order drawn from the game's
//! seed. So no line comes back until its whole pool has been heard.
//!
//! It never touches the game's random stream, so adding lines can't change
//! how a seed plays.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How often each line has been used in this game: `"<kind>:<index>"`, the
/// index being its place in the content file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Aired(BTreeMap<String, u32>);

impl Aired {
    /// The next line of `pool` (indexes into the content's list of `kind`),
    /// now marked as used. Lines in `avoid` are passed over while there is
    /// anything else to say. `None` if the pool is empty.
    pub fn next(
        &mut self,
        seed: u64,
        kind: &str,
        pool: &[usize],
        avoid: &[usize],
    ) -> Option<usize> {
        self.next_by(seed, kind, pool, avoid, |_| 0)
    }

    /// [`Aired::next`], choosing among the least used lines the one with the
    /// lowest `order` before the seed has its say.
    pub fn next_by(
        &mut self,
        seed: u64,
        kind: &str,
        pool: &[usize],
        avoid: &[usize],
        order: impl Fn(usize) -> usize,
    ) -> Option<usize> {
        let line = pool.iter().copied().min_by_key(|&i| {
            (
                avoid.contains(&i),
                self.times(kind, i),
                order(i),
                rank(seed, kind, i),
                i,
            )
        })?;
        *self.0.entry(key(kind, line)).or_default() += 1;
        Some(line)
    }

    fn times(&self, kind: &str, line: usize) -> u32 {
        self.0.get(&key(kind, line)).copied().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn key(kind: &str, line: usize) -> String {
    format!("{kind}:{line}")
}

/// Where this game's running order puts a line: the same all game long.
fn rank(seed: u64, kind: &str, line: usize) -> u64 {
    // FNV-1a over the key, mixed with the seed by the RNG.
    let h = key(kind, line)
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    Rng::new(seed ^ h).next_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_waits_for_its_whole_pool() {
        let pool = [2, 5, 7, 11];
        let mut orders = std::collections::BTreeSet::new();
        for seed in 0..50 {
            let mut aired = Aired::default();
            let mut round = || -> Vec<usize> {
                (0..4)
                    .map(|_| aired.next(seed, "x", &pool, &[]).unwrap())
                    .collect()
            };
            let (first, second) = (round(), round());
            let mut sorted = first.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, pool, "every line once a round");
            assert_eq!(first, second, "so the gap is always the whole pool");
            orders.insert(first);
        }
        assert!(orders.len() > 10, "the order depends on the seed");
    }

    #[test]
    fn order_counts_only_among_the_least_used() {
        let mut aired = Aired::default();
        let mut next =
            |first: usize| aired.next_by(1, "x", &[0, 1, 2], &[], |i| usize::from(i != first));
        assert_eq!(next(2), Some(2));
        assert_eq!(next(0), Some(0));
        assert_eq!(next(2), Some(1), "2 has had its turn");
        assert_eq!(next(2), Some(2));
    }

    #[test]
    fn a_new_line_beats_an_avoided_one_but_silence_does_not() {
        let mut aired = Aired::default();
        assert_eq!(aired.next(1, "x", &[0, 1], &[0]), Some(1));
        assert_eq!(aired.next(1, "x", &[0, 1], &[0]), Some(1));
        assert_eq!(aired.next(1, "x", &[0], &[0]), Some(0));
        assert_eq!(aired.next(1, "x", &[], &[]), None);
    }
}
