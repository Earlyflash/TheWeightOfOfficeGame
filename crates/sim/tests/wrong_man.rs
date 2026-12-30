//! The wrong man (#685): an innocent prisoner, and an officer the proof would
//! kill. The letter comes only while he is still inside and the country
//! hasn't heard, and each way of dealing with him has its own later news.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::{Content, Game, Government};
use std::sync::Arc;

const FIRST: &str = "wrong_man";
const LETTER: &str = "wrong_man_letter";
const PARDONED: &str = "tannen_pardoned";
const INSIDE: &str = "tannen_inside";
const LEAVE: usize = 0;
const PARDON: usize = 1;
const COURT: usize = 2;
const TELL: usize = 3;
const PARDON_NOW: usize = 0;
const ASK_HIM: usize = 1;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn has(g: &Game, flag: &str) -> bool {
    g.state.flags.contains(flag)
}

/// Play first options until `id` is on the desk, for `turns` at most.
/// Returns whether it came, and every line of later news on the way.
fn until(g: &mut Game, id: &str, turns: usize) -> (bool, Vec<String>) {
    let mut news = vec![];
    for _ in 0..turns {
        if g.state.forming {
            g.form_government(Government::Opposition).unwrap();
        }
        if g.is_over() || g.current_dilemma().is_some_and(|d| d.id == id) {
            break;
        }
        let report = g.choose(g.available_options()[0].0).unwrap();
        news.extend(report.events.iter().map(|e| e.text.clone()));
    }
    let came = !g.is_over() && g.current_dilemma().is_some_and(|d| d.id == id);
    (came, news)
}

/// A game that has just taken `option` on the first paper.
fn decided(c: &Arc<Content>, seed: u64, option: usize) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 3;
    g.state.current = Some(FIRST.into());
    g.state.seen.insert(FIRST.into(), 3);
    g.choose(option).unwrap();
    g
}

#[test]
fn he_writes_only_if_he_is_still_inside() {
    let c = content();
    for option in [LEAVE, PARDON, COURT, TELL] {
        let met = (0..12)
            .filter(|&seed| until(&mut decided(&c, seed, option), LETTER, 6).0)
            .count();
        assert_eq!(met > 0, option == LEAVE, "option {option}: {met} of 12");
    }
}

#[test]
fn the_letter_is_dropped_once_the_country_has_heard() {
    let c = content();
    for seed in 0..12 {
        let mut g = decided(&c, seed, LEAVE);
        g.state.flags.remove(&secret_flag(FIRST));
        assert!(!until(&mut g, LETTER, 6).0, "seed {seed}");
    }
}

#[test]
fn telling_the_country_ends_the_secret() {
    let g = decided(&content(), 1, TELL);
    assert!(has(&g, SOURCE_BURNED) && !has(&g, &secret_flag(FIRST)));
}

#[test]
fn a_late_pardon_frees_him_and_keeps_the_secret() {
    let c = content();
    let mut freed = 0;
    for seed in 0..12 {
        let mut g = decided(&c, seed, LEAVE);
        assert!(has(&g, INSIDE));
        if until(&mut g, LETTER, 6).0 {
            g.choose(PARDON_NOW).unwrap();
            assert!(has(&g, PARDONED) && !has(&g, INSIDE));
            assert!(has(&g, &secret_flag(FIRST)));
            freed += 1;
        }
    }
    assert!(freed > 0);
}

#[test]
fn each_choice_has_its_own_later_news() {
    let c = content();
    for (option, line) in [
        (LEAVE, "A retired judge"),
        (PARDON, "The watchman's daughter has read"),
        (COURT, "Eleven prisoners"),
        (TELL, "Another warehouse burns"),
    ] {
        let heard = (0..16).any(|seed| {
            let (_, news) = until(&mut decided(&c, seed, option), "no such paper", 5);
            news.iter().any(|n| n.starts_with(line))
        });
        assert!(heard, "option {option}: {line}");
    }
}

/// Asked to wait, he drops his appeal or nearly talks: never both.
#[test]
fn asked_to_wait_he_does_one_thing_or_the_other() {
    let c = content();
    let (mut waits, mut wavers) = (0, 0);
    for seed in 0..40 {
        let mut g = decided(&c, seed, LEAVE);
        if !until(&mut g, LETTER, 6).0 {
            continue;
        }
        g.choose(ASK_HIM).unwrap();
        let (_, news) = until(&mut g, "no such paper", 5);
        let said = |start: &str| news.iter().any(|n| n.starts_with(start));
        let (a, b) = (
            said("Joss Tannen has dropped his appeal"),
            said("Joss Tannen asked for a journalist"),
        );
        assert!(!(a && b), "seed {seed}");
        waits += usize::from(a);
        wavers += usize::from(b);
    }
    assert!(waits > 0 && wavers > 0, "{waits} wait, {wavers} waver");
}
