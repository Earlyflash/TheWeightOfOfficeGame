//! Zero hour (#633): an attack you know is coming and can't mention. What it
//! hits is what the minister who was right said, and the questions afterwards
//! depend on what you guarded.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::{Content, Game, Government};
use std::collections::BTreeSet;
use std::sync::Arc;

const WARNING: &str = "zero_hour_warning";
const GRID: usize = 0;
const BANKS: usize = 1;
const COMPANIES: usize = 2;
const TELL: usize = 3;
const BANKS_HIT: &str = "zero_hour_banks";

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn on_desk(g: &Game, id: &str) -> bool {
    g.current_dilemma().is_some_and(|d| d.id == id)
}

/// Play first options until `id` is on the desk.
fn until(g: &mut Game, id: &str) -> bool {
    for _ in 0..4 {
        if g.state.forming {
            g.form_government(Government::Opposition).unwrap();
        }
        if g.is_over() || on_desk(g, id) {
            break;
        }
        g.choose(g.available_options()[0].0).unwrap();
    }
    !g.is_over() && on_desk(g, id)
}

/// A game on the morning of the attack, with `option` taken before it.
fn attacked(c: &Arc<Content>, seed: u64, option: usize) -> Option<Game> {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 5;
    g.state.current = Some(WARNING.into());
    g.state.seen.insert(WARNING.into(), 5);
    g.choose(option).unwrap();
    until(&mut g, "zero_hour").then_some(g)
}

/// The briefing's lines about earlier decisions, in the pending dilemma.
fn recalled(g: &Game) -> Vec<String> {
    let d = g.current_dilemma().unwrap();
    let said = d.callbacks.iter().filter(|cb| g.meets(&cb.requires));
    said.map(|cb| cb.text.clone()).collect()
}

#[test]
fn the_attack_hits_what_the_right_minister_said() {
    let c = content();
    let mut seen = BTreeSet::new();
    for seed in 0..30 {
        for option in [GRID, BANKS, COMPANIES, TELL] {
            let Some(g) = attacked(&c, seed, option) else {
                continue;
            };
            // The truth is out before the paper that needs it.
            let mut disputes = g.state.conflicts.iter();
            let ours = disputes.find(|x| x.origin.dilemma == WARNING);
            let banks = g.state.flags.contains(BANKS_HIT);
            if let Some(x) = ours {
                assert!(x.settled);
                assert_eq!(banks, x.truth == 1);
            }
            let lines = recalled(&g);
            assert_eq!(lines.len(), 1, "one account of the attack: {lines:?}");
            assert_eq!(lines[0].contains("bank payments"), banks, "{lines:?}");
            seen.insert((option, banks));
        }
    }
    assert_eq!(seen.len(), 8, "every choice meets both targets: {seen:?}");
}

#[test]
fn the_morning_after_reads_differently_if_you_were_ready() {
    let c = content();
    let mut lines = BTreeSet::new();
    for seed in 0..30 {
        for option in [GRID, BANKS, COMPANIES, TELL] {
            let Some(mut g) = attacked(&c, seed, option) else {
                continue;
            };
            g.choose(0).unwrap();
            if until(&mut g, "zero_hour_after") {
                let said = recalled(&g);
                assert_eq!(said.len(), 1, "{said:?}");
                lines.extend(said);
                let open: Vec<usize> = g.available_options().iter().map(|o| o.0).collect();
                let all: &[usize] = if option == TELL {
                    &[0, 3]
                } else {
                    &[0, 1, 2, 3]
                };
                assert_eq!(open, all, "a secret can only be told once");
            }
        }
    }
    assert_eq!(lines.len(), 6, "{lines:?}");
}

#[test]
fn saying_you_were_told_leaves_nothing_to_come_out() {
    let c = content();
    let secret = secret_flag(WARNING);
    let revealed = &c
        .dilemma(WARNING)
        .unwrap()
        .classified
        .as_ref()
        .unwrap()
        .revealed;
    let mut due = 0;
    for seed in 0..40 {
        let Some(mut g) = attacked(&c, seed, GRID) else {
            continue;
        };
        g.choose(0).unwrap();
        if !until(&mut g, "zero_hour_after") {
            continue;
        }
        assert!(g.state.flags.contains(&secret));
        due += usize::from(g.state.kept[0].due.is_some());
        g.choose(1).unwrap();
        assert!(!g.state.flags.contains(&secret));
        assert!(g.state.flags.contains(SOURCE_BURNED));
        assert!(
            g.kept_from_public(&g.state.kept[0].origin.clone())
                .is_none()
        );
        until(&mut g, "no such paper");
        let news = |e: &sim::game::LogEntry| e.text.starts_with(revealed.trim());
        assert!(!g.state.log.iter().any(news), "told twice (seed {seed})");
    }
    assert!(due > 3, "some of them would have come out: {due}");
}
