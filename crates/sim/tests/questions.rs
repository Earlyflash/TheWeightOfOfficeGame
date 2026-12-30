//! Question time (#208): three questions in the chamber, answered in one of
//! three tones, judged on the true figures.

use sim::validate::{Severity, validate};
use sim::{Action, Content, Game, Replay, SaveGame, Tone};
use std::collections::BTreeSet;
use std::sync::Arc;

fn content() -> Content {
    Content::load_dir(sim::find_content_dir().expect("content dir")).expect("content loads")
}

/// The first game on or after `seed` whose chamber sits, at that point.
fn sitting(c: &Arc<Content>, seed: u64) -> Game {
    for seed in seed..seed + 100 {
        let mut g = Game::new(Arc::clone(c), seed);
        while !g.is_over() && g.forming_government().is_none() && g.state.turn < 9 {
            if g.question().is_some() {
                return g;
            }
            g.choose(0).unwrap();
        }
    }
    panic!("no question time in 100 games");
}

/// Play on by the first option, answering in `tone` whenever asked.
fn play_on(g: &mut Game, tone: Tone) {
    while !g.is_over() {
        if g.forming_government().is_some() {
            let deal = g.default_government();
            g.form_government(deal).unwrap();
            continue;
        }
        while g.question().is_some() {
            g.answer(tone).unwrap();
        }
        g.choose(0).unwrap();
    }
}

fn rng(g: &Game) -> serde_json::Value {
    serde_json::to_value(&g.state).unwrap()["rng"].clone()
}

#[test]
fn three_questions_on_three_briefs_and_no_turn_taken() {
    let c = Arc::new(content());
    let mut g = sitting(&c, 0);
    let (turn, before) = (g.state.turn, rng(&g));
    let mut briefs = BTreeSet::new();
    for n in 1..=3 {
        let q = g.question().unwrap();
        assert_eq!((q.number, q.of), (n, 3));
        briefs.insert(q.def.minister.clone());
        assert!(g.sketch().is_none());
        g.answer(Tone::Deflect).unwrap();
    }
    assert_eq!(briefs.len(), 3);
    assert!(g.question().is_none() && g.answer(Tone::Attack).is_err());
    assert!(!g.sketch().unwrap().contains('{'));
    assert_eq!(g.state.turn, turn);
    assert_eq!(rng(&g), before, "it has a random stream of its own");
}

/// Answer the first question in `tone` with every meter at `level`.
fn answer_at(level: i32, tone: Tone) -> (Game, sim::Answered, i32) {
    let mut g = sitting(&Arc::new(content()), 0);
    for v in g.state.values.values_mut() {
        *v = level;
    }
    let seat = g.question().unwrap().def.minister.clone();
    let before = g.confidence(&seat);
    let a = g.answer(tone).unwrap();
    let moved = g.confidence(&seat) - before;
    (g, a, moved)
}

#[test]
fn a_landing_depends_on_whether_the_question_was_fair() {
    let press = |a: &sim::Answered| a.consequences.iter().map(|c| c.delta).sum::<i32>();
    let (_, a, moved) = answer_at(20, Tone::Attack);
    assert!(a.asked.fair && press(&a) < 0 && moved == 0, "{a:?}");
    let (_, a, moved) = answer_at(90, Tone::Attack);
    assert!(!a.asked.fair && press(&a) == 0 && moved > 0, "{a:?}");
    let (g, a, moved) = answer_at(20, Tone::Concede);
    assert!(a.asked.fair && press(&a) > 0 && moved < 0, "{a:?}");
    let def = g.content.question(&a.asked.question).unwrap();
    assert_eq!(a.truth, def.truth);
    if let Some(f) = &def.concede_flag {
        assert!(g.state.flags.contains(f));
    }
    let (g, a, _) = answer_at(90, Tone::Deflect);
    assert!(press(&a) == 0 && g.state.flags.iter().all(|f| !f.starts_with("conceded_")));
}

#[test]
fn dodging_twice_is_noticed_and_nobody_resigns_over_an_answer() {
    let mut g = sitting(&Arc::new(content()), 0);
    let press = g.value("press");
    g.answer(Tone::Deflect).unwrap();
    assert_eq!(g.value("press"), press);
    g.answer(Tone::Deflect).unwrap();
    assert!(g.value("press") < press);
    let floor = g.content.world.cabinet.resign_below + 1;
    for c in g.state.confidence.values_mut() {
        *c = floor + 1;
    }
    g.answer(Tone::Concede).unwrap();
    assert!(g.state.confidence.values().all(|c| *c >= floor));
}

#[test]
fn a_minister_who_shades_the_figures_misleads_you_here_too() {
    let c = Arc::new(content());
    let mut misled = 0;
    for seed in 0..60 {
        let mut g = sitting(&c, seed);
        while let Some(q) = g.question() {
            let scoffs = c.world.question_time.scoffs.values();
            let said_unfair = scoffs.into_iter().any(|l| l.trim() == q.note);
            let a = g.answer(Tone::Deflect).unwrap();
            assert_eq!(said_unfair == a.asked.fair, !a.misled.is_empty(), "{a:?}");
            misled += u32::from(!a.misled.is_empty());
        }
    }
    assert!(misled > 0, "every note in 60 games was right");
}

#[test]
fn it_waits_for_a_quiet_evening_and_never_repeats_itself_too_soon() {
    let c = Arc::new(content());
    let cfg = &c.world.question_time;
    let mut evenings = 0;
    for seed in 0..40 {
        let mut g = Game::new(Arc::clone(&c), seed);
        play_on(&mut g, Tone::Attack);
        let asked = &g.state.asked;
        for (i, a) in asked.iter().enumerate() {
            assert!(a.turn >= cfg.first_turn);
            let earlier = asked[..i].iter().rev().find(|b| b.question == a.question);
            assert!(earlier.is_none_or(|b| a.turn - b.turn >= cfg.again_after));
        }
        let turns: Vec<u32> = asked
            .iter()
            .map(|a| a.turn)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        assert!(turns.windows(2).all(|w| w[1] - w[0] >= cfg.every));
        evenings += turns.len();
    }
    assert!(evenings > 40, "only {evenings} question times in 40 games");
}

#[test]
fn saves_and_replays_keep_the_answers() {
    let c = Arc::new(content());
    let mut g = sitting(&c, 5);
    g.answer(Tone::Concede).unwrap();
    // Saved between two questions, it goes on with the same one.
    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let back = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(back.state.asked, g.state.asked);
    assert_eq!(
        back.question().unwrap().def.id,
        g.question().unwrap().def.id
    );
    play_on(&mut g, Tone::Attack);
    let mut replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
    let again = replay.run(Arc::clone(&c)).unwrap();
    assert_eq!(again.state.asked, g.state.asked);
    assert_eq!(again.state.values, g.state.values);
    for a in &mut replay.actions {
        if let Action::Answer { question, .. } = a {
            *question = "another".into();
        }
    }
    assert!(replay.run(c).is_err());
}

#[test]
fn switched_off_nobody_asks() {
    let c = Arc::new(content().with_question_time(false));
    assert_ne!(c.version(), content().version());
    let mut g = Game::new(c, 3);
    play_on(&mut g, Tone::Attack);
    assert!(g.state.asked.is_empty() && !g.to_save().to_json().contains("\"asked\":"));
}

#[test]
fn the_validator_catches_bad_questions() {
    let broken = |change: fn(&mut sim::questions::QuestionTime), want: &str| {
        let mut c = content();
        change(&mut c.world.question_time);
        let found = validate(&c);
        assert!(
            (found.iter()).any(|i| i.severity == Severity::Error && i.message.contains(want)),
            "nothing about '{want}'"
        );
    };
    broken(
        |q| q.question[0].minister = "nobody".into(),
        "unknown minister",
    );
    broken(|q| q.question[0].untruth.clear(), "untruth");
    broken(|q| q.question[1].id = q.question[0].id.clone(), "unique");
    broken(|q| q.question[0].weight = 0, "weight");
    broken(|q| q.question[0].text = "x".repeat(300), "over 210");
    broken(|q| q.question[0].requires.flags.push("typo".into()), "typo");
    broken(|q| q.concede.fair.why.clear(), "no why");
    broken(|q| q.concede.fair.cabinet_why.clear(), "cabinet_why");
    broken(|q| drop(q.warns.remove("loyal")), "no line for 'loyal'");
    broken(|q| q.sketch.steady.clear(), "every line needs text");
    broken(|q| q.question.truncate(5), "two evenings");
}
