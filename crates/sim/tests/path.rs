//! The decision map on the game-over screen.

use sim::path::{Link, MAX_UNSEEN_PER_DECISION, NodeKind, decision_graph};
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

#[test]
fn decision_nodes_match_history() {
    let c = content();
    for seed in [1, 3, 7] {
        let g = finished(&c, seed);
        let m = decision_graph(&g);
        assert_eq!(m, decision_graph(&finished(&c, seed)), "seed {seed}");
        let decisions: Vec<_> = m
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Decision)
            .collect();
        assert_eq!(decisions.len(), g.state.history.len(), "seed {seed}");
        for (n, o) in m.nodes.iter().zip(&g.state.history) {
            assert_eq!(n.kind, NodeKind::Decision);
            assert_eq!(
                (n.turn, &n.dilemma, &n.detail),
                (o.turn, &o.dilemma, &o.choice)
            );
        }
        let echoes = g.state.log.iter().filter(|e| e.origin.is_some()).count();
        let drawn = m.nodes.iter().filter(|n| n.kind == NodeKind::Echo).count();
        assert_eq!(
            drawn, echoes,
            "seed {seed}: one node per delayed consequence"
        );
    }
}

#[test]
fn edges_point_forward_and_unseen_were_never_seen() {
    let c = content();
    let mut flag_links = 0;
    for seed in [1, 2, 3, 4, 5, 7] {
        let g = finished(&c, seed);
        let m = decision_graph(&g);
        let n = g.state.history.len();
        let mut per = vec![0; n];
        for e in &m.edges {
            assert!(e.from < n, "seed {seed}: every edge starts at a decision");
            let (a, b) = (&m.nodes[e.from], &m.nodes[e.to]);
            match &e.link {
                Link::Flag(_) | Link::Followup => {
                    assert!(e.from < e.to && e.to < n, "seed {seed}: {e:?}");
                    assert!(a.turn <= b.turn);
                    flag_links += 1;
                }
                Link::Because => {
                    assert_eq!(b.kind, NodeKind::Echo);
                    assert!(a.turn <= b.turn);
                }
                Link::Untaken => {
                    assert_eq!(b.kind, NodeKind::Unseen);
                    assert!(!g.state.seen.contains_key(&b.dilemma), "{}", b.dilemma);
                    assert_ne!(b.detail, a.detail, "an untaken option, not yours");
                    per[e.from] += 1;
                }
            }
        }
        assert!(per.iter().all(|&k| k <= MAX_UNSEEN_PER_DECISION));
    }
    assert!(flag_links > 0, "some decisions should chain together");
}
