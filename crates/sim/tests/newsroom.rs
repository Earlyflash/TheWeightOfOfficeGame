//! The press as a second player: seeded stories, and moves that change
//! which papers run them.

use sim::newsroom::PressError;
use sim::{Content, Game};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// A game where every story already has something to be about.
fn with_secrets(content: &Arc<Content>, seed: u64) -> Game {
    let mut game = Game::new(Arc::clone(content), seed);
    for f in [
        "ransom_paid",
        "informant_kept",
        "dorn_coverup",
        "surveillance_abuse",
    ] {
        game.state.flags.insert(f.into());
    }
    game
}

/// Play a fixed policy, optionally courting `court` every quarter.
fn play(content: &Arc<Content>, seed: u64, court: Option<&str>) -> Game {
    let mut game = with_secrets(content, seed);
    while !game.is_over() && game.state.turn < 16 {
        if game.forming_government().is_some() {
            game.form_government(game.default_government()).unwrap();
            continue;
        }
        if let Some(p) = court {
            let _ = game.press_move("interview", p);
        }
        let opts = game.available_options();
        let pick = opts[(game.state.turn as usize * 5 + 1) % opts.len()].0;
        game.choose(pick).expect("valid choice");
    }
    game
}

#[test]
fn the_same_seed_runs_the_same_stories() {
    let c = content();
    let mut any = false;
    for seed in 1..=10 {
        let a = play(&c, seed, None);
        let b = play(&c, seed, None);
        assert_eq!(a.state.stories, b.state.stories, "seed {seed}");
        any |= !a.state.stories.is_empty();
    }
    assert!(any, "with four secrets out there, some story should run");
}

#[test]
fn courting_a_paper_changes_which_stories_run() {
    let c = content();
    let (mut plain, mut courted, mut differs) = (0, 0, false);
    for seed in 1..=40 {
        let a = play(&c, seed, None);
        let b = play(&c, seed, Some("sentinel"));
        let by = |g: &Game| {
            g.state
                .stories
                .iter()
                .filter(|s| s.paper == "sentinel")
                .count()
        };
        plain += by(&a);
        courted += by(&b);
        differs |= a.state.stories != b.state.stories;
    }
    assert!(differs);
    assert!(
        courted < plain,
        "a courted paper runs fewer stories ({courted} vs {plain})"
    );
}

#[test]
fn stories_run_once_and_queue_their_fallout() {
    let c = content();
    for seed in 1..=20 {
        let g = play(&c, seed, None);
        let mut ids: Vec<&str> = g.state.stories.iter().map(|s| s.story.as_str()).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "seed {seed}: a story ran twice");
        if let Some(first) = g.state.stories.first() {
            assert!(g.state.flags.contains("story_broke"));
            if g.is_over() && first.turn == g.state.turn {
                continue; // The government fell the morning it ran.
            }
            assert!(
                g.state
                    .seen
                    .get("press_story_breaks")
                    .is_some_and(|&t| t >= first.turn),
                "seed {seed}: the story's dilemma never came"
            );
        }
    }
}

#[test]
fn one_press_move_a_quarter() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 3);
    assert_eq!(
        g.press_move("interview", "nope").err(),
        Some(PressError::UnknownPaper)
    );
    assert_eq!(
        g.press_move("nope", "beacon").err(),
        Some(PressError::UnknownMove)
    );
    g.press_move("attack", "beacon").expect("first move");
    assert_eq!(g.goodwill("beacon"), -2);
    assert!(g.state.flags.contains("fought_press"));
    assert_eq!(
        g.press_move("interview", "sentinel").err(),
        Some(PressError::AlreadyThisQuarter)
    );
    let pick = g.available_options()[0].0;
    g.choose(pick).unwrap();
    g.press_move("interview", "beacon").expect("a new quarter");
    assert_eq!(g.goodwill("beacon"), -1);
    assert_eq!(g.goodwill("sentinel"), -1, "the rival feels snubbed");
}

#[test]
fn press_moves_replay_exactly() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 7);
    let moves = ["interview", "leak", "attack"];
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let t = g.state.turn as usize;
        let _ = g.press_move(
            moves[t % 3],
            if t.is_multiple_of(2) {
                "beacon"
            } else {
                "sentinel"
            },
        );
        let opts = g.available_options();
        g.choose(opts[(t * 3 + 1) % opts.len()].0).unwrap();
    }
    let again = g
        .to_replay()
        .expect("replayable")
        .run(Arc::clone(&c))
        .expect("replays");
    assert!(!g.state.press_moves.is_empty());
    assert_eq!(again.state.press_moves, g.state.press_moves);
    assert_eq!(again.state.stories, g.state.stories);
    assert_eq!(again.state.values, g.state.values);
}

#[test]
fn validator_catches_a_paper_not_in_press_toml() {
    let mut c = (*content()).clone();
    c.world.newsroom.paper.push(sim::newsroom::PaperDesk {
        id: "gazette".into(),
        appetite: 10,
    });
    let issues = sim::validate::validate(&c);
    assert!(
        issues
            .iter()
            .any(|i| i.location.contains("gazette") && i.message.contains("press.toml"))
    );
}

/// Two stories breaking close together used to queue "The Story Breaks"
/// twice, and a queued followup skipped its cooldown, so the card came up
/// in consecutive quarters (#384).
#[test]
fn the_story_breaks_respects_its_cooldown() {
    let c = content();
    let cooldown = c.dilemma("press_story_breaks").unwrap().cooldown;
    let mut close_stories = false;
    for seed in 1..=40 {
        let mut game = with_secrets(&c, seed);
        let mut shown: Vec<u32> = Vec::new();
        while !game.is_over() && game.state.turn < 16 {
            if game.forming_government().is_some() {
                game.form_government(game.default_government()).unwrap();
                continue;
            }
            if game.state.current.as_deref() == Some("press_story_breaks") {
                shown.push(game.state.turn);
            }
            let opts = game.available_options();
            let pick = opts[(game.state.turn as usize * 5 + 1) % opts.len()].0;
            game.choose(pick).expect("valid choice");
        }
        let runs: Vec<u32> = game.state.stories.iter().map(|s| s.turn).collect();
        close_stories |= runs.windows(2).any(|w| w[1] - w[0] < cooldown);
        for w in shown.windows(2) {
            assert!(
                w[1] - w[0] >= cooldown,
                "seed {seed}: The Story Breaks at turns {shown:?} (stories at {runs:?})"
            );
        }
    }
    assert!(
        close_stories,
        "some seed should run two stories close together"
    );
}
