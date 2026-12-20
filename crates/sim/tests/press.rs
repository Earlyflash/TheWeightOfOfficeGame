//! "The morning papers": two rival front pages on every decision.

use sim::content::Choice;
use sim::press::{self, Tone};
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Every headline of a game played by a seeded rotation.
fn headlines(content: &Arc<Content>, seed: u64) -> Vec<Vec<press::FrontPage>> {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut i = seed as usize;
    let mut out = Vec::new();
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[i % opts.len()].0;
        out.push(g.choose(pick).unwrap().papers);
        i += 1;
    }
    out
}

#[test]
fn press_content_is_valid() {
    let c = content();
    assert_eq!(c.press.paper.len(), 2, "press.toml loads two papers");
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location.starts_with("press"))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn every_decision_makes_both_front_pages() {
    let c = content();
    for seed in [1, 3, 7] {
        let all = headlines(&c, seed);
        assert!(!all.is_empty());
        for papers in &all {
            assert_eq!(papers.len(), 2);
            for p in papers {
                assert!(!p.headline.contains('{'), "unfilled: {}", p.headline);
            }
        }
    }
}

#[test]
fn the_same_seed_prints_the_same_papers() {
    let c = content();
    assert_eq!(headlines(&c, 5), headlines(&c, 5));
}

#[test]
fn rival_papers_split_on_a_partisan_choice() {
    let c = content();
    let budget = c.dilemma("budget_review").expect("budget dilemma");
    let tax: &Choice = &budget.options[0];
    assert!(tax.lean <= -2);
    let pages = press::front_pages(
        &c.press,
        &[],
        &budget.id,
        &budget.title,
        tax,
        0,
        press::Mood::meter(50),
    );
    let tones: Vec<Tone> = pages.iter().map(|p| p.tone).collect();
    assert_eq!(tones, [Tone::Friendly, Tone::Harsh]);
    // The authored override wins over the templates.
    assert_eq!(pages[0].headline, tax.headline_left.clone().unwrap());
}

#[test]
fn a_hostile_press_shows_on_both_papers() {
    let c = content();
    let budget = c.dilemma("budget_review").expect("budget dilemma");
    let freeze = budget
        .options
        .iter()
        .find(|o| o.lean == 0)
        .expect("a centrist option");
    let warm = press::front_pages(
        &c.press,
        &[],
        &budget.id,
        &budget.title,
        freeze,
        0,
        press::Mood::meter(90),
    );
    let cold = press::front_pages(
        &c.press,
        &[],
        &budget.id,
        &budget.title,
        freeze,
        0,
        press::Mood::meter(5),
    );
    assert!(warm.iter().all(|p| p.tone == Tone::Friendly));
    assert!(cold.iter().all(|p| p.tone == Tone::Harsh));
}

#[test]
fn every_front_page_opens_an_article_in_its_own_voice() {
    let c = content();
    for seed in [1, 3, 7] {
        for papers in headlines(&c, seed) {
            for p in &papers {
                assert!(!p.opening.contains('{'), "unfilled: {}", p.opening);
                let sentences = p.opening.matches(['.', '!', '?']).count();
                assert!(sentences >= 2, "too short: {}", p.opening);
            }
            assert_ne!(papers[0].opening, papers[1].opening);
        }
    }
}

#[test]
fn an_opening_must_be_two_sentences() {
    let mut c = (*content()).clone();
    c.press.opening[0].text = "Just one sentence.".into();
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location == "press opening 1")
        .collect();
    assert_eq!(errors.len(), 1, "{errors:#?}");
}
