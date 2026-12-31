//! Eleven days of tablets (#686): a secret with nobody to protect. The second
//! paper remembers what you did, and differs if you had told the country.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::{Content, Game, Government};
use std::collections::BTreeSet;
use std::sync::Arc;

const FIRST: &str = "eleven_days";
const AFTER: &str = "eleven_days_after";
const TELL: usize = 3;
const KEEPS: [usize; 3] = [0, 1, 2];
const SAY_YOU_KNEW: usize = 0;
const NO_STOCKING_UP: usize = 1;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn has(g: &Game, flag: &str) -> bool {
    g.state.flags.contains(flag)
}

/// A game that has just taken `option` on the first paper.
fn decided(c: &Arc<Content>, seed: u64, option: usize) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 5;
    g.state.current = Some(FIRST.into());
    g.state.seen.insert(FIRST.into(), 5);
    g.choose(option).unwrap();
    g
}

/// The paper about the bus driver, with `option` behind it.
fn afterwards(c: &Arc<Content>, seed: u64, option: usize) -> Option<Game> {
    let mut g = decided(c, seed, option);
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

fn came_out(g: &Game) -> bool {
    let d = g.content.dilemma(FIRST).unwrap();
    let revealed = d.classified.as_ref().unwrap().revealed.trim();
    g.state.log.iter().any(|e| e.text.starts_with(revealed))
}

#[test]
fn the_second_paper_remembers_what_you_did() {
    let c = content();
    let mut lines = BTreeSet::new();
    for option in 0..4 {
        let g = (0..20).find_map(|s| afterwards(&c, s, option)).unwrap();
        let d = g.current_dilemma().unwrap();
        let said: Vec<&str> = (d.callbacks.iter())
            .filter(|cb| g.meets(&cb.requires))
            .map(|cb| cb.text.as_str())
            .collect();
        assert_eq!(said.len(), 1, "option {option}: {said:?}");
        lines.insert(said[0].to_string());

        // Owning up is for those who hid it, the new law for those who didn't.
        let open: Vec<usize> = g.available_options().iter().map(|o| o.0).collect();
        assert_eq!(open.contains(&SAY_YOU_KNEW), option != TELL);
        assert_eq!(open.contains(&NO_STOCKING_UP), option == TELL);
        assert_eq!(open.len(), 3);
    }
    assert_eq!(lines.len(), 4, "{lines:?}");
}

#[test]
fn the_secret_comes_out_or_never_does() {
    let c = content();
    for option in KEEPS {
        let (mut out, mut never) = (0, 0);
        for seed in 0..40 {
            // Pay him without a reason, so that nothing is said early.
            let Some(mut g) = afterwards(&c, seed, option) else {
                continue;
            };
            let due = g.state.kept[0].due;
            g.choose(2).unwrap();
            play_on(&mut g, 4);
            if due.is_some_and(|due| g.state.turn >= due) {
                assert!(came_out(&g));
                assert!(!has(&g, &secret_flag(FIRST)));
                out += 1;
            } else {
                assert!(!came_out(&g));
                assert!(has(&g, &secret_flag(FIRST)));
                never += usize::from(due.is_none());
            }
        }
        assert!(out > 5 && never > 5, "option {option}: {out}, {never}");
    }
}

#[test]
fn saying_you_knew_leaves_nothing_to_come_out() {
    let c = content();
    let mut played = 0;
    for option in KEEPS {
        for seed in 0..10 {
            let Some(mut g) = afterwards(&c, seed, option) else {
                continue;
            };
            g.choose(SAY_YOU_KNEW).unwrap();
            assert!(!has(&g, &secret_flag(FIRST)));
            play_on(&mut g, 6);
            assert!(!came_out(&g));
            played += 1;
        }
    }
    assert!(played > 5);
}

#[test]
fn telling_the_country_gives_nobody_away() {
    let c = content();
    let g = decided(&c, 1, TELL);
    assert!(!has(&g, SOURCE_BURNED));
    assert!(!has(&g, &secret_flag(FIRST)));
}
