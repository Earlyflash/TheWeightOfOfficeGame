//! The devaluation (#681): a secret that is a date. What you said that
//! morning decides how the paper afterwards reads, and nobody gave you away.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::{Content, Game, Government};
use std::collections::BTreeSet;
use std::sync::Arc;

const FRIDAY: &str = "crown_friday";
const AFTER: &str = "crown_after";
const CUT: &str = "crown_cut";
const LIE: usize = 0;
const SILENCE: usize = 1;
const DEFEND: usize = 2;
const TELL: usize = 3;
const SAY_YOU_KNEW: usize = 1;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn has(g: &Game, flag: &str) -> bool {
    g.state.flags.contains(flag)
}

/// A game in which you have just taken `option` that morning.
fn answered(c: &Arc<Content>, seed: u64, option: usize) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 5;
    g.state.current = Some(FRIDAY.into());
    g.state.seen.insert(FRIDAY.into(), 5);
    g.choose(option).unwrap();
    g
}

/// The paper about the couple in Selm, with `option` behind it.
fn afterwards(c: &Arc<Content>, seed: u64, option: usize) -> Option<Game> {
    let mut g = answered(c, seed, option);
    if g.state.forming {
        g.form_government(Government::Opposition).unwrap();
    }
    let here = !g.is_over() && g.current_dilemma().is_some_and(|d| d.id == AFTER);
    here.then_some(g)
}

/// Play first options for up to `turns` papers.
fn play_on(g: &mut Game, turns: usize) {
    for _ in 0..turns {
        if g.state.forming {
            g.form_government(Government::Opposition).unwrap();
        }
        if g.is_over() {
            break;
        }
        g.choose(g.available_options()[0].0).unwrap();
    }
}

/// Whether the news has told the country that you had the date.
fn came_out(g: &Game) -> bool {
    let d = g.content.dilemma(FRIDAY).unwrap();
    let revealed = d.classified.as_ref().unwrap().revealed.trim();
    g.state.log.iter().any(|e| e.text.starts_with(revealed))
}

#[test]
fn a_lie_and_a_silence_read_differently_afterwards() {
    let c = content();
    let mut lines = BTreeSet::new();
    for seed in 0..20 {
        for option in [LIE, SILENCE] {
            let Some(g) = afterwards(&c, seed, option) else {
                continue;
            };
            assert!(has(&g, CUT), "the cut comes before the paper about it");
            let d = g.current_dilemma().unwrap();
            let said: Vec<&str> = (d.callbacks.iter())
                .filter(|cb| g.meets(&cb.requires))
                .map(|cb| cb.text.as_str())
                .collect();
            assert_eq!(said.len(), 1, "{said:?}");
            lines.insert((option, said[0].to_string()));
        }
    }
    assert_eq!(lines.len(), 2, "{lines:?}");
}

#[test]
fn the_bank_run_waits_for_the_second_paper() {
    let c = content();
    for option in [LIE, SILENCE] {
        for next in 0..3 {
            let mut g = (0..20).find_map(|s| afterwards(&c, s, option)).unwrap();
            assert!(has(&g, "crown_weekend"));
            g.choose(next).unwrap();
            assert!(!has(&g, "crown_weekend"));
        }
    }
}

#[test]
fn it_never_starts_beside_a_running_crisis() {
    let c = content();
    let friday = &c.dilemma(FRIDAY).unwrap().requires;
    let mut both = 0;
    for seed in 0..60 {
        let mut g = Game::new(Arc::clone(&c), seed);
        while !g.is_over() && g.state.turn < 20 {
            if g.crisis().is_some() {
                assert!(!g.meets(friday), "seed {seed}");
                both += 1;
            }
            play_on(&mut g, 1);
        }
    }
    assert!(both > 0, "no game met the crisis");
}

#[test]
fn the_secret_comes_out_or_never_does() {
    let c = content();
    for option in [LIE, SILENCE, DEFEND] {
        let (mut out, mut never) = (0, 0);
        for seed in 0..40 {
            let mut g = answered(&c, seed, option);
            let due = g.state.kept[0].due;
            play_on(&mut g, 5);
            if due.is_some_and(|due| g.state.turn >= due) {
                assert!(came_out(&g));
                assert!(!has(&g, &secret_flag(FRIDAY)));
                out += 1;
            } else {
                assert!(!came_out(&g));
                assert!(has(&g, &secret_flag(FRIDAY)));
                never += usize::from(due.is_none());
            }
        }
        assert!(out > 5 && never > 5, "option {option}: {out}, {never}");
    }
}

#[test]
fn saying_you_knew_leaves_nothing_to_come_out() {
    let c = content();
    for seed in 0..20 {
        let Some(mut g) = afterwards(&c, seed, LIE) else {
            continue;
        };
        g.choose(SAY_YOU_KNEW).unwrap();
        assert!(!has(&g, &secret_flag(FRIDAY)));
        play_on(&mut g, 6);
        assert!(!came_out(&g));
    }
}

#[test]
fn a_secret_of_our_own_burns_no_source() {
    let c = content();
    let g = answered(&c, 1, TELL);
    assert!(!has(&g, SOURCE_BURNED));
    assert!(!has(&g, &secret_flag(FRIDAY)));
    let d = c.dilemma(FRIDAY).unwrap();
    assert!(!d.burns_source(&d.options[TELL]));
    let ships = c.dilemma("three_ships").unwrap();
    assert!(ships.options.iter().any(|o| ships.burns_source(o)));
}
