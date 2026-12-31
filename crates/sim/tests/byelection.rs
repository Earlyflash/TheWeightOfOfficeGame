//! By-elections (#242): when they come, who wins, and what they leave.

use sim::byelection::{LOST, WON};
use sim::{Byelection, Content, Game};
use std::sync::Arc;

fn content() -> Content {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Content::load_dir(&dir).expect("content loads")
}

/// Take the first open option until the game ends, forming whatever
/// government there is, but `pick` on the by-election's paper.
fn play(content: &Arc<Content>, seed: u64, pick: usize, mut each: impl FnMut(&Game)) -> Game {
    let mut g = Game::new(Arc::clone(content), seed);
    while !g.is_over() {
        if g.forming_government().is_some() {
            let count = g.parliament();
            let mut seats = count.yours().seats;
            let mut partners = Vec::new();
            for o in g.coalition_offers() {
                if seats < count.majority {
                    seats += o.seats;
                    partners.push(o.party);
                }
            }
            let how = if seats >= count.majority {
                sim::Government::Coalition { partners }
            } else {
                sim::Government::Minority
            };
            if g.form_government(how).is_err() {
                break;
            }
            continue;
        }
        each(&g);
        let open: Vec<usize> = g.available_options().iter().map(|(i, _)| *i).collect();
        let option = if g.byelection_pending() {
            if open.contains(&pick) { pick } else { open[0] }
        } else {
            open[(g.state.turn as usize + seed as usize) % open.len()]
        };
        g.choose(option).expect("an open option");
    }
    g
}

fn held(content: &Arc<Content>, pick: usize) -> Vec<Byelection> {
    (0..60)
        .flat_map(|seed| play(content, seed, pick, |_| ()).state.byelections)
        .collect()
}

#[test]
fn one_a_term_in_the_middle_of_it() {
    let content = Arc::new(content());
    let n = content.world.game.turns_per_term;
    let (mut turns, mut second) = (Vec::new(), 0);
    for seed in 0..60 {
        let g = play(&content, seed, 0, |_| ());
        // Every term that got past its window had exactly one.
        let whole = (0..content.world.game.terms).filter(|t| g.state.turn > t * n + 8);
        let held: Vec<u32> = g.state.byelections.iter().map(|b| b.term).collect();
        let want: Vec<u32> = whole.map(|t| t + 1).collect();
        assert!(
            held.starts_with(&want),
            "seed {seed}: {held:?} for {want:?}"
        );
        let mut once = held.clone();
        once.dedup();
        assert_eq!(once, held, "seed {seed}");
        for b in &g.state.byelections {
            let turn = b.turn % n + 1;
            assert!((5..=8).contains(&turn), "seed {seed}: turn {turn}");
            turns.push(turn);
        }
        if let [a, b] = &g.state.byelections[..] {
            assert_ne!(a.seat, b.seat, "seed {seed}");
            second += 1;
        }
    }
    turns.sort();
    turns.dedup();
    assert_eq!(turns, [5, 6, 7, 8]);
    assert!(second > 5, "too few second terms to tell: {second}");
}

#[test]
fn the_same_seed_gives_the_same_result() {
    let content = Arc::new(content());
    for seed in 0..10 {
        let run = || play(&content, seed, 1, |_| ()).state.byelections;
        assert_eq!(run(), run(), "seed {seed}");
    }
}

#[test]
fn the_result_adds_up_and_leaves_its_flag() {
    let content = Arc::new(content());
    let (mut won, mut lost) = (0, 0);
    for seed in 0..60 {
        let mut g = Game::new(Arc::clone(&content), seed);
        while !g.is_over() && g.forming_government().is_none() && !g.byelection_pending() {
            g.choose(0).expect("choice");
        }
        if !g.byelection_pending() {
            continue;
        }
        // The paper is told apart from any other: whose seat, and what two
        // ministers say. No tag is left unfilled.
        let told = g.byelection_forecasts();
        let paper = g.briefing().join("\n");
        assert!(!paper.contains('{'), "{paper}");
        let r = g.choose(1).expect("choice");
        let b = r.byelection.expect("a result");
        assert_eq!(b.forecasts, told);
        assert!(paper.contains(&b.seat));
        let best = b.votes.iter().max().copied();
        assert_eq!(Some(b.votes[b.winner]), best);
        assert_eq!(b.held(), b.winner == 0);
        assert_eq!(g.state.flags.contains(WON), b.held());
        assert_eq!(g.state.flags.contains(LOST), !b.held());
        let gone = u32::from(!b.held());
        assert_eq!(b.yours[1] + gone, b.yours[0]);
        if g.state.elections.is_empty() {
            assert_eq!(g.parliament().yours().seats, b.yours[1]);
        }
        let seats: u32 = g.parliament().parties.iter().map(|p| p.seats).sum();
        assert_eq!(seats, content.world.election.seats);
        assert!(!b.headline(&content).is_empty());
        let reckoning = b.reckoning();
        assert!(told.iter().all(|f| reckoning.contains(&f.name)));
        *(if b.held() { &mut won } else { &mut lost }) += 1;
    }
    assert!(won > 3 && lost > 3, "{won} held, {lost} lost");
}

#[test]
fn fighting_for_it_helps() {
    let content = Arc::new(content());
    let rate = |pick| {
        let all = held(&content, pick);
        all.iter().filter(|b| b.held()).count() as f32 / all.len() as f32
    };
    let (go, stay, pay) = (rate(0), rate(1), rate(2));
    assert!(go > stay && pay > stay, "go {go}, stay {stay}, pay {pay}");
    assert!(stay > 0.1 && pay < 0.97, "stay {stay}, pay {pay}");
}

#[test]
fn you_can_only_stand_aside_for_a_partner() {
    let content = Arc::new(content());
    let mut aside = 0;
    for seed in 0..120 {
        let g = play(&content, seed, 3, |g| {
            if g.byelection_pending() {
                let open = g.available_options().iter().any(|(i, _)| *i == 3);
                assert_eq!(open, g.state.flags.contains("coalition"), "seed {seed}");
            }
        });
        for b in g.state.byelections.iter().filter(|b| !b.contested()) {
            assert_eq!(b.votes[0], 0);
            assert!(b.reckoning().is_empty());
            assert_eq!(b.yours[1] + 1, b.yours[0]);
            if b.held() {
                assert_eq!(b.government[0], b.government[1]);
            }
            aside += 1;
        }
    }
    assert!(aside > 0, "no seed stood aside");
}

#[test]
fn losing_a_majority_doesnt_bring_you_down() {
    let content = Arc::new(content());
    let mut saved = 0;
    for seed in 0..400 {
        let g = play(&content, seed, 1, |_| ());
        for b in &g.state.byelections {
            let lost = b.government[0] >= b.majority && b.government[1] < b.majority;
            assert_eq!(b.independent, lost);
            let says = b.arithmetic(&content).contains("independent");
            assert_eq!(says, lost);
            saved += u32::from(lost);
        }
    }
    assert!(saved > 0, "no seed lost its majority");
}

#[test]
fn none_in_a_scenario_with_a_goal_or_when_switched_off() {
    let base = content();
    let goal = (base.scenarios.iter())
        .find(|s| s.goal.is_some() && s.quarters.is_none_or(|q| q >= 8))
        .map(|s| s.id.clone())
        .expect("a long scenario with a goal");
    let scenario = Arc::new(base.with_scenario(&goal).expect("scenario"));
    let off = Arc::new(content().without_byelections());
    assert_ne!(off.version(), content().version());
    for c in [scenario, off] {
        for seed in 0..10 {
            assert!(play(&c, seed, 0, |_| ()).state.byelections.is_empty());
        }
    }
}
