//! Voter groups and trait records (docs/ELECTORATE.md, #229).

use sim::electorate::{RECORD_START, TRAITS};
use sim::validate::{Severity, validate};
use sim::{Content, Game, SaveGame};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "T"
country = "X"
turns_per_term = 8
terms = 1

[election]
map = ["ab"]

[[election.regions]]
id = "city"
name = "City"
key = "a"
voters = { town = 2.0, guard = 1.0 }
stances = { environment = 0.5 }
wealth.town = { low = 0.25, high = 0.75 }

[[election.regions]]
id = "hills"
name = "Hills"
key = "b"
voters = { town = 1.0 }

[electorate]
k = 0.5

[[electorate.wealth]]
id = "low"
name = "Low"
stances = { fairness = 0.4 }

[[electorate.wealth]]
id = "high"
name = "High"
stances = { fairness = -0.6 }

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[factions]]
id = "town"
name = "Town"
start = 50
weight = 3.0
stances = { fairness = 0.8 }
wealth = { low = 1.0 }

[[factions]]
id = "guard"
name = "Guard"
start = 20
weight = 1.0
fail_below = 10
fail_text = "Coup."
stances = { security = 1.0, environment = -0.5 }
wealth = { low = 0.5, high = 0.5 }
"#;

const DILEMMA: &str = r#"
[[dilemma]]
id = "d"
title = "D"
text = "Text."
once = false
cooldown = 1

[[dilemma.options]]
label = "Fair"
outcome = "Done."
effects = { fairness = 10, treasury = -1 }
why = { fairness = "a", treasury = "b" }

[[dilemma.options]]
label = "Disarm"
outcome = "Done."
effects = { security = -20 }
why = { security = "a" }

[[dilemma.options]]
label = "Town"
outcome = "Done."
effects = { town = 4 }
why = { town = "a" }
"#;

fn content() -> Content {
    Content::from_strs(WORLD, &[DILEMMA]).unwrap()
}

fn errors(world: &str) -> Vec<String> {
    let c = Content::from_strs(world, &[DILEMMA]).unwrap();
    validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

#[test]
fn groups_split_every_voter_once_in_content_order() {
    let c = content();
    let cells: Vec<_> = (c.groups().iter())
        .map(|g| {
            (
                g.faction.as_str(),
                g.region.as_deref().unwrap(),
                g.wealth.as_deref().unwrap(),
                g.share,
            )
        })
        .collect();
    // The city splits the town's voters its own way; nobody in the hills is
    // well off, so that cell is left out.
    assert_eq!(
        cells,
        [
            ("town", "city", "low", 0.125),
            ("town", "city", "high", 0.375),
            ("town", "hills", "low", 0.25),
            ("guard", "city", "low", 0.125),
            ("guard", "city", "high", 0.125),
        ]
    );
    // Stances add up, and stop at 1.
    let fairness = TRAITS.iter().position(|(t, _)| *t == "fairness").unwrap();
    assert_eq!(c.groups()[0].stances[fairness], 1.0);
    assert!((c.groups()[1].stances[fairness] - 0.2).abs() < 1e-6);
}

#[test]
fn the_shipped_groups_match_the_factions_weights() {
    let c = Content::load_dir(sim::find_content_dir().unwrap()).unwrap();
    let total: f32 = c.world.factions.iter().map(|f| f.weight).sum();
    for f in &c.world.factions {
        let share: f32 = (c.groups().iter())
            .filter(|g| g.faction == f.id)
            .map(|g| g.share)
            .sum();
        assert!((share - f.weight / total).abs() < 1e-4, "{}", f.id);
    }
}

#[test]
fn neutral_records_change_nothing() {
    let g = Game::new(Arc::new(content()), 1);
    assert_eq!(g.records(), [RECORD_START; TRAITS.len()]);
    assert_eq!((g.value("town"), g.value("guard")), (50, 20));
    for (group, approval) in g.group_approvals() {
        assert_eq!(approval, g.value(&group.faction) as f32);
    }
    assert_eq!(g.meter_values(), g.state.values);
}

#[test]
fn a_record_moves_each_group_by_its_stance_and_the_type_by_the_mean() {
    let mut g = Game::new(Arc::new(content()), 1);
    let vote = g.projected_vote();
    let r = g.choose(0).unwrap();
    assert_eq!(g.value("fairness"), 60);
    // 10 points x k 0.5 x stance: 1.0, 0.2 and 1.0 for the town.
    let a: Vec<f32> = g.group_approvals().iter().map(|(_, a)| *a).collect();
    assert_eq!(a[..3], [55.0, 51.0, 55.0]);
    // Their mean by share is 53. The meter underneath hasn't moved.
    assert_eq!(g.value("town"), 53);
    assert_eq!(g.state.values["town"], 50);
    assert!(g.projected_vote() > vote);
    // The report says who moved, and never names the hidden record.
    assert_eq!(r.changes.get("town"), Some(&3));
    assert_eq!(r.changes.get("treasury"), Some(&-1));
    assert!(!r.changes.contains_key("fairness"));
    assert!(!g.snapshot().values.contains_key("fairness"));
    assert_eq!(g.snapshot().values["town"], 53);
    // An ordinary effect still moves the meter, on top of the record.
    g.choose(2).unwrap();
    assert_eq!(g.value("town"), 57);
}

#[test]
fn a_record_can_cross_a_types_fail_line() {
    let g = Game::new(Arc::new(content()), 1);
    let d = g.current_dilemma().unwrap().clone();
    let sinks = |i: usize| -> Vec<String> {
        let w = g.would_sink(&d.options[i]);
        w.iter().map(|m| m.id.clone()).collect()
    };
    assert!(sinks(0).is_empty());
    assert_eq!(sinks(1), ["guard"], "20 - 20 x 0.5 is on the line");
    let mut g = g;
    g.choose(1).unwrap();
    assert!(g.is_over());
}

#[test]
fn records_survive_saving_and_old_saves_have_neutral_ones() {
    let c = Arc::new(content());
    let mut g = Game::new(c.clone(), 1);
    // Untouched records aren't written, so this is what an old save holds.
    let old = g.to_save().to_json();
    assert!(!old.contains("records"));
    let back = Game::from_save(c.clone(), SaveGame::from_json(&old).unwrap()).unwrap();
    assert_eq!(back.records(), [RECORD_START; TRAITS.len()]);

    g.choose(0).unwrap();
    let json = g.to_save().to_json();
    let back = Game::from_save(c, SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(back.records(), g.records());
    assert_eq!(back.meter_values(), g.meter_values());
}

#[test]
fn a_world_without_regions_or_bands_has_one_group_per_type() {
    let world = r#"
[game]
title = "T"
country = "X"
turns_per_term = 8
terms = 1
[[factions]]
id = "town"
name = "Town"
start = 50
weight = 3.0
"#;
    let c = Content::from_strs(world, &[DILEMMA]).unwrap();
    assert_eq!(c.groups().len(), 1);
    assert_eq!(
        (&c.groups()[0].region, &c.groups()[0].wealth),
        (&None, &None)
    );
    assert_eq!(c.groups()[0].share, 1.0);
}

#[test]
fn the_validator_checks_the_electorate() {
    let base = errors(WORLD);
    for (from, to, want) in [
        ("k = 0.5", "k = 1.5", "k is 1.5"),
        (
            "stances = { security = 1.0,",
            "stances = { bravery = 1.0,",
            "faction 'guard': stance on unknown trait 'bravery'",
        ),
        (
            "stances = { fairness = 0.4 }",
            "stances = { fairness = 1.4 }",
            "wealth band 'low': stance on 'fairness' is 1.4",
        ),
        (
            "stances = { environment = 0.5 }",
            "stances = { ozone = 0.5 }",
            "region 'city': stance on unknown trait 'ozone'",
        ),
        (
            "wealth = { low = 1.0 }",
            "wealth = { low = 0.9 }",
            "faction 'town': its wealth split adds up to 0.9",
        ),
        (
            "wealth = { low = 1.0 }",
            "wealth = { rich = 1.0 }",
            "unknown wealth band 'rich'",
        ),
        (
            "wealth = { low = 1.0 }",
            "",
            "faction 'town': its wealth split adds up to",
        ),
        (
            "wealth.town = {",
            "wealth.country = {",
            "splits 'country' by wealth, but none of them live here",
        ),
        (
            "id = \"high\"\nname",
            "id = \"low\"\nname",
            "wealth band ids must be unique",
        ),
        ("id = \"treasury\"", "id = \"fairness\"", "duplicate id"),
        (
            "name = \"Treasury\"",
            "name = \"Treasury\"\nstances = { fairness = 1.0 }",
            "are for factions only",
        ),
    ] {
        assert!(WORLD.contains(from), "{from}");
        assert!(!base.iter().any(|e| e.contains(want)), "{base:?}");
        let errs = errors(&WORLD.replacen(from, to, 1));
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
}
