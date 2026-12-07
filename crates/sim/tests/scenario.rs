//! Starting scenarios (content/scenarios): they change where a game starts,
//! never the rules, and saves and replays remember which one was played.

use sim::validate::{Severity, validate};
use sim::{Content, Difficulty, Game, SaveGame, Scenario};
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn play(game: &mut Game, choices: usize) {
    for _ in 0..choices {
        if game.is_over() {
            break;
        }
        if game.forming_government().is_some() {
            game.form_government(game.default_government())
                .expect("valid government");
            continue;
        }
        let opts = game.available_options();
        let pick = opts[(game.state.turn as usize * 5 + 1) % opts.len()].0;
        game.choose(pick).expect("valid choice");
    }
}

fn state_json(game: &Game) -> String {
    serde_json::to_string(&game.state).unwrap()
}

#[test]
fn the_shipped_scenarios_load_and_validate() {
    let c = content();
    let ids: Vec<&str> = c.scenarios.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids[0], "fresh_mandate", "the default comes first");
    assert!(ids.contains(&"steady_start"), "an easier start exists");
    assert_eq!(c.scenarios[0].difficulty, Difficulty::Normal);
    let easy = c.scenario_def("steady_start").unwrap();
    assert_eq!(easy.difficulty, Difficulty::Easy);
    for id in ids {
        let applied = c.with_scenario(id).expect("scenario applies");
        let errors: Vec<_> = validate(&applied)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{id}: {errors:?}");
    }
}

#[test]
fn the_default_scenario_plays_exactly_like_plain_content() {
    let c = content();
    let plain = Arc::new(c.clone());
    let fresh = Arc::new(c.with_scenario("fresh_mandate").unwrap());
    let (mut a, mut b) = (Game::new(plain, 11), Game::new(fresh, 11));
    play(&mut a, 40);
    play(&mut b, 40);
    assert_eq!(a.state.log.len(), b.state.log.len());
    assert_eq!(a.state.values, b.state.values);
    assert_eq!(a.state.history.len(), b.state.history.len());
    assert_eq!(b.state.scenario.as_deref(), Some("fresh_mandate"));
}

#[test]
fn a_scenario_sets_start_values_confidence_flags_and_intro() {
    let mut c = content();
    c.set_scenarios(vec![Scenario {
        id: "test".into(),
        name: "Test".into(),
        description: "A test start.".into(),
        intro: "It begins.".into(),
        start: [("treasury".to_string(), 12)].into(),
        per_turn: [("treasury".to_string(), 0)].into(),
        fail_below: [("stability".to_string(), 1)].into(),
        confidence: [("finance".to_string(), 33)].into(),
        flags: vec!["disloyal_finance".into()],
        ..Scenario::default()
    }]);
    let applied = c.with_scenario("test").unwrap();
    assert_ne!(
        applied.version(),
        c.version(),
        "a scenario is other content"
    );
    assert_eq!(applied.meter("treasury").unwrap().per_turn, 0);
    assert_eq!(applied.meter("stability").unwrap().fail_below, Some(1));
    let game = Game::new(Arc::new(applied), 3);
    assert_eq!(game.value("treasury"), 12);
    assert_eq!(game.confidence("finance"), 33);
    assert!(game.state.flags.contains("disloyal_finance"));
    assert_eq!(game.state.log[0].text, "It begins.");
    assert!(c.with_scenario("nope").is_none());
}

#[test]
fn saves_and_replays_reapply_their_scenario() {
    let c = content();
    let base = Arc::new(c.clone());
    let mut game = Game::new(Arc::new(c.with_scenario("after_the_crash").unwrap()), 5);
    play(&mut game, 6);

    let save = SaveGame::from_json(&game.to_save().to_json()).unwrap();
    let mut resumed = Game::from_save(Arc::clone(&base), save).expect("save loads");
    assert_eq!(resumed.content.scenario.as_deref(), Some("after_the_crash"));

    let replay = game.to_replay().unwrap();
    let replayed = replay.run(Arc::clone(&base)).expect("replay runs");
    assert_eq!(state_json(&replayed), state_json(&game));

    play(&mut game, 6);
    play(&mut resumed, 6);
    assert_eq!(state_json(&resumed), state_json(&game));
}

#[test]
fn the_validator_rejects_bad_scenarios() {
    let mut c = content();
    c.set_scenarios(vec![Scenario {
        id: "bad".into(),
        name: "Bad".into(),
        description: "Broken on purpose.".into(),
        start: [("treasury".to_string(), 500), ("stability".to_string(), 2)].into(),
        confidence: [("nobody".to_string(), 50)].into(),
        flags: vec!["no_dilemma_reads_this".into()],
        ..Scenario::default()
    }]);
    let errors: Vec<String> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location == "scenario 'bad'")
        .map(|i| i.message)
        .collect();
    assert!(
        errors.iter().any(|e| e.contains("start.treasury")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("stability starts at 2")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("unknown minister")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("never read")),
        "{errors:?}"
    );
}

#[test]
fn a_hard_or_easy_scenario_must_change_something() {
    let mut c = content();
    c.set_scenarios(vec![Scenario {
        id: "fake_hard".into(),
        name: "Fake hard".into(),
        description: "Says hard, changes nothing.".into(),
        difficulty: Difficulty::Hard,
        ..Scenario::default()
    }]);
    let errors: Vec<String> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location == "scenario 'fake_hard'")
        .map(|i| i.message)
        .collect();
    assert!(
        errors.iter().any(|e| e.contains("overrides nothing")),
        "{errors:?}"
    );
}

#[test]
fn an_unknown_difficulty_is_rejected_at_load() {
    let bad = "id = \"x\"\nname = \"X\"\ndescription = \"x\"\ndifficulty = \"brutal\"\n";
    assert!(toml::from_str::<Scenario>(bad).is_err());
}
