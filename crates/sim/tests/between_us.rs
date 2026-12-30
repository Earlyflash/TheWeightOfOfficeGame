//! What your Finance Minister asked you not to say (#684): a secret that
//! belongs to one person, who has to be there for it, and who leaves without
//! resigning (`leaves`).

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::{Content, Game, Government};
use std::sync::Arc;

const ILL: &str = "moravec_ill";
const BUDGET: &str = "moravec_last_budget";
const MORAVEC: &str = "Ines Moravec";
const BACK: usize = 0;
const CHECK: usize = 1;
const MOVE: usize = 2;
const TELL: usize = 3;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn has(g: &Game, flag: &str) -> bool {
    g.state.flags.contains(flag)
}

/// A game in which she has just shut the door.
fn told(c: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = 5;
    g.state.current = Some(ILL.into());
    g.state.seen.insert(ILL.into(), 5);
    g
}

fn on_desk(g: &Game, id: &str) -> bool {
    !g.is_over() && g.current_dilemma().is_some_and(|d| d.id == id)
}

/// Play up to `turns` papers, stopping early at the last budget.
fn play_on(g: &mut Game, turns: usize) {
    for _ in 0..turns {
        if g.state.forming {
            g.form_government(Government::Opposition).unwrap();
        }
        if g.is_over() || on_desk(g, BUDGET) {
            break;
        }
        g.choose(g.available_options()[0].0).unwrap();
    }
}

fn is_minister(g: &Game) -> bool {
    !g.out_of_post("finance")
}

#[test]
fn it_needs_her_in_her_seat() {
    let c = content();
    for id in [ILL, BUDGET] {
        let needs = &c.dilemma(id).unwrap().requires;
        let mut g = told(&c, 1);
        g.state.turn = 14;
        assert!(g.meets(needs), "{id}");
        g.state.current = Some("budget_review".into());
        g.reshuffle("finance").unwrap();
        assert!(!g.meets(needs), "{id}");
    }
}

#[test]
fn skipping_the_subject_skips_both() {
    let c = content();
    for id in [ILL, BUDGET] {
        assert_eq!(c.dilemma(id).unwrap().subjects, ["terminal_illness"]);
    }
}

#[test]
fn moving_her_out_is_no_resignation() {
    let c = content();
    for seed in 0..10 {
        let mut g = told(&c, seed);
        g.choose(MOVE).unwrap();
        // A crisis may break the same evening, before the quarter is out.
        while g.state.turn == 5 && !g.is_over() {
            play_on(&mut g, 1);
        }
        assert!(!is_minister(&g), "seed {seed}");
        assert_eq!(g.state.departed.len(), 1);
        assert!(g.in_cabinet("finance"), "somebody took the seat");
        let news = format!("replacing {MORAVEC}");
        assert!(g.state.log.iter().any(|e| e.text.contains(&news)));
        assert!(!has(&g, "resigned_finance") && !has(&g, "sacked_finance"));
        assert!(!g.resigned_names().contains(&MORAVEC.to_string()));
        play_on(&mut g, 6);
        assert!(!on_desk(&g, BUDGET), "seed {seed}");
    }
}

#[test]
fn if_she_stays_the_budget_comes_and_then_she_goes() {
    let c = content();
    for option in [BACK, CHECK, TELL] {
        for next in 0..3 {
            let (mut came, mut went) = (0, 0);
            for seed in 0..20 {
                let mut g = told(&c, seed);
                g.choose(option).unwrap();
                play_on(&mut g, 12);
                if !on_desk(&g, BUDGET) {
                    // Only a lost game or a lost minister stops it.
                    assert!(g.is_over() || !g.in_post("finance"), "seed {seed}");
                    continue;
                }
                came += 1;
                g.choose(next).unwrap();
                let leaves_by = g.state.turn + 4;
                while !g.is_over() && g.state.turn < leaves_by {
                    play_on(&mut g, 1);
                }
                if !g.is_over() {
                    assert!(!is_minister(&g), "seed {seed}");
                    went += 1;
                }
            }
            assert!(came > 5 && went > 2, "{option}/{next}: {came}, {went}");
        }
    }
}

#[test]
fn sacked_in_between_she_leaves_only_once() {
    let c = content();
    for seed in 0..10 {
        let mut g = told(&c, seed);
        g.choose(BACK).unwrap();
        if g.is_over() || g.state.forming || g.reshuffle("finance").is_err() {
            continue;
        }
        play_on(&mut g, 10);
        assert!(g.state.departed.is_empty());
        assert!(!on_desk(&g, BUDGET));
        return;
    }
    panic!("no game let her be sacked");
}

#[test]
fn the_secret_comes_out_or_never_does() {
    let c = content();
    let revealed = &c
        .dilemma(ILL)
        .unwrap()
        .classified
        .as_ref()
        .unwrap()
        .revealed;
    for option in [BACK, CHECK, MOVE] {
        let (mut out, mut never) = (0, 0);
        for seed in 0..40 {
            let mut g = told(&c, seed);
            g.choose(option).unwrap();
            let due = g.state.kept[0].due;
            for _ in 0..6 {
                play_on(&mut g, 1);
                if on_desk(&g, BUDGET) {
                    g.choose(0).unwrap();
                }
            }
            let news = |e: &sim::game::LogEntry| e.text.starts_with(revealed.trim());
            let came_out = g.state.log.iter().any(news);
            assert_eq!(came_out, due.is_some_and(|due| g.state.turn >= due));
            assert_eq!(came_out, !has(&g, &secret_flag(ILL)));
            out += usize::from(came_out);
            never += usize::from(due.is_none());
        }
        assert!(out > 5 && never > 5, "option {option}: {out}, {never}");
    }
}

#[test]
fn telling_about_her_burns_no_source() {
    let c = content();
    let mut g = told(&c, 1);
    g.choose(TELL).unwrap();
    assert!(has(&g, "moravec_told"));
    assert!(!has(&g, SOURCE_BURNED) && !has(&g, &secret_flag(ILL)));
}

#[test]
fn leaves_needs_a_minister_who_exists() {
    let mut c = (*content()).clone();
    let d = c.dilemmas.iter_mut().find(|d| d.id == ILL).unwrap();
    d.options[MOVE].delayed[0].leaves = Some("nobody".into());
    let issues = sim::validate::validate(&c);
    let found = |i: &sim::validate::Issue| i.message.contains("unknown minister 'nobody'");
    assert!(issues.iter().any(found), "{issues:?}");
}
