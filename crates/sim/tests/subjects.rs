//! Subjects a player would rather not meet (#625): a game that leaves some
//! out never shows a paper about them, and one that doesn't is unchanged.

use sim::validate::{Severity, validate};
use sim::{Content, Game, Inheritance, Replay, SaveGame};
use std::collections::BTreeSet;
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn all(c: &Content) -> BTreeSet<String> {
    c.world.subjects.iter().map(|s| s.id.clone()).collect()
}

fn only(id: &str) -> BTreeSet<String> {
    [id.to_string()].into()
}

/// Play to the end with a varied policy, checking every paper on the way.
fn play(g: &mut Game, skipped: &BTreeSet<String>) {
    let about = |g: &Game, id: &str| {
        let d = g.content.dilemma(id).unwrap();
        d.subjects.iter().any(|s| skipped.contains(s))
    };
    let mut steps = 0;
    while !g.is_over() {
        steps += 1;
        assert!(steps < 200, "seed {} never ends", g.state.seed);
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[(steps * 7 + g.state.seed as usize) % opts.len()].0;
        g.choose(pick).expect("valid choice");
    }
    let shown = g.state.seen.keys().chain(&g.state.evening);
    for id in shown.chain(g.state.history.iter().map(|o| &o.dilemma)) {
        assert!(!about(g, id), "seed {}: {id} came up", g.state.seed);
    }
}

fn json(g: &Game) -> String {
    serde_json::to_string(&g.state).unwrap()
}

#[test]
fn a_skipped_subject_never_comes_up_and_every_game_ends() {
    let c = content();
    let mut sets: Vec<BTreeSet<String>> = all(&c).iter().map(|id| only(id)).collect();
    sets.push(all(&c));
    for skipped in sets {
        let less = Arc::new(c.skipping(&skipped));
        for seed in 0..60 {
            let mut g = Game::new(Arc::clone(&less), seed);
            play(&mut g, &skipped);
            assert!(!g.state.history.is_empty());
        }
    }
}

#[test]
fn scenarios_and_inherited_countries_leave_it_out_too() {
    let c = content();
    let skipped = all(&c);
    let less = c.skipping(&skipped);
    for sc in &c.scenarios {
        let on = Arc::new(less.with_scenario(&sc.id).unwrap());
        for seed in 0..15 {
            play(&mut Game::new(Arc::clone(&on), seed), &skipped);
        }
    }
    // The border's own opening paper is one of them.
    let on = Arc::new(less.with_scenario("the_border").unwrap());
    let g = Game::new(on, 1);
    assert!(g.current_dilemma().is_some_and(|d| d.id != "border_exodus"));

    // The first career met everything; the one after it doesn't.
    let (full, less) = (Arc::new(c), Arc::new(less));
    for seed in 0..30 {
        let mut first = Game::new(Arc::clone(&full), seed);
        play(&mut first, &BTreeSet::new());
        let left = Inheritance::of(&first).unwrap();
        let mut heir = Game::inheriting(Arc::clone(&less), seed, None, left).unwrap();
        play(&mut heir, &skipped);
    }
}

#[test]
fn skipping_nothing_changes_nothing() {
    let c = content();
    // The same content from before any paper was tagged.
    let mut untagged = c.clone();
    untagged
        .dilemmas
        .iter_mut()
        .for_each(|d| d.subjects.clear());
    let nothing = Arc::new(c.skipping(&BTreeSet::new()));
    let untagged = Arc::new(untagged);
    for seed in 0..40 {
        let mut a = Game::new(Arc::clone(&nothing), seed);
        let mut b = Game::new(Arc::clone(&untagged), seed);
        play(&mut a, &BTreeSet::new());
        play(&mut b, &BTreeSet::new());
        assert_eq!(json(&a), json(&b), "seed {seed}");
        assert!(!a.skips_subjects());
        // Nor does it leave a trace in the files.
        assert!(!json(&a).contains("skipped"));
        assert!(!a.to_replay().unwrap().to_json().contains("skipped"));
    }
}

#[test]
fn saves_and_replays_remember_the_choice() {
    let c = Arc::new(content());
    let skipped = all(&c);
    let mut g = Game::new(Arc::new(c.skipping(&skipped)), 5);
    for _ in 0..3 {
        let first = g.available_options()[0].0;
        g.choose(first).unwrap();
    }
    // Loaded on the plain content, it goes on leaving them out.
    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let mut back = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(json(&back), json(&g));
    assert!(back.skips_subjects());
    play(&mut back, &skipped);
    let replay = Replay::from_json(&back.to_replay().unwrap().to_json()).unwrap();
    assert_eq!(json(&replay.run(Arc::clone(&c)).unwrap()), json(&back));

    // And a full game replays in full, whatever this player skips now.
    let mut full = Game::new(Arc::clone(&c), 5);
    play(&mut full, &BTreeSet::new());
    let replay = full.to_replay().unwrap();
    let on = Arc::new(c.skipping(&skipped));
    assert_eq!(json(&replay.run(on).unwrap()), json(&full));
}

#[test]
fn a_crisis_goes_on_without_the_stage_it_leaves_out() {
    let mut c = content();
    let stages: Vec<String> = (c.crises()[0].stage.iter())
        .map(|s| s.dilemma.clone())
        .collect();
    c.world.crisis[0].chance = 1.0;
    c.world.crisis[0].requires = Default::default();
    for cut in [vec![0], vec![2], vec![4], vec![1, 3], vec![0, 1, 2, 3]] {
        let mut c = c.clone();
        for &i in &cut {
            let d = c.dilemmas.iter_mut().find(|d| d.id == stages[i]).unwrap();
            d.subjects = vec!["epidemics".into()];
        }
        let c = Arc::new(c.skipping(&only("epidemics")));
        let (mut ran, mut settled) = (0, 0);
        for seed in 0..40 {
            let mut g = Game::new(Arc::clone(&c), seed);
            play(&mut g, &only("epidemics"));
            for run in &g.state.crises {
                ran += 1;
                assert!(run.sittings.len() <= stages.len() - cut.len());
                // One still running was cut short by the end of the game.
                settled += usize::from(run.outcome.is_some());
                if run.sittings.len() == stages.len() - cut.len() {
                    assert!(run.outcome.is_some(), "seed {seed}, without {cut:?}");
                }
            }
        }
        assert!(
            ran > 10 && settled > 0,
            "without {cut:?}: {settled} of {ran}"
        );
    }

    // About the subject as a whole, or with no stage left, it never starts.
    let mut whole = c.clone();
    whole.world.crisis[0].subjects = vec!["epidemics".into()];
    for d in &mut c.dilemmas {
        if stages.contains(&d.id) {
            d.subjects = vec!["epidemics".into()];
        }
    }
    for c in [whole, c] {
        let c = Arc::new(c.skipping(&only("epidemics")));
        for seed in 0..10 {
            let mut g = Game::new(Arc::clone(&c), seed);
            play(&mut g, &only("epidemics"));
            assert!(g.state.crises.is_empty());
        }
    }
}

#[test]
fn the_end_of_the_game_doesnt_name_what_was_left_out() {
    let c = content();
    let skipped = all(&c);
    let left_out = c.dilemmas.iter().filter(|d| !d.subjects.is_empty());
    let titles: BTreeSet<String> = left_out.map(|d| d.title.clone()).collect();
    let less = Arc::new(c.skipping(&skipped));
    for seed in 0..40 {
        let mut g = Game::new(Arc::clone(&less), seed);
        play(&mut g, &skipped);
        let recap = sim::recap::recap(&g);
        assert_eq!(recap.total, c.dilemmas.len() - titles.len());
        assert!(recap.missed_example.is_none_or(|t| !titles.contains(&t)));
        let map = sim::path::decision_graph(&g);
        assert!(map.nodes.iter().all(|n| !titles.contains(&n.title)));
    }
}

#[test]
fn unknown_subjects_are_ignored_by_games_and_refused_in_content() {
    let c = content();
    assert!(c.skipping(&only("no_such_thing")).skipped.is_empty());
    let issues = |change: &dyn Fn(&mut Content), severity: Severity| -> String {
        let mut c = content();
        change(&mut c);
        let of = validate(&c).into_iter().filter(|i| i.severity == severity);
        of.map(|i| format!("{}: {}\n", i.location, i.message))
            .collect()
    };
    let errors = |change: &dyn Fn(&mut Content)| issues(change, Severity::Error);
    assert_eq!(errors(&|_| ()), "");
    let e = errors(&|c| c.dilemmas[0].subjects.push("spiders".into()));
    assert!(e.contains("unknown subject 'spiders'"), "{e}");
    let e = errors(&|c| c.world.crisis[0].subjects.push("spiders".into()));
    assert!(e.contains("crisis") && e.contains("spiders"), "{e}");
    let e = errors(&|c| c.world.subjects[0].name.clear());
    assert!(e.contains("name must have"), "{e}");
    let more = |c: &mut Content| {
        let mut extra = c.world.subjects[0].clone();
        extra.id = "spiders".into();
        c.world.subjects.push(extra);
    };
    let e = errors(&more);
    assert!(e.contains("room for 6"), "{e}");
    let w = issues(&more, Severity::Warning);
    assert!(w.contains("subject 'spiders': no dilemma"), "{w}");
}
