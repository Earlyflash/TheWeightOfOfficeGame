//! The election model: approval -> votes -> seats -> government.

use sim::Content;
use sim::election::{YOUR_PARTY, count};

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

/// Every group feels as its type does: `pairs`, or 50.
fn approvals(pairs: &[(&str, f32)]) -> Vec<f32> {
    let of = |id: &str| pairs.iter().find(|(k, _)| *k == id).map_or(50.0, |p| p.1);
    content().groups().iter().map(|g| of(&g.faction)).collect()
}

/// Paul's playtest (29 Nov): every faction at 42-57, a -1.7 swing on the
/// night. The old model called this "45.4% — DEFEATED". Now the vote reads
/// as a vote, his party comes first, and the result says why it lost.
#[test]
fn pauls_playtest_is_a_plurality_explained() {
    let c = content();
    let a = approvals(&[
        ("workers", 44.0),
        ("business", 49.0),
        ("rural", 42.0),
        ("progressives", 50.0),
        ("military", 57.0),
    ]);
    let r = count(&c, &a, -1.7);
    let you = r.yours();
    assert_eq!(you.id, YOUR_PARTY);
    assert!((30.0..40.0).contains(&you.votes), "vote {}", you.votes);
    // Largest party by a distance...
    assert!(r.parties.iter().skip(1).all(|p| p.seats < you.seats));
    // ...but short of a majority, and no partner trusts you enough.
    assert!(you.seats < r.majority);
    assert!(!r.won);
    let why = r.explain(&c).join(" ");
    assert!(why.contains("the largest party"), "{why}");
    assert!(why.contains("No party would join you"), "{why}");
    assert!(
        why.contains("Workers") && why.contains("Rural Calder"),
        "{why}"
    );
    // A few points better with the farmers and the unions and it governs.
    let better = approvals(&[
        ("workers", 52.0),
        ("business", 49.0),
        ("rural", 53.0),
        ("progressives", 50.0),
        ("military", 57.0),
    ]);
    let r = count(&c, &better, 0.0);
    assert!(r.won, "{:?}", r.explain(&c));
    assert!(!r.coalition.is_empty());
}

#[test]
fn votes_and_seats_add_up() {
    let c = content();
    for level in [20.0, 45.0, 60.0, 90.0] {
        let a = approvals(&[
            ("workers", level),
            ("business", level),
            ("rural", level),
            ("progressives", level),
            ("military", level),
        ]);
        let r = count(&c, &a, 0.0);
        let votes: f32 = r.parties.iter().map(|p| p.votes).sum();
        assert!((votes - 100.0).abs() < 0.01, "votes {votes}");
        assert_eq!(
            r.parties.iter().map(|p| p.seats).sum::<u32>(),
            r.total_seats
        );
    }
}

#[test]
fn more_approval_never_hurts() {
    let c = content();
    let mut last = (0.0, 0, false);
    for level in (20..=90).step_by(5) {
        let l = level as f32;
        let a = approvals(&[
            ("workers", l),
            ("business", l),
            ("rural", l),
            ("progressives", l),
            ("military", l),
        ]);
        let r = count(&c, &a, 0.0);
        let now = (r.yours().votes, r.yours().seats, r.won);
        assert!(now.0 >= last.0 && now.1 >= last.1 && (now.2 || !last.2));
        last = now;
    }
    assert!(last.2, "90% approval should govern");
}

/// Winning the mid-game election starts a honeymoon (every sitting minister
/// gains confidence) and sets the coalition flags when you need partners.
#[test]
fn a_won_election_starts_a_honeymoon_and_sets_coalition_flags() {
    use sim::Game;
    use std::sync::Arc;
    let c = Arc::new(content());
    let boost = c.world.election.honeymoon;
    assert!(boost > 0, "content sets a honeymoon");
    let term = c.world.game.turns_per_term;
    let (mut alone, mut coalition, mut checked) = (false, false, 0);
    for seed in 0..200 {
        let mut g = Game::new(Arc::clone(&c), seed);
        let mut before = None;
        while !g.is_over() && g.state.elections.is_empty() {
            if g.state.turn + 1 == term {
                before = Some(g.state.confidence.clone());
            }
            let (i, _) = g.available_options()[0];
            g.choose(i).unwrap();
        }
        // A hung parliament: govern as the sim used to choose.
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
        }
        let Some(e) = g.state.elections.first() else {
            continue;
        };
        if !e.won || g.is_over() {
            continue;
        }
        let partners = &e.count.as_ref().unwrap().coalition;
        assert_eq!(g.state.flags.contains("coalition"), !partners.is_empty());
        for p in &c.world.election.parties {
            assert_eq!(
                g.state.flags.contains(&format!("partner_{}", p.id)),
                partners.contains(&p.id)
            );
        }
        if partners.is_empty() {
            alone = true;
        } else {
            coalition = true;
        }
        checked += 1;
        assert!(
            g.state
                .log
                .iter()
                .any(|l| l.turn == term && l.text == c.world.election.honeymoon_text.trim())
        );
        // A minister who wasn't moved by the last decision gains the boost.
        if let Some(before) = before {
            let gained = c
                .world
                .advisors
                .iter()
                .filter(|a| g.in_cabinet(&a.id))
                .any(|a| g.confidence(&a.id) >= (before[&a.id] + boost).min(100));
            assert!(gained, "seed {seed}: no minister felt the honeymoon");
        }
        if alone && coalition {
            return;
        }
    }
    // Picking the first option rarely wins outright, so a majority win may
    // not turn up; a coalition win must.
    assert!(
        checked > 0 && coalition,
        "no coalition win checked (alone {alone}, coalition {coalition})"
    );
}

/// The regions are a breakdown of the national vote, not a second model:
/// weighted by size they add up to every party's national share, under any
/// approvals and swing.
#[test]
fn regions_add_up_to_the_national_vote() {
    let c = content();
    assert!(!c.world.election.regions.is_empty());
    for (a, swing) in [
        (approvals(&[]), 0.0),
        (
            approvals(&[
                ("workers", 44.0),
                ("business", 49.0),
                ("rural", 42.0),
                ("progressives", 50.0),
                ("military", 57.0),
            ]),
            -1.7,
        ),
        (
            approvals(&[
                ("workers", 80.0),
                ("business", 10.0),
                ("rural", 65.0),
                ("progressives", 30.0),
                ("military", 95.0),
            ]),
            3.0,
        ),
    ] {
        let national = count(&c, &a, swing);
        let regions = sim::election::regions(&c, &a, swing);
        assert_eq!(regions.len(), c.world.election.regions.len());
        let size: f32 = regions.iter().map(|r| r.size).sum();
        assert!((size - 100.0).abs() < 0.01, "sizes add up to {size}");
        for (i, p) in national.parties.iter().enumerate() {
            let sum: f32 = regions.iter().map(|r| r.size * r.votes[i] / 100.0).sum();
            assert!(
                (sum - p.votes).abs() < 0.01,
                "{}: regions {sum} vs national {}",
                p.name,
                p.votes
            );
        }
        for r in &regions {
            let total: f32 = r.votes.iter().sum();
            assert!((total - 100.0).abs() < 0.01, "{} adds up to {total}", r.id);
            assert!(r.winner() < national.parties.len());
        }
    }
}

/// The capital and the Varn valley vote differently: the map has something
/// to show.
#[test]
fn regions_differ() {
    let c = content();
    let a = approvals(&[
        ("workers", 50.0),
        ("business", 50.0),
        ("rural", 30.0),
        ("progressives", 70.0),
        ("military", 50.0),
    ]);
    let r = sim::election::regions(&c, &a, 0.0);
    let get = |id: &str| r.iter().find(|x| x.id == id).unwrap();
    assert!(get("capital").votes[0] > get("varn_valley").votes[0] + 5.0);
}

/// The validator keeps the regions honest: voters must add up to each
/// faction's weight, and the map and the region keys must agree.
#[test]
fn the_validator_checks_regions_and_the_map() {
    let world = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/world.toml"
    ))
    .unwrap();
    let errors = |w: &str| -> Vec<String> {
        let c = Content::from_strs(w, &[]).unwrap();
        sim::validate::validate(&c)
            .into_iter()
            .filter(|i| i.severity == sim::validate::Severity::Error)
            .map(|i| format!("{}: {}", i.location, i.message))
            .collect()
    };
    let region_errors = |w: &str| -> Vec<String> {
        errors(w)
            .into_iter()
            .filter(|e| e.contains("region") || e.contains("map"))
            .collect()
    };
    assert!(region_errors(&world).is_empty(), "{:#?}", errors(&world));

    let lopsided = world.replace(
        "voters = { workers = 0.6, business = 1.0,",
        "voters = { workers = 0.9, business = 1.0,",
    );
    assert_ne!(lopsided, world);
    assert!(
        errors(&lopsided)
            .iter()
            .any(|e| e.contains("faction 'workers'") && e.contains("add up to")),
        "{:#?}",
        errors(&lopsided)
    );

    let off_map = world.replace("key = \"K\"", "key = \"Z\"");
    let e = region_errors(&off_map);
    assert!(
        e.iter().any(|e| e.contains("'Z' is not on the map")),
        "{e:#?}"
    );
    assert!(
        e.iter().any(|e| e.contains("'K' is not a region's key")),
        "{e:#?}"
    );

    let ragged = world.replace("\"...........SS...............\"", "\"...SS\"");
    assert!(
        region_errors(&ragged)
            .iter()
            .any(|e| e.contains("same length"))
    );
}
