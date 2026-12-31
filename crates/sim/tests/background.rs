//! "Who you were before" (#575): a past that opens some options, closes
//! others and shifts where a career starts.

use sim::validate::{Severity, validate};
use sim::{Content, Game, Replay, SaveGame};
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn with(c: &Content, id: &str) -> Arc<Content> {
    Arc::new(c.with_background(id).expect("a real background"))
}

/// Play `turns` turns (or to the end) with a varied policy.
fn play(g: &mut Game, turns: u32) {
    while !g.is_over() && g.state.turn < turns {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[(g.state.turn as usize * 7 + g.state.seed as usize) % opts.len()].0;
        g.choose(pick).expect("valid choice");
    }
}

fn json(g: &Game) -> String {
    serde_json::to_string(&g.state).unwrap()
}

fn errors(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

/// The game's content with the first ordinary dilemma of `seed` changed: its
/// first option is closed to doctors and its last only open to officers.
fn gated(seed: u64) -> Content {
    let mut c = content();
    let id = Game::new(Arc::new(c.clone()), seed).state.current.unwrap();
    let d = c.dilemmas.iter_mut().find(|d| d.id == id).unwrap();
    let reason = |id: &str, why: &str| [(id.to_string(), why.to_string())].into();
    d.options[0].closed_to = reason("doctor", "You took an oath.");
    d.options.last_mut().unwrap().open_to = reason("army_officer", "You know the generals.");
    c
}

#[test]
fn there_are_four_and_each_starts_as_told() {
    let c = content();
    assert_eq!(c.leader_choices.background.len(), 4);
    let plain = Game::new(Arc::new(c.clone()), 3);
    for b in &c.leader_choices.background {
        let g = Game::new(with(&c, &b.id), 3);
        assert_eq!(g.state.background.as_deref(), Some(b.id.as_str()));
        assert!(g.state.flags.contains(&format!("was_{}", b.id)));
        for m in c.meters() {
            let by = b.start.get(&m.id).copied().unwrap_or(0);
            assert_eq!(g.value(&m.id), plain.value(&m.id) + by, "{}", m.id);
        }
        for a in &c.world.advisors {
            let by = b.confidence.get(&a.id).copied().unwrap_or(0);
            assert_eq!(g.confidence(&a.id), plain.confidence(&a.id) + by);
        }
        let told =
            |e: &sim::game::LogEntry| e.text.starts_with(&b.story) && e.text.contains(&b.aim);
        assert!(g.state.log.iter().any(told));
        let l = c.leanings(b);
        assert_eq!((l.warmer.len(), l.cooler.len()), (2, 2), "{}", b.id);
    }
}

#[test]
fn no_background_leaves_no_trace() {
    let c = content();
    let mut before = c.clone();
    before.leader_choices.background.clear();
    for seed in 0..10 {
        let mut a = Game::new(Arc::new(c.clone()), seed);
        let mut b = Game::new(Arc::new(before.clone()), seed);
        play(&mut a, u32::MAX);
        play(&mut b, u32::MAX);
        assert_eq!(json(&a), json(&b), "seed {seed}");
        assert!(!json(&a).contains("\"background\""));
    }
    assert!(c.with_background("astronaut").is_none());
}

#[test]
fn saves_and_replays_keep_the_background() {
    let c = Arc::new(content());
    for b in &c.leader_choices.background {
        let mut g = Game::new(with(&c, &b.id), 11);
        play(&mut g, 6);
        // Both load into the plain content, or into another past's.
        for into in [Arc::clone(&c), with(&c, "doctor")] {
            let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
            let mut back = Game::from_save(Arc::clone(&into), save).unwrap();
            assert_eq!(json(&back), json(&g));
            assert_eq!(back.content.background, g.state.background);
            play(&mut back, 9);
            let mut on = Game::from_save(Arc::clone(&c), g.to_save()).unwrap();
            play(&mut on, 9);
            assert_eq!(json(&back), json(&on));

            let replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
            assert_eq!(json(&replay.run(into).unwrap()), json(&g));
        }
    }
    // A plain save stays plain whatever content it is loaded into.
    let save = Game::new(Arc::clone(&c), 11).to_save();
    let g = Game::from_save(with(&c, "doctor"), save).unwrap();
    assert_eq!(g.content.background, None);
}

#[test]
fn a_background_goes_with_a_scenario() {
    let c = content();
    let sc = &c.scenarios[1].id;
    let plain = Game::new(Arc::new(c.with_scenario(sc).unwrap()), 5);
    let one = c.with_background("doctor").unwrap().with_scenario(sc);
    let two = c.with_scenario(sc).unwrap().with_background("doctor");
    for c in [one, two] {
        let g = Game::new(Arc::new(c.unwrap()), 5);
        assert_eq!(g.value("retirees"), plain.value("retirees") + 6);
        let back = Game::from_save(Arc::new(content()), g.to_save()).unwrap();
        assert_eq!(json(&back), json(&g));
    }
}

/// Options, as (dilemma, option index).
type Options = Vec<(String, usize)>;

/// The options a background opens and the ones it closes.
fn touched(c: &Content, id: &str) -> (Options, Options) {
    let find = |on: fn(&sim::Choice) -> &std::collections::BTreeMap<String, String>| {
        (c.dilemmas.iter())
            .flat_map(|d| (d.options.iter().enumerate()).map(move |(i, o)| (d, i, o)))
            .filter(|(_, _, o)| on(o).contains_key(id))
            .map(|(d, i, _)| (d.id.clone(), i))
            .collect()
    };
    (find(|o| &o.open_to), find(|o| &o.closed_to))
}

#[test]
fn every_past_opens_five_options_and_closes_one() {
    let c = content();
    for b in &c.leader_choices.background {
        let (open, closed) = touched(&c, &b.id);
        assert_eq!((open.len(), closed.len()), (5, 1), "{}", b.id);
        // The random bot takes each of them, and never a closed one.
        let r = sim::balance::run(with(&c, &b.id), sim::balance::Policy::Random, 400, 5);
        for (d, i) in &open {
            assert!(r.dilemmas[d].pick_share[*i] > 0.0, "{}: {d}", b.id);
        }
        let (d, i) = &closed[0];
        assert!(r.dilemmas[d].fired > 0 && r.dilemmas[d].pick_share[*i] == 0.0);
    }
}

#[test]
fn the_history_books_judge_every_private_aim_once() {
    let c = content();
    let aims = |g: &Game| -> Vec<String> {
        let told = sim::legacy::fragments(g).into_iter();
        told.filter(|f| f.id.starts_with("aim_"))
            .map(|f| f.id.rsplit('_').next().unwrap().to_string())
            .collect()
    };
    for b in &c.leader_choices.background {
        let past = with(&c, &b.id);
        let mut seen = std::collections::BTreeMap::<String, u32>::new();
        for seed in 0..120 {
            let mut g = Game::new(Arc::clone(&past), seed);
            play(&mut g, u32::MAX);
            let told = aims(&g);
            assert_eq!(told.len(), 1, "{} seed {seed}: {told:?}", b.id);
            *seen.entry(told[0].clone()).or_default() += 1;
        }
        for how in ["met", "short", "broken"] {
            assert!(seen.contains_key(how), "{} never {how}: {seen:?}", b.id);
        }
    }
    let mut plain = Game::new(Arc::new(c), 3);
    play(&mut plain, u32::MAX);
    assert!(aims(&plain).is_empty());
}

#[test]
fn options_open_and_close_with_the_reason() {
    let c = gated(4);
    let all = c.dilemmas.iter().map(|d| d.options.len());
    assert!(all.min().unwrap() >= 2);
    let indices = |g: &Game| -> Vec<usize> {
        let options = g.available_options();
        options.iter().map(|(i, _)| *i).collect()
    };

    let mut doctor = Game::new(with(&c, "doctor"), 4);
    let n = doctor.current_dilemma().unwrap().options.len();
    assert!(!indices(&doctor).contains(&0) && !indices(&doctor).contains(&(n - 1)));
    let closed = doctor.closed_options();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].1, "You took an oath.");
    assert!(doctor.choose(0).is_err());

    let officer = Game::new(with(&c, "army_officer"), 4);
    assert!(indices(&officer).contains(&0) && indices(&officer).contains(&(n - 1)));
    assert!(officer.closed_options().is_empty());
    let (_, last) = *officer.available_options().last().unwrap();
    assert_eq!(officer.open_because(last), Some("You know the generals."));

    let nobody = Game::new(Arc::new(c), 4);
    assert!(indices(&nobody).contains(&0) && !indices(&nobody).contains(&(n - 1)));
    assert!(nobody.closed_options().is_empty());
}

#[test]
fn only_what_a_background_changes_counts_as_the_version() {
    let c = content();
    let edited = |f: fn(&mut sim::Background)| {
        let mut e = c.clone();
        f(&mut e.leader_choices.background[0]);
        e.set_scenarios(e.scenarios.clone());
        e.version().to_string()
    };
    assert_eq!(edited(|b| b.story = "Else.".into()), c.version());
    assert_ne!(
        edited(|b| *b.start.get_mut("workers").unwrap() += 1),
        c.version()
    );
    assert_eq!(with(&c, "doctor").version(), c.version());
}

#[test]
fn the_validator_holds_backgrounds_to_the_rules() {
    assert_eq!(errors(&content()), Vec::<String>::new());
    let broken = |f: fn(&mut Content), want: &str| {
        let mut c = content();
        f(&mut c);
        let found = errors(&c);
        assert!(found.iter().any(|e| e.contains(want)), "{want}: {found:?}");
    };
    fn past(c: &mut Content) -> &mut sim::Background {
        &mut c.leader_choices.background[0]
    }
    broken(|c| past(c).id = "doctor".into(), "unique snake_case");
    broken(|c| past(c).story.clear(), "needs a story");
    broken(|c| past(c).aim.clear(), "needs a aim");
    broken(
        |c| *past(c).start.get_mut("workers").unwrap() = 7,
        "start must add up to 0",
    );
    broken(
        |c| past(c).start = [("workers".into(), 9), ("business".into(), -9)].into(),
        "1 to 8 either way",
    );
    broken(
        |c| {
            past(c).start = [("workers".into(), 8), ("treasury".into(), -8)].into();
            c.scenarios[1].start.insert("treasury".into(), 10);
        },
        "treasury could start in danger",
    );
    broken(
        |c| past(c).start = [("workers".into(), 1), ("luck".into(), -1)].into(),
        "unknown meter 'luck'",
    );
    broken(
        |c| past(c).confidence = [("labour".into(), 1), ("nobody".into(), -1)].into(),
        "unknown advisor 'nobody'",
    );
    broken(
        |c| c.dilemmas[0].options[0].set_flags.push("was_king".into()),
        "only a background sets",
    );
    broken(
        |c| {
            let o = &mut c.dilemmas[0].options[0];
            o.open_to = [("astronaut".into(), "Space.".into())].into();
        },
        "unknown background 'astronaut'",
    );
    broken(
        |c| {
            let o = &mut c.dilemmas[0].options[0];
            o.closed_to = [("doctor".into(), " ".into())].into();
        },
        "the reason for 'doctor'",
    );
    broken(
        |c| {
            for o in &mut c.dilemmas[0].options {
                o.closed_to = [("doctor".into(), "No.".into())].into();
            }
        },
        "leaves fewer than 2 options without requirements to doctor",
    );
}

#[test]
fn a_leader_with_no_past_never_feels_the_options_they_cannot_see() {
    let c = content();
    let mut plain = c.clone();
    for d in &mut plain.dilemmas {
        d.options.retain(|o| o.open_to.is_empty());
    }
    let (c, plain) = (Arc::new(c), Arc::new(plain));
    for seed in 0..25 {
        let mut with = Game::new(c.clone(), seed);
        let mut without = Game::new(plain.clone(), seed);
        play(&mut with, 60);
        play(&mut without, 60);
        assert_eq!(json(&with), json(&without), "seed {seed}");
        let roads = |g: &Game| format!("{:?}", sim::path::decision_graph(g));
        assert_eq!(roads(&with), roads(&without), "seed {seed}");
    }
}
