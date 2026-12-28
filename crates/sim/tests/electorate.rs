//! Voter groups and trait records (docs/ELECTORATE.md, #229).

use sim::electorate::{RECORD_START, TRAITS};
use sim::validate::{Severity, validate};
use sim::{Content, Game, PollBy, SaveGame, TurnReport};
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
why = { town = "its own" }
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
    for (group, approval) in g.content.groups().iter().zip(g.group_approvals()) {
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
    let a = g.group_approvals();
    assert_eq!(a[..3], [55.0, 51.0, 55.0]);
    // Their mean by share is 53. The meter underneath hasn't moved.
    assert_eq!(g.value("town"), 53);
    assert_eq!(g.state.values["town"], 50);
    assert!(g.projected_vote() > vote);
    // The report says who moved, and never names the hidden record.
    assert_eq!(r.changes.get("town"), Some(&3));
    assert_eq!(r.changes.get("treasury"), Some(&-1));
    assert!(!r.changes.contains_key("fairness"));
    // It gives the trait's reason, which is all that moved the town.
    let why = |r: &TurnReport, m: &str| {
        let c = r.consequences.iter().find(|c| c.meter == m).unwrap();
        c.why.clone()
    };
    assert_eq!(why(&r, "town"), "a");
    assert!(!g.snapshot().values.contains_key("fairness"));
    assert_eq!(g.snapshot().values["town"], 53);
    // An ordinary effect still moves the meter, on top of the record.
    let r = g.choose(2).unwrap();
    assert_eq!(g.value("town"), 57);
    assert_eq!(why(&r, "town"), "its own");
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

/// A bot weighs a trait by the approval it lands as; the election counts it
/// group by group. Both must come to the same change in the vote.
#[test]
fn a_trait_is_worth_the_same_to_the_bots_as_in_the_count() {
    let mut g = Game::new(Arc::new(content()), 1);
    let before = g.projected_vote();
    let fx = [("fairness".to_string(), 10)].into_iter().collect();
    let c = &g.content.world;
    let total: f32 = c.factions.iter().map(|f| f.weight).sum();
    let landed: f64 = (g.content.landed(&fx).iter())
        .map(|(id, d)| d * f64::from(g.content.meter(id).unwrap().weight / total))
        .sum();
    let expect = landed as f32 * c.election.conversion;
    assert!(expect > 0.5);
    g.state.records.insert("fairness".into(), 60);
    let moved = g.projected_vote() - before;
    assert!((moved - expect).abs() < 1e-3, "{moved} vs {expect}");
}

#[test]
fn a_record_makes_regions_vote_differently() {
    let mut g = Game::new(Arc::new(content()), 1);
    let votes = |g: &Game| -> Vec<f32> {
        let r = g.projected_regions(0.0);
        r.iter().map(|r| r.votes[0]).collect()
    };
    let before = votes(&g);
    g.state.records.insert("environment".into(), 100);
    let after = votes(&g);
    // The city wants it, except its guards; the hills don't care.
    let city = 50.0 * 0.5 * 0.5 * (2.0 / 3.0) * g.content.world.election.conversion;
    assert!((after[0] - before[0] - city).abs() < 1e-3, "{after:?}");
    assert_eq!(after[1], before[1]);
    // And the regions still add up to the national vote.
    let national = g.projected_election(0.0);
    for (i, p) in national.parties.iter().enumerate() {
        let sum: f32 = (g.projected_regions(0.0).iter())
            .map(|r| r.size * r.votes[i] / 100.0)
            .sum();
        assert!((sum - p.votes).abs() < 0.01, "{}", p.name);
    }
}

#[test]
fn parties_draw_voters_who_want_what_they_stand_for() {
    let parties = r#"
[[election.parties]]
id = "greens"
name = "Greens"
appeal = { town = 1.0 }
appeal_traits = { environment = 2.0 }
partner_min = 40.0

[[election.parties]]
id = "others"
name = "Others"
appeal = { town = 1.0, guard = 1.0 }
"#;
    let count = |world: &str| {
        let g = Game::new(Arc::new(Content::from_strs(world, &[DILEMMA]).unwrap()), 1);
        (g.projected_election(0.0), g.projected_regions(0.0))
    };
    let world = format!("{WORLD}{parties}");
    let (with, regions) = count(&world);
    let (without, _) = count(&world.replace("appeal_traits = { environment = 2.0 }\n", ""));
    // Your own vote doesn't depend on who else is standing.
    assert_eq!(with.yours().votes, without.yours().votes);
    assert!(with.parties[1].votes > without.parties[1].votes);
    // In the hills nobody cares, so the town there splits evenly.
    let hills = &regions[1].votes;
    assert!((hills[1] - hills[2]).abs() < 1e-3, "{hills:?}");
    // Guards cancel out their region's green streak, so no more are drawn,
    // and the party speaks for the town alone.
    assert!((with.parties[1].mood - 50.0).abs() < 1e-3);
    assert!(with.parties[1].willing);

    for (from, to, want) in [
        (
            "environment = 2.0",
            "ozone = 2.0",
            "appeal_traits on unknown trait 'ozone'",
        ),
        (
            "environment = 2.0",
            "environment = -2.0",
            "negative appeal_traits on 'environment'",
        ),
    ] {
        assert!(!errors(&world).iter().any(|e| e.contains(want)));
        let errs = errors(&world.replace(from, to));
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
}

#[test]
fn election_night_names_who_moved_most() {
    let world = WORLD
        .replace(
            "turns_per_term = 8",
            "turns_per_term = 1\nelection_noise = 0.0",
        )
        .replace("terms = 1", "terms = 3")
        .replace(
            "[election]",
            "[election]\nseats = 1\nconversion = 1.0\nthreshold = 0.0",
        )
        .replace("start = 50\nweight = 3.0", "start = 70\nweight = 3.0");
    let c = Arc::new(Content::from_strs(&world, &[DILEMMA]).unwrap());
    let mut g = Game::new(c, 1);
    // Fairness: the low-paid move by 5 (10 x 0.5 x stance 1), the guard's
    // low band by 2 and its high band by -3. The hills' low band is bigger
    // than the city's.
    let r = g.choose(0).unwrap();
    let el = r.election.unwrap();
    assert_eq!(el.groups.len(), g.content.groups().len());
    assert_eq!(
        g.explain_moves(&el).unwrap(),
        "Moved most since you took office: Town in Hills, low (up 5 points); \
         Guard in City, high (down 3 points)."
    );
    // The next one is measured from that election, not from the start.
    let el = g.choose(2).unwrap().election.unwrap();
    assert_eq!(
        g.explain_moves(&el).unwrap(),
        "Moved most since the last election: Town in City, high (up 4 points)."
    );
    // A save from before groups voted has nothing to compare.
    g.state.elections[0].groups.clear();
    assert_eq!(g.explain_moves(&el), None);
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

/// An institution has a meter and a fail line, but no votes: no groups, no
/// seats, no poll, no shield, and your record doesn't move it.
#[test]
fn an_institution_matters_without_voting() {
    let world = WORLD
        .replace(", guard = 1.0 }", " }")
        .replace(
            "weight = 1.0\nfail_below = 10",
            "fail_below = 10",
        )
        .replace(
            "stances = { security = 1.0, environment = -0.5 }\nwealth = { low = 0.5, high = 0.5 }\n",
            "",
        )
        + "\n[polls]\nstale_after = 1\n[[polls.tiers]]\nid = \"p\"\nname = \"P\"\nmargin = 2.0\n";
    let errs = errors(&world);
    assert!(errs.iter().all(|e| e.starts_with("dilemma")), "{errs:?}");
    let c = Arc::new(Content::from_strs(&world, &[DILEMMA]).unwrap());
    let share: f32 = c.groups().iter().map(|g| g.share).sum();
    assert!((share - 1.0).abs() < 1e-6);
    assert!(c.groups().iter().all(|g| g.faction == "town"));

    let mut g = Game::new(Arc::clone(&c), 1);
    let poll = g.commission_poll("p").unwrap();
    assert!(poll.factions.contains_key("town") && !poll.factions.contains_key("guard"));
    let vote = |g: &Game| sim::election::count(&c, &g.group_approvals(), 0.0);
    let before = vote(&g);
    // Its meter moves no votes...
    g.state.values.insert("guard".into(), 90);
    assert_eq!(vote(&g).yours().votes, before.yours().votes);
    // ...and a record moves the voters, but not the institution.
    g.state.records.insert("security".into(), 0);
    assert_eq!(g.value("guard"), 90);
    // The fail line still ends the game.
    g.state.values.insert("guard".into(), 5);
    g.choose(2).unwrap();
    assert!(g.is_over());
}

#[test]
fn the_validator_keeps_institutions_out_of_elections() {
    let world = WORLD.replace("weight = 1.0\nfail_below = 10\n", "");
    let world = world.replace(
        "[electorate]",
        "[[election.parties]]\nid = \"boots\"\nname = \"Boots\"\nappeal = { guard = 1.0 }\n\n[electorate]",
    );
    let errs = errors(&world);
    for want in [
        "'guard': has no weight, so no votes: give it one, or a fail line",
        "'guard': stances and wealth are for factions with votes",
        "'guard': its voters across the regions add up to 1, not its weight 0",
        "appeal to 'guard', which has no votes",
    ] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    let nobody = WORLD
        .replace("weight = 3.0\n", "")
        .replace("weight = 1.0\n", "");
    assert!(
        errors(&nobody)
            .iter()
            .any(|e| e.contains("no faction has any votes"))
    );
}

/// Paul's decision (5 Dec): the Military keeps its coup and its minister,
/// and has no votes.
#[test]
fn the_shipped_military_is_an_institution() {
    let c = Content::load_dir(sim::find_content_dir().unwrap()).unwrap();
    let m = c.meter("military").unwrap();
    assert!(!m.votes() && m.fail_below.is_some());
    assert!(c.groups().iter().all(|g| g.faction != "military"));
}

/// A poll can be broken down by region or wealth, for a price: every reading
/// holds the truth, and the national part says what it would have said.
#[test]
fn a_poll_can_be_broken_down_for_a_price() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let c = Arc::new(Content::load_dir(dir).unwrap());
    for seed in 0..40 {
        let game = || {
            let mut g = Game::new(Arc::clone(&c), seed);
            g.state.records.insert("tradition".into(), 80);
            g.state.records.insert("fairness".into(), 25);
            g
        };
        let national = game().commission_poll("standard").unwrap();
        assert!(national.cells.is_empty());
        for (by, cells) in [(PollBy::Region, 5), (PollBy::Wealth, 3)] {
            let mut g = game();
            let truth = g.approval_by(by);
            let poll = g.commission_poll_by("standard", by).unwrap();
            assert_eq!(poll.factions, national.factions);
            assert_eq!(poll.vote, national.vote);
            assert_eq!(poll.cells.len(), cells);
            for (id, t) in truth {
                let r = poll.cells[&id];
                assert!(r.low <= t && t <= r.high, "{id}: {r:?} vs {t}");
            }
            assert_eq!(poll.cost["treasury"], national.cost["treasury"] - 1);
        }
    }
    // Replays remember the breakdown.
    let mut g = Game::new(Arc::clone(&c), 5);
    g.commission_poll_by("private", PollBy::Wealth).unwrap();
    let action = g.state.actions.last().unwrap();
    let json = serde_json::to_string(action).unwrap();
    assert_eq!(&serde_json::from_str::<sim::Action>(&json).unwrap(), action);
}

#[test]
fn a_breakdown_must_cost_and_have_something_to_break_down() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut c = Content::load_dir(dir).unwrap();
    let errors = |c: &Content| -> Vec<String> {
        (validate(c).into_iter())
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.message)
            .collect()
    };
    assert_eq!(errors(&c), Vec::<String>::new());
    c.world.polls.breakdowns[0].cost.clear();
    c.world.polls.breakdowns[1].by = PollBy::Nation;
    c.voices.line[0].region = Some("atlantis".into());
    let all = errors(&c).join("\n");
    for want in [
        "cost more than the national",
        "national already",
        "unknown region",
    ] {
        assert!(all.contains(want), "{want}: {all}");
    }
}
