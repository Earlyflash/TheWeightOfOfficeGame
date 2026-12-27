//! Scenario goals (#441): a scenario can run on its own clock and is judged
//! failed, met or gold when it runs out. Losing office first fails it.

use sim::content::{Goal, GoalBound, GoalTarget};
use sim::validate::{Severity, validate};
use sim::{Content, Ending, Game, SaveGame, Scenario, ScenarioResult, UnlockAt};
use std::sync::Arc;

/// The shipped content with nothing locked: these tests bring their own
/// scenarios, so the ones it waits for aren't there.
fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    let mut c = Content::load_dir(dir).expect("content loads");
    c.dilemmas.iter_mut().for_each(|d| d.unlock = None);
    let seats = c.world.advisors.iter_mut();
    seats
        .flat_map(|a| &mut a.successors)
        .for_each(|s| s.unlock = None);
    c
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
    let goals = base.scenarios.iter().filter(|s| s.goal.is_some());
    for id in goals.map(|s| s.id.as_str()) {
        let mut g = Game::new(Arc::new(base.with_scenario(id).unwrap()), 5);
        // The first dilemma may have put its clues in after it.
        assert!(g.state.log.iter().any(|e| e.text.starts_with("Your goal")));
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

/// A scenario with a goal (and gold), waiting for `by` if given.
fn rung(id: &str, by: Option<&str>, unlock: UnlockAt) -> Scenario {
    let t = target("treasury", at_least(50));
    Scenario {
        id: id.into(),
        name: id.into(),
        description: "A rung.".into(),
        goal: Some(goal(t.clone(), Some(t))),
        unlocked_by: by.map(str::to_string),
        unlock,
        ..Scenario::default()
    }
}

#[test]
fn beating_a_scenario_opens_the_next() {
    use ScenarioResult::{Failed, Gold, Met};
    let open = rung("a", None, UnlockAt::Met);
    let met = rung("b", Some("a"), UnlockAt::Met);
    let gold = rung("c", Some("a"), UnlockAt::Gold);
    for (best, expected) in [
        (None, [true, false, false]),
        (Some(Failed), [true, false, false]),
        (Some(Met), [true, true, false]),
        (Some(Gold), [true, true, true]),
    ] {
        let of = |id: &str| best.filter(|_| id == "a");
        let got = [&open, &met, &gold].map(|s| s.unlocked(of));
        assert_eq!(got, expected, "{best:?}");
    }
}

#[test]
fn the_ladder_reads_from_toml_and_leaves_saves_alone() {
    let text =
        "id = \"b\"\nname = \"B\"\ndescription = \"b\"\nunlocked_by = \"a\"\nunlock = \"gold\"";
    let s: Scenario = toml::from_str(text).unwrap();
    assert_eq!(s.unlocked_by.as_deref(), Some("a"));
    assert_eq!(s.unlock, UnlockAt::Gold);
    assert!(toml::from_str::<Scenario>(&text.replace("gold", "failed")).is_err());

    let version = |by: Option<&str>| {
        let mut c = content();
        c.set_scenarios(vec![
            rung("a", None, UnlockAt::Met),
            rung("b", by, UnlockAt::Met),
        ]);
        c.version().to_string()
    };
    assert_eq!(version(None), version(Some("a")));
}

#[test]
fn the_validator_rejects_a_broken_ladder() {
    let errors = |scenarios: Vec<Scenario>| -> String {
        let mut c = content();
        c.set_scenarios(scenarios);
        validate(&c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| format!("{}: {}\n", i.location, i.message))
            .collect()
    };
    let a = rung("a", None, UnlockAt::Met);
    let b = rung("b", Some("a"), UnlockAt::Gold);
    let c = rung("c", Some("b"), UnlockAt::Met);
    assert_eq!(errors(vec![a.clone(), b.clone(), c.clone()]), "");
    assert!(errors(vec![b.clone()]).contains("unknown scenario 'a'"));
    assert!(errors(vec![rung("a", None, UnlockAt::Gold)]).contains("needs unlocked_by"));

    let mut no_gold = a.clone();
    no_gold.goal.as_mut().unwrap().gold = None;
    assert!(errors(vec![no_gold, b.clone()]).contains("no [goal.gold]"));
    let mut no_goal = a;
    no_goal.goal = None;
    assert!(errors(vec![no_goal, b.clone()]).contains("no goal to beat"));

    let looped = errors(vec![rung("a", Some("c"), UnlockAt::Met), b, c]);
    for id in ["a", "b", "c"] {
        assert!(looped.contains(&format!("scenario '{id}': unlocked_by")));
    }
    assert!(errors(vec![rung("a", Some("a"), UnlockAt::Met)]).contains("a cycle"));
}

#[test]
fn a_scenario_opens_with_its_own_dilemma() {
    let base = content();
    for sc in base.scenarios.iter().filter(|s| s.opens_with.is_some()) {
        let c = Arc::new(base.with_scenario(&sc.id).unwrap());
        for seed in 0..20 {
            let g = Game::new(Arc::clone(&c), seed);
            assert_eq!(g.state.current, sc.opens_with, "{} seed {seed}", sc.id);
        }
    }
}

/// A scenario whose term, clock and goal are one year.
fn snap(goal: Goal) -> Scenario {
    Scenario {
        id: "snap".into(),
        name: "Snap".into(),
        description: "A vote in a year.".into(),
        quarters: Some(4),
        term: Some(4),
        goal: Some(goal),
        ..Scenario::default()
    }
}

#[test]
fn a_short_term_brings_the_election_forward_and_counts_seats() {
    let seats = |n| GoalTarget {
        summary: "Win seats.".into(),
        seats: Some(n),
        ..GoalTarget::default()
    };
    let mut c = content();
    c.set_scenarios(vec![snap(goal(seats(1), Some(seats(151))))]);
    let c = Arc::new(c.with_scenario("snap").unwrap());
    let mut met = 0;
    for seed in 0..20 {
        let mut g = Game::new(Arc::clone(&c), seed);
        assert!(g.goal_checks().iter().all(|c| !c.met), "no vote held yet");
        play(&mut g, 100);
        assert_eq!(g.state.turn, 4);
        assert_eq!(g.state.elections.len(), 1);
        if g.state.elections[0].won {
            assert_eq!(g.scenario_result(), Some(ScenarioResult::Met));
            met += 1;
        } else {
            assert_eq!(g.scenario_result(), Some(ScenarioResult::Failed));
        }
    }
    assert!(met > 0);
}

#[test]
fn the_validator_rejects_bad_terms_openings_and_seats() {
    let errors = |sc: Scenario| -> String {
        let mut c = content();
        c.set_scenarios(vec![sc]);
        validate(&c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error && i.location == "scenario 'snap'")
            .map(|i| i.message + "\n")
            .collect()
    };
    let seats = |n| {
        let t = GoalTarget {
            summary: "Win seats.".into(),
            seats: Some(n),
            ..GoalTarget::default()
        };
        snap(goal(t, None))
    };
    let opens = |id: &str| Scenario {
        opens_with: Some(id.into()),
        ..seats(60)
    };
    assert_eq!(errors(opens("general_strike")), "");
    assert!(errors(opens("nothing")).contains("unknown dilemma"));
    assert!(errors(opens("port_strike")).contains("must be followup_only"));
    assert!(errors(seats(0)).contains("seats = 0"));
    assert!(errors(seats(152)).contains("seats = 152"));
    let zero = Scenario {
        term: Some(0),
        ..seats(60)
    };
    assert!(errors(zero).contains("term must be > 0"));
    let no_vote = Scenario {
        term: None,
        ..seats(60)
    };
    assert!(errors(no_vote).contains("needs an election"));
    let too_long = Scenario {
        quarters: Some(25),
        ..seats(60)
    };
    assert!(errors(too_long).contains("quarters = 25"));
}
