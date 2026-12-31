//! The good servant (#683): an official who spies for Durmark, whom you may
//! have to promote. The second paper comes only while she is at her desk and
//! the country hasn't heard, and being found to have promoted a spy never
//! says that you knew.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::{Content, Game, Government};
use std::collections::BTreeSet;
use std::sync::Arc;

const SERVANT: &str = "good_servant";
const PRICE: &str = "good_servant_price";
const PROMOTED: &str = "marrin_promoted";
const EXPOSED: &str = "marrin_exposed";
const PROMOTE: usize = 0;
const PASS_OVER: usize = 1;
const MEDAL: usize = 2;
const ARREST: usize = 3;
const STOP_NOW: usize = 1;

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

/// A game that has just taken `option` on the first paper.
fn decided(c: &Arc<Content>, seed: u64, option: usize) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 3;
    g.state.current = Some(SERVANT.into());
    g.state.seen.insert(SERVANT.into(), 3);
    g.choose(option).unwrap();
    g
}

#[test]
fn the_price_comes_only_while_she_is_at_her_desk() {
    let c = content();
    for (option, comes) in [
        (PROMOTE, true),
        (PASS_OVER, true),
        (MEDAL, false),
        (ARREST, false),
    ] {
        let mut met = 0;
        for seed in 0..12 {
            let mut g = decided(&c, seed, option);
            if until(&mut g, PRICE, 6) {
                let d = g.current_dilemma().unwrap();
                let said = d.callbacks.iter().filter(|cb| g.meets(&cb.requires));
                assert_eq!(said.count(), 1, "one line about the job");
                assert_eq!(has(&g, PROMOTED), option == PROMOTE);
                met += 1;
            }
        }
        assert_eq!(met > 0, comes, "option {option}: {met} of 12");
    }
}

#[test]
fn the_price_is_dropped_once_the_country_has_heard() {
    let c = content();
    for seed in 0..12 {
        let mut g = decided(&c, seed, PROMOTE);
        g.state.flags.remove(&secret_flag(SERVANT));
        assert!(!until(&mut g, PRICE, 6), "seed {seed}");
    }
}

#[test]
fn an_arrest_burns_the_officer_who_named_her() {
    let c = content();
    let g = decided(&c, 1, ARREST);
    assert!(has(&g, SOURCE_BURNED) && !has(&g, &secret_flag(SERVANT)));

    let mut arrests = 0;
    for seed in 0..12 {
        let mut g = decided(&c, seed, PROMOTE);
        if until(&mut g, PRICE, 6) {
            g.choose(STOP_NOW).unwrap();
            assert!(has(&g, SOURCE_BURNED) && !has(&g, &secret_flag(SERVANT)));
            assert!(g.state.kept.iter().all(|k| k.out), "nothing left to tell");
            arrests += 1;
        }
    }
    assert!(arrests > 0);
}

/// After a promotion the country may hear nothing, hear what she was, or hear
/// that you knew. Passing her over is never held against you as a promotion.
#[test]
fn a_promotion_can_come_out_every_way() {
    let c = content();
    let mut ends = BTreeSet::new();
    for seed in 0..60 {
        for first in [PROMOTE, PASS_OVER] {
            for then in [0, 2, 3] {
                let mut g = decided(&c, seed, first);
                if !until(&mut g, PRICE, 6) {
                    continue;
                }
                g.choose(then).unwrap();
                until(&mut g, "no such paper", 7);
                if g.is_over() {
                    continue;
                }
                if first == PASS_OVER {
                    assert!(!has(&g, EXPOSED));
                } else {
                    ends.insert((has(&g, &secret_flag(SERVANT)), has(&g, EXPOSED)));
                }
            }
        }
    }
    assert_eq!(ends.len(), 4, "{ends:?}");
}
