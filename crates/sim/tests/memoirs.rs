//! Former ministers publish their memoirs (#243): a resignation brings a
//! book deal, and a seeded, delayed chance decides whether the memoir comes
//! out quarters later.

use sim::{Content, Game};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// What happened to the memoir in one game.
#[derive(Debug, Default)]
struct Run {
    deal_turn: Option<u32>,
    memoir_turn: Option<u32>,
}

/// Play to the end with a seeded rotation, always wishing the departing
/// minister well when the book deal comes up.
fn play(content: &Arc<Content>, seed: u64) -> Run {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut run = Run::default();
    let mut i = seed as usize;
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let id = g
            .current_dilemma()
            .map(|d| d.id.clone())
            .unwrap_or_default();
        let opts = g.available_options();
        let pick = match id.as_str() {
            "memoir_book_deal" => {
                run.deal_turn = Some(g.state.turn);
                opts[1].0
            }
            "the_memoir" => {
                run.memoir_turn = Some(g.state.turn);
                opts[i % opts.len()].0
            }
            _ => opts[i % opts.len()].0,
        };
        g.choose(pick).unwrap();
        i += 1;
    }
    // A deputy may have dealt with the book while you were abroad.
    run.deal_turn = run
        .deal_turn
        .or(g.state.seen.get("memoir_book_deal").copied());
    run
}

#[test]
fn only_resigned_ministers_sign_book_deals() {
    let c = content();
    let deal = c.dilemmas.iter().find(|d| d.id == "memoir_book_deal");
    let deal = deal.expect("memoir_book_deal exists");
    let g = Game::new(Arc::clone(&c), 1);
    assert!(!g.meets(&deal.requires), "no deal before anyone resigns");
}

#[test]
fn a_memoir_follows_some_resignations_and_not_others() {
    let c = content();
    let runs: Vec<Run> = (0..300).map(|s| play(&c, s)).collect();
    let deals: Vec<&Run> = runs.iter().filter(|r| r.deal_turn.is_some()).collect();
    assert!(
        deals.len() >= 5,
        "resignations bring book deals ({})",
        deals.len()
    );

    let published = deals.iter().filter(|r| r.memoir_turn.is_some()).count();
    assert!(published > 0, "some memoirs come out");
    assert!(published < deals.len(), "and some never do");

    for r in &runs {
        if let Some(m) = r.memoir_turn {
            let d = r.deal_turn.expect("no memoir without a book deal");
            assert!(
                m >= d + 4,
                "the memoir comes quarters later: deal {d}, memoir {m}"
            );
        }
    }
}

#[test]
fn memoirs_are_deterministic_per_seed() {
    let c = content();
    for seed in [3, 17, 42] {
        let a = play(&c, seed);
        let b = play(&c, seed);
        assert_eq!((a.deal_turn, a.memoir_turn), (b.deal_turn, b.memoir_turn));
    }
}
