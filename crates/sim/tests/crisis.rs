//! Long crises (#569): extra turns between the ordinary ones, a severity
//! that moves, and an end one way or another.

use sim::balance::{self, Policy};
use sim::crisis::{MAX_STAGES, MIN_STAGES};
use sim::validate::{Severity, validate};
use sim::{Content, CrisisOutcome, Game, GameError, Heading, SaveGame, TurnReport};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 8
terms = 2

[defer]
in_turns = 2
cost = { people = -1 }
why = { people = "Dithering." }
text = "Later."
returning_text = "Again."

[deputy]
title = "While you were away"
[deputy.memos]
loyal = "I settled {title}: {choice}."

[[stats]]
id = "treasury"
name = "Treasury"
start = 80

[[factions]]
id = "people"
name = "People"
start = 80
weight = 1.0

[[advisors]]
id = "money"
name = "Coyne"
role = "Minister of Money"
confidence = 90

[[advisors]]
id = "home"
name = "Holm"
role = "Minister of Home"
confidence = 80
"#;

/// An ordinary paper that is always there. Its option 1 sends you abroad.
const DAILY: &str = r#"
[[dilemma]]
id = "daily"
title = "Daily business"
text = "The usual."
once = false
cooldown = 1
[[dilemma.options]]
label = "Sign it"
effects = { people = -1 }
why = { people = "Grumbles." }
[[dilemma.options.delayed]]
in_turns = 1
chance = 1.0
effects = { people = 1 }
text = "It blows over."
[[dilemma.options.advice]]
advisor = "home"
stance = "against"
text = "No."
[[dilemma.options]]
label = "Go abroad"
away = true
effects = { people = -1 }
why = { people = "Grumbles." }
[[dilemma.options.advice]]
advisor = "money"
stance = "against"
text = "No."
"#;

const CRISIS: &str = r#"
[[crisis]]
id = "bank"
title = "The bank"
advisor = "money"
chance = 1.0
severity = 50
intro = "The bank is short of money."
won = { text = "The bank is saved.", effects = { people = 5 }, set_flags = ["bank_won"] }
lost = { text = "The bank fails.", effects = { people = -9 }, set_flags = ["bank_lost"] }
backed_out = { text = "You wash your hands of the bank.", set_flags = ["bank_left"] }
"#;

/// The paper of stage `n`: hold, spend, get worse, or back out.
fn stage(n: usize) -> String {
    format!(
        r#"
[[crisis.stage]]
name = "Stage {n}"
dilemma = "bank_{n}"

[[dilemma]]
id = "bank_{n}"
title = "The bank, {n}"
text = "It is still short."
followup_only = true
deferrable = false
[[dilemma.callbacks]]
requires = {{ min = {{ crisis_spent = 6 }} }}
text = "You have sunk a lot into this."
[[dilemma.callbacks]]
requires = {{ min = {{ crisis_severity = 80 }} }}
text = "It has never looked worse."
{OPTIONS}"#
    )
}

const OPTIONS: &str = r#"
[[dilemma.options]]
label = "Hold"
effects = { people = -1 }
why = { people = "Worry." }
[[dilemma.options.advice]]
advisor = "money"
stance = "against"
text = "Act."
[[dilemma.options]]
label = "Spend"
effects = { treasury = -3 }
why = { treasury = "The bill." }
crisis = { severity = -15 }
[[dilemma.options.advice]]
advisor = "money"
stance = "against"
text = "Costly."
[[dilemma.options]]
label = "Talk it down"
effects = { people = -1 }
why = { people = "Panic." }
crisis = { severity = 20 }
[[dilemma.options.advice]]
advisor = "money"
stance = "against"
text = "Hush."
[[dilemma.options]]
label = "Walk away"
effects = { people = -6 }
why = { people = "You look weak." }
crisis = { back_out = true }
[[dilemma.options.advice]]
advisor = "home"
stance = "against"
text = "Weak."
"#;

const HOLD: usize = 0;
const SPEND: usize = 1;
const WORSE: usize = 2;
const LEAVE: usize = 3;

fn source(stages: usize) -> String {
    let papers: String = (1..=stages).map(stage).collect();
    // Tables of the crisis itself come first, so tests can edit them.
    format!("{CRISIS}{papers}")
}

fn content(src: &str) -> Arc<Content> {
    let c = Content::from_strs(WORLD, &[DAILY, src]).expect("parses");
    Arc::new(c)
}

fn errors(src: &str) -> String {
    let c = content(src);
    let v = validate(&c);
    v.iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}\n", i.location, i.message))
        .collect()
}

/// Play one turn's ordinary paper, up to and including the turn after which
/// the crisis comes up.
fn until_crisis(g: &mut Game) -> TurnReport {
    loop {
        assert!(!g.is_over(), "no crisis came");
        let r = g.choose(0).expect("choose");
        if g.crisis_turn() {
            return r;
        }
    }
}

/// Take `option` on every crisis paper until the crisis is over. Returns
/// how many there were and the last report.
fn see_through(g: &mut Game, option: usize) -> (usize, TurnReport) {
    let mut papers = 0;
    loop {
        until_crisis(g);
        papers += 1;
        let r = g.choose(option).expect("choose");
        if g.crisis().is_none() {
            return (papers, r);
        }
    }
}

fn outcome(g: &Game) -> Option<CrisisOutcome> {
    g.state.crises.last().and_then(|r| r.outcome)
}

fn told(r: &TurnReport, text: &str) -> bool {
    r.events.iter().any(|e| e.text == text)
}

#[test]
fn the_fixture_is_valid() {
    for n in MIN_STAGES..=MAX_STAGES {
        assert_eq!(errors(&source(n)), "");
    }
    // Its papers and flags are accounted for: no unreachable paper.
    let issues = validate(&content(&source(5)));
    assert!(!issues.iter().any(|i| i.message.contains("unreachable")));
    assert!(issues.iter().any(|i| i.location == "flag 'bank_won'"));
}

#[test]
fn crisis_papers_are_extra_turns_and_elections_keep_their_dates() {
    let quiet = Content::from_strs(WORLD, &[DAILY]).expect("parses");
    let mut plain = Game::new(Arc::new(quiet), 4);
    let mut g = Game::new(content(&source(5)), 4);
    assert!(g.crisis().is_none(), "never on the first paper");
    g.choose(0).expect("choose");
    assert!(!g.crisis_turn(), "nor on the first turn");
    plain.choose(0).expect("choose");
    let mut extra = 0;
    while !plain.is_over() {
        // The same turns, in the same months, with the same elections.
        assert_eq!(g.state.turn, plain.state.turn);
        assert_eq!(g.month(), plain.month());
        assert_eq!(g.election_month(), plain.election_month());
        assert_eq!(g.state.elections.len(), plain.state.elections.len());
        plain.choose(0).expect("choose");
        g.choose(0).expect("choose");
        if g.crisis_turn() {
            let (turn, month) = (g.state.turn, g.month());
            let r = g.choose(HOLD).expect("choose");
            assert_eq!(g.state.turn, turn + 1, "only now does the clock move");
            assert_eq!(g.state.history.last().map(|o| o.turn), Some(turn));
            assert_eq!(g.month_at(turn), month);
            assert_eq!(r.election.is_some(), (turn + 1).is_multiple_of(8));
            extra += 1;
        }
    }
    assert!(g.is_over());
    assert_eq!(extra, 5);
    assert_eq!(g.state.history.len(), plain.state.history.len() + 5);
    assert_eq!(g.state.trend.len(), plain.state.trend.len());
}

#[test]
fn it_is_won_once_calm_but_not_before_the_fourth_paper() {
    let mut g = Game::new(content(&source(6)), 1);
    let first = until_crisis(&mut g);
    assert!(told(&first, "The bank is short of money."));
    // 50 - 15 a time: calm at the fourth, with two stages to spare.
    let mut papers = 0;
    while g.crisis().is_some() {
        papers += 1;
        let before = g.value("people");
        let r = g.choose(SPEND).expect("choose");
        if g.crisis().is_none() {
            assert!(told(&r, "The bank is saved."));
            assert_eq!(g.value("people"), before + 5 + 1, "and a grumble undone");
        } else {
            until_crisis(&mut g);
        }
    }
    assert_eq!(papers, 4);
    assert_eq!(outcome(&g), Some(CrisisOutcome::Won));
    assert!(g.state.flags.contains("bank_won"));
    assert_eq!(g.state.crises[0].spent("treasury"), 12);

    // Calm by the second paper, it still comes back until the fourth.
    let calm = source(6).replace("severity = -15", "severity = -50");
    let mut g = Game::new(content(&calm), 1);
    assert_eq!(see_through(&mut g, SPEND).0, 4);
    assert_eq!(outcome(&g), Some(CrisisOutcome::Won));
}

#[test]
fn it_is_lost_at_its_worst() {
    let mut g = Game::new(content(&source(6)), 1);
    let (papers, r) = see_through(&mut g, WORSE);
    assert_eq!(papers, 4);
    assert_eq!(outcome(&g), Some(CrisisOutcome::Lost));
    assert!(told(&r, "The bank fails."));
    assert!(g.state.flags.contains("bank_lost"));
}

#[test]
fn the_last_stage_settles_it_either_way() {
    let line = |at: i32| source(5).replacen("severity = 50", &format!("severity = {at}"), 1);
    for (at, how) in [(49, CrisisOutcome::Won), (50, CrisisOutcome::Lost)] {
        let mut g = Game::new(content(&line(at)), 1);
        assert_eq!(see_through(&mut g, HOLD).0, 5);
        assert_eq!(outcome(&g), Some(how));
    }
}

#[test]
fn trends_on_a_crisis_turn_include_the_ordinary_paper() {
    let mut g = Game::new(content(&source(5)), 1);
    until_crisis(&mut g);
    g.choose(SPEND).expect("choose");
    until_crisis(&mut g);
    let start = g.state.trend.last().expect("snapshot").values["people"];
    assert_eq!(g.value("people"), start - 1);
    assert_eq!(g.recent_values("people", 2), [start, start - 1]);
    let q = g.last_quarter("people").expect("change");
    assert_eq!((q.delta, q.unexplained), (-1, 0));
}

#[test]
fn you_can_back_out_at_once_for_the_price_on_the_option() {
    let mut g = Game::new(content(&source(5)), 1);
    until_crisis(&mut g);
    let price = g.option_effects(&g.current_dilemma().expect("paper").options[LEAVE]);
    assert_eq!(price["people"], -6);
    let r = g.choose(LEAVE).expect("choose");
    assert_eq!(r.changes["people"], -6);
    assert_eq!(outcome(&g), Some(CrisisOutcome::BackedOut));
    assert!(told(&r, "You wash your hands of the bank."));
    assert!(g.state.flags.contains("bank_left"));
    // It doesn't come back, this game.
    while !g.is_over() {
        assert!(!g.crisis_turn());
        g.choose(0).expect("choose");
    }
    assert_eq!(g.state.crises.len(), 1);
}

#[test]
fn time_moves_it_and_pushes_add_up() {
    let moving = source(6).replacen(
        "severity = 50",
        "severity = 50\ndrift = -4\npush = [\n\
         { requires = { max = { crisis_spent = 5 } }, severity = 10, why = \"Unpaid.\" },\n\
         { requires = { min = { treasury = 101 } }, severity = 50, why = \"Never.\" }]",
        1,
    );
    assert_eq!(errors(&moving), "");
    let mut g = Game::new(content(&moving), 1);
    let severity = |g: &Game| g.crisis().map(|(_, r)| r.severity);
    until_crisis(&mut g);
    assert_eq!(severity(&g), Some(50));
    g.choose(SPEND).expect("choose"); // 35, then +6 for the turn
    assert_eq!(severity(&g), Some(41));
    assert_eq!(g.state.crises[0].sittings[0].severity, 35);
    until_crisis(&mut g);
    g.choose(SPEND).expect("choose"); // 26, and enough spent to stop the push
    assert_eq!(severity(&g), Some(22));
}

#[test]
fn time_alone_can_end_it() {
    // One more turn passes between papers than decisions need.
    let src = source(6).replacen("severity = 50", "severity = 55\ndrift = 9\nevery = 2", 1);
    let mut g = Game::new(content(&src), 1);
    for _ in 0..4 {
        until_crisis(&mut g);
        g.choose(HOLD).expect("choose");
    }
    assert_eq!(outcome(&g), Some(CrisisOutcome::Lost));
}

#[test]
fn papers_bring_up_what_you_spent_and_how_bad_it_is() {
    let mut g = Game::new(content(&source(5)), 1);
    until_crisis(&mut g);
    assert_eq!(g.briefing().len(), 1);
    for _ in 0..2 {
        g.choose(SPEND).expect("choose");
        until_crisis(&mut g);
    }
    assert_eq!(g.briefing()[1], "You have sunk a lot into this.");
    g.choose(LEAVE).expect("choose");
    assert_eq!(g.value("crisis_spent"), 0, "nothing runs");

    let mut g = Game::new(content(&source(5)), 1);
    for _ in 0..2 {
        until_crisis(&mut g);
        g.choose(WORSE).expect("choose");
    }
    until_crisis(&mut g);
    assert_eq!(g.briefing()[1], "It has never looked worse.");
}

#[test]
fn only_one_runs_at_a_time() {
    let other = source(4)
        .replace("bank", "mine")
        .replace("[[crisis]]", "[[crisis]]\nevery = 1");
    let both = Content::from_strs(WORLD, &[DAILY, &source(4), &other]).expect("parses");
    let mut g = Game::new(Arc::new(both), 2);
    while !g.is_over() {
        let running = g.state.crises.iter().filter(|r| r.outcome.is_none());
        assert!(running.count() <= 1);
        g.choose(HOLD).expect("choose");
    }
    assert_eq!(g.state.crises.len(), 2, "one after the other");
    assert_ne!(g.state.crises[0].id, g.state.crises[1].id);
}

#[test]
fn it_starts_only_with_room_to_finish() {
    // Five papers from turn 11 end on turn 15, the last one; not from 12.
    for (from, starts) in [(11, true), (12, false)] {
        let late = source(5).replace(
            "chance = 1.0\nseverity",
            &format!("chance = 1.0\nrequires = {{ min_turn = {from} }}\nseverity"),
        );
        let mut g = Game::new(content(&late), 1);
        while !g.is_over() {
            g.choose(HOLD).expect("choose");
        }
        assert_eq!(!g.state.crises.is_empty(), starts, "from {from}");
        assert!(!starts || outcome(&g).is_some());
    }
}

#[test]
fn it_waits_while_you_are_abroad_and_cannot_be_slept_on() {
    let mut g = Game::new(content(&source(5)), 1);
    until_crisis(&mut g);
    assert!(!g.can_defer());
    assert_eq!(g.defer().err(), Some(GameError::CannotDefer));
    g.choose(HOLD).expect("choose");
    // Its next paper is due this turn, but your deputy doesn't get it: they
    // take the next ordinary one, and it is there when you are back.
    let turn = g.state.turn;
    let r = g.choose(1).expect("choose");
    assert_eq!(r.deputy.expect("memo").dilemma, "Daily business");
    assert_eq!(g.state.turn, turn + 1);
    assert!(g.crisis_turn());
}

#[test]
fn a_quiet_turn_still_has_room_for_it() {
    let once = DAILY.replacen("once = false", "once = true", 1);
    let c = Content::from_strs(WORLD, &[&once, &source(4)]).expect("parses");
    let mut g = Game::new(Arc::new(c), 1);
    // Abroad for the only ordinary paper; the crisis is yours to answer.
    let r = g.choose(1).expect("choose");
    assert!(r.deputy.is_none());
    for turn in 1..=4 {
        assert!(g.crisis_turn());
        assert_eq!(g.state.turn, turn);
        g.choose(HOLD).expect("choose");
    }
    assert!(outcome(&g).is_some());
}

#[test]
fn a_crisis_that_never_starts_changes_nothing() {
    let never = source(5).replacen(
        "chance = 1.0",
        "chance = 1.0\nrequires = { min = { treasury = 101 } }",
        1,
    );
    let plain = Arc::new(Content::from_strs(WORLD, &[DAILY]).expect("parses"));
    let (mut a, mut b) = (Game::new(plain, 9), Game::new(content(&never), 9));
    while !a.is_over() {
        a.choose(0).expect("choose");
        b.choose(0).expect("choose");
    }
    let json = |g: &Game| serde_json::to_string(&g.state).expect("json");
    assert_eq!(json(&a), json(&b));
    assert!(!json(&a).contains("crises"));
}

#[test]
fn saves_and_replays_keep_it() {
    let c = content(&source(5));
    let mut g = Game::new(Arc::clone(&c), 3);
    until_crisis(&mut g);
    g.choose(SPEND).expect("choose");
    until_crisis(&mut g);
    let save = SaveGame::from_json(&g.to_save().to_json()).expect("reads");
    let mut back = Game::from_save(Arc::clone(&c), save).expect("loads");
    assert!(back.crisis_turn());
    for g in [&mut g, &mut back] {
        while !g.is_over() {
            g.choose(HOLD).expect("choose");
        }
    }
    let json = |g: &Game| serde_json::to_string(&g.state).expect("json");
    assert_eq!(json(&g), json(&back));
    let again = g.to_replay().expect("replay").run(c).expect("replays");
    assert_eq!(json(&g), json(&again));
}

#[test]
fn bots_finish_games_with_a_crisis() {
    let c = content(&source(6));
    for policy in [Policy::Random, Policy::Greedy, Policy::Populist] {
        let r = balance::run(Arc::clone(&c), policy, 50, 1);
        assert!(r.mean_turns > 1.0);
        assert!(r.mean_decisions > r.mean_turns, "crisis papers are extra");
        let seen: u64 = r.crises["bank"].values().sum();
        assert_eq!(seen, 50, "{:?}", r.crises);
    }
}

/// #571: every ending of every crisis in the game comes up in play.
#[test]
fn the_games_crises_reach_every_ending() {
    let c =
        Arc::new(Content::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")).unwrap());
    let r = balance::run(Arc::clone(&c), Policy::Random, 400, 1);
    for x in c.crises() {
        for how in ["won", "lost", "backed_out"] {
            assert!(
                r.crises[&x.id].contains_key(how),
                "'{}' never ended '{how}': {:?}",
                x.id,
                r.crises[&x.id]
            );
        }
    }
}

#[test]
fn the_validator_catches_broken_crises() {
    let five = source(5);
    for (from, to, says) in [
        ("id = \"bank\"", "id = \"The Bank\"", "snake_case"),
        (
            "advisor = \"money\"",
            "advisor = \"nobody\"",
            "unknown advisor",
        ),
        ("chance = 1.0", "chance = 0.0", "chance is 0"),
        ("severity = 50", "severity = 100", "severity is 100"),
        (
            "severity = 50",
            "severity = 50\ncounts = \"gold\"",
            "counts unknown meter",
        ),
        (
            "severity = 50",
            "severity = 50\nevery = 9",
            "too long to fit",
        ),
        ("severity = 50", "severity = 50\nevery = 0", "every must be"),
        ("The bank is saved.", "", "won needs text"),
        (
            "effects = { people = 5 }",
            "effects = { gold = 5 }",
            "unknown meter 'gold'",
        ),
        (
            "hands of the bank.\"",
            "hands of the bank.\", effects = { people = -1 }",
            "backed_out can't",
        ),
        ("dilemma = \"bank_2\"", "dilemma = \"bank_1\"", "two stages"),
        (
            "dilemma = \"bank_2\"",
            "dilemma = \"nothing\"",
            "unknown dilemma",
        ),
        (
            "dilemma = \"bank_2\"",
            "dilemma = \"daily\"",
            "must be followup_only",
        ),
        (
            "followup_only = true",
            "followup_only = true\nrequires = { min_turn = 3 }",
            "can't have requires",
        ),
        (
            "effects = { people = -6 }",
            "effects = { people = 6 }",
            "must show a price",
        ),
        (
            "severity = 50",
            "severity = 50\nrequires = { min = { crisis_spent = 3 } }",
            "unknown meter 'crisis_spent'",
        ),
        (
            "severity = 50",
            "severity = 50\npush = [{ requires = {}, severity = 0, why = \"\" }]",
            "a push needs",
        ),
    ] {
        let bad = five.replacen(from, to, 1);
        assert_ne!(bad, five, "{from}");
        let e = errors(&bad);
        assert!(e.contains(says), "{to}: {e}");
    }
    let no_exit = five.replace("crisis = { back_out = true }", "");
    assert!(errors(&no_exit).contains("no option backs out"));
    assert!(errors(&source(3)).contains("has 3 stages"));
    assert!(errors(&source(7)).contains("has 7 stages"));
    // An ordinary dilemma can neither move a crisis nor lead to its paper.
    for (extra, says) in [
        ("crisis = { severity = 1 }", "no crisis's paper"),
        ("followup = \"bank_2\"", "is a crisis paper"),
    ] {
        let daily = DAILY.replacen(
            "label = \"Sign it\"",
            &format!("label = \"Sign it\"\n{extra}"),
            1,
        );
        let c = Content::from_strs(WORLD, &[&daily, &five]).expect("parses");
        assert!(
            validate(&c).iter().any(|i| i.message.contains(says)),
            "{says}"
        );
    }
}

#[test]
fn its_heading_follows_your_latest_decision() {
    let heading = |g: &Game| g.crisis().map(|(def, run)| def.heading(run));
    for (option, want) in [
        (HOLD, Heading::Steady),
        (SPEND, Heading::Better),
        (WORSE, Heading::Worse),
    ] {
        let mut g = Game::new(content(&source(5)), 1);
        until_crisis(&mut g);
        assert_eq!(heading(&g), Some(Heading::Begun));
        g.choose(option).expect("choose");
        assert_eq!(heading(&g), Some(want));
        until_crisis(&mut g);
        // Still so when its next paper comes, and over once you hold.
        assert_eq!(heading(&g), Some(want));
        g.choose(HOLD).expect("choose");
        assert_eq!(heading(&g), Some(Heading::Steady));
    }
    // Drift alone is a heading too.
    let drifting = source(5).replacen("severity = 50", "severity = 50\ndrift = 6", 1);
    let mut g = Game::new(content(&drifting), 1);
    until_crisis(&mut g);
    g.choose(HOLD).expect("choose");
    assert_eq!(heading(&g), Some(Heading::Worse));
}

#[test]
fn only_the_pushes_that_hold_are_told() {
    let push = "push = [{ requires = { min = { crisis_spent = 3 } }, severity = 1, why = \"Talk.\" }]\nintro";
    let mut g = Game::new(content(&source(5).replacen("intro", push, 1)), 1);
    assert!(g.crisis_pushes().is_empty());
    until_crisis(&mut g);
    assert!(g.crisis_pushes().is_empty());
    g.choose(SPEND).expect("choose");
    assert_eq!(g.crisis_pushes()[0].why, "Talk.");
}

#[test]
fn a_file_can_be_added_to_loaded_content() {
    let base = Content::from_strs(WORLD, &[DAILY]).expect("parses");
    let version = base.version().to_string();
    let c = base.with_file(&source(4)).expect("parses");
    assert_ne!(c.version(), version);
    let mut g = Game::new(Arc::new(c), 1);
    until_crisis(&mut g);
    assert_eq!(g.current_dilemma().map(|d| d.id.as_str()), Some("bank_1"));
}
