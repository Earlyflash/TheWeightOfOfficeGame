//! Great projects (#577): choosing one, a year of work at a time, and every
//! way it can go wrong.

use sim::balance::{self, Policy};
use sim::content::Effects;
use sim::legacy::legacy;
use sim::validate::{Severity, validate};
use sim::{
    Content, Ending, Game, ProjectError, ProjectMove, ProjectOutcome, Replay, SaveGame, TurnReport,
};
use std::sync::Arc;

/// Three turns a year, and two terms of three years.
const WORLD: &str = r#"
projects_enabled = true

[game]
title = "Test"
country = "Testland"
turns_per_term = 9
terms = 2
months_per_turn = 4
month_gap = [4, 4]

[capital]
max = 10
start = 5
election_why = "Won."
cabinet_text = "Favours."
faction_text = "Favours for {faction}."

[[stats]]
id = "treasury"
name = "Treasury"
start = 60
fail_below = 0
fail_text = "Broke."

[[factions]]
id = "town"
name = "Town"
start = 80
weight = 1.0

[[factions]]
id = "hills"
name = "Hills"
start = 80
weight = 0.1

[[advisors]]
id = "money"
name = "Coyne"
role = "Minister of Money"
confidence = 90

[[advisors]]
id = "works"
name = "Holm"
role = "Minister of Works"
confidence = 90

[[projects]]
id = "canal"
name = "The Long Canal"
description = "Water from one coast to the other."
cost = { treasury = -5 }
why = { treasury = "Diggers want paying." }
protect_cost = 3
advice = [
  { advisor = "works", stance = "for", text = "Dig." },
  { advisor = "money", stance = "against", text = "Don't." },
]
paused = { text = "The diggers go home.", effects = { town = -2 }, why = { town = "Jobs stop." } }
starved = { text = "Half a lock stands in the rain.", effects = { town = -4 }, why = { town = "Wages go unpaid." } }
cancelled = { text = "The canal is filled in.", effects = { town = -6 }, why = { town = "All that for a ditch." } }
[[projects.stage]]
name = "Survey"
text = "The route is pegged out."
[[projects.stage]]
name = "Digging"
text = "The first ten miles are dug."
effects = { town = 1 }
why = { town = "There is work." }
[[projects.stage]]
name = "Locks"
text = "The locks hold water."
effects = { hills = -1 }
why = { hills = "It runs across their land." }
[[projects.stage]]
name = "Opening"
text = "The first barge goes through."
effects = { town = 5, treasury = 7 }
why = { town = "They built this.", treasury = "Tolls come in." }
[projects.unfinished]
biographer = "{finisher} cut the ribbon on the canal the {leader} began."
opposition = "It took {finisher} to finish the ditch."
textbook = "The canal was completed by {finisher}."
"#;

/// Option 1 takes the project's money.
const DAILY: &str = r#"
[[dilemma]]
id = "daily"
title = "Daily business"
text = "The usual."
once = false
cooldown = 0
[[dilemma.options]]
label = "Carry on"
effects = { treasury = -1 }
why = { treasury = "It costs." }
advice = [{ advisor = "money", stance = "against", text = "No." }]
[[dilemma.options]]
label = "Use the canal money"
effects = { treasury = 10 }
why = { treasury = "It was just sitting there." }
raids_project = true
advice = [{ advisor = "works", stance = "against", text = "No." }]
"#;

const HISTORY: &str = r#"
[biographer]
title = "A"
byline = "by"
[opposition]
title = "B"
byline = "by"
[textbook]
title = "C"
byline = "by"
[[fragment]]
id = "open"
part = "opening"
biographer = "o1"
opposition = "o2"
textbook = "o3"
[[fragment]]
id = "end"
part = "verdict"
biographer = "v1"
opposition = "v2"
textbook = "v3"
"#;

fn content_of(world: &str, daily: &str) -> Content {
    let mut c = Content::from_strs(world, &[daily]).unwrap();
    c.history = toml::from_str(HISTORY).unwrap();
    c
}

fn game() -> Game {
    Game::new(Arc::new(content_of(WORLD, DAILY)), 1)
}

fn start() -> ProjectMove {
    ProjectMove::Start {
        project: "canal".into(),
    }
}

fn begun() -> Game {
    let mut g = game();
    g.move_project(start()).unwrap();
    g
}

/// Play to the turn of the next calendar year, taking option 0.
fn year(g: &mut Game) -> TurnReport {
    let now = g.month() / 12;
    loop {
        let r = g.choose(0).unwrap();
        if g.month() / 12 > now || g.is_over() {
            return r;
        }
    }
}

fn built(g: &Game) -> usize {
    g.state.project.as_ref().unwrap().built
}

fn news(r: &TurnReport) -> Option<(String, Effects)> {
    let mut news = r.events.iter();
    news.find(|e| e.text.starts_with("The Long Canal: "))
        .map(|e| (e.text.clone(), e.changes.clone()))
}

fn has(g: &Game, flag: &str) -> bool {
    g.state.flags.contains(flag)
}

#[test]
fn fed_every_year_it_finishes_in_the_second_term() {
    let mut g = begun();
    assert!(has(&g, "project_canal"));
    assert_eq!(g.value("treasury"), 60, "starting it is free");
    let r = year(&mut g);
    let bill = Effects::from([("treasury".into(), -5)]);
    let told = "The Long Canal: The route is pegged out.".to_string();
    assert_eq!(news(&r), Some((told, bill)));
    assert_eq!(g.value("treasury"), 60 - 3 - 5);
    assert_eq!(g.value("project_stage"), 1);
    year(&mut g);
    assert_eq!(g.value("town"), 81);
    year(&mut g);
    assert_eq!((built(&g), g.state.elections.len()), (3, 1));
    assert!(g.project().is_some(), "not done when the first term is");
    let r = year(&mut g);
    // The last bill and what the canal brings in are one change.
    let changes = Effects::from([("treasury".into(), 2), ("town".into(), 5)]);
    assert_eq!(news(&r).unwrap().1, changes);
    let run = g.state.project.clone().unwrap();
    assert_eq!(run.outcome, Some(ProjectOutcome::Finished));
    assert!(has(&g, "project_canal_finished") && !has(&g, "project_canal"));
    assert_eq!(g.value("project_stage"), 4);
    assert!(g.project().is_none());
    // No more bills, and nothing left to finish or cancel.
    assert_eq!(news(&year(&mut g)), None);
    assert_eq!(
        g.can_move_project(&ProjectMove::Cancel),
        Err(ProjectError::NoProject)
    );
    year(&mut g);
    assert!(matches!(g.state.ending, Some(Ending::Retired { .. })));
    assert_eq!(g.project_finisher(), None);
}

#[test]
fn one_is_chosen_in_the_first_year_or_never() {
    let mut g = begun();
    assert_eq!(
        g.move_project(start()).unwrap_err(),
        ProjectError::AlreadyChosen
    );
    g.move_project(ProjectMove::Cancel).unwrap();
    assert_eq!(
        g.move_project(start()).unwrap_err(),
        ProjectError::AlreadyChosen
    );

    let mut g = game();
    let other = ProjectMove::Start {
        project: "tower".into(),
    };
    assert_eq!(
        g.move_project(other).unwrap_err(),
        ProjectError::UnknownProject
    );
    assert_eq!(
        g.move_project(ProjectMove::Pause).unwrap_err(),
        ProjectError::NoProject
    );
    assert_eq!(news(&year(&mut g)), None);
    assert_eq!(g.move_project(start()).unwrap_err(), ProjectError::TooLate);
    assert_eq!(g.value("project_stage"), 0);

    // Nor in a game too short to finish it.
    let short = WORLD.replace("turns_per_term = 9", "turns_per_term = 4");
    let mut g = Game::new(Arc::new(content_of(&short, DAILY)), 1);
    assert_eq!(g.move_project(start()).unwrap_err(), ProjectError::TooLate);
}

#[test]
fn a_paused_year_costs_no_money_and_builds_nothing() {
    let mut g = begun();
    assert_eq!(
        g.move_project(ProjectMove::Pause).unwrap_err(),
        ProjectError::ChangedThisYear
    );
    year(&mut g);
    assert_eq!(
        g.move_project(ProjectMove::Resume).unwrap_err(),
        ProjectError::NoChange
    );
    let entry = g.move_project(ProjectMove::Pause).unwrap();
    assert_eq!(entry.text, "Budget: The Long Canal, paused.");
    assert_eq!(
        g.move_project(ProjectMove::Resume).unwrap_err(),
        ProjectError::ChangedThisYear
    );
    assert!(!g.can_raid_project(), "there is no money to take");
    assert_eq!(g.available_options().len(), 1);
    let r = year(&mut g);
    let changes = Effects::from([("town".into(), -2)]);
    let told = "The Long Canal: The diggers go home.".to_string();
    assert_eq!(news(&r), Some((told, changes)));
    assert_eq!(built(&g), 1);
    // It stays paused until resumed, then goes on where it stopped.
    year(&mut g);
    assert_eq!(built(&g), 1);
    g.move_project(ProjectMove::Resume).unwrap();
    year(&mut g);
    assert_eq!(built(&g), 2);
}

#[test]
fn a_raided_year_starves_it() {
    let mut g = begun();
    assert_eq!(g.available_options().len(), 2);
    g.choose(1).unwrap();
    assert_eq!(g.value("treasury"), 70);
    assert_eq!(g.available_options().len(), 1, "it is gone already");
    let r = year(&mut g);
    let changes = Effects::from([("town".into(), -4)]);
    let told = "The Long Canal: Half a lock stands in the rain.".to_string();
    assert_eq!(news(&r), Some((told, changes)), "and no bill comes");
    assert_eq!(built(&g), 0);
    // Next year has its own money.
    assert_eq!(g.available_options().len(), 2);
    year(&mut g);
    assert_eq!(built(&g), 1);
}

#[test]
fn a_bill_that_would_end_the_game_starves_it_instead() {
    let mut g = begun();
    // Two turns' costs leave 5, exactly the bill.
    g.state.values.insert("treasury".into(), 8);
    let r = year(&mut g);
    assert!(news(&r).unwrap().0.ends_with("in the rain."));
    assert!(!g.is_over());
    assert_eq!((built(&g), g.value("treasury")), (0, 5));

    // Favours carry the year without the money.
    let mut g = begun();
    g.state.values.insert("treasury".into(), 8);
    g.move_project(ProjectMove::Protect).unwrap();
    let r = year(&mut g);
    assert_eq!(news(&r).unwrap().1, Effects::new());
    assert_eq!((built(&g), g.value("treasury")), (1, 5));
}

#[test]
fn political_capital_protects_one_year() {
    let mut g = begun();
    g.choose(1).unwrap();
    g.move_project(ProjectMove::Protect).unwrap();
    assert_eq!(g.capital(), 2);
    assert_eq!(
        g.move_project(ProjectMove::Protect).unwrap_err(),
        ProjectError::NoChange
    );
    let r = year(&mut g);
    assert!(news(&r).unwrap().0.ends_with("pegged out."));
    assert_eq!(built(&g), 1);
    // It covered that year only, and there isn't enough for another.
    assert_eq!(
        g.move_project(ProjectMove::Protect).unwrap_err(),
        ProjectError::CannotProtect
    );
    g.choose(1).unwrap();
    year(&mut g);
    assert_eq!(built(&g), 1);
}

#[test]
fn cancelling_costs_at_once_and_is_for_good() {
    let mut g = begun();
    year(&mut g);
    let town = g.value("town");
    let entry = g.move_project(ProjectMove::Cancel).unwrap();
    assert_eq!(entry.text, "The canal is filled in.");
    assert_eq!(g.value("town"), town - 6);
    assert!(has(&g, "project_canal_cancelled") && !has(&g, "project_canal"));
    assert_eq!(g.value("project_stage"), 0);
    assert_eq!(news(&year(&mut g)), None);
}

#[test]
fn dilemmas_can_read_its_stage() {
    let gated = DAILY.to_string()
        + r#"
[[dilemma.options]]
label = "Show off the canal"
requires = { min = { project_stage = 1 }, flags = ["project_canal"] }
effects = { town = -1 }
why = { town = "They have seen it." }
advice = [{ advisor = "money", stance = "against", text = "No." }]
"#;
    let c = Arc::new(content_of(WORLD, &gated));
    assert_eq!(errors(&c), Vec::<String>::new());
    let mut g = Game::new(c, 1);
    g.move_project(start()).unwrap();
    assert_eq!(g.available_options().len(), 2);
    year(&mut g);
    assert_eq!(g.available_options().len(), 3);
}

#[test]
fn the_history_books_say_who_finished_it() {
    let world = WORLD.to_string()
        + r#"
[election]
party = "Us"
[[election.parties]]
id = "few"
name = "The Few"
appeal = { town = 1.0 }
[[election.parties]]
id = "many"
name = "The Many"
appeal = { town = 3.0 }
"#;
    let c = Arc::new(content_of(&world, DAILY));
    let textbook = |g: &Game| legacy(g)[2].paragraphs.clone();

    let mut g = Game::new(Arc::clone(&c), 1);
    g.move_project(start()).unwrap();
    year(&mut g);
    assert_eq!(g.project_finisher(), None, "you may finish it yourself");
    g.state.values.insert("town".into(), 5);
    while !g.is_over() {
        g.choose(0).unwrap();
    }
    assert!(matches!(g.state.ending, Some(Ending::LostElection { .. })));
    let told = "The canal was completed by The Many.";
    assert_eq!(textbook(&g), ["o3", told, "v3"]);

    // Your own party carries on after two terms.
    let mut g = Game::new(Arc::clone(&c), 1);
    g.move_project(start()).unwrap();
    year(&mut g);
    g.move_project(ProjectMove::Pause).unwrap();
    while !g.is_over() {
        g.choose(0).unwrap();
    }
    assert!(matches!(g.state.ending, Some(Ending::Retired { .. })));
    assert_eq!(textbook(&g)[1], "The canal was completed by Us.");

    // With nothing built there is nothing to finish.
    let mut g = Game::new(c, 1);
    g.move_project(start()).unwrap();
    g.state.values.insert("treasury".into(), 1);
    g.choose(0).unwrap();
    assert!(matches!(g.state.ending, Some(Ending::Collapse { .. })));
    assert_eq!(textbook(&g), ["o3", "v3"]);
}

#[test]
fn saves_and_replays_keep_it() {
    let mut g = begun();
    g.choose(1).unwrap();
    g.move_project(ProjectMove::Protect).unwrap();
    year(&mut g);
    g.move_project(ProjectMove::Pause).unwrap();
    let text = g.to_save().to_json();
    let c = Arc::clone(&g.content);
    let mut back = Game::from_save(c, SaveGame::from_json(&text).unwrap()).unwrap();
    assert_eq!(back.state.project, g.state.project);
    for g in [&mut g, &mut back] {
        year(g);
        g.move_project(ProjectMove::Resume).unwrap();
        g.move_project(ProjectMove::Cancel).unwrap();
        year(g);
    }
    let replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
    let again = replay.run(Arc::clone(&g.content)).unwrap();
    let state = |g: &Game| serde_json::to_string(&g.state).unwrap();
    assert_eq!(state(&back), state(&g));
    assert_eq!(state(&again), state(&g));
}

#[test]
fn the_bots_run_one_and_the_report_says_how_it_went() {
    let paying = WORLD.replace("town = 5, treasury = 7", "town = 15, treasury = 7");
    let c = Arc::new(content_of(&paying, DAILY));
    let careful = balance::run(Arc::clone(&c), Policy::Greedy, 40, 1);
    assert!(careful.projects["canal"]["finished"] > 0);
    let random = balance::run(c, Policy::Random, 200, 1);
    let went = &random.projects["canal"];
    assert!(went["cancelled"] > 0 && went["unfinished"] > 0, "{went:?}");
}

#[test]
fn without_projects_nothing_changes() {
    let bare = WORLD.split("[[projects]]").next().unwrap();
    let bare = &bare.replace("projects_enabled = true\n", "");
    let daily = DAILY.replace("raids_project = true\n", "");
    let c = content_of(bare, &daily);
    let json = serde_json::to_string(&c.world).unwrap();
    assert!(!json.contains("project"), "the content version would move");
    let mut g = Game::new(Arc::new(c), 1);
    assert_eq!(
        g.move_project(start()).unwrap_err(),
        ProjectError::UnknownProject
    );
    assert!(!serde_json::to_string(&g.state).unwrap().contains("project"));
}

/// What the validator says of this content, less what a test world lacks.
fn errors(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .filter(|m| !m.starts_with("history: no unconditional"))
        .collect()
}

#[test]
fn the_validator_checks_projects() {
    assert_eq!(errors(&content_of(WORLD, DAILY)), Vec::<String>::new());
    let last = "[[projects.stage]]\nname = \"Opening\"";
    let extra = format!("[[projects.stage]]\nname = \"More\"\ntext = \"t\"\n{last}");
    let twice = format!("{extra}\n").replace("More", "Even more") + "text = \"t\"\n" + &extra;
    let cases = [
        (
            "cost = { treasury = -5 }",
            "cost = { treasury = 5 }",
            "only take",
        ),
        (
            "cost = { treasury = -5 }",
            "cost = { gold = -5 }",
            "unknown meter 'gold'",
        ),
        (
            "why = { treasury = \"Diggers want paying.\" }",
            "why = {}",
            "has no why",
        ),
        (
            "name = \"Digging\"",
            "name = \"Survey\"",
            "a name of its own",
        ),
        (last, twice.as_str(), "leave a year to spare"),
        (
            "protect_cost = 3",
            "protect_cost = 30",
            "never hold more capital",
        ),
        (
            "effects = { town = -2 }",
            "effects = { town = 2 }",
            "paused must cost",
        ),
        (
            "effects = { town = 5, treasury = 7 }",
            "effects = { town = -5 }",
            "must give something",
        ),
        ("completed by {finisher}", "completed", "who finished it"),
        (
            "completed by {finisher}",
            "completed by {finisher} {x}",
            "unknown placeholder",
        ),
        ("id = \"canal\"", "id = \"money\"", "duplicate id"),
    ];
    for (from, to, says) in cases {
        assert!(WORLD.contains(from), "{from}");
        let found = errors(&content_of(&WORLD.replace(from, to), DAILY));
        assert!(found.iter().any(|m| m.contains(says)), "{says}: {found:?}");
    }
    let cases = [
        (
            "effects = { treasury = 10 }",
            "effects = { treasury = -10 }",
            "for nothing",
        ),
        (
            "label = \"Carry on\"",
            "label = \"Carry on\"\nraids_project = true",
            "every option raids",
        ),
        (
            "label = \"Carry on\"",
            "label = \"Carry on\"\nset_flags = [\"project_canal\"]",
            "only the project",
        ),
    ];
    for (from, to, says) in cases {
        let found = errors(&content_of(WORLD, &DAILY.replace(from, to)));
        assert!(found.iter().any(|m| m.contains(says)), "{says}: {found:?}");
    }
    let bare = WORLD.split("[[projects]]").next().unwrap();
    let found = errors(&content_of(bare, DAILY));
    assert!(
        found
            .iter()
            .any(|m| m.contains("there are no [[projects]]"))
    );
}

#[test]
fn they_are_laid_before_you_once_and_can_be_declined() {
    let mut g = game();
    while !g.project_due() {
        assert!(g.state.turn < 2, "never asked");
        g.choose(0).unwrap();
    }
    assert_eq!(g.month() / 12, 0, "still the first year");
    let mut chosen = Game::new(Arc::clone(&g.content), 1);
    chosen.move_project(start()).unwrap();
    chosen.choose(0).unwrap();
    chosen.choose(0).unwrap();
    assert!(!chosen.project_due(), "one is under way");

    g.move_project(ProjectMove::Decline).unwrap();
    assert!(!g.project_due());
    assert_eq!(
        g.can_move_project(&ProjectMove::Decline),
        Err(ProjectError::NoChange)
    );
    // The answer survives a save and a replay.
    let text = g.to_save().to_json();
    let c = Arc::clone(&g.content);
    let back = Game::from_save(c, SaveGame::from_json(&text).unwrap()).unwrap();
    assert!(!back.project_due());
    let again = g.to_replay().unwrap().run(Arc::clone(&g.content)).unwrap();
    assert!(again.state.project_declined);
}

#[test]
fn switched_off_none_is_on_offer() {
    let c = Arc::new(content_of(WORLD, DAILY).with_projects(false));
    assert!(c.projects().is_empty());
    let mut g = Game::new(c, 1);
    assert_eq!(
        g.move_project(start()).unwrap_err(),
        ProjectError::UnknownProject
    );
    g.choose(0).unwrap();
    g.choose(0).unwrap();
    assert!(!g.project_due());
}

#[test]
fn each_needs_somebody_against_it() {
    let against = "{ advisor = \"money\", stance = \"against\", text = \"Don't.\" },";
    for (from, to, says) in [
        (against, "", "needs a minister against it"),
        ("{ hills = -1 }", "{ hills = 1 }", "no voters lose by it"),
        (
            "advisor = \"works\", stance",
            "advisor = \"nobody\", stance",
            "unknown minister",
        ),
    ] {
        assert!(WORLD.contains(from), "{from}");
        let found = errors(&content_of(&WORLD.replace(from, to), DAILY));
        assert!(found.iter().any(|m| m.contains(says)), "{says}: {found:?}");
    }
}

/// #578: the game's own projects. The careful bot has no favourite, and each
/// of them can be finished and can fail.
#[test]
fn the_games_projects_are_all_worth_a_look() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    let c = Arc::new(Content::load_dir(dir).unwrap().with_projects(true));
    assert_eq!(c.projects().len(), 6);
    let careful = balance::run(Arc::clone(&c), Policy::Greedy, 200, 1);
    let random = balance::run(Arc::clone(&c), Policy::Random, 500, 1);
    for p in c.projects() {
        let went = |r: &balance::BalanceReport, how: &str| {
            r.projects
                .get(&p.id)
                .and_then(|w| w.get(how))
                .copied()
                .unwrap_or(0)
        };
        let all = ["finished", "unfinished", "cancelled"];
        let chosen: u64 = all.iter().map(|how| went(&careful, how)).sum();
        assert!(chosen <= 100, "'{}' chosen in {chosen} of 200", p.id);
        for how in all {
            let n = went(&careful, how) + went(&random, how);
            assert!(n > 0, "'{}' never ended {how}", p.id);
        }
    }
}
