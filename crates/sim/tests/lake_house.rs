//! The house by the lake (#682): secret talks with Durmark. The deal reads
//! differently for what you told a father at Ternby, and once a peace is
//! signed nothing is left of the feud, or of the secret.

use sim::classified::secret_flag;
use sim::{Content, Game, Government};
use std::collections::BTreeSet;
use std::sync::Arc;

const TALKS: &str = "lake_house";
const FUNERAL: &str = "lake_house_funeral";
const DEAL: &str = "lake_house_deal";
const PEACE: &str = "kessel_peace";
const LOST: &str = "kessel_peace_lost";
const SIGN: usize = 0;
const VOTE: usize = 1;
const HOLD_OUT: usize = 2;
const LET_DIE: usize = 3;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn has(g: &Game, flag: &str) -> bool {
    g.state.flags.contains(flag)
}

/// Play first options until `id` is on the desk, for `turns` at most.
fn until(g: &mut Game, id: &str, turns: usize) -> bool {
    for _ in 0..turns {
        if g.state.forming {
            g.form_government(Government::Opposition).unwrap();
        }
        if g.is_over() || g.current_dilemma().is_some_and(|d| d.id == id) {
            break;
        }
        g.choose(g.available_options()[0].0).unwrap();
    }
    !g.is_over() && g.current_dilemma().is_some_and(|d| d.id == id)
}

/// A game with the paper on the table, after `talks` and `funeral`.
fn at_the_table(c: &Arc<Content>, seed: u64, talks: usize, funeral: usize) -> Option<Game> {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 3;
    g.state.current = Some(TALKS.into());
    g.state.seen.insert(TALKS.into(), 3);
    g.choose(talks).unwrap();
    if !until(&mut g, FUNERAL, 3) {
        return None;
    }
    g.choose(funeral).unwrap();
    until(&mut g, DEAL, 6).then_some(g)
}

#[test]
fn the_paper_remembers_what_you_told_the_father() {
    let c = content();
    let mut lines = BTreeSet::new();
    let mut met = BTreeSet::new();
    for seed in 0..12 {
        for funeral in 0..4 {
            let Some(g) = at_the_table(&c, seed, 0, funeral) else {
                continue;
            };
            let d = g.current_dilemma().unwrap();
            let said = d.callbacks.iter().filter(|cb| g.meets(&cb.requires));
            let said: Vec<_> = said.map(|cb| cb.text.clone()).collect();
            assert_eq!(said.len(), 1, "one line about Ternby: {said:?}");
            lines.extend(said);
            met.insert(funeral);
        }
    }
    assert_eq!((met.len(), lines.len()), (4, 4), "{lines:?}");
}

#[test]
fn a_signed_peace_ends_the_feud_and_the_secret() {
    let c = content();
    let mut signed = 0;
    for seed in 0..12 {
        for talks in 0..2 {
            let Some(mut g) = at_the_table(&c, seed, talks, 0) else {
                continue;
            };
            g.state.flags.insert("durmark_standoff".into());
            g.choose(SIGN).unwrap();
            assert!(has(&g, PEACE));
            for gone in [&secret_flag(TALKS), "lake_house_talks", "durmark_standoff"] {
                assert!(!has(&g, gone), "{gone}");
            }
            assert!(g.state.kept.iter().all(|k| k.out), "nothing left to tell");
            signed += 1;
        }
    }
    assert!(signed > 0);
}

/// Every paper about shooting at the border waits for the talks, and never
/// comes back after a peace.
#[test]
fn no_border_paper_after_a_peace() {
    let c = content();
    let papers = [
        "border_incident",
        "durmark_ultimatum",
        "kessel_villages",
        "durmark_provocation",
        "durmark_gas",
    ];
    for id in papers {
        let mut g = Game::new(Arc::clone(&c), 1);
        g.state.turn = 12;
        let needs = c.dilemma(id).unwrap().requires.clone();
        g.state.flags.extend(needs.flags.iter().cloned());
        assert!(g.meets(&needs), "{id} without the talks");
        for flag in ["lake_house_talks", PEACE] {
            g.state.flags.insert(flag.into());
            assert!(!g.meets(&needs), "{id} with {flag}");
            g.state.flags.remove(flag);
        }
    }
}

#[test]
fn a_vote_or_a_wait_ends_one_way_or_the_other() {
    let c = content();
    for option in [VOTE, HOLD_OUT] {
        let mut ends = BTreeSet::new();
        for seed in 0..40 {
            for talks in 0..2 {
                let Some(mut g) = at_the_table(&c, seed, talks, 1) else {
                    continue;
                };
                g.choose(option).unwrap();
                for _ in 0..8 {
                    if !has(&g, PEACE) && !has(&g, LOST) {
                        until(&mut g, "no such paper", 1);
                    }
                }
                if g.is_over() {
                    continue;
                }
                let end = (has(&g, PEACE), has(&g, LOST));
                assert_ne!(end.0, end.1, "exactly one ending");
                ends.insert(end);
            }
        }
        assert_eq!(ends.len(), 2, "option {option} can go both ways");
    }
}

#[test]
fn a_peace_that_died_quietly_may_or_may_not_come_out() {
    let c = content();
    let mut out = BTreeSet::new();
    for seed in 0..40 {
        let Some(mut g) = at_the_table(&c, seed, 0, 3) else {
            continue;
        };
        g.choose(LET_DIE).unwrap();
        assert!(has(&g, LOST) && has(&g, &secret_flag(TALKS)));
        until(&mut g, "no such paper", 5);
        if !g.is_over() {
            let mut kept = g.state.kept.iter();
            let ours = kept.find(|k| k.origin.dilemma == TALKS).unwrap();
            assert_eq!(has(&g, &secret_flag(TALKS)), !ours.out);
            out.insert(has(&g, &secret_flag(TALKS)));
        }
    }
    assert_eq!(out.len(), 2);
}
