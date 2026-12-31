//! Two papers, one evening (#567): you take one, and the minister who
//! brought each of the others decides it.

use sim::balance::{self, Policy};
use sim::validate::{Severity, validate};
use sim::{Content, Game, GameError, Replay, SaveGame, TurnReport};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 8
terms = 1

[defer]
in_turns = 2

[cabinet]
votes_per_term = 2

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
confidence = 60
temperament = "bold"
cares = ["treasury"]

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
confidence = 80
temperament = "cautious"

[evenings]
enabled = true
chance = 1.0
intro = "Pick one."
title = "Meanwhile"
[evenings.hints]
cautious = "Treads softly."
bold = "Leaps."
[evenings.memos]
cautious = "Careful on {title}: {choice}."
bold = "Bold on {title}: {choice}."
"#;

/// A dilemma for turn `turn`, brought by `advisor`: "Gamble" (bold) or
/// "Play safe" (cautious).
fn paper(id: &str, advisor: &str, turn: u32, extra: &str) -> String {
    format!(
        r#"
[[dilemma]]
id = "{id}"
title = "The {id}"
text = "Something must be decided."
{advisor}
requires = {{ min_turn = {turn}, max_turn = {turn} }}
{extra}

[[dilemma.options]]
label = "Gamble"
lean = 3
effects = {{ treasury = 9, people = -8 }}
why = {{ treasury = "A windfall.", people = "Furious." }}
set_flags = ["{id}_gambled"]
[[dilemma.options.delayed]]
in_turns = 1
chance = 1.0
effects = {{ people = -2 }}
text = "The {id} gamble sours."
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Reckless."

[[dilemma.options]]
label = "Play safe"
effects = {{ treasury = -1, people = 1 }}
why = {{ treasury = "A little.", people = "Fine." }}
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Timid."
"#
    )
}

const HAWK: &str = "advisor = \"hawk\"";
const DOVE: &str = "advisor = \"dove\"";

/// Turn 0 has one paper, turn 1 has one from each minister, and filler
/// follows.
fn dilemmas(extra: &str) -> String {
    dilemmas_from(DOVE, extra)
}

/// The same with the school brought by `advisor`, and `extra` fields on it.
fn dilemmas_from(advisor: &str, extra: &str) -> String {
    let mut out = paper("opening", HAWK, 0, "")
        + &paper("bridge", HAWK, 1, "")
        + &paper("school", advisor, 1, extra);
    for turn in 2..8 {
        out += &paper(&format!("filler{turn}"), HAWK, turn, "");
    }
    out
}

fn build(world: &str, dilemmas: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(world, &[dilemmas]).unwrap())
}

/// A game on turn 1, with the bridge and the school on the desk.
fn evening() -> Game {
    let mut g = Game::new(build(WORLD, &dilemmas("")), 1);
    assert_eq!(g.papers().len(), 1, "never on the first turn");
    g.choose(1).unwrap();
    assert_eq!(g.papers().len(), 2);
    g
}

fn real(on: bool) -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).unwrap().with_evenings(on))
}

fn state(g: &Game) -> String {
    serde_json::to_string(&g.state).unwrap()
}

fn replayed(g: &Game) -> Game {
    let replay = g.to_replay().expect("replayable");
    Replay::from_json(&replay.to_json())
        .unwrap()
        .run(Arc::clone(&g.content))
        .unwrap()
}

#[test]
fn the_minister_who_brought_it_decides_the_paper_you_leave() {
    // (the paper you take, who decides the other, what they pick)
    for (take, left, who, picks, memo) in [
        (
            "school",
            "bridge",
            "Hawk",
            "Gamble",
            "Bold on The bridge: Gamble.",
        ),
        (
            "bridge",
            "school",
            "Dove",
            "Play safe",
            "Careful on The school: Play safe.",
        ),
    ] {
        let mut g = evening();
        g.open_paper(take).unwrap();
        let left_def = g.content.dilemma(left).unwrap();
        let seat = g.decides(left_def).unwrap();
        assert_eq!(g.minister_name(seat), who, "not the most confident one");
        let r = g.choose(1).unwrap();

        assert_eq!(r.dilemma, take, "the report leads on your own");
        assert!(r.deputy.is_none());
        let [note] = r.delegated.as_slice() else {
            panic!("one note, got {:?}", r.delegated);
        };
        assert_eq!((note.name.as_str(), note.choice.as_str()), (who, picks));
        assert_eq!(note.memo, memo);
        assert_eq!(note.heading, "Meanwhile");
        // Both in one turn, and only yours is your own.
        assert_eq!(g.state.turn, 2);
        let [_, yours, theirs] = g.state.history.as_slice() else {
            panic!("three decisions");
        };
        assert_eq!((yours.dilemma.as_str(), &yours.by), (take, &None));
        assert!(!yours.deputy && theirs.deputy);
        assert_eq!(theirs.by.as_deref(), Some(who));
        assert_eq!((yours.turn, theirs.turn), (1, 1));
        assert!(g.state.evening.is_empty());
        assert_eq!(g.papers().len(), 1);
    }
}

#[test]
fn what_they_decide_lands_in_full_and_is_explained_as_theirs() {
    let mut g = evening();
    let before = (g.value("treasury"), g.value("people"));
    g.open_paper("school").unwrap();
    let r = g.choose(1).unwrap();
    // Yours (-1, +1) and Hawk's gamble (+9, -8), then its delayed -2.
    assert_eq!(r.changes["treasury"], 8);
    assert_eq!(r.changes["people"], -7);
    assert_eq!(r.delegated[0].changes["treasury"], 9);
    assert_eq!(r.delegated[0].consequences.len(), 2);
    assert_eq!(g.value("treasury"), before.0 + 8);
    assert_eq!(g.value("people"), before.1 - 9);
    assert!(g.state.flags.contains("bridge_gambled"));
    // Its delayed consequence names the minister, and so does the log.
    let sour = r.events.iter().find(|e| e.text.contains("sours")).unwrap();
    let cause = sour.origin.as_ref().unwrap().cause();
    assert_eq!(cause, "The bridge, decided by Hawk");
    let logged = "The bridge: Gamble (decided by Hawk)";
    assert!(g.state.log.iter().any(|e| e.text == logged));
    // The cabinet minds their decision too: Dove argued against it.
    let dove = r.cabinet.iter().filter(|c| c.advisor == "dove").count();
    assert_eq!(dove, 1, "{:?}", r.cabinet);
    // The recap finds what it did on the day.
    let recap = sim::recap::recap(&g);
    let bridge = recap
        .defining
        .iter()
        .find(|d| d.origin.dilemma == "bridge")
        .unwrap();
    assert_eq!(bridge.immediate["treasury"], 9);
}

#[test]
fn opening_papers_is_free_until_you_commit() {
    let mut g = evening();
    let first = g.state.current.clone().unwrap();
    let start = state(&g);
    for id in ["school", "bridge", first.as_str()] {
        g.open_paper(id).unwrap();
        assert_eq!(g.state.current.as_deref(), Some(id));
    }
    assert_eq!(state(&g), start, "looking changes nothing");
    assert_eq!(g.open_paper("opening"), Err(GameError::CannotOpen));
    // A cabinet vote settles which one you took.
    let v = g.put_to_cabinet().unwrap();
    let other = if first == "bridge" {
        "school"
    } else {
        "bridge"
    };
    assert_eq!(g.open_paper(other), Err(GameError::CannotOpen));
    let r = g.choose(v.option).unwrap();
    assert_eq!(r.delegated.len(), 1);
    assert!(r.vote.is_some());
}

#[test]
fn sleeping_on_one_still_leaves_the_other_to_its_minister() {
    let mut g = evening();
    g.open_paper("school").unwrap();
    let r = g.defer().unwrap();
    assert!(r.deferred);
    assert_eq!(r.delegated.len(), 1);
    assert_eq!(r.delegated[0].name, "Hawk");
    assert_eq!(g.in_tray().len(), 1);
    assert_eq!(state(&replayed(&g)), state(&g));
}

#[test]
fn saves_and_replays_keep_the_paper_you_took() {
    for take in ["bridge", "school"] {
        let mut g = evening();
        g.open_paper(take).unwrap();
        // Saved with the paper open, and carried on from there.
        let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
        let mut resumed = Game::from_save(Arc::clone(&g.content), save).unwrap();
        assert_eq!(resumed.papers().len(), 2);
        g.choose(0).unwrap();
        resumed.choose(0).unwrap();
        assert_eq!(state(&g), state(&resumed));
        assert_eq!(state(&replayed(&g)), state(&g));
    }
}

#[test]
fn some_papers_are_never_left_to_a_minister() {
    let alone = |advisor: &str, extra: &str| {
        let text = dilemmas_from(advisor, extra);
        let mut g = Game::new(build(WORLD, &text), 1);
        g.choose(1).unwrap();
        assert_eq!(g.state.turn, 1);
        assert_eq!(g.papers().len(), 1, "{advisor} {extra}");
        assert!(g.choose(1).unwrap().delegated.is_empty());
    };
    alone(
        DOVE,
        "deferrable = false\nurgent = { seconds = 30, default_option = 1, text = \"Late.\" }",
    );
    alone(DOVE, "campaign = true");
    alone(DOVE, "speech = true");
    alone(DOVE, "followup_only = true");
    alone("", "");
    // Two papers never come from the same minister.
    alone(HAWK, "");
}

#[test]
fn their_department_and_the_cabinet_take_part_of_the_weight() {
    // Dove settles the school by playing safe (treasury -1, people +1), and
    // Hawk, who argued against that, minds.
    let play = |extra: &str, bill: i32| {
        let world = WORLD.replacen("chance = 1.0", &format!("chance = 1.0\n{extra}"), 1);
        let papers = dilemmas("").replace("treasury = -1,", &format!("treasury = {bill},"));
        let mut g = Game::new(build(&world, &papers), 1);
        g.choose(1).unwrap();
        g.open_paper("bridge").unwrap();
        let before = g.confidence("hawk");
        let r = g.choose(0).unwrap();
        let note = r.delegated[0].clone();
        assert_eq!(note.choice, "Play safe");
        assert_eq!(note.changes["people"], 1, "gains and other costs in full");
        (note, g.confidence("hawk") - before)
    };
    let paid = "paid = \"Their budget.\"";
    let (note, _) = play("", -8);
    assert_eq!(note.changes["treasury"], -8);
    assert!(!format!("{note:?}").contains("Their budget"));
    let (note, _) = play(&format!("department_pays = 0.75\n{paid}"), -8);
    assert_eq!(note.changes["treasury"], -2);
    let why = note.consequences.iter().find(|c| c.meter == "treasury");
    assert_eq!(why.unwrap().why, "A little. Their budget.");
    // The whole bill: nothing is left to explain it, so the outcome does.
    let (note, _) = play(&format!("department_pays = 1.0\n{paid}"), -8);
    assert!(!note.changes.contains_key("treasury"));
    assert!(note.outcome.ends_with("Their budget."), "{}", note.outcome);
    let (_, blamed) = play("", -1);
    let (_, spared) = play("forgiven = 1.0", -1);
    assert!(spared > blamed, "{spared} against {blamed}");
}

#[test]
fn every_paper_has_a_first_line_and_a_hint_that_fit_a_sheet() {
    let content = real(true);
    for d in content.dilemmas.iter().filter(|d| d.delegable()) {
        let gist = d.gist();
        assert!(d.text.trim().starts_with(gist), "{}", d.id);
        assert!((20..=180).contains(&gist.len()), "{}: {gist}", d.id);
        assert!(
            gist.ends_with(['.', '!', '?', '\'', '"', '’', '”']),
            "{gist}"
        );
    }
    let g = Game::new(content, 1);
    let left = g.content.dilemmas.iter().find(|d| d.delegable()).unwrap();
    assert!(!g.delegate_hint(left).is_empty());
    let gist = |text: &str| {
        let mut d = left.clone();
        d.text = text.into();
        d.gist().to_string()
    };
    assert_eq!(gist("Dr. Lind rings. He is worried."), "Dr. Lind rings.");
    assert_eq!(gist("It cost 3.5 billion. Ouch."), "It cost 3.5 billion.");
    assert_eq!(gist("'Resign!' they shout. You wait."), "'Resign!'");
    assert_eq!(gist("No full stop"), "No full stop");
}

#[test]
fn switched_off_every_paper_comes_alone() {
    let off = WORLD.replace("enabled = true", "enabled = false");
    let mut g = Game::new(build(&off, &dilemmas("")), 1);
    while !g.is_over() {
        assert_eq!(g.papers().len(), 1);
        assert!(g.choose(1).unwrap().delegated.is_empty());
    }
    let json = g.to_save().to_json();
    assert!(!json.contains("\"evening\"") && !json.contains("\"by\""));
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    assert!(
        Content::load_dir(dir).unwrap().world.evenings.enabled,
        "as shipped"
    );
}

#[test]
fn the_real_game_brings_two_papers_about_one_turn_in_three() {
    // Without by-elections, whose paper always comes alone.
    let content = Content::clone(&real(true)).without_byelections();
    let content = Arc::new(content);
    let (mut turns, mut shared, mut thirds) = (0, 0, 0);
    for seed in 0..60 {
        let mut g = Game::new(Arc::clone(&content), seed);
        while !g.is_over() {
            if g.forming_government().is_some() {
                g.form_government(g.default_government()).unwrap();
                continue;
            }
            let ids: Vec<String> = g.papers().iter().map(|d| d.id.clone()).collect();
            turns += 1;
            shared += u32::from(ids.len() > 1);
            thirds += u32::from(ids.len() > 2);
            if ids.len() > 1 {
                assert!(g.papers().iter().all(|d| d.delegable()));
            }
            g.open_paper(ids.last().unwrap()).unwrap();
            let options = g.available_options();
            let pick = options[(seed as usize + g.state.turn as usize) % options.len()].0;
            let r: TurnReport = g.choose(pick).unwrap();
            for note in &r.delegated {
                assert!(note.memo.contains(&note.choice), "{}", note.memo);
                assert!(!note.memo.contains('{'), "{}", note.memo);
            }
        }
        assert_eq!(state(&replayed(&g)), state(&g), "seed {seed}");
    }
    let share = f64::from(shared) / f64::from(turns);
    assert!((0.25..0.42).contains(&share), "{share:.2} of turns");
    assert!(thirds > 0 && thirds * 3 < shared, "{thirds} of {shared}");
}

#[test]
fn every_bot_plays_evenings_and_the_careful_one_keeps_the_risky_paper() {
    for policy in [Policy::Random, Policy::Greedy, Policy::Populist] {
        let on = balance::run(real(true), policy, 40, 11);
        assert!(!on.endings.contains_key("stalled"), "{policy:?}");
        assert!(on.mean_delegated.unwrap() > 1.0, "{policy:?}");
        let twice = balance::run(real(true), policy, 40, 11);
        assert_eq!(on.mean_final, twice.mean_final, "{policy:?}");
        let off = balance::run(real(false), policy, 40, 11);
        assert_eq!(off.mean_delegated, None);
    }
    // Hawk would gamble, Dove would play safe as the bot would: it keeps
    // the bridge out of Hawk's hands.
    let r = balance::run(build(WORLD, &dilemmas("")), Policy::Greedy, 20, 7);
    assert_eq!(r.dilemmas["bridge"].delegated, 0);
    assert_eq!(r.dilemmas["school"].delegated, 20);
}

#[test]
fn the_validator_checks_the_section() {
    let complaints = |from: &str, to: &str| -> String {
        assert!(WORLD.contains(from), "{from}");
        validate(&build(&WORLD.replacen(from, to, 1), &dilemmas("")))
            .iter()
            .filter(|i| i.severity == Severity::Error && i.location == "world.evenings")
            .map(|i| format!("{}\n", i.message))
            .collect()
    };
    assert_eq!(complaints("Test", "Test"), "");
    for (from, to, want) in [
        ("chance = 1.0", "chance = 0.0", "chance is 0"),
        ("chance = 1.0", "chance = 1.5", "chance is 1.5"),
        (
            "chance = 1.0",
            "chance = 1.0\nthird_chance = 2.0",
            "third_chance is 2",
        ),
        ("title = \"Meanwhile\"", "", "needs a title"),
        ("intro = \"Pick one.\"", "", "needs an intro"),
        ("bold = \"Leaps.\"", "", "no hint for temperament 'bold'"),
        (
            "bold = \"Leaps.\"",
            "rash = \"Leaps.\"",
            "hint for unknown temperament 'rash'",
        ),
        (
            "chance = 1.0",
            "chance = 1.0\ndepartment_pays = 0.5",
            "needs a 'paid' line",
        ),
        (
            "chance = 1.0",
            "chance = 1.0\nforgiven = 1.5",
            "forgiven is 1.5",
        ),
        (
            "bold = \"Bold on",
            "rash = \"Bold on",
            "no memo for temperament 'bold'",
        ),
        (
            "bold = \"Bold on",
            "rash = \"Bold on",
            "unknown temperament 'rash'",
        ),
    ] {
        let got = complaints(from, to);
        assert!(got.contains(want), "{to:?} should say {want:?}, got: {got}");
    }
}
