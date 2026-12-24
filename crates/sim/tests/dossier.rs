//! The handover file (#446): notes on the starting ministers, right about
//! `accuracy` of the time, and never part of the simulation.

use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::path::Path;
use std::sync::Arc;

fn content() -> Content {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Content::load_dir(dir).expect("shipped content loads")
}

fn errors(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

#[test]
fn one_note_per_starting_minister_and_the_same_for_a_seed() {
    let c = Arc::new(content());
    for seed in 0..50 {
        let notes = Game::new(Arc::clone(&c), seed).dossier();
        assert_eq!(notes, Game::new(Arc::clone(&c), seed).dossier());
        let seats: Vec<&str> = notes.iter().map(|n| n.advisor.as_str()).collect();
        let all: Vec<&str> = c.world.advisors.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(seats, all);
        assert!(notes.iter().all(|n| !n.text.contains('{')));
    }
    let texts = |seed| {
        let notes = Game::new(Arc::clone(&c), seed).dossier();
        notes.into_iter().map(|n| n.text).collect::<Vec<_>>()
    };
    assert_ne!(texts(1), texts(2));
}

#[test]
fn notes_are_right_about_as_often_as_accuracy_says() {
    let c = Arc::new(content());
    let d = c.world.dossier.as_ref().unwrap();
    let (mut right, mut agenda, mut all) = (0, 0, 0);
    for seed in 0..1000 {
        let game = Game::new(Arc::clone(&c), seed);
        for n in game.dossier() {
            // The truth beside each note is the minister's own.
            assert_eq!(n.agenda, game.agenda(&n.advisor));
            assert_eq!(n.honesty, game.seat_honesty(&n.advisor));
            // And the line really is one of that band's or agenda's.
            let lines = if n.about_agenda {
                &d.agenda[&n.agenda]
            } else {
                &d.honesty[&n.band]
            };
            let pool = if n.right { &lines.right } else { &lines.wrong };
            let fill = |l: &String| {
                l.replace("{name}", &n.name)
                    .replace("{department}", &n.department)
            };
            assert!(pool.iter().any(|l| fill(l) == n.text), "{n:?}");
            right += u32::from(n.right);
            agenda += u32::from(n.about_agenda);
            all += 1;
        }
    }
    let rate = f64::from(right) / f64::from(all);
    assert!((rate - d.accuracy).abs() < 0.03, "right {rate}");
    let share = f64::from(agenda) / f64::from(all);
    assert!((share - 0.5).abs() < 0.03, "about agendas {share}");
}

#[test]
fn a_note_stays_with_its_minister_and_successors_have_none() {
    let c = Arc::new(content());
    let mut g = Game::new(Arc::clone(&c), 5);
    let finance = g.dossier_note("finance").unwrap();
    let health = g.dossier_note("health").unwrap();
    let file = g.dossier();
    g.swap("finance", "health").unwrap();
    assert_eq!(g.dossier_note("health"), Some(finance));
    assert_eq!(g.dossier_note("finance"), Some(health));

    let mut g = Game::new(c, 5);
    g.reshuffle("finance").unwrap();
    assert_eq!(g.dossier_note("finance"), None);
    assert_eq!(g.dossier(), file, "the file itself never changes");
}

#[test]
fn reading_the_file_leaves_the_game_alone() {
    let c = Arc::new(content());
    let mut a = Game::new(Arc::clone(&c), 11);
    let mut b = Game::new(c, 11);
    for _ in 0..3 {
        let _ = a.dossier();
        a.choose(0).unwrap();
        b.choose(0).unwrap();
    }
    assert_eq!(a.state.values, b.state.values);
    assert_eq!(a.state.current, b.state.current);
}

#[test]
fn the_validator_checks_the_notes() {
    use sim::content::Agenda;
    use sim::dossier::{Band, DossierConfig};
    assert_eq!(errors(&content()), Vec::<String>::new());
    type Break = fn(&mut DossierConfig);
    let cases: [(Break, &str); 6] = [
        (|d| d.accuracy = 1.5, "accuracy 1.5"),
        (|d| d.high_from = 10, "in order"),
        (
            |d| d.honesty.get_mut(&Band::Low).unwrap().right.clear(),
            "honesty.low needs at least one right",
        ),
        (
            |d| {
                d.agenda.remove(&Agenda::Plotter);
            },
            "agenda.plotter needs at least one wrong",
        ),
        (
            |d| d.honesty.get_mut(&Band::High).unwrap().right[0] = "Ask {minister}.".into(),
            "unknown placeholder",
        ),
        (
            |d| d.agenda.get_mut(&Agenda::Loyalist).unwrap().wrong[0] = "New line.".into(),
            "gives itself away",
        ),
    ];
    for (break_it, want) in cases {
        let mut c = content();
        break_it(c.world.dossier.as_mut().unwrap());
        let found = errors(&c);
        assert!(found.iter().any(|e| e.contains(want)), "{want}: {found:?}");
    }
    let mut c = content();
    c.world.dossier = None;
    assert_eq!(errors(&c), Vec::<String>::new());
    assert!(Game::new(Arc::new(c), 1).dossier().is_empty());
}
