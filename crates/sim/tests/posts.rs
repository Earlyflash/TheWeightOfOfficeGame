//! Papers and the ministers they name (#645): the game's own content, with
//! the cabinet changed under it.

use sim::content::Requirements;
use sim::validate::{Severity, validate};
use sim::{Content, Game, ReshuffleError};
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn game() -> Game {
    Game::new(Arc::new(content()), 153)
}

/// `g` with `dilemma` on the desk.
fn desk(g: &mut Game, dilemma: &str) {
    g.state.evening.clear();
    g.state.current = Some(dilemma.to_string());
}

/// Bring `dilemma` to the desk as a paper that is due, as the turn moves on
/// from an ordinary one. Whether it came up at once.
fn comes_up(g: &mut Game, dilemma: &str) -> bool {
    // The queue is private: go through the state as saved.
    let mut state = serde_json::to_value(&g.state).unwrap();
    state["queued"] = serde_json::json!([[g.state.turn + 1, dilemma]]);
    g.state = serde_json::from_value(state).unwrap();
    desk(g, "port_strike");
    g.choose(2).unwrap();
    g.state.current.as_deref() == Some(dilemma)
}

fn original(g: &Game, seat: &str) -> String {
    g.content.advisor(seat).unwrap().name.clone()
}

#[test]
fn the_inquiry_names_whoever_is_chief_of_staff_now() {
    let mut g = game();
    desk(&mut g, "port_strike");
    g.reshuffle("chief_of_staff").unwrap();
    let now = g.minister_name("chief_of_staff").to_string();
    assert_ne!(now, original(&g, "chief_of_staff"));
    desk(&mut g, "inquiry_report");
    let text = g.briefing().join(" ");
    assert!(text.contains(&now) && !text.contains("Fenn"), "{text}");
    // Making them resign removes the person the paper named.
    let r = g.choose(2).unwrap();
    let surname = now.rsplit(' ').next().unwrap();
    assert!(r.outcome.starts_with(surname), "{}", r.outcome);
    let gone = r.cabinet.iter().find(|c| c.resigned).unwrap();
    assert_eq!(gone.advisor, "chief_of_staff");
    assert_ne!(g.minister_name("chief_of_staff"), now);
}

#[test]
fn a_paper_about_a_person_waits_for_nobody_else() {
    // The villa is Wilk's: not his successor's, nor whoever swaps with him.
    let about = |g: &Game| {
        g.content
            .dilemma("inquiry_report")
            .unwrap()
            .requires
            .clone()
    };
    let mut g = game();
    assert!(g.meets(&about(&g)));
    assert!(comes_up(&mut g, "inquiry_report"));

    let mut g = game();
    desk(&mut g, "port_strike");
    g.reshuffle("agriculture").unwrap();
    assert!(!g.meets(&about(&g)));
    assert!(g.out_of_post("agriculture"));
    assert!(!comes_up(&mut g, "inquiry_report"));

    let mut g = game();
    desk(&mut g, "port_strike");
    g.swap("agriculture", "labour").unwrap();
    assert!(!g.in_post("agriculture") && !g.in_post("labour"));
    assert!(!g.out_of_post("agriculture"), "still in the cabinet");
    // Even one you slept on.
    g.state.deferred.insert("minister_scandal".into());
    assert!(!comes_up(&mut g, "minister_scandal"));
}

#[test]
fn a_minister_stays_while_a_paper_about_them_is_on_the_desk() {
    let mut g = game();
    desk(&mut g, "minister_scandal");
    assert_eq!(g.can_reshuffle("agriculture"), Err(ReshuffleError::OnDesk));
    assert_eq!(
        g.can_swap("labour", "agriculture"),
        Err(ReshuffleError::OnDesk)
    );
    assert_eq!(g.can_reshuffle("labour"), Ok(()));
}

#[test]
fn late_news_names_the_minister_of_the_day() {
    let mut g = game();
    desk(&mut g, "bombing_plot");
    let then = g.minister_name("interior").to_string();
    g.choose(2).unwrap();
    let surname = then.rsplit(' ').next().unwrap();
    let state = serde_json::to_value(&g.state).unwrap();
    let news = state["scheduled"].to_string();
    assert!(news.contains(&format!("{surname}'s request is read out")));
    // The news still means them once they have gone.
    desk(&mut g, "port_strike");
    g.reshuffle("interior").unwrap();
    let state = serde_json::to_value(&g.state).unwrap();
    assert_eq!(state["scheduled"].to_string(), news);
}

/// Every text of every paper, with every seat in the hands of a successor,
/// names nobody from `world.toml`, or can't come up.
#[test]
fn no_paper_names_a_minister_who_has_left() {
    let mut g = game();
    let seats: Vec<String> = (g.content.world.advisors.iter())
        .map(|a| a.id.clone())
        .collect();
    for s in &seats {
        g.state.appointed.insert(s.clone(), 1);
        g.state.sacked.push(sim::game::Sacking {
            turn: 0,
            advisor: s.clone(),
            holder: 0,
            name: original(&g, s),
        });
    }
    let surnames: Vec<String> = (seats.iter())
        .map(|s| original(&g, s).rsplit(' ').next().unwrap().to_string())
        .collect();
    let papers: Vec<_> = g.content.dilemmas.clone();
    let mut shown = 0;
    for d in papers {
        let needs = Requirements {
            in_post: d.requires.in_post.clone(),
            out_of_post: d.requires.out_of_post.clone(),
            ..Default::default()
        };
        if !g.meets(&needs) || !d.requires.out_of_post.is_empty() {
            continue;
        }
        shown += 1;
        desk(&mut g, &d.id);
        let mut said = vec![d.title.clone()];
        said.extend(g.briefing());
        for o in &d.options {
            said.push(o.label.clone());
            said.push(g.name_ministers(&o.outcome));
        }
        for text in said {
            assert!(!text.contains("{minister") && !text.contains("{surname"));
            for n in &surnames {
                assert!(!text.contains(n.as_str()), "{}: {text}", d.id);
            }
        }
    }
    assert!(shown > 100);
}

#[test]
fn the_validator_wants_a_guard_or_a_placeholder() {
    let mut c = content();
    let errors = |c: &Content| -> Vec<String> {
        (validate(c).into_iter())
            .filter(|i| i.severity == Severity::Error)
            .map(|i| format!("{}: {}", i.location, i.message))
            .collect()
    };
    assert_eq!(errors(&c), Vec::<String>::new());
    let d = c
        .dilemmas
        .iter_mut()
        .find(|d| d.id == "port_strike")
        .unwrap();
    d.text = "Petra Halloran waits.".into();
    d.title = "{surname:labour} waits".into();
    d.options[0].outcome = "{minister:sport} waits.".into();
    d.options[1].outcome = "Nell Arvane waits.".into();
    d.requires.in_post = vec!["finance".into(), "sport".into()];
    let e = errors(&c).join("\n");
    for want in [
        "text: names Petra Halloran",
        "title: a minister's placeholder isn't filled in here",
        "options.outcome: placeholder for an unknown minister",
        "names Nell Arvane, who may never take office",
        "requires.in_post: unknown minister 'sport'",
    ] {
        assert!(e.contains(want), "no '{want}' in:\n{e}");
    }
    let d = c
        .dilemmas
        .iter_mut()
        .find(|d| d.id == "port_strike")
        .unwrap();
    d.requires.in_post = vec!["labour".into()];
    assert!(!errors(&c).join("\n").contains("names Petra Halloran"));
}
