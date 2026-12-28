//! Policy levels: their drift, the once-a-year rule, saves, replays, the
//! validator and the bots' budget rule, all with the switch on, and nothing
//! at all with it off.

use sim::balance::{self, Policy};
use sim::content::Effects;
use sim::validate::validate;
use sim::{Content, Game, PolicyError, Replay, SaveGame};
use std::sync::Arc;

const WORLD: &str = r#"
policies_enabled = true

[game]
title = "Test"
country = "Testland"
turns_per_term = 12
terms = 2
month_gap = [3, 3]

[[stats]]
id = "treasury"
name = "Treasury"
start = 50
per_turn = -1
fail_below = 0
fail_text = "Broke."

[[factions]]
id = "town"
name = "Town"
start = 60
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"

[[policies]]
id = "tax"
name = "Taxes"
description = "What the state takes."
start = 2
[[policies.levels]]
name = "Low"
drift = { treasury = -2, town = 1 }
why = { treasury = "Less comes in.", town = "Lower bills." }
[[policies.levels]]
name = "Middling"
[[policies.levels]]
name = "High"
drift = { treasury = 3, town = -1 }
drift_every = 2
why = { treasury = "More comes in.", town = "Higher bills." }

[[policies]]
id = "welfare"
name = "Welfare"
description = "What the state gives."
start = 1
[[policies.levels]]
name = "Thin"
[[policies.levels]]
name = "Fair"
drift = { treasury = -1, town = 1 }
why = { treasury = "It costs.", town = "It helps." }
[[policies.levels]]
name = "Rich"
drift = { treasury = -3, town = 2 }
why = { treasury = "It costs.", town = "It helps." }
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "quiet"
title = "A Quiet Week"
text = "Nothing much."
once = false
cooldown = 0

[[dilemma.options]]
label = "Wait"
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "No."

[[dilemma.options]]
label = "Wait some more"
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "No."
"#;

fn content(world: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(world, &[DILEMMAS]).unwrap())
}

fn game() -> Game {
    Game::new(content(WORLD), 1)
}

fn turns(g: &mut Game, n: u32) {
    for _ in 0..n {
        g.choose(0).unwrap();
    }
}

fn meters(g: &Game) -> (i32, i32) {
    (g.value("treasury"), g.value("town"))
}

fn real(on: bool) -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).unwrap().with_policies(on))
}

#[test]
fn a_level_drifts_the_meters_on_top_of_their_own_drift() {
    let mut g = game();
    turns(&mut g, 1);
    assert_eq!(meters(&g), (49, 60), "the starting level moves nothing");
    let entry = g.set_policy("tax", 0).unwrap();
    assert_eq!(entry.text, "Budget: Taxes, from Middling to Low.");
    assert_eq!(meters(&g), (49, 60), "setting it is free");
    assert_eq!(g.state.turn, 1);
    turns(&mut g, 2);
    assert_eq!(meters(&g), (43, 62));
    // Policies add up.
    g.set_policy("welfare", 1).unwrap();
    turns(&mut g, 1);
    assert_eq!(meters(&g), (39, 64));
}

#[test]
fn what_the_budget_did_is_logged_under_the_level_that_did_it() {
    let mut g = game();
    turns(&mut g, 1);
    let at_work = |g: &Game| {
        let mut log = g.state.log.iter();
        log.rfind(|e| e.text.starts_with("Your budget")).cloned()
    };
    assert!(at_work(&g).is_none(), "the starting level moves nothing");
    g.set_policy("tax", 0).unwrap();
    turns(&mut g, 1);
    let landed = at_work(&g).unwrap();
    assert_eq!(landed.text, "Your budget at work: Taxes (Low).");
    let changes = Effects::from([("treasury".into(), -2), ("town".into(), 1)]);
    assert_eq!(landed.changes, changes);
    let q = g.last_quarter("treasury").unwrap();
    assert!(q.moves.contains(&(landed.text, -2)));
}

#[test]
fn drift_every_spaces_it_out_and_the_projection_matches() {
    let mut g = game();
    let trial = g.policy_drift(4, &[("tax", 2)]);
    assert_eq!((trial["treasury"], trial["town"]), (6, -2));
    assert!(g.policy_drift(4, &[]).is_empty());
    g.set_policy("tax", 2).unwrap();
    assert_eq!(g.policy_drift(4, &[]), trial);
    assert!(g.policy_drift(1, &[]).is_empty(), "nothing on odd turns");
    turns(&mut g, 1);
    assert_eq!(meters(&g), (49, 60));
    turns(&mut g, 1);
    assert_eq!(meters(&g), (51, 59));
    turns(&mut g, 2);
    assert_eq!(meters(&g), (50 - 4 + 6, 60 - 2));
}

#[test]
fn each_policy_changes_once_a_calendar_year() {
    // Even three-month turns: four to the year, January first.
    let mut g = game();
    g.set_policy("tax", 0).unwrap();
    assert_eq!(
        g.set_policy("tax", 2).unwrap_err(),
        PolicyError::ChangedThisYear
    );
    g.set_policy("welfare", 1).unwrap();
    for _ in 0..3 {
        turns(&mut g, 1);
        assert_eq!(
            g.can_set_policy("tax", 2),
            Err(PolicyError::ChangedThisYear)
        );
    }
    turns(&mut g, 1);
    assert_eq!(g.month(), 12);
    g.set_policy("tax", 2).unwrap();
    assert_eq!(g.policy_level("tax"), Some(2));
    assert_eq!(
        g.set_policy("tax", 0).unwrap_err(),
        PolicyError::ChangedThisYear
    );
}

#[test]
fn uneven_turns_still_give_one_change_a_year() {
    let c = content(&WORLD.replace("month_gap = [3, 3]", "month_gap = [1, 5]"));
    for seed in 0..20 {
        let mut g = Game::new(Arc::clone(&c), seed);
        let mut years = Vec::new();
        while !g.is_over() && g.forming_government().is_none() {
            let to = if g.policy_level("welfare") == Some(0) {
                1
            } else {
                0
            };
            if g.set_policy("welfare", to).is_ok() {
                years.push(g.month() / 12);
            }
            g.choose(0).unwrap();
        }
        assert!(years.len() >= 3, "seed {seed}: {years:?}");
        let want: Vec<u32> = (0..years.len() as u32).collect();
        assert_eq!(years, want, "seed {seed}: every year, once");
    }
}

#[test]
fn refusals_change_nothing() {
    let mut g = game();
    assert_eq!(g.set_policy("tax", 1).unwrap_err(), PolicyError::SameLevel);
    assert_eq!(
        g.set_policy("tax", 3).unwrap_err(),
        PolicyError::UnknownLevel
    );
    assert_eq!(
        g.set_policy("nope", 0).unwrap_err(),
        PolicyError::UnknownPolicy
    );
    assert!(g.state.policies.is_empty() && g.state.actions.is_empty());
    g.state.current = None;
    assert_eq!(g.set_policy("tax", 0).unwrap_err(), PolicyError::NotNow);
}

#[test]
fn a_whole_budget_can_be_projected_at_once() {
    let mut g = game();
    let trial = [("tax", 2), ("welfare", 1)];
    let both = g.policy_drift(4, &trial);
    assert_eq!((both["treasury"], both["town"]), (6 - 4, -2 + 4));
    for (id, level) in trial {
        g.set_policy(id, level).unwrap();
    }
    assert_eq!(g.policy_drift(4, &[]), both);
}

#[test]
fn the_budget_is_due_once_a_year_until_a_decision_or_a_change() {
    // Three months a turn: turn 4 opens the second year.
    let mut g = game();
    assert!(g.budget_due());
    turns(&mut g, 1);
    assert!(!g.budget_due(), "the year has begun");
    turns(&mut g, 3);
    assert_eq!(g.month(), 12);
    assert!(g.budget_due());
    g.set_policy("tax", 0).unwrap();
    assert!(!g.budget_due(), "it is set");
    turns(&mut g, 4);
    assert!(g.budget_due());
    assert!(!Game::new(real(false), 1).budget_due());
    assert!(Game::new(real(true), 1).budget_due());
}

#[test]
fn policy_drift_toward_a_fail_line_warns_a_turn_sooner() {
    // The margin is 5 (no option hits the treasury) plus 1 for its drift.
    let mut g = game();
    g.state.values.insert("treasury".into(), 8);
    assert!(!g.in_danger("treasury"));
    g.set_policy("tax", 0).unwrap();
    assert!(g.in_danger("treasury"));
}

#[test]
fn drift_can_sink_you() {
    let mut g = game();
    g.state.values.insert("treasury".into(), 3);
    g.set_policy("tax", 0).unwrap();
    turns(&mut g, 1);
    assert!(g.is_over());
    assert_eq!(
        g.set_policy("welfare", 1).unwrap_err(),
        PolicyError::GameOver
    );
}

#[test]
fn saves_and_replays_keep_the_levels() {
    let mut g = game();
    g.set_policy("tax", 0).unwrap();
    turns(&mut g, 4);
    g.set_policy("tax", 2).unwrap();
    turns(&mut g, 2);

    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let back = Game::from_save(content(WORLD), save).unwrap();
    assert_eq!(back.policy_level("tax"), Some(2));
    assert_eq!(back.state.policies, g.state.policies);

    let replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
    let again = replay.run(content(WORLD)).unwrap();
    assert_eq!(again.state.values, g.state.values);
    assert_eq!(again.state.policies, g.state.policies);
}

#[test]
fn switched_off_it_does_nothing() {
    let c = content(&WORLD.replace("policies_enabled = true\n", ""));
    let mut g = Game::new(c, 1);
    assert_eq!(g.set_policy("tax", 0).unwrap_err(), PolicyError::Off);
    assert_eq!(g.policy_level("tax"), None);
    assert!(g.policy_drift(12, &[("tax", 0)]).is_empty());
    turns(&mut g, 2);
    assert_eq!(meters(&g), (48, 60));
    assert!(!g.to_save().to_json().contains("policies"));
}

#[test]
fn the_shipped_policies_are_valid_and_on() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    let c = Content::load_dir(dir).unwrap();
    assert!(c.world.policies_enabled);
    let ids: Vec<&str> = c.world.policies.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["tax", "welfare", "defence", "infrastructure"]);
    let off = c.clone().with_policies(false);
    assert_ne!(off.version(), c.version());
    // Taking office changes nothing: every starting level is neutral.
    let g = Game::new(Arc::new(c), 1);
    assert!(g.policy_drift(24, &[]).is_empty());
}

#[test]
fn the_validator_catches_bad_policies() {
    let complaints = |from: &str, to: &str| -> String {
        assert!(WORLD.contains(from), "{from}");
        validate(&content(&WORLD.replacen(from, to, 1)))
            .iter()
            .filter(|i| i.location.contains("policy") || i.location == "world")
            .map(|i| format!("{}: {}\n", i.location, i.message))
            .collect()
    };
    assert_eq!(complaints("Test", "Test"), "");
    for (from, to, want) in [
        ("start = 2\n", "start = 4\n", "start is 4"),
        ("start = 2\n", "start = 0\n", "start is 0"),
        (
            "treasury = -2, town = 1 }",
            "treasure = -2, town = 1 }",
            "unknown meter",
        ),
        (
            "treasury = -2, town = 1 }",
            "treasury = 2, town = 1 }",
            "both help and hurt",
        ),
        (
            "treasury = -2, town = 1 }",
            "treasury = -9, town = 1 }",
            "1 to 5 either way",
        ),
        (
            "treasury = \"Less comes in.\"",
            "treasury = \"\"",
            "has no why",
        ),
        ("drift = { treasury = -2, town = 1 }\n", "", "doesn't move"),
        ("drift_every = 2", "drift_every = 0", "drift_every must be"),
        ("name = \"High\"", "name = \"Low\"", "repeats the name"),
        ("[[policies.levels]]\nname = \"Middling\"\n", "", "3 to 5"),
        ("id = \"welfare\"", "id = \"town\"", "duplicate id"),
    ] {
        let got = complaints(from, to);
        assert!(got.contains(want), "{to:?} should say {want:?}, got: {got}");
    }
}

#[test]
fn careful_bots_budget_for_what_they_lack() {
    // Rich but unpopular: spend. Popular but nearly broke: save.
    let world = |treasury: &str, town: &str| {
        content(
            &WORLD
                .replace("start = 50", treasury)
                .replace("start = 60", town),
        )
    };
    let end = |c: Arc<Content>| {
        let r = balance::run(c, Policy::Greedy, 20, 7);
        (r.mean_final["treasury"], r.mean_final["town"])
    };
    let off = |c: &Arc<Content>| Arc::new((**c).clone().with_policies(false));
    let rich = world("start = 95", "start = 20");
    assert!(end(Arc::clone(&rich)).1 > end(off(&rich)).1);
    let broke = world("start = 14", "start = 95");
    assert!(end(Arc::clone(&broke)).0 > end(off(&broke)).0);
}

#[test]
fn every_bot_plays_the_real_game_with_policies_on() {
    for policy in [Policy::Random, Policy::Greedy, Policy::Populist] {
        let on = balance::run(real(true), policy, 40, 11);
        assert!(!on.endings.contains_key("stalled"), "{policy:?}");
        let off = balance::run(real(false), policy, 40, 11);
        assert_ne!(on.mean_final, off.mean_final, "{policy:?} sets budgets");
        // Same seeds, same games.
        let twice = balance::run(real(true), policy, 40, 11);
        assert_eq!(on.mean_final, twice.mean_final, "{policy:?}");
    }
}
