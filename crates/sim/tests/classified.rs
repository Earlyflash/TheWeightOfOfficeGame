//! Secret briefings (#632): the country sees the decision but not the
//! reason, which may come out later, never, or because you told it.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::validate::{Severity, validate};
use sim::{Content, Game, Government};
use std::sync::Arc;

const ID: &str = "three_ships";
const TURN_AWAY: usize = 0;
const PAPERWORK: usize = 1;
const DOCK: usize = 2;
const TELL: usize = 3;

fn dir() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")
}

fn content() -> Arc<Content> {
    Arc::new(Content::load_dir(dir()).expect("content loads"))
}

/// The game's content with a change to the ships' dilemma.
fn changed(change: impl FnOnce(&mut sim::content::Dilemma)) -> Content {
    let mut c = Content::load_dir(dir()).expect("content loads");
    change(c.dilemmas.iter_mut().find(|d| d.id == ID).unwrap());
    c
}

/// The turn the ships are on the desk, well before the first election.
const TURN: u32 = 5;

/// A game with the ships on the desk.
fn with_ships(c: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.state.turn = TURN;
    g.state.current = Some(ID.into());
    g.state.seen.insert(ID.into(), TURN);
    g
}

/// Play on, taking first options, for `turns` turns or until it is over.
fn play_on(g: &mut Game, turns: usize) -> Vec<sim::game::TurnReport> {
    let mut out = Vec::new();
    for _ in 0..turns {
        if g.state.forming {
            g.form_government(Government::Opposition).unwrap();
        }
        if g.is_over() {
            break;
        }
        let pick = g.available_options()[0].0;
        out.push(g.choose(pick).unwrap());
    }
    out
}

/// The news line that gives the reason, if it has come.
fn revelation(g: &Game) -> Option<&sim::game::LogEntry> {
    let d = g.content.dilemma(ID).unwrap();
    let known = d.classified.as_ref().unwrap().revealed.trim();
    g.state.log.iter().find(|e| e.text.starts_with(known))
}

#[test]
fn every_option_plays_through() {
    let c = content();
    let d = c.dilemma(ID).unwrap();
    for (i, o) in d.options.iter().enumerate() {
        let mut g = with_ships(&c, 5);
        let r = g.choose(i).unwrap();
        for m in o.at_once().keys().filter(|m| c.meter_ref(m).is_some()) {
            let said = r.consequences.iter().find(|x| x.meter == *m);
            // A meter already at the end of its scale can't move.
            assert!(said.is_none_or(|x| !x.why.is_empty()), "{i} {m}");
        }
        match &o.unexplained {
            Some(u) => {
                assert!(r.outcome.ends_with(u.text.trim()), "{}", r.outcome);
                assert!(g.state.flags.contains(&secret_flag(ID)));
                assert!(!g.state.flags.contains(SOURCE_BURNED));
            }
            None => assert_eq!(i, TELL),
        }
        play_on(&mut g, 5);
    }
}

#[test]
fn the_reason_comes_out_or_never_does() {
    let c = content();
    let d = c.dilemma(ID).unwrap();
    let after = d.classified.as_ref().unwrap().comes_out.in_turns;
    let (mut out, mut never) = (0, 0);
    for seed in 0..60 {
        for option in [TURN_AWAY, PAPERWORK, DOCK] {
            let mut g = with_ships(&c, seed);
            g.choose(option).unwrap();
            let origin = g.state.kept[0].origin.clone();
            assert!(g.kept_from_public(&origin).is_some());
            let reports = play_on(&mut g, after as usize + 1);
            let text = d.options[option].comes_out.as_ref().unwrap().text.trim();
            match (g.state.kept[0].due, revelation(&g)) {
                (Some(due), Some(news)) => {
                    out += 1;
                    assert_eq!((due, news.turn), (TURN + after, TURN + after));
                    assert!(news.text.ends_with(text));
                    assert_eq!(news.origin.as_ref(), Some(&origin));
                    assert!(!news.changes.is_empty());
                    let told = |e: &sim::game::LogEntry| e.text == news.text;
                    assert!(reports.iter().any(|r| r.events.iter().any(told)));
                    assert!(!g.state.flags.contains(&secret_flag(ID)));
                    assert!(g.kept_from_public(&origin).is_none());
                }
                (None, None) => {
                    never += 1;
                    assert!(g.state.flags.contains(&secret_flag(ID)));
                    assert!(g.kept_from_public(&origin).is_some());
                }
                // The game stopped before it was due.
                (Some(due), None) => assert!(g.state.turn < due),
                (None, Some(_)) => panic!("came out though it never should"),
            }
        }
    }
    assert!(out > 20 && never > 20, "{out} out, {never} never");
}

#[test]
fn telling_the_country_leaves_nothing_to_come_out() {
    let c = content();
    for seed in 0..20 {
        let mut g = with_ships(&c, seed);
        g.choose(TELL).unwrap();
        assert!(g.state.flags.contains(SOURCE_BURNED));
        assert!(!g.state.flags.contains(&secret_flag(ID)));
        assert!(g.state.kept.is_empty());
        play_on(&mut g, 6);
        assert!(revelation(&g).is_none());
    }
}

#[test]
fn a_secret_briefing_never_moves_the_games_dice() {
    let open = Arc::new(changed(|d| d.classified = None));
    let dice = |c: &Arc<Content>| {
        let mut g = with_ships(c, 3);
        g.choose(TURN_AWAY).unwrap();
        let save: serde_json::Value = serde_json::from_str(&g.to_save().to_json()).unwrap();
        save["state"]["rng"].clone()
    };
    assert!(!dice(&open).is_null());
    assert_eq!(dice(&open), dice(&content()));
}

/// Papers, street voices and questions, while the reason is a secret.
#[test]
fn nothing_the_public_reads_gives_the_reason() {
    let c = content();
    let hush = &c.dilemma(ID).unwrap().classified.as_ref().unwrap().hush;
    let clean = |text: &str| {
        let low = text.to_lowercase();
        assert!(!hush.iter().any(|w| low.contains(w.as_str())), "{text}");
        assert!(!low.contains("test the grain"), "{text}");
        assert!(!low.contains("blame the paperwork"), "{text}");
    };
    let mut asked = 0;
    for seed in 0..60 {
        for option in [TURN_AWAY, PAPERWORK, DOCK] {
            let mut g = with_ships(&c, seed);
            // Every mood the papers can be in.
            let press = [15, 50, 85][seed as usize % 3];
            g.state.values.insert("press".into(), press);
            let r = g.choose(option).unwrap();
            assert_eq!(r.papers.len(), 2);
            let own = &c.dilemma(ID).unwrap().options[option];
            for p in &r.papers {
                clean(&p.headline);
                clean(&p.opening);
                let theirs = [&own.headline_left, &own.headline_right];
                assert!(theirs.iter().any(|h| h.as_deref() == Some(&*p.headline)));
            }
            for v in g.street_voices(&r) {
                clean(&v.line.text);
            }
            while let Some(q) = g.question() {
                asked += usize::from(q.def.id == "ships_sent_away");
                for t in [&q.def.text, &q.def.deflect, &q.def.attack, &q.def.concede] {
                    clean(t);
                }
                g.answer(sim::questions::Tone::Concede).unwrap();
            }
        }
    }
    assert!(asked > 0, "the opposition asks about the ships");
}

#[test]
fn the_history_books_open_a_secret_that_was_kept() {
    let c = content();
    let mut opened = 0;
    for seed in 0..40 {
        let mut g = with_ships(&c, seed);
        g.choose(TURN_AWAY).unwrap();
        play_on(&mut g, 40);
        if !g.is_over() {
            continue;
        }
        let kept = g.state.flags.contains(&secret_flag(ID));
        for a in sim::legacy::legacy(&g) {
            let opened = |p: &String| p.to_lowercase().contains("papers") && p.contains("at Selm");
            let told = a.paragraphs.iter().any(opened);
            assert_eq!(told, kept, "{}: {:?}", a.title, a.paragraphs);
        }
        opened += usize::from(kept);
    }
    assert!(opened > 0);
}

#[test]
fn a_half_written_secret_is_rejected() {
    type Change = fn(&mut sim::content::Dilemma);
    let cases: [(&str, Change); 12] = [
        ("needs `unexplained`", |d| d.options[0].unexplained = None),
        ("needs `comes_out`", |d| d.options[0].comes_out = None),
        ("needs `headline`", |d| d.options[0].headline = None),
        ("needs `headline`", |d| d.options[1].headline_left = None),
        ("needs `headline`", |d| d.options[2].headline_right = None),
        ("gives the secret away: 'mould'", |d| {
            d.options[0].headline = Some("Mouldy grain turned away".into());
        }),
        ("no `why`", |d| {
            let u = d.options[0].unexplained.as_mut().unwrap();
            u.why.clear();
        }),
        ("in both `effects` and `unexplained`", |d| {
            d.options[0].effects.insert("press".into(), -1);
        }),
        ("are for an option that keeps", |d| {
            d.options[0].tells = true
        }),
        ("`tells` is for", |d| d.classified = None),
        ("must list the words", |d| {
            d.classified.as_mut().unwrap().hush.clear();
        }),
        ("only the reason is hidden", |d| d.options[0].secret = true),
    ];
    let fine = validate(&changed(|_| {}));
    assert!(fine.iter().all(|i| i.severity != Severity::Error));
    for (want, change) in cases {
        let issues = validate(&changed(change));
        assert!(
            issues
                .iter()
                .any(|i| i.severity == Severity::Error && i.message.contains(want)),
            "{want}: {issues:?}"
        );
    }
}
