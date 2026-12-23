//! Scenario goals (#441): a scenario can run on its own clock and is judged
//! failed, met or gold when it runs out. Losing office first fails it.

use sim::content::{Goal, GoalBound, GoalTarget};
use sim::validate::{Severity, validate};
use sim::{Content, Ending, Game, SaveGame, Scenario, ScenarioResult};
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn at_least(n: i32) -> GoalBound {
    GoalBound {
        at_least: Some(n),
        at_most: None,
    }
}

fn target(meter: &str, bound: GoalBound) -> GoalTarget {
    GoalTarget {
        summary: "Do it.".into(),
        meters: [(meter.to_string(), bound)].into(),
        ..GoalTarget::default()
    }
}

/// A game in a scenario of `quarters` with this goal.
fn game(quarters: u32, goal: Goal, seed: u64) -> Game {
    let mut c = content();
    c.set_scenarios(vec![Scenario {
        id: "test".into(),
        name: "Test".into(),
        description: "A test.".into(),
        quarters: Some(quarters),
        goal: Some(goal),
        ..Scenario::default()
    }]);
    Game::new(Arc::new(c.with_scenario("test").unwrap()), seed)
}

fn goal(target: GoalTarget, gold: Option<GoalTarget>) -> Goal {
    Goal { target, gold }
}

fn play(game: &mut Game, choices: usize) {
    for _ in 0..choices {
        if game.is_over() {
            break;
        }
        let opts = game.available_options();
        let pick = opts[(game.state.turn as usize * 5 + 1) % opts.len()].0;
        game.choose(pick).expect("valid choice");
    }
}

fn result_of(mut g: Game) -> (Game, Option<ScenarioResult>) {
    assert_eq!(g.scenario_result(), None, "no result while it runs");
    play(&mut g, 50);
    let r = g.scenario_result();
    (g, r)
}

#[test]
fn a_goal_is_failed_met_or_gold_when_the_clock_runs_out() {
    // Always true, and never true: stability can't pass 100.
    let easy = || target("stability", at_least(0));
    let hard = || target("stability", at_least(100));
    for (g, expected) in [
        (goal(hard(), None), ScenarioResult::Failed),
        (goal(hard(), Some(easy())), ScenarioResult::Failed),
        (goal(easy(), None), ScenarioResult::Met),
        (goal(easy(), Some(hard())), ScenarioResult::Met),
        (goal(easy(), Some(easy())), ScenarioResult::Gold),
    ] {
        let (played, result) = result_of(game(4, g, 3));
        assert_eq!(result, Some(expected));
        assert_eq!(played.state.turn, 4, "it ends after its quarters");
        let ending = played.state.ending.clone().unwrap();
        assert!(matches!(ending, Ending::Scenario { quarters: 4, .. }));
        assert_eq!(ending.is_win(), expected != ScenarioResult::Failed);
        assert!(played.state.current.is_none());
        assert!(!sim::legacy::legacy(&played).is_empty());
    }
}

#[test]
fn every_kind_of_condition_is_judged() {
    let mut t = target(
        "stability",
        GoalBound {
            at_least: None,
            at_most: Some(100),
        },
    );
    t.max_resignations = Some(0);
    t.flags_all = vec!["disloyal_finance".into()];
    let (mut g, result) = result_of(game(3, goal(t, None), 3));
    assert_eq!(result, Some(ScenarioResult::Failed), "the flag isn't set");
    let met: Vec<bool> = g.goal_checks().iter().map(|c| c.met).collect();
    assert_eq!(met, [true, true, false]);
    g.state.flags.insert("disloyal_finance".into());
    g.state.resigned.push("finance".into());
    let met: Vec<bool> = g.goal_checks().iter().map(|c| c.met).collect();
    assert_eq!(met, [true, false, true]);
}

#[test]
fn losing_office_early_fails_the_goal() {
    let easy = target("stability", at_least(0));
    let mut g = game(8, goal(easy.clone(), Some(easy)), 3);
    play(&mut g, 2);
    g.state.values.insert("treasury".into(), -1000);
    play(&mut g, 1);
    assert!(matches!(g.state.ending, Some(Ending::Collapse { .. })));
    assert!(g.state.turn < 8);
    assert_eq!(g.scenario_result(), Some(ScenarioResult::Failed));
}

#[test]
fn an_election_on_the_last_day_must_be_won() {
    let tpt = content().world.game.turns_per_term;
    let easy = || target("stability", at_least(0));
    let (mut won, mut lost) = (0, 0);
    for seed in 0..40 {
        let mut g = game(tpt, goal(easy(), None), seed);
        play(&mut g, 100);
        assert!(g.is_over() && g.forming_government().is_none());
        match &g.state.ending {
            Some(Ending::Scenario { .. }) => {
                assert!(g.state.elections[0].won);
                assert_eq!(g.scenario_result(), Some(ScenarioResult::Met));
                won += 1;
            }
            Some(Ending::LostElection { .. }) => {
                assert_eq!(g.scenario_result(), Some(ScenarioResult::Failed));
                assert!(!g.can_lead_opposition(), "the run stops here");
                lost += 1;
            }
            _ => {}
        }
    }
    assert!(won > 0 && lost > 0, "won {won}, lost {lost}");
}

#[test]
fn a_decision_cannot_be_put_off_past_the_clock() {
    let mut g = game(3, goal(target("stability", at_least(0)), None), 3);
    let wait = g.content.world.defer.in_turns;
    while !g.is_over() {
        if g.state.turn + wait >= 3 {
            assert!(!g.can_defer(), "turn {}", g.state.turn);
        }
        play(&mut g, 1);
    }
}

#[test]
fn saves_and_replays_keep_the_result() {
    let base = Arc::new(content());
    for id in ["after_the_crash", "fragile_coalition"] {
        let mut g = Game::new(Arc::new(base.with_scenario(id).unwrap()), 5);
        assert!(g.state.log.last().unwrap().text.starts_with("Your goal"));
        play(&mut g, 4);
        let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
        let mut resumed = Game::from_save(Arc::clone(&base), save).unwrap();
        play(&mut g, 100);
        play(&mut resumed, 100);
        let result = g.scenario_result();
        assert!(result.is_some(), "{id} ends with a result");
        let json = |g: &Game| serde_json::to_string(&g.state).unwrap();
        assert_eq!(json(&resumed), json(&g));
        let replayed = g.to_replay().unwrap().run(Arc::clone(&base)).unwrap();
        assert_eq!(replayed.scenario_result(), result);
        let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
        let loaded = Game::from_save(Arc::clone(&base), save).unwrap();
        assert_eq!(loaded.scenario_result(), result);
    }
}

#[test]
fn games_without_a_goal_have_no_result() {
    let c = content();
    assert_eq!(c.last_turn(), c.total_turns());
    let mut g = Game::new(Arc::new(c), 3);
    assert!(g.state.log.is_empty() && g.goal_checks().is_empty());
    g.state.values.insert("treasury".into(), -1000);
    play(&mut g, 1);
    assert!(g.is_over());
    assert_eq!(g.scenario_result(), None);
}

#[test]
fn the_schema_reads_meters_beside_named_fields() {
    let sc: Scenario = toml::from_str(
        "id = \"x\"\nname = \"X\"\ndescription = \"x\"\nquarters = 8\n\
         [goal]\nsummary = \"a\"\ntreasury = { at_least = 50 }\nflags_all = [\"f\"]\n\
         [goal.gold]\nsummary = \"b\"\nmax_resignations = 0\n",
    )
    .unwrap();
    let g = sc.goal.unwrap();
    assert_eq!(g.target.meters["treasury"].at_least, Some(50));
    assert_eq!(g.target.meters.len(), 1);
    assert_eq!(g.target.flags_all, ["f"]);
    assert_eq!(g.gold.unwrap().max_resignations, Some(0));
}

#[test]
fn the_validator_rejects_bad_goals() {
    let errors = |quarters: Option<u32>, goal: Option<Goal>| -> String {
        let mut c = content();
        c.set_scenarios(vec![Scenario {
            id: "bad".into(),
            name: "Bad".into(),
            description: "Broken on purpose.".into(),
            quarters,
            goal,
            ..Scenario::default()
        }]);
        validate(&c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.message + "\n")
            .collect()
    };
    let ok = target("treasury", at_least(50));
    assert_eq!(errors(Some(8), Some(goal(ok.clone(), None))), "");
    assert!(errors(Some(8), None).contains("needs a [goal]"));
    for q in [0, content().total_turns() + 1] {
        assert!(errors(Some(q), Some(goal(ok.clone(), None))).contains("quarters = "));
    }
    let bad = [
        (GoalTarget::default(), "summary is required"),
        (GoalTarget::default(), "sets no condition"),
        (target("tresury", at_least(5)), "unknown meter 'tresury'"),
        (target("treasury", at_least(500)), "outside"),
        (target("treasury", GoalBound::default()), "needs at_least"),
        (
            GoalTarget {
                flags_all: vec!["nothing_sets_this".into()],
                ..ok.clone()
            },
            "never set",
        ),
        (
            GoalTarget {
                max_resignations: Some(99),
                ..ok.clone()
            },
            "always holds",
        ),
    ];
    for (t, expected) in bad {
        let found = errors(Some(8), Some(goal(t.clone(), None)));
        assert!(found.contains(expected), "{expected}: {found}");
        let found = errors(Some(8), Some(goal(ok.clone(), Some(t))));
        assert!(found.contains("goal.gold: "), "{expected}: {found}");
    }
}
