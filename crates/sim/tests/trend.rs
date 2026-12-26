//! The per-turn record of every meter and the projected vote that the
//! end-of-run charts draw.

use sim::{Content, Game};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn play_out(game: &mut Game) {
    let mut step = 0;
    while !game.is_over() && step < 500 {
        if game.forming_government().is_some() {
            game.form_government(game.default_government()).unwrap();
            continue;
        }
        // Sleep on every fifth dilemma when allowed, so deferrals are covered.
        if !(step % 5 == 4 && game.defer().is_ok()) {
            let opts = game.available_options();
            let pick = opts[step % opts.len()].0;
            game.choose(pick).expect("valid choice");
        }
        step += 1;
        assert_eq!(
            game.state.trend.len() as u32,
            game.state.turn + 1,
            "one snapshot per turn played"
        );
    }
}

#[test]
fn trend_has_one_snapshot_per_turn_and_ends_on_the_final_state() {
    let c = content();
    for seed in [1, 3, 7, 11] {
        let mut game = Game::new(Arc::clone(&c), seed);
        assert_eq!(game.state.trend.len(), 1, "the starting position");
        play_out(&mut game);
        let last = game.state.trend.last().unwrap();
        assert_eq!(last.values, game.meter_values(), "seed {seed}");
        for (i, s) in game.state.trend.iter().enumerate() {
            assert_eq!(s.values.len(), c.meters().count());
            assert!((0.0..=100.0).contains(&s.vote));
            if i + 1 < game.state.trend.len() {
                assert_eq!(s.turn, i as u32);
            }
        }
    }
}

#[test]
fn the_trend_is_deterministic() {
    // Same seed, same picks: the same record, so replays chart the same.
    let c = content();
    let mut a = Game::new(Arc::clone(&c), 5);
    let mut b = Game::new(Arc::clone(&c), 5);
    play_out(&mut a);
    play_out(&mut b);
    assert_eq!(a.state.values, b.state.values);
    assert_eq!(a.state.trend, b.state.trend);
}

#[test]
fn last_quarter_explains_each_meter_move() {
    // Every move since the last turn start is the logged events plus an
    // unexplained remainder (drift, clamping); and recent_values ends on
    // the value now.
    let c = content();
    for seed in [2, 3, 9] {
        let mut game = Game::new(Arc::clone(&c), seed);
        let first = c.meters().next().unwrap().id.clone();
        assert!(game.last_quarter(&first).is_none(), "nothing on turn one");
        let mut step = 0;
        while !game.is_over() && step < 40 {
            if game.forming_government().is_some() {
                game.form_government(game.default_government()).unwrap();
                continue;
            }
            let opts = game.available_options();
            game.choose(opts[step % opts.len()].0).unwrap();
            step += 1;
            if game.is_over() {
                break;
            }
            for m in c.meters() {
                let q = game.last_quarter(&m.id).expect("after a turn");
                let explained: i32 = q.moves.iter().map(|(_, d)| d).sum();
                assert_eq!(explained + q.unexplained, q.delta, "seed {seed} {}", m.id);
                assert!(q.moves.iter().all(|(t, d)| !t.is_empty() && *d != 0));
                let recent = game.recent_values(&m.id, 8);
                assert!(!recent.is_empty() && recent.len() <= 8);
                assert_eq!(*recent.last().unwrap(), game.value(&m.id));
            }
        }
    }
}
