//! The legacy recap on the game-over card.

use sim::recap::{MAX_DEFINING, recap};
use sim::{Content, Game};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Play to the end, picking options by a simple seeded rotation.
fn finished(content: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut i = seed as usize;
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[i % opts.len()].0;
        g.choose(pick).unwrap();
        i += 1;
    }
    g
}

/// Total size of every logged change that traces back to a decision.
fn weight(g: &Game, o: &sim::game::Origin) -> i32 {
    let text = format!("{}: {}", o.title, o.choice);
    g.state
        .log
        .iter()
        .filter(|e| {
            e.origin.as_ref() == Some(o)
                || (e.turn == o.turn && e.origin.is_none() && e.text == text)
        })
        .flat_map(|e| e.changes.values())
        .map(|v| v.abs())
        .sum()
}

#[test]
fn recap_is_deterministic_and_heaviest_first() {
    let c = content();
    for seed in [1, 3, 7] {
        let g = finished(&c, seed);
        let r = recap(&g);
        assert_eq!(r, recap(&finished(&c, seed)), "seed {seed}");
        assert!(!r.defining.is_empty(), "seed {seed}: no defining decisions");
        assert!(r.defining.len() <= MAX_DEFINING);
        for w in r.defining.windows(2) {
            assert!(w[0].weight >= w[1].weight, "seed {seed}: heaviest first");
        }
        let top = r.defining[0].weight;
        for o in &g.state.history {
            assert!(weight(&g, o) <= top, "seed {seed}: {o:?} outweighs the top");
        }
        for d in &r.defining {
            assert_eq!(d.weight, weight(&g, &d.origin), "seed {seed}");
        }
        assert_eq!(r.resignations.len(), g.state.resigned.len());
        assert!(r.unseen < r.total);
        if let Some(p) = r.press {
            assert!(p.quarters > 0 && p.total <= 0, "seed {seed}: {p:?}");
        }
    }
}

#[test]
fn echoes_and_resignations_trace_back_to_decisions() {
    let c = content();
    let games: Vec<_> = (1..16).map(|s| finished(&c, s)).collect();
    assert!(
        games
            .iter()
            .any(|g| recap(g).defining.iter().any(|d| !d.echoes.is_empty())),
        "no delayed consequence traced back in 15 seeds"
    );
    for g in &games {
        for r in recap(g).resignations {
            if let Some(o) = r.over {
                assert!(g.state.history.contains(&o));
            }
        }
    }
    assert!(
        games
            .iter()
            .any(|g| recap(g).resignations.iter().any(|r| r.over.is_some())),
        "no resignation matched to a decision in 15 seeds"
    );
}
