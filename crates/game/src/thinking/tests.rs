use super::*;
use sim::Content;
use std::sync::Arc;

fn game(seed: u64) -> Game {
    let content = Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap();
    Game::new(Arc::new(content), seed)
}

fn moment(dt: f32) -> Moment {
    Moment {
        dt,
        reading: true,
        touched: true,
        selected: None,
    }
}

/// `n` seconds at the paper, moving the mouse every second.
fn think(t: &mut Thinking, g: &Game, n: u32) {
    for _ in 0..n {
        t.tick(g, moment(1.0));
    }
}

fn take(t: &mut Thinking, g: &mut Game) {
    let option = g.available_options()[0].0;
    g.choose(option).unwrap();
    t.catch_up(g);
}

/// Take first options until the paper on the desk passes `wanted`.
fn play_until(wanted: impl Fn(&Game) -> bool) -> Game {
    for seed in 1..60 {
        let mut g = game(seed);
        while !g.is_over() && g.forming_government().is_none() {
            if wanted(&g) {
                return g;
            }
            let option = g.available_options()[0].0;
            g.choose(option).unwrap();
        }
    }
    panic!("no such paper in 60 games");
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leader-thinking-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn made_up(turn: u32, seconds: f32, words: usize) -> Thought {
    Thought {
        turn,
        seconds,
        words,
        ..Thought::default()
    }
}

#[test]
fn time_adds_up_across_a_poll_and_a_vote() {
    let mut g = game(3);
    let mut t = Thinking::start(&g);
    let id = g.current_dilemma().unwrap().id.clone();
    let words = g.briefing()[0].clone();
    think(&mut t, &g, 20);
    let tier = g.content.world.polls.tiers[0].id.clone();
    g.commission_poll(&tier).unwrap();
    think(&mut t, &g, 30);
    g.put_to_cabinet().unwrap();
    think(&mut t, &g, 5);
    let option = g.vote().unwrap().option;
    let label = g.current_dilemma().unwrap().options[option].label.clone();
    g.choose(option).unwrap();
    // The report isn't time spent on the decision.
    t.tick(
        &g,
        Moment {
            reading: false,
            ..moment(60.0)
        },
    );
    let top = t.hardest();
    assert_eq!(top.len(), 1);
    assert_eq!((top[0].dilemma.as_str(), top[0].turn), (id.as_str(), 0));
    assert_eq!(top[0].seconds, 55.0);
    assert_eq!(top[0].choice.as_ref(), Some(&label));
    assert!(top[0].options.contains(&label));
    assert!(top[0].text.starts_with(&words));
}

#[test]
fn time_adds_up_over_a_quarter_slept_on() {
    let mut g = play_until(|g| g.can_defer());
    let mut t = Thinking::start(&g);
    let id = g.current_dilemma().unwrap().id.clone();
    think(&mut t, &g, 40);
    g.defer().unwrap();
    while g.current_dilemma().unwrap().id != id {
        think(&mut t, &g, 1);
        take(&mut t, &mut g);
    }
    think(&mut t, &g, 25);
    take(&mut t, &mut g);
    let decided = t.kept.decided.iter().find(|d| d.dilemma == id).unwrap();
    assert_eq!(decided.seconds, 65.0);
}

#[test]
fn it_stops_when_the_paper_is_not_being_read() {
    let g = game(3);
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 10);
    for _ in 0..50 {
        // Paused, in another window, or at something ahead of the paper.
        t.tick(
            &g,
            Moment {
                reading: false,
                ..moment(1.0)
            },
        );
    }
    think(&mut t, &g, 5);
    assert_eq!(t.kept.open[0].seconds, 15.0);
}

#[test]
fn a_long_quiet_spell_counts_as_half_a_minute() {
    let g = game(3);
    let quiet = Moment {
        touched: false,
        ..moment(1.0)
    };
    // Two minutes of quiet reading count in full.
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 10);
    (0..119).for_each(|_| t.tick(&g, quiet));
    think(&mut t, &g, 1);
    assert_eq!(t.kept.open[0].seconds, 130.0);
    // Longer, and they had gone, whether the frames kept coming…
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 10);
    (0..500).for_each(|_| t.tick(&g, quiet));
    think(&mut t, &g, 1);
    assert_eq!(t.kept.open[0].seconds, 40.0);
    // …or the laptop slept and one huge one did.
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 10);
    t.tick(&g, moment(40_000.0));
    think(&mut t, &g, 1);
    assert_eq!(t.kept.open[0].seconds, 41.0);
}

#[test]
fn one_decision_counts_for_a_quarter_of_an_hour_at_most() {
    let g = game(3);
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 2000);
    assert_eq!(t.kept.open[0].seconds, CAP);
    assert_eq!(t.kept.open[0].time(), "15 minutes");
}

#[test]
fn long_papers_do_not_win_on_reading_alone() {
    let mut t = Thinking::default();
    // Three minutes' reading and ten seconds' thought, against one minute.
    t.kept.decided = vec![made_up(1, 190.0, 600), made_up(2, 60.0, 50)];
    let turns: Vec<u32> = t.hardest().iter().map(|p| p.turn).collect();
    assert_eq!(turns, [2, 1]);
    // The time shown is still all of it.
    assert_eq!(t.hardest()[1].time(), "3 minutes");
}

#[test]
fn the_three_longest_come_longest_first() {
    let mut t = Thinking::default();
    assert!(t.hardest().is_empty());
    t.kept.decided = vec![made_up(1, 0.0, 0), made_up(2, 40.0, 0)];
    assert_eq!(t.hardest().len(), 1, "a decision with no time isn't timed");
    t.kept.decided.extend([
        made_up(3, 90.0, 0),
        made_up(4, 70.0, 0),
        made_up(5, 90.0, 0),
        made_up(6, 10.0, 0),
    ]);
    let turns: Vec<u32> = t.hardest().iter().map(|p| p.turn).collect();
    assert_eq!(turns, [3, 5, 4], "the earlier of two alike goes first");
}

#[test]
fn time_is_told_in_seconds_then_minutes() {
    let time = |s| made_up(0, s, 0).time();
    assert_eq!(time(1.0), "1 second");
    assert_eq!(time(40.4), "40 seconds");
    assert_eq!(time(61.0), "1 minute");
    assert_eq!(time(235.0), "4 minutes");
}

#[test]
fn what_others_decide_is_not_yours() {
    // An option that sends you away leaves the next paper to your deputy.
    let away = |g: &Game| {
        let options = g.available_options();
        options.iter().find(|(_, c)| c.away).map(|&(i, _)| i)
    };
    let mut g = play_until(|g| away(g).is_some());
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 30);
    // Even one the player had looked at before.
    for d in &g.content.dilemmas {
        if Some(&d.id) != g.state.current.as_ref() {
            t.kept.open.push(Thought {
                dilemma: d.id.clone(),
                seconds: 500.0,
                ..Thought::default()
            });
        }
    }
    let before = g.state.history.len();
    g.choose(away(&g).unwrap()).unwrap();
    assert!(g.state.history[before..].iter().any(|o| o.deputy));
    t.catch_up(&g);
    assert_eq!(t.hardest().len(), 1);
    assert_eq!(t.hardest()[0].seconds, 30.0);
}

#[test]
fn a_countdown_that_ran_out_was_not_your_choice() {
    let mut g = play_until(|g| g.urgent().is_some());
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 30);
    t.lapse(&g);
    g.time_out().unwrap();
    t.catch_up(&g);
    assert!(t.hardest().is_empty());
}

#[test]
fn times_survive_leaving_partway_through_a_decision() {
    let dir = folder("resume");
    let mut g = game(3);
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 30);
    take(&mut t, &mut g);
    think(&mut t, &g, 20);
    t.save(&dir, 1);

    let mut back = Thinking::load(&dir, 1, &g);
    assert_eq!(back.kept, t.kept);
    think(&mut back, &g, 15);
    take(&mut back, &mut g);
    let seconds: Vec<f32> = back.kept.decided.iter().map(|d| d.seconds).collect();
    assert_eq!(seconds, [30.0, 35.0]);

    remove(&dir, 1);
    assert!(Thinking::load(&dir, 1, &g).hardest().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_games_file_or_a_broken_one_is_no_times() {
    let dir = folder("foreign");
    let mut g = game(3);
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 30);
    take(&mut t, &mut g);
    t.save(&dir, 0);
    assert_eq!(Thinking::load(&dir, 0, &g).hardest().len(), 1);
    // Another seed, and another run at the same seed.
    let (other, again) = (game(4), game(3));
    assert!(Thinking::load(&dir, 0, &other).hardest().is_empty());
    assert!(Thinking::load(&dir, 0, &again).hardest().is_empty());
    std::fs::write(path(&dir, 0), "{\"seed\": 3, \"deci").unwrap();
    assert!(Thinking::load(&dir, 0, &g).hardest().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn it_counts_with_player_packs_in_the_game() {
    // Telemetry follows no such game; this clock doesn't care, or ask.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    let content = Content::load_dir(sim::find_content_dir().unwrap()).unwrap();
    let found = sim::packs::find(&root, &content);
    assert!(!found.packs.is_empty(), "the example pack");
    let mut g = Game::new(Arc::new(content.with_packs(&found.packs)), 3);
    assert!(g.uses_packs());
    let mut t = Thinking::start(&g);
    think(&mut t, &g, 12);
    take(&mut t, &mut g);
    assert_eq!(t.hardest().len(), 1);
}
